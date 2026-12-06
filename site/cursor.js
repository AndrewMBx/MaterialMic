// A cursor made of springs, for mice only (never on phones, never for people who prefer less motion).
// Several styles (window.MM.cursor, see opts.js): trail, ring, grow, snap (and three variations), magnet, label, shape,
// morph, invert, comet, arrow, or none (the normal arrow).
// Over text every style becomes a thin bar; pressing squeezes it and a click lets a few shapes fly out.
// It only runs while something moves.
(function () {
  var fine = window.matchMedia("(hover: hover) and (pointer: fine)").matches;
  var still = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  if (!fine || still) return;
  var MM = window.MM || { cursor: "trail" };

  var root = document.documentElement;
  var el = document.createElement("div");      // the body: follows with a spring
  el.className = "cur";
  el.setAttribute("aria-hidden", "true");
  el.innerHTML = '<svg class="blob" viewBox="0 0 100 100"><use href="#cookie"/></svg>' +
    '<svg class="ico i-out" viewBox="0 0 24 24"><path d="M7 7h10v10h-2V10.41L6.41 19 5 17.59 13.59 9H7V7z"/></svg>' +
    '<svg class="ico i-down" viewBox="0 0 24 24"><path d="M11 4h2v9.17l3.59-3.58L18 11l-6 6-6-6 1.41-1.41L11 13.17V4zM5 19h14v2H5v-2z"/></svg>' +
    '<svg class="ico i-plus" viewBox="0 0 24 24"><path d="M19 13h-6v6h-2v-6H5v-2h6V5h2v6h6v2z"/></svg>';
  var dot = document.createElement("div");     // the exact pointer (only some styles)
  dot.className = "cur-dot";
  dot.setAttribute("aria-hidden", "true");
  dot.innerHTML = '<svg class="arrow" viewBox="0 0 24 24"><path d="M4 2.5V19l4.3-4.1 2.9 6.6 2.8-1.2-2.9-6.5 6.4-.2L4 2.5z"/></svg>';
  var tails = [];                              // comet: little dots that follow the pointer, each a bit later
  for (var q = 0; q < 5; q++) {
    var tl = document.createElement("i");
    tl.className = "cur-tail"; tl.setAttribute("aria-hidden", "true");
    var tsz = 8 - q;
    tl.style.cssText = "width:" + tsz + "px;height:" + tsz + "px;margin:" + (-tsz / 2) + "px 0 0 " + (-tsz / 2) + "px;--o:" + (0.6 - q * 0.1);
    tails.push(tl); document.body.appendChild(tl);
  }
  var tail = tails.map(function () { return { x: spring(-100), y: spring(-100) }; });
  var TK = [[700, 38], [460, 30], [320, 25], [220, 20], [150, 16]];
  document.body.appendChild(el);
  document.body.appendChild(dot);

  var HOT = "a, button, summary, [data-qr], .langmenu li, label, .confetti svg, .phone .orb, .phone .tile2, .phone .volt";
  var TEXT = "p, h1, h2, h3, h4, li, .fine, small, figcaption, .chip";
  var SHAPES = ["sparkle", "pentagon", "puffy", "triangle", "gem", "diamond", "cookie", "flower"];
  var COLORS = ["var(--primary)", "var(--tertiary)", "var(--secondary)"];

  // size at rest, size over a button, how much it shrinks when pressed, and how stiff/damped the spring is
  var STY = {
    trail:  { w: 30, hot: 50, press: 0.82, k: 380,  c: 30 },
    ring:   { w: 26, hot: 46, press: 0.82, k: 420,  c: 32 },
    grow:   { w: 14, hot: 44, press: 0.78, k: 1300, c: 56 },
    snap:      { w: 14, hot: 44, press: 0.78, k: 900, c: 48, snap: 1 },
    snapsoft:  { w: 14, hot: 44, press: 0.78, k: 900, c: 48, snap: 1 },
    snapflat:  { w: 14, hot: 44, press: 0.78, k: 900, c: 48, snap: 1 },
    snapdot:   { w: 14, hot: 44, press: 0.78, k: 900, c: 48, snap: 1 },
    underline: { w: 14, hot: 44, press: 0.78, k: 900, c: 48, snap: 2 },
    shape:  { w: 18, hot: 40, press: 0.8,  k: 700,  c: 40 },
    invert: { w: 16, hot: 46, press: 0.8,  k: 1300, c: 56 },
    label:  { w: 14, hot: 56, press: 0.86, k: 1000, c: 52 },
    magnet: { w: 34, hot: 60, press: 0.86, k: 520,  c: 36 },
    morph:  { w: 16, hot: 38, press: 0.8,  k: 900,  c: 44 },
    comet:  { w: 14, hot: 46, press: 0.82, k: 700,  c: 38 },
    arrow:  { w: 14, hot: 14, press: 1,    k: 1300, c: 56 }
  };

  // One spring per number: it is pulled to its target and slowed by friction.
  function spring(v) { return { x: v, v: 0 }; }
  // Small sub-steps keep even a very stiff spring steady when a frame takes long.
  function step(s, to, dt, k, c) {
    var n = Math.ceil(dt / 0.008), h = dt / n;
    for (var i = 0; i < n; i++) { s.v += (k * (to - s.x) - c * s.v) * h; s.x += s.v * h; }
  }
  function resting(s, to) { return Math.abs(s.v) < 0.05 && Math.abs(to - s.x) < 0.05; }

  var px = -100, py = -100;            // where the pointer is
  var pos = { x: spring(-100), y: spring(-100) };
  var box = { w: spring(14), h: spring(14), r: spring(7), s: spring(1), a: spring(0) };
  var spins = 0, icon = "";
  var target = null, mode = "dot", pressed = false, shown = false, hotR = 12;
  var raf = 0, prev = 0, until = 0, recheck = false, style = MM.cursor;

  function apply() {
    style = STY[MM.cursor] ? MM.cursor : "native";
    root.classList.toggle("cursor-on", style !== "native");
    if (style !== "native") {
      var st = STY[style];
      box.w.x = box.h.x = st.w; box.r.x = st.w / 2; box.w.v = box.h.v = box.r.v = 0;
      pos.x.x = px; pos.y.x = py; pos.x.v = pos.y.v = 0;
      box.a.x = box.a.v = 0; spins = 0;
      tail.forEach(function (t) { t.x.x = px; t.y.x = py; t.x.v = t.y.v = 0; });
      wake();
    }
  }
  document.addEventListener("mm-change", function (e) { if (!e.detail || e.detail.key === "cursor") { MM = window.MM || MM; apply(); } });

  function setMode(next, hot) {
    if (next !== mode) {
      if (next === "hot") spins++;   // morph: it turns a quarter each time it lands on something
      mode = next;
      el.classList.toggle("hot", mode === "hot");
      el.classList.toggle("text", mode === "text");
      dot.classList.toggle("hot", mode === "hot");
      dot.classList.toggle("text", mode === "text");
      tails.forEach(function (t) { t.classList.toggle("off", mode !== "dot"); });
    }
    var filled = !!(hot && hot.matches && hot.matches(".btn.filled"));
    el.classList.toggle("onfilled", filled);
    dot.classList.toggle("onfilled", filled);
    var ic = hot ? iconFor(hot) : "";
    if (ic !== icon) { icon = ic; el.setAttribute("data-icon", ic); }
  }
  // label: what kind of thing is under the pointer (a way out of the page, a download, something that opens)
  function iconFor(h) {
    if (h.matches("summary")) return "plus";
    var href = (h.getAttribute && h.getAttribute("href")) || "";
    if (h.matches("[data-qr]") || /\/download\//.test(href)) return "down";
    if (/^https?:/.test(href)) return "out";
    return "";
  }

  function look_(t) {
    var hot = t && t.closest ? t.closest(HOT) : null;
    if (hot) {
      if (hot !== target) {
        var rad = parseFloat(getComputedStyle(hot).borderTopLeftRadius);
        hotR = isNaN(rad) ? 8 : rad;
      }
      target = hot; setMode("hot", hot); return;
    }
    var txt = t && t.closest ? t.closest(TEXT) : null;
    if (txt) { target = txt; setMode("text", null); return; }
    target = null; setMode("dot", null);
  }

  function frame(t) {
    raf = 0;
    if (style === "native") return;
    var st = STY[style];
    var dt = Math.min((t - prev) / 1000 || 0.016, 0.034);
    prev = t;
    if (recheck) { recheck = false; look_(document.elementFromPoint(px, py)); }
    var tx = px, ty = py, tw = st.w, th = st.w, tr = st.w / 2, ts = pressed ? st.press : 1, ta = 0;
    if (mode === "hot" && target) {
      var r = st.snap || style === "magnet" ? target.getBoundingClientRect() : null;
      if (style === "morph") { tw = th = st.hot; tr = 12; ta = spins * 90; }
      else if (style === "label") { tw = th = icon ? st.hot : 40; tr = tw / 2; }
      else if (r && style === "magnet" && r.width < 260) {
        // Magnet: the ring is pulled toward the middle of the button (the little dot stays at the real pointer).
        var mx = r.left + r.width / 2, my = r.top + r.height / 2;
        tx = mx + (px - mx) * 0.3; ty = my + (py - my) * 0.45;
        tw = th = Math.min(Math.max(r.height + 8, 44), 68); tr = tw / 2;
      } else if (r && st.snap && r.width < 460 && r.height < 140) {
        // Snap: hug the button, drifting a little toward the pointer (underline: a bar under it instead).
        var cx = r.left + r.width / 2, cy = r.top + r.height / 2;
        // The soft shape is a bit bigger and drifts like snap does, but never so far that the button peeks out of it.
        var soft = style === "snapsoft" || style === "snapflat", pad = soft ? 12 : 10, lim = soft ? pad / 2 - 1.5 : 999;
        tx = cx + Math.max(-lim, Math.min(lim, (px - cx) * 0.1));
        if (st.snap === 2) {
          ty = r.bottom + 6; tw = Math.max(r.width * 0.86, 24); th = 4; tr = 2;
        } else {
          ty = cy + Math.max(-lim, Math.min(lim, (py - cy) * 0.14));
          tw = r.width + pad; th = r.height + pad;
          tr = Math.min(hotR + pad / 2, Math.min(tw, th) / 2);
        }
        ts = pressed ? 0.97 : 1;
      } else { tw = th = st.hot; tr = st.hot / 2; }
    } else if (mode === "text" && style !== "trail") {
      tw = 2; th = 22; tr = 1;
    }
    // Over a button the shape settles softly; the rest of the time the pointer is followed almost directly (the trail and ring styles keep their lag on purpose).
    var loose = mode === "hot" || style === "trail" || style === "ring" || style === "magnet" || style === "shape" || style === "comet";
    var pk = loose ? st.k : 4200, pc = loose ? st.c : 110;
    step(pos.x, tx, dt, pk, pc); step(pos.y, ty, dt, pk, pc);
    step(box.w, tw, dt, 600, 36); step(box.h, th, dt, 600, 36); step(box.r, tr, dt, 600, 36); step(box.s, ts, dt, 700, 30);
    step(box.a, ta, dt, 260, 20);
    var tailsAtRest = true;
    if (style === "comet") {
      for (var i = 0; i < tails.length; i++) {
        step(tail[i].x, px, dt, TK[i][0], TK[i][1]); step(tail[i].y, py, dt, TK[i][0], TK[i][1]);
        tails[i].style.transform = "translate3d(" + tail[i].x.x + "px," + tail[i].y.x + "px,0)";
        if (!resting(tail[i].x, px) || !resting(tail[i].y, py)) tailsAtRest = false;
      }
    }

    var w = Math.max(box.w.x, 1), h = Math.max(box.h.x, 1);
    el.style.width = w + "px";
    el.style.height = h + "px";
    el.style.borderRadius = Math.max(box.r.x, 0) + "px";
    el.style.transform = "translate3d(" + (pos.x.x - w / 2) + "px," + (pos.y.x - h / 2) + "px,0) scale(" + box.s.x + ")" + (box.a.x ? " rotate(" + box.a.x + "deg)" : "");

    var settled = resting(pos.x, tx) && resting(pos.y, ty) && resting(box.w, tw) && resting(box.h, th) &&
      resting(box.r, tr) && resting(box.s, ts) && resting(box.a, ta) && tailsAtRest;
    // At rest it stops (a scroll or a move wakes it again); a button that is still growing gets a moment more.
    if (!settled || t < until) raf = requestAnimationFrame(frame);
  }
  function wake() { until = performance.now() + 450; if (!raf) { prev = performance.now(); raf = requestAnimationFrame(frame); } }

  document.addEventListener("pointermove", function (e) {
    if (e.pointerType !== "mouse") return;
    px = e.clientX; py = e.clientY;
    dot.style.transform = "translate3d(" + px + "px," + py + "px,0)";
    if (!shown) {
      // The first time: appear right where the pointer is.
      shown = true; pos.x.x = px; pos.y.x = py; el.classList.add("on"); dot.classList.add("on");
      tail.forEach(function (t) { t.x.x = px; t.y.x = py; });
      tails.forEach(function (t) { t.classList.add("on"); });
    }
    look_(e.target);
    if (style !== "native") wake();
  }, { passive: true });
  document.addEventListener("pointerdown", function (e) {
    if (e.pointerType !== "mouse") return;
    pressed = true; wake();
    if (e.button === 0 && style !== "native") burst(e.clientX, e.clientY);
  });
  document.addEventListener("pointerup", function () { pressed = false; wake(); });
  document.addEventListener("pointercancel", function () { pressed = false; wake(); });
  // The page moves under a pointer that does not: look again at what is there.
  window.addEventListener("scroll", function () { recheck = true; if (style !== "native") wake(); }, { passive: true });
  document.documentElement.addEventListener("pointerleave", function () { shown = false; el.classList.remove("on"); dot.classList.remove("on"); tails.forEach(function (t) { t.classList.remove("on"); }); setMode("dot", null); });
  window.addEventListener("blur", function () { pressed = false; });
  apply();

  // A click: a ring opens and a few shapes fly out and fade.
  function burst(x, y) {
    var ring = document.createElement("i");
    ring.className = "cur-ring";
    ring.style.left = x + "px"; ring.style.top = y + "px";
    document.body.appendChild(ring);
    ring.animate([{ transform: "translate(-50%,-50%) scale(.2)", opacity: 0.7 }, { transform: "translate(-50%,-50%) scale(1.6)", opacity: 0 }],
      { duration: 520, easing: "cubic-bezier(.2,0,0,1)" }).onfinish = function () { ring.remove(); };
    for (var i = 0; i < 6; i++) {
      var a = Math.random() * Math.PI * 2, d = 36 + Math.random() * 46, size = 10 + Math.random() * 10;
      var s = document.createElementNS("http://www.w3.org/2000/svg", "svg");
      s.setAttribute("viewBox", "0 0 100 100");
      s.setAttribute("class", "cur-bit");
      s.style.cssText = "left:" + x + "px;top:" + y + "px;width:" + size + "px;height:" + size + "px;color:" + COLORS[i % 3];
      var u = document.createElementNS("http://www.w3.org/2000/svg", "use");
      u.setAttribute("href", "#" + SHAPES[(Math.random() * SHAPES.length) | 0]);
      s.appendChild(u);
      document.body.appendChild(s);
      var spin = (Math.random() - 0.5) * 360;
      s.animate([
        { transform: "translate(-50%,-50%) scale(.3) rotate(0)", opacity: 1 },
        { transform: "translate(calc(-50% + " + Math.cos(a) * d + "px), calc(-50% + " + (Math.sin(a) * d + 10) + "px)) scale(1) rotate(" + spin + "deg)", opacity: 1, offset: 0.55 },
        { transform: "translate(calc(-50% + " + Math.cos(a) * d * 1.2 + "px), calc(-50% + " + (Math.sin(a) * d * 1.2 + 34) + "px)) scale(.4) rotate(" + spin * 1.4 + "deg)", opacity: 0 }
      ], { duration: 650 + Math.random() * 250, easing: "cubic-bezier(.2,.7,.3,1)" }).onfinish = (function (n) { return function () { n.remove(); }; })(s);
    }
  }
})();
