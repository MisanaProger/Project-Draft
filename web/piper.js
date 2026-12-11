// Нейросетевой голос Piper для озвучки пояснений (см. piper-worker.js).
// Интерфейс для приложения — window.pdPiper:
//   load(voiceId, force) — загрузить голос (force — заново, после ошибки) (≈ 63 МБ один раз, затем из кэша браузера);
//   status()             — {state: "off"|"loading"|"ready"|"error", voice, progress 0…1, message};
//   speak(text, rate)    — прочитать (прерывает предыдущее), фразы синтезируются по очереди,
//                          следующая — пока звучит текущая;
//   prefetch(text, rate) — заранее синтезировать (следующий шаг);
//   stop(), busy().
// Адреса библиотек и моделей можно переопределить до загрузки: window.PIPER_BASES = {ort, phonemize, models: [...]}.
(function () {
    "use strict";
    const BASES = Object.assign(
        {
            ort: "https://cdn.jsdelivr.net/npm/onnxruntime-web@1.18.0/dist/",
            phonemize: "https://cdn.jsdelivr.net/npm/@diffusionstudio/piper-wasm@1.0.0/build/",
            // официальные голоса Piper и зеркало
            models: [
                "https://huggingface.co/rhasspy/piper-voices/resolve/v1.0.0",
                "https://huggingface.co/diffusionstudio/piper-voices/resolve/main",
            ],
        },
        window.PIPER_BASES || {}
    );

    let worker = null;
    let st = { state: "off", voice: "", progress: 0, message: "" };
    let ctx = null;
    let nextId = 1;
    const waiting = new Map(); // id → {resolve, key}
    const cache = new Map(); // ключ фразы → Promise<AudioBuffer|null>
    let gen = 0; // номер текущей озвучки
    let source = null; // звучащий фрагмент
    let speaking = false;

    function audio() {
        if (!ctx) {
            ctx = new (window.AudioContext || window.webkitAudioContext)();
            // браузер разрешает звук после действия пользователя
            const resume = () => ctx.state !== "running" && ctx.resume();
            for (const ev of ["pointerdown", "keydown", "touchstart"]) document.addEventListener(ev, resume, true);
        }
        if (ctx.state !== "running") ctx.resume().catch(() => {});
        return ctx;
    }

    function load(voice, force) {
        if (!force && st.voice === voice && st.state !== "off") return;
        if (worker) worker.terminate();
        cache.clear();
        waiting.forEach((w) => w.resolve(null));
        waiting.clear();
        st = { state: "loading", voice, progress: 0, message: "загрузка…" };
        audio();
        worker = new Worker(new URL("piper-worker.js", document.baseURI));
        const sizes = {};
        worker.onmessage = (e) => {
            const m = e.data;
            if (m.type === "progress") {
                sizes[m.what] = [m.loaded, m.total];
                // доля по самому большому файлу — модели голоса
                const [l, t] = sizes["голос"] || [0, 1];
                st.progress = t ? Math.min(1, l / t) : 0;
                st.message = `${m.what}: ${(m.loaded / 1048576).toFixed(1)}${m.total ? " из " + (m.total / 1048576).toFixed(0) : ""} МБ`;
            } else if (m.type === "ready") {
                st = { state: "ready", voice, progress: 1, message: "готов" };
            } else if (m.type === "error") {
                st = { state: "error", voice, progress: 0, message: m.message };
            } else if (m.type === "audio") {
                const w = waiting.get(m.id);
                waiting.delete(m.id);
                if (w) w.resolve(m.error ? null : m);
            }
        };
        worker.onerror = (e) => {
            st = { state: "error", voice, progress: 0, message: e.message || "ошибка загрузки" };
        };
        worker.postMessage({ type: "load", voice, bases: BASES });
    }

    /** Фразы по предложениям: первая звучит, пока синтезируются следующие. */
    function sentences(text) {
        const out = [];
        for (let s of text.match(/[^.!?…]+[.!?…]*/g) || []) {
            s = s.trim();
            if (!s) continue;
            // длинное предложение — по запятым, кускам до ~180 знаков
            while (s.length > 220) {
                let cut = s.lastIndexOf(",", 180);
                if (cut < 60) cut = s.lastIndexOf(" ", 180);
                if (cut < 20) cut = 180;
                out.push(s.slice(0, cut + 1).trim());
                s = s.slice(cut + 1).trim();
            }
            if (/[\p{L}\p{N}]/u.test(s)) out.push(s);
        }
        // первая фраза — короткая (до запятой или двоеточия), чтобы голос зазвучал сразу,
        // пока синтезируются следующие
        if (out.length && out[0].length > 70) {
            const f = out[0];
            const m = /[,:;—]\s/g;
            let cut = -1;
            for (let x; (x = m.exec(f)); ) {
                if (x.index >= 15) {
                    cut = x.index;
                    break;
                }
            }
            if (cut > 0 && cut < f.length - 15) out.splice(0, 1, f.slice(0, cut + 1).trim(), f.slice(cut + 1).trim());
        }
        return out;
    }

    function synth(text, rate) {
        const key = rate.toFixed(2) + "|" + text;
        if (!cache.has(key)) {
            const id = nextId++;
            const p = new Promise((resolve) => waiting.set(id, { resolve, key })).then((m) => {
                if (!m) {
                    if (cache.get(key) === p) cache.delete(key);
                    return null;
                }
                const c = audio();
                const buf = c.createBuffer(1, m.pcm.length, m.rate);
                buf.copyToChannel(m.pcm, 0);
                return buf;
            });
            cache.set(key, p);
            // кэш небольшой: старые фразы вытесняются
            if (cache.size > 80) cache.delete(cache.keys().next().value);
            worker.postMessage({ type: "synth", id, text, rate });
        }
        return cache.get(key);
    }

    function stop() {
        gen++;
        speaking = false;
        if (source) {
            try {
                source.onended = null;
                source.stop();
            } catch (_) {}
            source = null;
        }
    }

    async function speak(text, rate) {
        stop();
        if (st.state !== "ready" && st.state !== "loading") return;
        const my = gen;
        const parts = sentences(text);
        if (!parts.length) return;
        // ещё не начатые фразы прошлой озвучки не нужны (кроме фраз этого текста,
        // уже заказанных заранее)
        const r = (rate || 1).toFixed(2);
        const need = new Set(parts.map((s) => r + "|" + s));
        const keep = [];
        for (const [id, w] of waiting) {
            if (need.has(w.key)) {
                keep.push(id);
            } else {
                waiting.delete(id);
                cache.delete(w.key);
                w.resolve(null);
            }
        }
        worker.postMessage({ type: "clear", keep });
        speaking = true;
        const jobs = parts.map((s) => synth(s, rate || 1));
        for (const job of jobs) {
            const buf = await job;
            if (my !== gen) return;
            if (!buf) continue;
            await new Promise((done) => {
                const c = audio();
                source = c.createBufferSource();
                source.buffer = buf;
                source.connect(c.destination);
                source.onended = () => done();
                source.start();
            });
            if (my !== gen) return;
            // короткая пауза между предложениями
            await new Promise((r) => setTimeout(r, 120));
            if (my !== gen) return;
        }
        speaking = false;
        source = null;
    }

    window.pdPiper = {
        load,
        status: () => Object.assign({}, st),
        speak: (text, rate) => {
            speak(String(text), +rate || 1);
        },
        prefetch: (text, rate) => {
            if (st.state === "ready") sentences(String(text)).forEach((s) => synth(s, +rate || 1));
        },
        stop,
        busy: () => speaking,
    };
})();
