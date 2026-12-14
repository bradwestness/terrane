// Minimal Cross-Origin Isolation Service Worker for static GitHub Pages hosting.
// Adds COOP/COEP headers so `z3-solver` WebAssembly pthreads (`SharedArrayBuffer`)
// can run client-side proofs at https://terrane.westness.cc with zero backend.

if (typeof document === "undefined") {
  self.addEventListener("install", () => self.skipWaiting());
  self.addEventListener("activate", (event) => {
    event.waitUntil(self.clients.claim());
  });
  self.addEventListener("fetch", (event) => {
    const req = event.request;
    if (req.cache === "only-if-cached" && req.mode !== "same-origin") {
      return;
    }
    const url = new URL(req.url);
    if (url.origin !== self.location.origin) {
      return;
    }
    event.respondWith(
      fetch(req)
        .then((res) => {
          if (res.status === 0) return res;
          const headers = new Headers(res.headers);
          headers.set("Cross-Origin-Embedder-Policy", "credentialless");
          headers.set("Cross-Origin-Opener-Policy", "same-origin");
          return new Response(res.body, {
            status: res.status,
            statusText: res.statusText,
            headers,
          });
        }),
    );
  });
} else {
  (() => {
    if (globalThis.crossOriginIsolated) return;
    if (!("serviceWorker" in navigator)) return;
    const key = "terrane-coi-reloaded";
    navigator.serviceWorker.register("./coi-serviceworker.js").then((reg) => {
      if (reg.active && !navigator.serviceWorker.controller) {
        try {
          if (!sessionStorage.getItem(key)) {
            sessionStorage.setItem(key, "1");
            globalThis.location.reload();
          }
        } catch {
          // Ignore private-browsing storage restrictions.
        }
      }
      navigator.serviceWorker.addEventListener("controllerchange", () => {
        try {
          if (!sessionStorage.getItem(key)) {
            sessionStorage.setItem(key, "1");
            globalThis.location.reload();
          }
        } catch {
          // Ignore storage restrictions.
        }
      });
    }).catch(() => {
      // Service workers are unavailable on non-secure origins; playground still works without Z3.
    });
  })();
}
