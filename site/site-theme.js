// Lightweight theme toggle for standalone Terrane monograph pages (pave.html, videos.html).
(function () {
  const root = document.documentElement;
  const btn = document.getElementById("theme-toggle");
  if (!btn) return;

  function resolveTheme() {
    const attr = root.getAttribute("data-theme");
    if (attr === "dark" || attr === "light") return attr;
    return globalThis.matchMedia?.("(prefers-color-scheme: dark)").matches
      ? "dark"
      : "light";
  }

  function applyTheme(next) {
    root.setAttribute("data-theme", next);
    btn.setAttribute("aria-pressed", String(next === "dark"));
    try {
      localStorage.setItem("theme", next);
    } catch (_e) {
      // Ignore storage errors in restricted browsing modes.
    }
  }

  btn.setAttribute("aria-pressed", String(resolveTheme() === "dark"));
  btn.addEventListener("click", () => {
    const next = resolveTheme() === "dark" ? "light" : "dark";
    applyTheme(next);
  });
})();
