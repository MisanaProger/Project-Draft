// Service worker Project Draft: приложение работает без сети после первого открытия.
// Страница — «сначала сеть» (чтобы получать обновления), остальное (wasm, js, шрифты,
// значки) — из кэша с фоновым обновлением. Имена wasm/js у trunk содержат хэш, поэтому
// старые версии вытесняются сами: кэш чистится при смене CACHE.
const CACHE = "project-draft-v1";

self.addEventListener("install", () => self.skipWaiting());

self.addEventListener("activate", (e) => {
    e.waitUntil(
        caches.keys()
            .then((keys) => Promise.all(keys.filter((k) => k !== CACHE).map((k) => caches.delete(k))))
            .then(() => self.clients.claim())
    );
});

self.addEventListener("fetch", (e) => {
    const req = e.request;
    if (req.method !== "GET" || new URL(req.url).origin !== self.location.origin) return;
    if (req.mode === "navigate") {
        e.respondWith(
            fetch(req)
                .then((res) => {
                    const copy = res.clone();
                    caches.open(CACHE).then((c) => c.put(req, copy));
                    return res;
                })
                .catch(() => caches.match(req).then((r) => r || caches.match("./")))
        );
        return;
    }
    e.respondWith(
        caches.open(CACHE).then((c) =>
            c.match(req).then((hit) => {
                const net = fetch(req)
                    .then((res) => {
                        if (res.ok) c.put(req, res.clone());
                        return res;
                    })
                    .catch(() => hit);
                return hit || net;
            })
        )
    );
});
