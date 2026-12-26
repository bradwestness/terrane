function assert(cond, msg) {
  if (!cond) throw new Error(msg || "assertion failed");
}

Deno.test("videos.html embeds the Terrane YouTube playlist and featured episodes safely", async () => {
  const html = await Deno.readTextFile(
    new URL("../videos.html", import.meta.url),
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
    html.includes("https://www.youtube-nocookie.com/embed/OT2-riJs_sw?rel=0"),
    "videos.html missing Wasm by Design & HttpArena Episode 3 embed",
  );
  assert(
    html.includes("https://youtu.be/OT2-riJs_sw"),
    "videos.html missing direct Episode 3 YouTube link",
  );
  assert(
    html.includes('href="videos.html" aria-current="page"'),
    "videos.html missing active nav indicator",
  );
  assert(
    html.includes('<script src="site-theme.js"></script>'),
    "videos.html missing site-theme.js",
  );
});

Deno.test("pave.html covers the three-pronged Pave family with unique SVG defs and demo embed", async () => {
  const html = await Deno.readTextFile(
    new URL("../pave.html", import.meta.url),
  );
  for (
    const needle of [
      "Pave (Web)",
      "Pave Desktop",
      "Pave Mobile",
      'id="fig-pave-family"',
      "terrane init my-app --pave",
      "pave-architect",
      "terrane_pave_plan",
      "https://github.com/bradwestness/terrane/wiki/Pave-Desktop",
      "https://www.youtube-nocookie.com/embed/yeB1y1o6AcQ?rel=0",
      'href="pave.html" aria-current="page"',
      '<script src="site-theme.js"></script>',
    ]
  ) {
    assert(
      html.includes(needle),
      `pave.html missing expected content: ${needle}`,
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

Deno.test("index.html, sitemap.xml, and build-site.sh wire pave.html and videos.html", async () => {
  const indexHtml = await Deno.readTextFile(
    new URL("../index.html", import.meta.url),
  );
  const sitemap = await Deno.readTextFile(
    new URL("../sitemap.xml", import.meta.url),
  );
  const buildScript = await Deno.readTextFile(
    new URL("../../scripts/build-site.sh", import.meta.url),
  );

  assert(
    indexHtml.includes('href="pave.html"'),
    "index.html missing pave.html link",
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
    sitemap.includes("https://terrane.westness.cc/videos.html"),
    "sitemap.xml missing videos.html",
  );
  assert(
    buildScript.includes("site/pave.html"),
    "build-site.sh missing pave.html copy",
  );
  assert(
    buildScript.includes("site/videos.html"),
    "build-site.sh missing videos.html copy",
  );
  assert(
    buildScript.includes("site/site-theme.js"),
    "build-site.sh missing site-theme.js copy",
  );
});
