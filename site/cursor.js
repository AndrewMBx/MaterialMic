// A cursor made of springs, for mice only (never on phones, never for people who prefer less motion).
// Several styles (window.MM.cursor, see opts.js): trail, grow, snap, shape, invert, or none (the normal arrow).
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
  el.innerHTML = '<svg viewBox="0 0 100 100"><use href="#cookie"/></svg>';
  var dot = document.createElement("div");     // the exact pointer (only some styles)
  dot.className = "cur-dot";
  dot.setAttribute("aria-hidden", "true");
  document.body.appendChild(el);
  document.body.appendChild(dot);

  var HOT = "a, button, summary, [data-qr], .langmenu li, label, .confetti svg";
  var TEXT = "p, h1, h2, h3, h4, li, .fine, small, figcaption, .chip";
  var SHAPES = ["sparkle", "pentagon", "puffy", "triangle", "gem", "diamond", "cookie", "flower"];
  var COLORS = ["var(--primary)", "var(--tertiary)", "var(--secondary)"];

  // size at rest, size over a button, how much it shrinks when pressed, and how stiff/damped the spring is
  var STY = {
    trail:  { w: 30, hot: 50, press: 0.82, k: 380,  c: 30 },
    grow:   { w: 14, hot: 44, press: 0.78, k: 1300, c: 56 },
    snap:   { w: 14, hot: 44, press: 0.78, k: 900,  c: 48 },
    shape:  { w: 18, hot: 40, press: 0.8,  k: 700,  c: 40 },
    invert: { w: 16, hot: 46, press: 0.8,  k: 1300, c: 56 }
  };

  // One spring per number: it is pulled to its target and slowed by friction.
  function spring(v) { return { x: v, v: 0 }; }
  function step(s, to, dt, k, c) { s.v += (k * (to - s.x) - c * s.v) * dt; s.x += s.v * dt; }
  function resting(s, to) { return Math.abs(s.v) < 0.05 && Math.abs(to - s.x) < 0.05; }

  var px = -100, py = -100;            // where the pointer is
  var pos = { x: spring(-100), y: spring(-100) };
  var box = { w: spring(14), h: spring(14), r: spring(7), s: spring(1) };
  var target = null, mode = "dot", pressed = false, shown = false, hotR = 12;
  var raf = 0, prev = 0, until = 0, recheck = false, style = MM.cursor;

  function apply() {
    style = STY[MM.cursor] ? MM.cursor : "native";
    root.classList.toggle("cursor-on", style !== "native");
    if (style !== "native") {
      var st = STY[style];
      box.w.x = box.h.x = st.w; box.r.x = st.w / 2; box.w.v = box.h.v = box.r.v = 0;
      pos.x.x = px; pos.y.x = py; pos.x.v = pos.y.v = 0;
      wake();
    }
  }
  document.addEventListener("mm-change", function (e) { if (!e.detail || e.detail.key === "cursor") { MM = window.MM || MM; apply(); } });

  function setMode(next, hot) {
    if (next !== mode) {
      mode = next;
      el.classList.toggle("hot", mode === "hot");
      el.classList.toggle("text", mode === "text");
      dot.classList.toggle("hot", mode === "hot");
      dot.classList.toggle("text", mode === "text");
    }
    var filled = !!(hot && hot.matches && hot.matches(".btn.filled"));
    el.classList.toggle("onfilled", filled);
    dot.classList.toggle("onfilled", filled);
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
    var tx = px, ty = py, tw = st.w, th = st.w, tr = st.w / 2, ts = pressed ? st.press : 1;
    if (mode === "hot" && target) {
      var r = style === "snap" ? target.getBoundingClientRect() : null;
      if (r && r.width < 460 && r.height < 140) {
        // Snap: hug the button, drifting a little toward the pointer.
        var cx = r.left + r.width / 2, cy = r.top + r.height / 2;
        tx = cx + (px - cx) * 0.1; ty = cy + (py - cy) * 0.14;
        tw = r.width + 10; th = r.height + 10;
        tr = Math.min(hotR + 5, Math.min(tw, th) / 2);
        ts = pressed ? 0.97 : 1;
      } else { tw = th = st.hot; tr = st.hot / 2; }
    } else if (mode === "text" && style !== "trail") {
      tw = 2; th = 22; tr = 1;
    }
    step(pos.x, tx, dt, st.k, st.c); step(pos.y, ty, dt, st.k, st.c);
    step(box.w, tw, dt, 600, 36); step(box.h, th, dt, 600, 36); step(box.r, tr, dt, 600, 36); step(box.s, ts, dt, 700, 30);

    var w = Math.max(box.w.x, 1), h = Math.max(box.h.x, 1);
    el.style.width = w + "px";
    el.style.height = h + "px";
    el.style.borderRadius = Math.max(box.r.x, 0) + "px";
    el.style.transform = "translate3d(" + (pos.x.x - w / 2) + "px," + (pos.y.x - h / 2) + "px,0) scale(" + box.s.x + ")";

    var settled = resting(pos.x, tx) && resting(pos.y, ty) && resting(box.w, tw) && resting(box.h, th) &&
      resting(box.r, tr) && resting(box.s, ts);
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
  document.documentElement.addEventListener("pointerleave", function () { shown = false; el.classList.remove("on"); dot.classList.remove("on"); setMode("dot", null); });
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
