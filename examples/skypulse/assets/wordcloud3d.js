// SkyPulse 3D Word Cloud (Three.js WebGL with zero-dep 3D Canvas fallback)
// Showcases bidirectional JS <-> Terrane WebAssembly closure interop:
//   Terrane -> JS: renderWordCloud3D(layoutRows) updates 3D sphere nodes
//   JS -> Terrane: clicking a 3D word invokes the capturing Terrane closure directly
window.SkyPulseWordCloud = (() => {
  const TIER_COLORS = ["#94a3b8", "#38bdf8", "#f472b6"];

  function parseLayout(raw) {
    const out = [];
    if (!raw) return out;
    for (const line of raw.split("\n")) {
      if (!line) continue;
      const parts = line.split("|");
      if (parts.length < 4) continue;
      out.push({
        word: parts[0],
        weight: Number(parts[1]) || 30,
        tier: Math.max(0, Math.min(2, Number(parts[2]) || 0)),
        count: Number(parts[3]) || 1,
      });
    }
    return out;
  }

  function fibonacciSphere(n) {
    const pts = [];
    const phi = Math.PI * (3 - Math.sqrt(5));
    for (let i = 0; i < n; i++) {
      const y = n > 1 ? 1 - (i / (n - 1)) * 2 : 0;
      const r = Math.sqrt(Math.max(0, 1 - y * y));
      const theta = phi * i;
      pts.push({ x: Math.cos(theta) * r, y, z: Math.sin(theta) * r });
    }
    return pts;
  }

  function makeWordTexture(THREE, item, selected) {
    const c = document.createElement("canvas");
    c.width = 256;
    c.height = 64;
    const ctx = c.getContext("2d");
    const color = selected ? "#fde047" : TIER_COLORS[item.tier];
    ctx.clearRect(0, 0, c.width, c.height);
    if (selected) {
      ctx.fillStyle = "rgba(250, 204, 21, 0.18)";
      ctx.strokeStyle = "rgba(250, 204, 21, 0.85)";
      ctx.lineWidth = 2;
      ctx.beginPath();
      ctx.roundRect(12, 10, c.width - 24, c.height - 20, 18);
      ctx.fill();
      ctx.stroke();
    }
    const fontSize = Math.round(18 + (item.weight / 100) * 18);
    ctx.font = `700 ${fontSize}px ui-sans-serif, system-ui, -apple-system, sans-serif`;
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.shadowColor = color;
    ctx.shadowBlur = selected ? 14 : 8;
    ctx.fillStyle = color;
    ctx.fillText(item.word.slice(0, 18), c.width / 2, c.height / 2);
    const tex = new THREE.CanvasTexture(c);
    tex.needsUpdate = true;
    return tex;
  }

  function createBridge() {
    let stage = null;
    let onWordClosure = null;
    let items = [];
    let selectedWord = "";
    let rotX = 0.25, rotY = 0.0, dragging = false, lastX = 0, lastY = 0;
    let rendererKind = "canvas3d";

    // Three.js state (used when window.THREE is loaded)
    let tScene = null, tCam = null, tRenderer = null, tGroup = null, tSprites = [];
    // Fallback 2D-projected 3D Canvas state
    let cv = null, ctx = null, hitBoxes = [];

    function setupCanvasFallback(el) {
      el.innerHTML = "";
      cv = document.createElement("canvas");
      cv.style.width = "100%";
      cv.style.height = "100%";
      cv.style.display = "block";
      el.appendChild(cv);
      ctx = cv.getContext("2d");
      rendererKind = "canvas3d";
    }

    function setupThree(el) {
      const THREE = window.THREE;
      el.innerHTML = "";
      const w = Math.max(240, el.clientWidth || 480);
      const h = Math.max(180, el.clientHeight || 250);
      tScene = new THREE.Scene();
      tCam = new THREE.PerspectiveCamera(45, w / h, 0.1, 100);
      tCam.position.z = 4.2;
      tRenderer = new THREE.WebGLRenderer({ antialias: true, alpha: true });
      tRenderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
      tRenderer.setSize(w, h);
      el.appendChild(tRenderer.domElement);
      tGroup = new THREE.Group();
      // Wireframe orbital meridian rings for depth perception
      const ringGeo = new THREE.TorusGeometry(1.55, 0.008, 8, 64);
      const ringMat = new THREE.MeshBasicMaterial({ color: 0x334155, transparent: true, opacity: 0.45 });
      tGroup.add(new THREE.Mesh(ringGeo, ringMat));
      const ring2 = new THREE.Mesh(ringGeo, ringMat);
      ring2.rotation.y = Math.PI / 2;
      tGroup.add(ring2);
      tScene.add(tGroup);
      rendererKind = "three.js";
    }

    function rebuildThreeSprites() {
      if (!tGroup || !window.THREE) return;
      const THREE = window.THREE;
      for (const s of tSprites) {
        if (s.material && s.material.map) s.material.map.dispose();
        if (s.material) s.material.dispose();
        tGroup.remove(s);
      }
      tSprites = [];
      const pts = fibonacciSphere(items.length);
      for (let i = 0; i < items.length; i++) {
        const it = items[i];
        const tex = makeWordTexture(THREE, it, it.word === selectedWord);
        const mat = new THREE.SpriteMaterial({ map: tex, transparent: true, depthWrite: false });
        const sp = new THREE.Sprite(mat);
        const scale = 0.72 + (it.weight / 100) * 0.65;
        sp.scale.set(scale * 1.9, scale * 0.48, 1);
        sp.position.set(pts[i].x * 1.55, pts[i].y * 1.35, pts[i].z * 1.55);
        sp.userData = { word: it.word };
        tGroup.add(sp);
        tSprites.push(sp);
      }
    }

    function selectWord(word) {
      selectedWord = word;
      if (rendererKind === "three.js") rebuildThreeSprites();
      if (typeof onWordClosure === "function") {
        // JS -> Terrane: invoke live capturing Terrane closure directly via __indirect_function_table!
        return onWordClosure(word);
      }
      return "";
    }

    function handleClick(e) {
      if (!stage) return;
      const rect = stage.getBoundingClientRect();
      const x = e.clientX - rect.left;
      const y = e.clientY - rect.top;
      if (rendererKind === "three.js" && window.THREE && tCam && tSprites.length) {
        const THREE = window.THREE;
        const ndc = new THREE.Vector2((x / rect.width) * 2 - 1, -(y / rect.height) * 2 + 1);
        const ray = new THREE.Raycaster();
        ray.setFromCamera(ndc, tCam);
        const hits = ray.intersectObjects(tSprites, false);
        if (hits.length > 0 && hits[0].object.userData.word) {
          selectWord(hits[0].object.userData.word);
        }
        return;
      }
      for (let i = hitBoxes.length - 1; i >= 0; i--) {
        const b = hitBoxes[i];
        if (x >= b.x - b.w / 2 && x <= b.x + b.w / 2 && y >= b.y - b.h / 2 && y <= b.y + b.h / 2) {
          selectWord(b.word);
          return;
        }
      }
    }

    function renderCanvasFrame() {
      if (!cv || !ctx || !stage) return;
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      const w = Math.max(240, stage.clientWidth || 480);
      const h = Math.max(180, stage.clientHeight || 250);
      if (cv.width !== Math.round(w * dpr) || cv.height !== Math.round(h * dpr)) {
        cv.width = Math.round(w * dpr);
        cv.height = Math.round(h * dpr);
      }
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, w, h);
      const cx = w / 2, cy = h / 2, rad = Math.min(w, h) * 0.37;
      ctx.strokeStyle = "rgba(148, 163, 184, 0.16)";
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.arc(cx, cy, rad, 0, Math.PI * 2);
      ctx.stroke();

      const pts = fibonacciSphere(items.length);
      const cosY = Math.cos(rotY), sinY = Math.sin(rotY);
      const cosX = Math.cos(rotX), sinX = Math.sin(rotX);
      const proj = [];
      for (let i = 0; i < items.length; i++) {
        const p = pts[i];
        const x1 = p.x * cosY - p.z * sinY;
        const z1 = p.x * sinY + p.z * cosY;
        const y2 = p.y * cosX - z1 * sinX;
        const z2 = p.y * sinX + z1 * cosX;
        const persp = 2.6 / (2.6 - z2);
        proj.push({ it: items[i], x: cx + x1 * rad * persp, y: cy + y2 * rad * persp, z: z2, s: persp });
      }
      proj.sort((a, b) => a.z - b.z);
      hitBoxes = [];
      for (const n of proj) {
        const isSel = n.it.word === selectedWord;
        const fs = Math.round((11 + (n.it.weight / 100) * 11) * Math.max(0.65, n.s));
        const alpha = Math.max(0.28, Math.min(1, (n.z + 1.4) / 2.2));
        ctx.font = `700 ${fs}px ui-sans-serif, system-ui, sans-serif`;
        ctx.textAlign = "center";
        ctx.textBaseline = "middle";
        const tw = ctx.measureText(n.it.word).width + 14;
        const th = fs + 10;
        if (isSel) {
          ctx.fillStyle = "rgba(250, 204, 21, 0.22)";
          ctx.strokeStyle = "#fde047";
          ctx.beginPath();
          ctx.roundRect(n.x - tw / 2, n.y - th / 2, tw, th, 8);
          ctx.fill();
          ctx.stroke();
        }
        ctx.globalAlpha = isSel ? 1 : alpha;
        ctx.fillStyle = isSel ? "#fde047" : TIER_COLORS[n.it.tier];
        ctx.fillText(n.it.word, n.x, n.y);
        ctx.globalAlpha = 1;
        hitBoxes.push({ word: n.it.word, x: n.x, y: n.y, w: tw, h: th });
      }
    }

    function animate() {
      if (!dragging) rotY += 0.0045;
      if (rendererKind === "three.js" && tRenderer && tScene && tCam && tGroup) {
        tGroup.rotation.y = rotY;
        tGroup.rotation.x = rotX;
        tRenderer.render(tScene, tCam);
      } else {
        renderCanvasFrame();
      }
      requestAnimationFrame(animate);
    }

    return {
      bindWordCloud3D(selector, closureCb) {
        onWordClosure = closureCb;
        stage = document.querySelector(selector);
        if (!stage) return "Word Cloud stage missing";
        if (window.THREE) {
          try { setupThree(stage); } catch (_) { setupCanvasFallback(stage); }
        } else {
          setupCanvasFallback(stage);
        }
        let moved = false;
        stage.addEventListener("pointerdown", (e) => {
          dragging = true; moved = false; lastX = e.clientX; lastY = e.clientY;
        });
        window.addEventListener("pointermove", (e) => {
          if (!dragging) return;
          const dx = e.clientX - lastX, dy = e.clientY - lastY;
          if (Math.abs(dx) + Math.abs(dy) > 4) moved = true;
          rotY += dx * 0.008;
          rotX = Math.max(-1.2, Math.min(1.2, rotX + dy * 0.008));
          lastX = e.clientX; lastY = e.clientY;
        });
        window.addEventListener("pointerup", () => { dragging = false; });
        stage.addEventListener("click", (e) => { if (!moved) handleClick(e); });
        requestAnimationFrame(animate);
        return `3D Word Cloud active (${rendererKind}) — click any orbiting term to invoke Terrane closure`;
      },
      renderWordCloud3D(layout) {
        items = parseLayout(layout);
        if (rendererKind === "three.js") rebuildThreeSprites();
        return String(items.length);
      },
    };
  }

  return { createBridge };
})();
