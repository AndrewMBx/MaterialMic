// A cursor made of springs, for mice only (never on phones, never for people who prefer less motion).
// A small dot follows the pointer; over buttons and links it grows into a ring (and the button leans a
// little toward the pointer); over text it turns into a thin bar; pressing squeezes it and a click lets a
// few shapes fly out. It only runs while something moves.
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
  var pos = { x: spring(-100, 1100, 58), y: spring(-100, 1100, 58) };
  var box = { w: spring(14, 600, 36), h: spring(14, 600, 36), r: spring(7, 600, 36), s: spring(1, 700, 30) };
  var target = null, mode = "dot", pressed = false, shown = false, pulled = null;
  var raf = 0, prev = 0, recheck = false;

  function setMode(next, hot) {
    if (next !== mode) {
      mode = next;
      el.classList.toggle("hot", mode === "hot");
      el.classList.toggle("text", mode === "text");
    }
    el.classList.toggle("onfilled", !!(hot && hot.matches && hot.matches(".btn.filled")));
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
    var tx = px, ty = py, tw = 14, th = 14, tr = 7, ts = pressed ? 0.75 : 1;
    if (mode === "hot" && target) {
      // A ring around the pointer; the button leans toward it.
      tw = th = 44; tr = 22; ts = pressed ? 0.8 : 1;
      if (pulled) {
        var r = pulled.getBoundingClientRect();
        pulled.style.translate = (px - (r.left + r.width / 2)) * 0.08 + "px " + (py - (r.top + r.height / 2)) * 0.16 + "px";
      }
    } else if (mode === "text") {
      tw = 2; th = 22; tr = 1;
    }
    step(pos.x, tx, dt); step(pos.y, ty, dt);
    step(box.w, tw, dt); step(box.h, th, dt); step(box.r, tr, dt); step(box.s, ts, dt);

    var w = Math.max(box.w.x, 1), h = Math.max(box.h.x, 1);
    el.style.width = w + "px";
    el.style.height = h + "px";
    el.style.borderRadius = Math.max(box.r.x, 0) + "px";
    el.style.transform = "translate3d(" + (pos.x.x - w / 2) + "px," + (pos.y.x - h / 2) + "px,0) scale(" + box.s.x + ")";

    var settled = resting(pos.x, tx) && resting(pos.y, ty) && resting(box.w, tw) && resting(box.h, th) &&
      resting(box.r, tr) && resting(box.s, ts);
    // At rest it stops (a scroll or a move wakes it again).
    if (!settled) raf = requestAnimationFrame(frame);
  }
  function wake() { if (!raf) { prev = performance.now(); raf = requestAnimationFrame(frame); } }

  document.addEventListener("pointermove", function (e) {
    if (e.pointerType !== "mouse") return;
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
