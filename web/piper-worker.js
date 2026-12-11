// Нейросетевой синтез русской речи Piper в браузере (фоновый поток, чтобы не подвешивать
// интерфейс). Текст → фонемы (espeak-ng, piper_phonemize в WebAssembly) → модель VITS
// (onnxruntime-web) → звук PCM 22 кГц.
//
// Сообщения от страницы:
//   {type: "load", voice, bases}   — загрузить голос (модель кэшируется в Cache Storage);
//   {type: "synth", id, text, rate} — синтезировать фразу;
//   {type: "clear", keep: [id…]}   — отменить ещё не начатые фразы, кроме keep.
// Ответы: {type: "progress", loaded, total, what}, {type: "ready", voice}, {type: "error", message},
//   {type: "audio", id, pcm: Float32Array, rate: частота дискретизации}.

let bases = null;
let ready = null; // Promise загрузки голоса
let voiceId = null;
let config = null;
let session = null;
let phonData = null; // ArrayBuffer piper_phonemize.data (espeak-ng-data)
let phonWasm = null; // ArrayBuffer piper_phonemize.wasm
const queue = [];
let running = false;

const MODEL_CACHE = "piper-voices-v1";

function post(msg, transfer) {
    self.postMessage(msg, transfer || []);
}

/** Загрузка с прогрессом; модели — через Cache Storage (качаются один раз). */
async function fetchBytes(urls, what, cacheable) {
    let lastErr = null;
    const cache = cacheable && self.caches ? await caches.open(MODEL_CACHE) : null;
    for (const url of urls) {
        try {
            if (cache) {
                const hit = await cache.match(url);
                if (hit) return await hit.arrayBuffer();
            }
            const res = await fetch(url);
            if (!res.ok) throw new Error(`${url}: HTTP ${res.status}`);
            const total = +(res.headers.get("Content-Length") || 0);
            const reader = res.body.getReader();
            const chunks = [];
            let loaded = 0;
            let last = 0;
            for (;;) {
                const { done, value } = await reader.read();
                if (done) break;
                chunks.push(value);
                loaded += value.length;
                if (loaded - last > 256 * 1024) {
                    last = loaded;
                    post({ type: "progress", loaded, total, what });
                }
            }
            const buf = new Uint8Array(loaded);
            let off = 0;
            for (const c of chunks) {
                buf.set(c, off);
                off += c.length;
            }
            if (cache) {
                await cache.put(url, new Response(buf.slice(0), { headers: { "Content-Type": "application/octet-stream" } }));
            }
            return buf.buffer;
        } catch (e) {
            lastErr = e;
        }
    }
    throw lastErr || new Error("не удалось загрузить " + what);
}

/** Путь к модели: ru_RU-irina-medium → ru/ru_RU/irina/medium/ru_RU-irina-medium.onnx */
function modelPath(id) {
    const [loc, speaker, quality] = id.split("-");
    return `${loc.split("_")[0]}/${loc}/${speaker}/${quality}/${id}.onnx`;
}

async function load(id) {
    importScripts(bases.ort + "ort.wasm.min.js", bases.phonemize + "piper_phonemize.js");
    ort.env.wasm.wasmPaths = bases.ort;
    ort.env.wasm.numThreads = self.crossOriginIsolated ? Math.min(4, navigator.hardwareConcurrency || 1) : 1;
    [phonWasm, phonData] = await Promise.all([
        fetchBytes([bases.phonemize + "piper_phonemize.wasm"], "фонемайзер", true),
        fetchBytes([bases.phonemize + "piper_phonemize.data"], "словари espeak-ng", true),
    ]);
    const path = modelPath(id);
    const urls = bases.models.map((b) => `${b}/${path}`);
    config = JSON.parse(new TextDecoder().decode(await fetchBytes(urls.map((u) => u + ".json"), "настройки голоса", true)));
    const model = await fetchBytes(urls, "голос", true);
    session = await ort.InferenceSession.create(model, { executionProviders: ["wasm"] });
    voiceId = id;
}

/** Фонемы фразы (номера фонем модели). */
function phonemize(text) {
    return new Promise((resolve, reject) => {
        let done = false;
        createPiperPhonemize({
            wasmBinary: phonWasm,
            // словари espeak-ng — из уже загруженного файла, без повторной загрузки
            getPreloadedPackage: () => phonData.slice(0),
            print: (data) => {
                if (done) return;
                done = true;
                try {
                    resolve(JSON.parse(data).phoneme_ids);
                } catch (e) {
                    reject(e);
                }
            },
            printErr: (m) => {
                if (!done && /error/i.test(m)) {
                    done = true;
                    reject(new Error(m));
                }
            },
            locateFile: (u) => bases.phonemize + u,
        })
            .then((m) => {
                m.callMain(["-l", config.espeak.voice, "--input", JSON.stringify([{ text }]), "--espeak_data", "/espeak-ng-data"]);
            })
            .catch(reject);
    });
}

async function synth(text, rate) {
    const ids = await phonemize(text);
    const inf = config.inference || {};
    const feeds = {
        input: new ort.Tensor("int64", BigInt64Array.from(ids.map(BigInt)), [1, ids.length]),
        input_lengths: new ort.Tensor("int64", BigInt64Array.from([BigInt(ids.length)]), [1]),
        // скорость — через длительность фонем (высота голоса не меняется)
        scales: new ort.Tensor("float32", Float32Array.from([inf.noise_scale ?? 0.667, (inf.length_scale ?? 1) / (rate || 1), inf.noise_w ?? 0.8]), [3]),
    };
    if (config.num_speakers > 1) feeds.sid = new ort.Tensor("int64", BigInt64Array.from([0n]), [1]);
    const out = await session.run(feeds);
    return out.output.data;
}

async function pump() {
    if (running) return;
    running = true;
    while (queue.length) {
        const job = queue.shift();
        try {
            await ready;
            const pcm = await synth(job.text, job.rate);
            post({ type: "audio", id: job.id, pcm, rate: config.audio.sample_rate }, [pcm.buffer]);
        } catch (e) {
            post({ type: "audio", id: job.id, error: String(e && e.message || e) });
        }
    }
    running = false;
}

self.onmessage = (e) => {
    const m = e.data;
    if (m.type === "load") {
        bases = m.bases;
        ready = load(m.voice).then(
            () => post({ type: "ready", voice: m.voice }),
            (err) => {
                post({ type: "error", message: String(err && err.message || err) });
                throw err;
            }
        );
        ready.catch(() => {});
    } else if (m.type === "synth") {
        queue.push(m);
        pump();
    } else if (m.type === "clear") {
        // отменить ещё не начатые фразы, кроме нужных (`keep` — их номера)
        const keep = new Set(m.keep || []);
        const rest = queue.filter((j) => keep.has(j.id));
        queue.length = 0;
        queue.push(...rest);
    }
};
