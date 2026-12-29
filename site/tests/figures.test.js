function assert(cond, msg) {
  if (!cond) throw new Error(msg || "assertion failed");
}

Deno.test("encyclopedia site includes all three geological textbook figures with unique SVG defs", async () => {
  const html = await Deno.readTextFile(
    new URL("../../site-dist/index.html", import.meta.url),
  );
  const css = await Deno.readTextFile(
    new URL("../styles.css", import.meta.url),
  );
  const playground = await Deno.readTextFile(
    new URL("../playground.js", import.meta.url),
  );

  for (
    const id of [
      "fig-terrane-strata",
      "fig-verification-cycle",
      "fig-plate-accretion",
    ]
  ) {
    assert(html.includes(`id="${id}"`), `missing geological figure #${id}`);
  }
  for (const num of ["Figure 1", "Figure 2", "Figure 3"]) {
    assert(
      html.includes(`<span class="geo-fig-num">${num}</span>`),
      `missing caption ${num}`,
    );
  }
  assert(
    !html.includes("Plate I"),
    "overloaded Plate I figure label remains in index.html",
  );
  assert(
    !html.includes("pg-showcase-bar"),
    "redundant pg-showcase-bar toolbar remains in index.html",
  );

  // Ensure every geological figure carries an accessible SVG diagram.
  const geoSvgs = [...html.matchAll(/<svg class="geo-svg"[^>]*>/g)];
  assert(
    geoSvgs.length === 3,
    `expected 3 geological SVGs, found ${geoSvgs.length}`,
  );
  for (const [tag] of geoSvgs) {
    assert(tag.includes('role="img"'), `geo SVG missing role="img": ${tag}`);
    assert(
      tag.includes('aria-label="Figure '),
      `geo SVG missing Figure aria-label: ${tag}`,
    );
  }

  // Ensure SVG <defs> IDs are unique across the entire document.
  const defIds = [...html.matchAll(/<(?:pattern|marker) id="([^"]+)"/g)].map((
    m,
  ) => m[1]);
  assert(
    defIds.length >= 6,
    `expected geological patterns and markers, found ${defIds.length}`,
  );
  assert(
    new Set(defIds).size === defIds.length,
    `duplicate SVG def IDs: ${defIds.join(", ")}`,
  );

  // Ensure the legacy flywheel widget is completely removed.
  assert(
    !html.includes("fw-runway") && !html.includes("fw-dial"),
    "legacy flywheel markup remains in index.html",
  );
  assert(
    !css.includes(".fw-runway") && !css.includes(".fw-dial"),
    "legacy flywheel styles remain in styles.css",
  );
  assert(
    !playground.includes("flywheel"),
    "legacy flywheel import remains in playground.js",
  );
});
