function assert(cond, msg) {
  if (!cond) throw new Error(msg || "assertion failed");
}

function stripTags(html) {
  return html.replace(/<[^>]+>/g, "");
}

Deno.test("videos.html embeds the Terrane YouTube playlist and featured episodes safely", async () => {
  const html = await Deno.readTextFile(
    new URL("../../site-dist/videos.html", import.meta.url),
  );
  assert(
    html.includes(
      'src="https://www.youtube-nocookie.com/embed/videoseries?list=PLJkexMJ6f3j4&rel=0"',
    ),
    "videos.html missing privacy-enhanced playlist embed",
  );
  assert(
    html.includes("https://www.youtube.com/playlist?list=PLJkexMJ6f3j4"),
    "videos.html missing direct YouTube playlist link",
  );
  assert(
    html.includes("https://www.youtube-nocookie.com/embed/9NziWucmIro?rel=0"),
    "videos.html missing Terrane overview video embed",
  );
  assert(
    html.includes("https://www.youtube-nocookie.com/embed/yeB1y1o6AcQ?rel=0"),
    "videos.html missing Pave demo video embed",
  );
  assert(
    html.includes("https://www.youtube-nocookie.com/embed/Z684KDZ3ZUI?rel=0"),
    "videos.html missing Wasm by Design & HttpArena Episode 3 embed",
  );
  assert(
    html.includes("https://youtu.be/Z684KDZ3ZUI"),
    "videos.html missing direct Episode 3 YouTube link",
  );
  assert(
    html.includes("https://www.youtube-nocookie.com/embed/9wnkiaQYSqQ?rel=0"),
    "videos.html missing Episode 4 OCI Containers embed",
  );
  assert(
    html.includes("https://youtu.be/9wnkiaQYSqQ"),
    "videos.html missing direct Episode 4 YouTube link",
  );
  assert(
    html.includes("https://www.youtube-nocookie.com/embed/Ln0Ys26kfac?rel=0"),
    "videos.html missing Episode 5 Pave Desktop embed",
  );
  assert(
    html.includes("https://youtu.be/Ln0Ys26kfac"),
    "videos.html missing direct Episode 5 YouTube link",
  );
  assert(
    html.includes("https://www.youtube-nocookie.com/embed/Jq_b3k2DP_E?rel=0"),
    "videos.html missing Episode 6 Production Diagnostics embed",
  );
  assert(
    html.includes("https://youtu.be/Jq_b3k2DP_E"),
    "videos.html missing direct Episode 6 YouTube link",
  );
  assert(
    html.includes("https://www.youtube-nocookie.com/embed/w8V_91dD-OY?rel=0"),
    "videos.html missing Episode 7 Zero-Trust Capabilities & CEL embed",
  );
  assert(
    html.includes("https://youtu.be/w8V_91dD-OY"),
    "videos.html missing direct Episode 7 YouTube link",
  );
  assert(
    html.includes('href="videos.html" aria-current="page"'),
    "videos.html missing active nav indicator",
  );
  assert(
    html.includes('href="weir.html"'),
    "videos.html missing weir.html nav link",
  );
  assert(
    html.includes('href="docs/"'),
    "videos.html missing docs/ nav link",
  );
  assert(
    html.includes(
      '<script type="module" src="terrane.boot.mjs" data-wasm="wasm/site_ui.wasm"></script>',
    ),
    "videos.html missing pure-Terrane site_ui.wasm boot tag",
  );
});

