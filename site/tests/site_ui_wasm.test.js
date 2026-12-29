function assert(cond, msg) {
  if (!cond) throw new Error(msg || "assertion failed");
}

function makeFakeDom() {
  const attrs = new Map();
  const storage = new Map();
  const listeners = new Map();
  const classes = new Set();

  function makeEl(id) {
    return {
      id,
      hidden: true,
      value: "",
      innerHTML: "",
      textContent: "",
      attributes: new Map(),
      classList: {
        add(c) {
          classes.add(`${id}:${c}`);
        },
        remove(c) {
          classes.delete(`${id}:${c}`);
        },
        toggle(c) {
          const k = `${id}:${c}`;
          if (classes.has(k)) {
            classes.delete(k);
            return false;
          }
          classes.add(k);
          return true;
        },
      },
      setAttribute(k, v) {
        this.attributes.set(k, String(v));
      },
      getAttribute(k) {
        return this.attributes.get(k) ?? null;
      },
      addEventListener(ev, fn) {
        listeners.set(`${id}:${ev}`, fn);
      },
      querySelectorAll() {
        return [];
      },
      contains() {
        return false;
      },
    };
  }

  const themeBtn = makeEl("theme-toggle");
  const menuBtn = makeEl("docs-menu-toggle");
  const sidebar = makeEl("docs-sidebar");
  const docEl = {
    setAttribute(k, v) {
      attrs.set(k, String(v));
    },
    getAttribute(k) {
      return attrs.get(k) ?? null;
    },
  };

  const elements = {
    "#theme-toggle": themeBtn,
    "#docs-menu-toggle": menuBtn,
    "#docs-sidebar": sidebar,
  };

  const fakeDoc = {
    documentElement: docEl,
    querySelector(sel) {
      return elements[sel] ?? null;
    },
    querySelectorAll() {
      return [];
    },
    addEventListener(ev, fn) {
      listeners.set(`doc:${ev}`, fn);
    },
  };

  const fakeWin = {
    innerWidth: 1280,
    matchMedia() {
      return { matches: false };
    },
    localStorage: {
      getItem(k) {
        return storage.get(k) ?? null;
      },
      setItem(k, v) {
        storage.set(k, String(v));
      },
    },
  };

  return {
    attrs,
    storage,
    listeners,
    classes,
    themeBtn,
    menuBtn,
    sidebar,
    fakeDoc,
    fakeWin,
  };
}

Deno.test("pure-Terrane site_ui.wasm exports score_doc, make_snippet, toggle_theme_name, and drives mount() in V8", async () => {
  const bootUrl = new URL("../../site-dist/terrane.boot.mjs", import.meta.url);
  const wasmUrl = new URL(
    "../../site-dist/wasm/site_ui.wasm",
    import.meta.url,
  );
  const wasmBytes = await Deno.readFile(wasmUrl);
  assert(
    wasmBytes.byteLength > 1000 && wasmBytes.byteLength <= 65536,
    `unexpected site_ui.wasm size: ${wasmBytes.byteLength}`,
  );

  const dom = makeFakeDom();
  const prevWin = globalThis.window;
  const prevDoc = globalThis.document;
  const prevLsDesc = Object.getOwnPropertyDescriptor(
    globalThis,
    "localStorage",
  );
  try {
    globalThis.window = dom.fakeWin;
    globalThis.document = dom.fakeDoc;
    Object.defineProperty(globalThis, "localStorage", {
      value: dom.fakeWin.localStorage,
      configurable: true,
      writable: true,
    });

    const boot = await import(bootUrl.href);
    const inst = await boot.load(wasmBytes);

    assert(
      inst.callText("toggle_theme_name", "dark") === "light",
      "toggle_theme_name(dark) should return light",
    );
    assert(
      inst.callText("toggle_theme_name", "light") === "dark",
      "toggle_theme_name(light) should return dark",
    );
    assert(
      Number(
        inst.callI64(
          "score_doc",
          "Slipform SSG",
          "Guides",
          "Tarmac Views",
          "Static sites",
          "slipform views",
        ),
      ) === 18,
      "score_doc should combine title (+12) and headings (+6) hits",
    );
    assert(
      Number(
        inst.callI64(
          "score_doc",
          "Slipform SSG",
          "Guides",
          "Tarmac Views",
          "Static sites",
          "slipform missing",
        ),
      ) === 0,
      "score_doc should return 0 when any term misses",
    );
    assert(
      inst.callText(
        "make_snippet",
        "Pure Terrane static site generator",
        "terrane",
      ) ===
        "Pure Terrane static site generator",
      "make_snippet should return short text unmodified",
    );
    assert(
      inst.callText("render_empty_results").includes(
        "No matching guides found.",
      ),
      "render_empty_results should include empty state text",
    );

    // mount() ran automatically via boot.load(): verify theme toggle + mobile menu listeners!
    assert(
      dom.themeBtn.getAttribute("aria-pressed") === "false",
      "initial aria-pressed should reflect light theme",
    );
    const themeClick = dom.listeners.get("theme-toggle:click");
    assert(
      typeof themeClick === "function",
      "missing theme-toggle click listener",
    );
    themeClick();
    assert(
      dom.attrs.get("data-theme") === "dark",
      "clicking theme-toggle should set data-theme=dark",
    );
    assert(
      dom.storage.get("theme") === "dark",
      "clicking theme-toggle should persist dark theme in localStorage",
    );
    assert(
      dom.themeBtn.getAttribute("aria-pressed") === "true",
      "aria-pressed should update to true",
    );

    const menuClick = dom.listeners.get("docs-menu-toggle:click");
    assert(
      typeof menuClick === "function",
      "missing docs-menu-toggle click listener",
    );
    menuClick();
    assert(
      dom.classes.has("docs-sidebar:open"),
      "clicking docs-menu-toggle should open mobile sidebar",
    );
    assert(
      dom.menuBtn.getAttribute("aria-expanded") === "true",
      "aria-expanded should update to true",
    );
  } finally {
    globalThis.window = prevWin;
    globalThis.document = prevDoc;
    if (prevLsDesc) {
      Object.defineProperty(globalThis, "localStorage", prevLsDesc);
    } else {
      delete globalThis.localStorage;
    }
  }
});
