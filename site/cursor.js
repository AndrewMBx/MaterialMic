// A cursor made of springs, for mice only (never on phones, never for people who prefer less motion).
// A small blob follows the pointer and stretches the way it moves; over buttons and links it springs
// into a rounded box around them (and pulls them a little toward the pointer); over text it turns into a
// thin bar; pressing squeezes it and a click lets a few shapes fly out. It only runs while something moves.
(function () {
  var fine = window.matchMedia("(hover: hover) and (pointer: fine)").matches;
  var still = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  if (!fine || still) return;

  var root = document.documentElement;
  var el = document.createElement("div");
  el.className = "cur";
  el.setAttribute("aria-hidden", "true");
  document.body.appendChild(el);
  root.classList.add("cursor-on");

  var HOT = "a, button, summary, [data-qr], .langmenu li, label, .confetti svg";
  var TEXT = "p, h1, h2, h3, h4, li, .fine, small, figcaption, .chip";
  var PULL = ".btn, .icon-btn, .langbtn, .nav a, .brand";
  var SHAPES = ["sparkle", "pentagon", "puffy", "triangle", "gem", "diamond", "cookie", "flower"];
  var COLORS = ["var(--primary)", "var(--tertiary)", "var(--secondary)"];

  // One spring per number: it is pulled to its target and slowed by friction.
  function spring(v, k, c) { return { x: v, v: 0, k: k, c: c }; }
  function step(s, to, dt) { s.v += (s.k * (to - s.x) - s.c * s.v) * dt; s.x += s.v * dt; }
  function resting(s, to) { return Math.abs(s.v) < 0.05 && Math.abs(to - s.x) < 0.05; }

  var px = -100, py = -100;            // where the pointer is
  var pos = { x: spring(-100, 520, 34), y: spring(-100, 520, 34) };
  var box = { w: spring(16, 380, 26), h: spring(16, 380, 26), r: spring(8, 380, 26), s: spring(1, 420, 20) };
  var look = { sx: spring(1, 300, 22), sy: spring(1, 300, 22), a: 0 };
  var vx = 0, vy = 0, lastX = -100, lastY = -100, lastT = 0;
  var target = null, mode = "dot", pressed = false, shown = false, pulled = null;
  var raf = 0, prev = 0, recheck = false;

  function setMode(next, hot) {
    if (next !== mode) {
      mode = next;
      el.classList.toggle("hot", mode === "hot");
      el.classList.toggle("text", mode === "text");
    }
    if (hot !== pulled) {
      if (pulled) { pulled.style.translate = ""; pulled.classList.remove("pulled"); }
      pulled = hot && hot.matches && hot.matches(PULL) ? hot : null;
      if (pulled) pulled.classList.add("pulled");
    }
  }

  function look_(t) {
    var hot = t && t.closest ? t.closest(HOT) : null;
    if (hot) { target = hot; setMode("hot", hot); return; }
    var txt = t && t.closest ? t.closest(TEXT) : null;
    if (txt) { target = txt; setMode("text", null); return; }
    target = null; setMode("dot", null);
  }

  function frame(t) {
    raf = 0;
    var dt = Math.min((t - prev) / 1000 || 0.016, 0.034);
    prev = t;
    if (recheck) { recheck = false; look_(document.elementFromPoint(px, py)); }
    var tx = px, ty = py, tw = 16, th = 16, tr = 8, ts = pressed ? 0.7 : 1;
    if (mode === "hot" && target) {
      var r = target.getBoundingClientRect();
      var pad = 6, radius = parseFloat(getComputedStyle(target).borderTopLeftRadius) || 12;
      tw = r.width + pad * 2; th = r.height + pad * 2;
      tr = Math.min(radius + pad, Math.min(tw, th) / 2);
      // The box sits on the thing, leaning a little toward the pointer.
      tx = r.left + r.width / 2 + (px - (r.left + r.width / 2)) * 0.12;
      ty = r.top + r.height / 2 + (py - (r.top + r.height / 2)) * 0.12;
      if (pulled) pulled.style.translate = (px - (r.left + r.width / 2)) * 0.1 + "px " + (py - (r.top + r.height / 2)) * 0.18 + "px";
      ts = pressed ? 0.96 : 1;
    } else if (mode === "text" && target) {
      var fs = parseFloat(getComputedStyle(target).fontSize) || 16;
      tw = 3; th = Math.round(fs * 1.25); tr = 2;
    }
    // Stretch along the way it is moving (only as a plain blob).
    var speed = Math.hypot(vx, vy);
    var stretch = mode === "dot" ? Math.min(speed / 2600, 0.7) : 0;
    if (speed > 60) look.a = Math.atan2(vy, vx);
    step(pos.x, tx, dt); step(pos.y, ty, dt);
    step(box.w, tw, dt); step(box.h, th, dt); step(box.r, tr, dt); step(box.s, ts, dt);
    step(look.sx, 1 + stretch, dt); step(look.sy, 1 - stretch * 0.45, dt);
    vx *= 0.82; vy *= 0.82;

    var w = Math.max(box.w.x, 1), h = Math.max(box.h.x, 1);
    el.style.width = w + "px";
    el.style.height = h + "px";
    el.style.borderRadius = Math.max(box.r.x, 0) + "px";
    var rot = mode === "dot" ? "rotate(" + look.a + "rad) scale(" + look.sx.x + "," + look.sy.x + ")" : "";
    el.style.transform = "translate3d(" + (pos.x.x - w / 2) + "px," + (pos.y.x - h / 2) + "px,0) scale(" + box.s.x + ") " + rot;

    var settled = resting(pos.x, tx) && resting(pos.y, ty) && resting(box.w, tw) && resting(box.h, th) &&
      resting(box.r, tr) && resting(box.s, ts) && resting(look.sx, 1 + stretch) && resting(look.sy, 1 - stretch * 0.45) &&
      speed < 5;
    // At rest it stops (a scroll or a move wakes it again).
    if (!settled) raf = requestAnimationFrame(frame);
  }
  function wake() { if (!raf) { prev = performance.now(); raf = requestAnimationFrame(frame); } }

  document.addEventListener("pointermove", function (e) {
    if (e.pointerType !== "mouse") return;
    var now = performance.now();
    if (lastT) {
      var d = Math.max(now - lastT, 1) / 1000;
      vx = vx * 0.5 + ((e.clientX - lastX) / d) * 0.5;
      vy = vy * 0.5 + ((e.clientY - lastY) / d) * 0.5;
    }
    lastX = e.clientX; lastY = e.clientY; lastT = now;
    px = e.clientX; py = e.clientY;
    if (!shown) {
      // The first time: appear right where the pointer is.
      shown = true; pos.x.x = px; pos.y.x = py; el.classList.add("on");
    }
    look_(e.target);
    wake();
  }, { passive: true });
  document.addEventListener("pointerdown", function (e) {
    if (e.pointerType !== "mouse") return;
    pressed = true; wake();
    if (e.button === 0) burst(e.clientX, e.clientY);
  });
  document.addEventListener("pointerup", function () { pressed = false; wake(); });
  document.addEventListener("pointercancel", function () { pressed = false; wake(); });
  // The page moves under a pointer that does not: look again at what is there.
  window.addEventListener("scroll", function () { recheck = true; wake(); }, { passive: true });
  document.documentElement.addEventListener("pointerleave", function () { shown = false; el.classList.remove("on"); setMode("dot", null); });
  window.addEventListener("blur", function () { pressed = false; });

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