Deno.test("pave.html covers the three-pronged Pave family cleanly with unique SVG defs and hosted docs links", async () => {
  const html = await Deno.readTextFile(
    new URL("../../site-dist/pave.html", import.meta.url),
  );
  const text = stripTags(html);
  assert(
    html.includes('class="tok-'),
    "pave.html should be syntax-highlighted by Slipform",
  );
  for (
    const needle of [
      "Pave (Web)",
      "Pave Desktop",
      "Pave Mobile (Android &amp; iOS)",
      "XCFramework",
      "PAVE_DATA_DIR",
      "ext/pave/pubsub_backplane",
      'id="fig-pave-family"',
      "pave-architect",
      "terrane_pave_plan",
      'href="docs/Pave-Web-Framework.html"',
      'href="docs/Pave-Desktop.html"',
      'href="weir.html"',
      'href="docs/"',
      "https://www.youtube-nocookie.com/embed/yeB1y1o6AcQ?rel=0",
      "https://www.youtube-nocookie.com/embed/Ln0Ys26kfac?rel=0",
      'href="pave.html" aria-current="page"',
      '<script type="module" src="terrane.boot.mjs" data-wasm="wasm/site_ui.wasm"></script>',
    ]
  ) {
    assert(
      html.includes(needle),
      `pave.html missing expected content: ${needle}`,
    );
  }
  assert(
    text.includes("terrane init my-app --pave"),
    "pave.html missing expected command text: terrane init my-app --pave",
  );
  for (const stale of ["Phases 1–2 Shipped", "Phase 3 Shipped", "SHIPPED ·"]) {
    assert(
      !html.includes(stale),
      `pave.html retains internal phase/shipped wording: ${stale}`,
    );
  }

  const defIds = [...html.matchAll(/<(?:pattern|marker) id="([^"]+)"/g)].map(
    (m) => m[1],
  );
  assert(defIds.length >= 3, "pave.html expected at least 3 SVG defs");
  assert(
    new Set(defIds).size === defIds.length,
    `pave.html duplicate SVG def IDs: ${defIds.join(", ")}`,
  );
});

Deno.test("weir.html defines what a weir is, covers multi-source fault isolation and decision valves, and has unique SVG defs", async () => {
  const html = await Deno.readTextFile(
    new URL("../../site-dist/weir.html", import.meta.url),
  );
  const text = stripTags(html);
  assert(
    html.includes('class="tok-'),
    "weir.html should be syntax-highlighted by Slipform",
  );
  for (
    const needle of [
      "What Is a Weir?",
      'id="fig-weir-hydraulic"',
      'id="fig-weir-host"',
      "WeirHost",
      "WeirHttpHost",
      "CircuitBreaker",
      "ext/decision",
      "hybrid_valve_router",
      "ext/weir/cache",
      'href="docs/Weir.html"',
      'href="docs/Weir-Sources-Sinks-and-Fault-Isolation.html"',
      'href="docs/Weir-Valves-Rules-Decisions-and-Caching.html"',
      'href="docs/Weir-Topologies-Simulation-and-Ops.html"',
      'href="docs/Ext-Decision.html"',
      'href="weir.html" aria-current="page"',
      '<script type="module" src="terrane.boot.mjs" data-wasm="wasm/site_ui.wasm"></script>',
    ]
  ) {
    assert(
      html.includes(needle),
      `weir.html missing expected content: ${needle}`,
    );
  }
  for (
    const cmd of ["terrane init my-router --weir", "terrane gen weir --check"]
  ) {
    assert(
      text.includes(cmd),
      `weir.html missing expected command text: ${cmd}`,
    );
  }

  const defIds = [...html.matchAll(/<(?:pattern|marker) id="([^"]+)"/g)].map(
    (m) => m[1],
  );
  assert(defIds.length >= 8, "weir.html expected at least 8 SVG defs");
  assert(
    new Set(defIds).size === defIds.length,
    `weir.html duplicate SVG def IDs: ${defIds.join(", ")}`,
  );
});

Deno.test("index.html, sitemap.xml, build-site.sh, and docs assets wire pave.html, weir.html, videos.html, and docs/", async () => {
  const indexHtml = await Deno.readTextFile(
    new URL("../../site-dist/index.html", import.meta.url),
  );
  const sitemap = await Deno.readTextFile(
    new URL("../../site-dist/sitemap.xml", import.meta.url),
  );
  const buildScript = await Deno.readTextFile(
    new URL("../../scripts/build-site.sh", import.meta.url),
  );
  const docsCss = await Deno.readTextFile(
    new URL("../docs.css", import.meta.url),
  );
  const siteClientSrc = await Deno.readTextFile(
    new URL("../client/.trn/main.trn", import.meta.url),
  );

  assert(
    indexHtml.includes('href="pave.html"'),
    "index.html missing pave.html link",
  );
  assert(
    indexHtml.includes('href="weir.html"'),
    "index.html missing weir.html link",
  );
  assert(
    indexHtml.includes('href="docs/"'),
    "index.html missing docs/ link",
  );
  assert(
    indexHtml.includes('href="videos.html"'),
    "index.html missing videos.html link",
  );
  assert(
    indexHtml.includes('href="videos.html#wasm-httparena"'),
    "index.html missing Episode 3 architecture walkthrough link",
  );
  assert(
    sitemap.includes("https://terrane.westness.cc/pave.html"),
    "sitemap.xml missing pave.html",
  );
  assert(
    sitemap.includes("https://terrane.westness.cc/weir.html"),
    "sitemap.xml missing weir.html",
  );
  assert(
    sitemap.includes("https://terrane.westness.cc/docs/"),
    "sitemap.xml missing docs/",
  );
  assert(
    sitemap.includes("https://terrane.westness.cc/videos.html"),
    "sitemap.xml missing videos.html",
  );
  const siteLayout = await Deno.readTextFile(
    new URL("../builder/views/layouts/site.trn.html", import.meta.url),
  );
  assert(
    siteLayout.includes("@theme('theme', '#f9f6ee', '#1b1814')"),
    "site layout should use Tarmac @theme(...) directive",
  );
  assert(
    indexHtml.includes('localStorage.getItem("theme")'),
    "compiled index.html missing @theme zero-FOUC bootstrap script",
  );
  assert(
    buildScript.includes("build site/client"),
    "build-site.sh missing pure-Terrane site/client Wasm build",
  );
  assert(
    buildScript.includes("site/docs.css"),
    "build-site.sh missing docs.css copy",
  );
  assert(
    buildScript.includes("site/builder"),
    "build-site.sh missing pure-Terrane site/builder invocation",
  );
  assert(
    docsCss.includes(".docs-shell"),
    "docs.css missing .docs-shell layout styles",
  );
  assert(
    docsCss.includes(".docs-nav-summary"),
    "docs.css missing collapsible .docs-nav-summary styles",
  );
  assert(
    siteClientSrc.includes("search-index.json"),
    "site/client/.trn/main.trn missing search-index.json fetch",
  );
  for (
    const needle of [
      'id="pg-share-btn"',
      'id="pg-fix-btn"',
      'id="pg-witness-card"',
      'id="pg-spec-backdrop"',
      'id="pg-source-backdrop"',
      'id="pg-diag-list"',
      'data-spec-view="split"',
    ]
  ) {
    assert(
      indexHtml.includes(needle),
      `index.html missing 1.0 playground control: ${needle}`,
    );
  }
  for (
    const needle of [
      "site/workbench-wasm.js",
      "build site/workbench",
      "site/builder",
      "transfer_guard.wasm",
      "billing_calc.wasm",
    ]
  ) {
    assert(
      buildScript.includes(needle),
      `build-site.sh missing 1.0 playground asset/preset: ${needle}`,
    );
  }
  const presetsSrc = await Deno.readTextFile(
    new URL("../builder/.trn/presets.trn", import.meta.url),
  );
  for (const needle of ['"z3_counterexample"', '"cap_confinement"']) {
    assert(
      presetsSrc.includes(needle),
      `site/builder/.trn/presets.trn missing 1.0 preset: ${needle}`,
    );
  }
  const docsView = await Deno.readTextFile(
    new URL("../builder/views/docs_page.trn.html", import.meta.url),
  );
  assert(
    docsView.includes("@extends('layouts/base.trn.html')"),
    "site/builder/views/docs_page.trn.html should use compile-time @extends layout inheritance",
  );
});
