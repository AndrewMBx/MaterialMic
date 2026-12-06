// Material Mic website: language, theme and the reveal-on-scroll. No libraries.
(function () {
  var root = document.documentElement;
  function get(k) { try { return localStorage.getItem(k); } catch (e) { return null; } }
  function put(k, v) { try { localStorage.setItem(k, v); } catch (e) {} }

  // ---- download numbers: written four times a day into the `stats` branch by a workflow; shown when there are some ----
  (function () {
    var box = document.getElementById("counts");
    if (!box) return;
    fetch("https://raw.githubusercontent.com/AndrewMBx/MaterialMic/stats/downloads.json", { cache: "no-cache" })
      .then(function (r) { return r.ok ? r.json() : null; })
      .then(function (d) {
        if (!d || (d.windows || 0) + (d.android || 0) < 20) return;
        var fmt = new Intl.NumberFormat(root.lang || "en", { notation: "compact", maximumFractionDigits: 1 });
        document.getElementById("n-win").textContent = fmt.format(d.windows || 0);
        document.getElementById("n-and").textContent = fmt.format(d.android || 0);
        box.hidden = false;
      })
      .catch(function () {});
  })();

  // ---- languages: the page is written in English; the others are loaded from /lang/xx.json ----
  var LANGS = [
    ["en", "English"], ["pt", "Português"], ["es", "Español"], ["fr", "Français"], ["de", "Deutsch"],
    ["it", "Italiano"], ["ru", "Русский"], ["ja", "日本語"], ["zh", "简体中文"], ["ko", "한국어"], ["tr", "Türkçe"]
  ];
  var codes = LANGS.map(function (l) { return l[0]; });
  var nodes = document.querySelectorAll("[data-t]");
  var en = {};
  nodes.forEach(function (n) { en[n.getAttribute("data-t")] = n.textContent; });
  var cache = { en: en };
  var langBtn = document.getElementById("langbtn");
  var langName = document.getElementById("langname");
  var menu = document.getElementById("langmenu");
  var current = "en";

  function paint(l, dict) {
    nodes.forEach(function (n) {
      var k = n.getAttribute("data-t");
      n.textContent = (dict && dict[k]) || en[k];
    });
    // The credit: only the name is a link.
    var made = document.querySelector('[data-t="made"]');
    if (made) {
      var t = made.textContent, at = t.indexOf("AndrewMB");
      if (at >= 0) {
        var a = document.createElement("a");
        a.className = "made"; a.href = "https://yoursit.ee/andrewmb"; a.target = "_blank"; a.rel = "noopener"; a.textContent = "AndrewMB";
        made.textContent = "";
        made.append(t.slice(0, at), a, t.slice(at + 8));
      }
    }
    current = l;
    root.lang = l === "zh" ? "zh-Hans" : l;
    LANGS.forEach(function (x) { if (x[0] === l && langName) langName.textContent = x[1]; });
    if (menu) menu.querySelectorAll("li").forEach(function (li) {
      li.setAttribute("aria-selected", String(li.getAttribute("data-lang") === l));
    });
  }
  function setLang(l, remember) {
    if (codes.indexOf(l) < 0) l = "en";
    if (remember) put("mm-lang", l);
    if (cache[l]) { paint(l, cache[l]); return; }
    fetch("/lang/" + l + ".json").then(function (r) { return r.json(); }).then(function (d) {
      cache[l] = d; paint(l, d);
    }).catch(function () { paint("en", en); });
  }
  // The browser's languages, in the order the person set them: the first one we have wins.
  function detect() {
    var list = navigator.languages && navigator.languages.length ? navigator.languages : [navigator.language || "en"];
    for (var i = 0; i < list.length; i++) {
      var base = String(list[i]).toLowerCase().split("-")[0];
      if (codes.indexOf(base) >= 0) return base;
    }
    return "en";
  }
  if (menu) {
    LANGS.forEach(function (x) {
      var li = document.createElement("li");
      li.setAttribute("role", "option");
      li.setAttribute("data-lang", x[0]);
      li.setAttribute("tabindex", "-1");
      li.innerHTML = '<span>' + x[1] + '</span><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M9 16.17L4.83 12l-1.42 1.41L9 19 21 7l-1.41-1.41z"/></svg>';
      li.addEventListener("click", function () { setLang(x[0], true); close(); langBtn.focus(); });
      li.addEventListener("keydown", function (e) {
        if (e.key === "Enter" || e.key === " ") { e.preventDefault(); li.click(); }
        else if (e.key === "ArrowDown" && li.nextElementSibling) { e.preventDefault(); li.nextElementSibling.focus(); }
        else if (e.key === "ArrowUp" && li.previousElementSibling) { e.preventDefault(); li.previousElementSibling.focus(); }
        else if (e.key === "Escape") { close(); langBtn.focus(); }
      });
      menu.appendChild(li);
    });
    var open = function () {
      menu.hidden = false;
      langBtn.setAttribute("aria-expanded", "true");
      requestAnimationFrame(function () { menu.classList.add("open"); });
      var sel = menu.querySelector('[aria-selected="true"]') || menu.firstElementChild;
      if (sel) sel.focus();
    };
    var close = function () {
      menu.classList.remove("open");
      langBtn.setAttribute("aria-expanded", "false");
      setTimeout(function () { if (!menu.classList.contains("open")) menu.hidden = true; }, 160);
    };
    langBtn.addEventListener("click", function () { if (menu.hidden) open(); else close(); });
    document.addEventListener("click", function (e) { if (!e.target.closest(".lang")) close(); });
    document.addEventListener("keydown", function (e) { if (e.key === "Escape") close(); });
  }
  var saved = get("mm-lang");
  var want = codes.indexOf(saved) >= 0 ? saved : detect();
  if (want !== "en") setLang(want, false); else paint("en", en);

  // ---- the Android button on a computer: a QR code to scan with the phone (the link still works) ----
  var qr = document.getElementById("qr");
  if (qr && typeof qr.showModal === "function") {
    document.querySelectorAll("[data-qr]").forEach(function (a) {
      a.addEventListener("click", function (e) {
        if (/Android/i.test(navigator.userAgent)) return;
        e.preventDefault();
        qr.showModal();
      });
    });
    qr.addEventListener("click", function (e) { if (e.target === qr || e.target.closest(".qr-x")) qr.close(); });
  }

  // ---- theme: follows the system until the button is used ----
  var th = get("mm-theme");
  if (th === "dark" || th === "light") root.setAttribute("data-theme", th);
  var btn = document.getElementById("theme");
  if (btn) btn.addEventListener("click", function () {
    var dark = root.getAttribute("data-theme") === "dark" ||
      (!root.getAttribute("data-theme") && window.matchMedia("(prefers-color-scheme: dark)").matches);
    var next = dark ? "light" : "dark";
    root.setAttribute("data-theme", next);
    put("mm-theme", next);
  });

  var still = window.matchMedia("(prefers-reduced-motion: reduce)").matches;

  // ---- show things as they come into view, a group of them one after the other ----
  var items = [].slice.call(document.querySelectorAll(".rise, .pop, .grow"));
  // The delay of an item: its place among the items of its own kind that sit together.
  // The first screen is one group, so the logo, the words, the buttons and the chips follow each other.
  var hero = document.querySelector(".hero");
  var seen = new Map();
  items.forEach(function (el) {
    var group = el.closest(".hero") === hero ? hero : el.parentElement;
    var n = seen.get(group) || 0;
    seen.set(group, n + 1);
    el.style.setProperty("--d", Math.min(n, 12) * (group === hero ? 110 : 85) + (group === hero ? 80 : 0) + "ms");
  });
  if (!("IntersectionObserver" in window) || still) {
    items.forEach(function (e) { e.classList.add("in"); });
  } else {
    var io = new IntersectionObserver(function (es) {
      es.forEach(function (e) { if (e.isIntersecting) { e.target.classList.add("in"); io.unobserve(e.target); } });
    }, { rootMargin: "0px 0px -8% 0px" });
    items.forEach(function (e) { io.observe(e); });
  }

  // ---- sections only animate their drifting shapes and packets while they are on screen ----
  if ("IntersectionObserver" in window) {
    var live = new IntersectionObserver(function (es) {
      es.forEach(function (e) { e.target.classList.toggle("live", e.isIntersecting); });
    });
    document.querySelectorAll("section, footer").forEach(function (sec) { live.observe(sec); });
  }

  // ---- the top bar: it slides away when you scroll down and comes back when you scroll up ----
  var bar = document.querySelector(".bar");
  if (bar) {
    var last = window.scrollY, ticking = false, down = 0, up = 0;
    var onScroll = function () {
      ticking = false;
      var y = Math.max(window.scrollY, 0), dy = y - last;
      last = y;
      bar.classList.toggle("lifted", y > 8);
      if (y < 90) { bar.classList.remove("away"); down = up = 0; return; }
      // A little movement does not count (so it does not flicker), and it stays while the menu is open.
      if (dy > 0) { down += dy; up = 0; } else { up -= dy; down = 0; }
      if (down > 14 && !bar.querySelector('[aria-expanded="true"]')) bar.classList.add("away");
      else if (up > 6) bar.classList.remove("away");
    };
    window.addEventListener("scroll", function () { if (!ticking) { ticking = true; requestAnimationFrame(onScroll); } }, { passive: true });
    // Reaching for the bar with the keyboard brings it back.
    bar.addEventListener("focusin", function () { bar.classList.remove("away"); });
    onScroll();
  }

  // ---- the menu shows which section you are in ----
  var links = [].slice.call(document.querySelectorAll(".nav a"));
  if (links.length && "IntersectionObserver" in window) {
    var targets = links.map(function (a) { return document.querySelector(a.getAttribute("href")); });
    var spy = new IntersectionObserver(function (es) {
      es.forEach(function (e) {
        if (!e.isIntersecting) return;
        var i = targets.indexOf(e.target);
        links.forEach(function (a, k) { a.classList.toggle("on", k === i); });
      });
    }, { rootMargin: "-40% 0px -55% 0px" });
    targets.forEach(function (t) { if (t) spy.observe(t); });
    window.addEventListener("scroll", function () { if (window.scrollY < 200) links.forEach(function (a) { a.classList.remove("on"); }); }, { passive: true });
  }

  // ---- buttons: some hover styles need to know where the pointer is (see opts.js, html[data-btn]) ----
  var BTN = ".btn, .icon-btn, .nav a";
  function edge(e, from) {
    if (!window.MM || window.MM.btn !== "sweep") return;
    var b = e.target.closest ? e.target.closest(BTN) : null;
    if (!b || (from && b.contains(from))) return;
    var r = b.getBoundingClientRect();
    b.style.setProperty("--mx", e.clientX - r.left + "px");
    b.style.setProperty("--my", e.clientY - r.top + "px");
  }
  document.addEventListener("pointerover", function (e) { edge(e, e.relatedTarget); }, { passive: true });
  document.addEventListener("pointerout", function (e) { edge(e, e.relatedTarget); }, { passive: true });
  // follow: the hovered button drifts a few pixels toward the pointer and settles back when it leaves
  var follow = null;
  function unfollow() { if (follow) { follow.style.removeProperty("--fx"); follow.style.removeProperty("--fy"); follow = null; } }
  document.addEventListener("pointermove", function (e) {
    if (e.pointerType !== "mouse" || !window.MM || (window.MM.btn !== "follow" && window.MM.btn !== "followsquish")) { unfollow(); return; }
    var b = e.target.closest ? e.target.closest(".btn, .icon-btn") : null;
    if (b !== follow) unfollow();
    if (!b) return;
    follow = b;
    var r = b.getBoundingClientRect();
    var dx = (e.clientX - (r.left + r.width / 2)) / (r.width / 2), dy = (e.clientY - (r.top + r.height / 2)) / (r.height / 2);
    b.style.setProperty("--fx", Math.max(-1, Math.min(1, dx)) * 4 + "px");
    b.style.setProperty("--fy", Math.max(-1, Math.min(1, dy)) * 3 + "px");
  }, { passive: true });
  document.addEventListener("pointerleave", unfollow);
  document.addEventListener("mm-change", unfollow);

  // ---- selected text ----
  // On a computer with a mouse the selection is drawn here as one rounded, themed shape, made to behave like the
  // browser's own: it follows the pointer with no delay, every line is as tall as the line, lines that wrap meet
  // each other with no gaps or double color, and only the outer corners are round. The browser's own highlight is
  // hidden then. On touch screens, in the top bar, in dialogs and in fields the browser's own (in the theme color) is used.
  (function () {
    var fine = window.matchMedia("(hover: hover) and (pointer: fine)").matches;
    if (!fine || !window.getSelection || !document.createRange) return;
    var NS = "http://www.w3.org/2000/svg";
    var layer = document.createElement("div");
    layer.className = "sel";
    layer.setAttribute("aria-hidden", "true");
    var svg = document.createElementNS(NS, "svg");
    var path = document.createElementNS(NS, "path");
    svg.appendChild(path);
    layer.appendChild(svg);
    document.body.appendChild(layer);
    var queued = false, shown = false, drawnAt = 0, R = 7;
    function on() { return !window.MM || window.MM.sel !== "native"; }
    function sync() {
      document.documentElement.classList.toggle("sel-on", on());
      if (!on()) { path.setAttribute("d", ""); shown = false; }
      else later();
    }

    // The boxes of the text in the range, one per line (document coordinates).
    function lines(range) {
      var out = [];
      var top = window.scrollY - 1500, bottom = window.scrollY + window.innerHeight + 1500;
      var host = range.commonAncestorContainer;
      var walker = document.createTreeWalker(host.nodeType === 3 ? host.parentNode : host, NodeFilter.SHOW_TEXT, {
        acceptNode: function (n) {
          if (!n.nodeValue || !n.nodeValue.trim()) return NodeFilter.FILTER_REJECT;
          var p = n.parentNode;
          if (p.closest && p.closest(".sel, .bar, dialog, script, style, input, textarea, [aria-hidden='true']")) return NodeFilter.FILTER_REJECT;
          if (getComputedStyle(p).userSelect === "none") return NodeFilter.FILTER_REJECT;   // not selectable, so not highlighted
          return range.intersectsNode(n) ? NodeFilter.FILTER_ACCEPT : NodeFilter.FILTER_REJECT;
        }
      });
      var n, count = 0;
      while ((n = walker.nextNode()) && count < 900) {
        var part = document.createRange();
        part.selectNodeContents(n);
        if (n === range.startContainer) part.setStart(n, range.startOffset);
        if (n === range.endContainer) part.setEnd(n, range.endOffset);
        var rects = part.getClientRects();
        // A line box is as tall as the line, not just the letters: take it from the parent's line height.
        var cs = getComputedStyle(n.parentNode);
        var lh = parseFloat(cs.lineHeight);
        for (var i = 0; i < rects.length; i++) {
          var r = rects[i];
          if (r.width < 0.5 || r.height < 1) continue;
          var y = r.top + window.scrollY, h = r.height;
          if (y > bottom || y + h < top) continue;
          if (lh && lh > h) { y -= (lh - h) / 2; h = lh; }
          out.push({ x: r.left + window.scrollX, y: y, w: r.width, h: h });
          count++;
        }
      }
      // Pieces on the same line become one box.
      out.sort(function (a, b) { return a.y - b.y || a.x - b.x; });
      var merged = [];
      out.forEach(function (r) {
        var m = merged[merged.length - 1];
        if (m && Math.abs((m.y + m.h / 2) - (r.y + r.h / 2)) < Math.min(m.h, r.h) * 0.4 && r.x <= m.x + m.w + 8) {
          var right = Math.max(m.x + m.w, r.x + r.w), bot = Math.max(m.y + m.h, r.y + r.h);
          m.y = Math.min(m.y, r.y); m.h = bot - m.y; m.w = right - m.x;
        } else merged.push({ x: r.x, y: r.y, w: r.w, h: r.h });
      });
      return merged;
    }

    // Lines of the same block meet exactly (no gap, no overlap), and a line that goes on to the next one reaches a little
    // further, like the browser's (the line break is selected too). Each line remembers the one above and below it.
    function fit(ls) {
      for (var i = 0; i < ls.length; i++) {
        var a = ls[i];
        for (var j = i + 1; j < ls.length; j++) {
          var b = ls[j];
          if (b.y > a.y + a.h * 2.5) break;
          if (b.y < a.y + a.h * 0.5 || b.up) continue;
          if (Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x) <= 0) continue;
          var gap = b.y - (a.y + a.h);
          if (gap > a.h * 0.9) break;
          var mid = gap < 0 ? (b.y + a.y + a.h) / 2 : a.y + a.h + gap / 2;
          b.h = b.y + b.h - mid; b.y = mid; a.h = mid - a.y;
          a.down = b; b.up = a; a.w += 5;
          break;
        }
      }
    }

    // One path: every line a rounded box, with round corners only where the shape really turns.
    function shape(ls) {
      var d = "", E = 0.6;
      for (var i = 0; i < ls.length; i++) {
        var c = ls[i], p = c.up, nx = c.down;
        var r = Math.min(R, c.h / 2, c.w / 2);
        var x = c.x, y = c.y, w = c.w, h = c.h;
        var tl = p && p.x <= x + E ? 0 : r;
        var tr = p && p.x + p.w >= x + w - E ? 0 : r;
        var bl = nx && nx.x <= x + E ? 0 : r;
        var br = nx && nx.x + nx.w >= x + w - E ? 0 : r;
        d += "M" + (x + tl) + " " + y + "H" + (x + w - tr) + (tr ? "A" + tr + " " + tr + " 0 0 1 " + (x + w) + " " + (y + tr) : "") +
          "V" + (y + h - br) + (br ? "A" + br + " " + br + " 0 0 1 " + (x + w - br) + " " + (y + h) : "") +
          "H" + (x + bl) + (bl ? "A" + bl + " " + bl + " 0 0 1 " + x + " " + (y + h - bl) : "") +
          "V" + (y + tl) + (tl ? "A" + tl + " " + tl + " 0 0 1 " + (x + tl) + " " + y : "") + "Z";
      }
      return d;
    }

    function draw() {
      queued = false;
      if (!on()) return;
      var sel = window.getSelection();
      var active = document.activeElement;
      if (!sel || sel.rangeCount === 0 || sel.isCollapsed || (active && /^(INPUT|TEXTAREA)$/.test(active.tagName))) {
        path.setAttribute("d", ""); shown = false; return;
      }
      var ls = lines(sel.getRangeAt(0));
      fit(ls);
      drawnAt = window.scrollY;
      path.setAttribute("d", shape(ls));
      if (!shown) {
        // It only fades in when it first appears; while you drag it just follows.
        shown = true;
        layer.classList.remove("fresh"); void layer.offsetWidth; layer.classList.add("fresh");
      }
    }
    function later() { if (!queued) { queued = true; requestAnimationFrame(draw); } }
    document.addEventListener("selectionchange", later);
    window.addEventListener("resize", later);
    document.addEventListener("toggle", later, true);
    document.addEventListener("mm-change", function (e) { if (e.detail && e.detail.key === "sel") sync(); });
    // A very long selection only draws what is near the screen: draw again after a long scroll.
    window.addEventListener("scroll", function () { if (shown && Math.abs(window.scrollY - drawnAt) > 700) later(); }, { passive: true });
    if (document.fonts && document.fonts.ready) document.fonts.ready.then(later);
    sync();
  })();
  // ---- taps: things answer a tap ----
  // A small bounce, shapes that turn a bit more each time, and a short buzz on phones that have one. The little phone in
  // the first screen works like the app: tap the orb or "Mute" to mute, tap the other buttons to switch them, drag the
  // volume bar. Everything runs only while you touch it.
  (function () {
    function buzz(ms) { if (!still && navigator.vibrate) { try { navigator.vibrate(ms); } catch (e) {} } }
    function bounce(el) {
      if (still || !el.animate) return;
      el.animate([{ scale: "1" }, { scale: ".94", offset: .22 }, { scale: "1.03", offset: .6 }, { scale: "1" }], { duration: 520, easing: "cubic-bezier(.2,0,0,1)" });
    }
    function spin(host, deg) {
      var n = (parseFloat(host.getAttribute("data-spin")) || 0) + deg;
      host.setAttribute("data-spin", n);
      host.style.setProperty("--spin", n + "deg");
    }
    document.addEventListener("click", function (e) {
      var t = e.target;
      if (!t.closest) return;
      if (t.closest("a, button, summary, [data-qr]")) { buzz(8); return; }
      var dot = t.closest(".confetti svg");
      if (dot) {
        spin(dot, 120);
        if (!still && dot.animate) dot.animate([{ translate: "0 0" }, { translate: "0 -16px", offset: .4 }, { translate: "0 0" }], { duration: 560, easing: "cubic-bezier(.34,1.56,.64,1)" });
        buzz(8);
        return;
      }
      var el = t.closest(".tile, .step, .card, .node, .chip, .note");
      if (el && !t.closest(".phone")) { bounce(el); spin(el, 45); buzz(8); }
    });

    var phone = document.querySelector(".phone");
    if (!phone) return;
    var orb = phone.querySelector(".orb"), state = phone.querySelector(".state"), sub = phone.querySelector(".sub");
    var tiles = phone.querySelectorAll(".tile2"), volt = phone.querySelector(".volt");
    function setMuted(m) {
      phone.classList.toggle("muted", m);
      state.textContent = m ? "Muted" : "Microphone on";
      sub.textContent = m ? "Tap to unmute" : "Tap to mute";
      if (tiles[0]) tiles[0].classList.toggle("on", m);
      buzz(m ? 16 : 8);
    }
    if (orb) orb.addEventListener("click", function () { setMuted(!phone.classList.contains("muted")); bounce(orb); });
    tiles.forEach(function (tl, i) {
      tl.addEventListener("click", function () {
        if (i === 0) setMuted(!phone.classList.contains("muted"));
        else { tl.classList.toggle("on"); buzz(8); }
        bounce(tl);
      });
    });
    if (volt) {
      var outs = volt.querySelectorAll("b"), down = false;
      var set = function (e) {
        var r = volt.getBoundingClientRect();
        var f = Math.max(.04, Math.min(1, (e.clientX - r.left) / r.width));
        volt.style.setProperty("--f", (f * 100).toFixed(1) + "%");
        for (var q = 0; q < outs.length; q++) outs[q].textContent = Math.round(f * 300) + "%";
      };
      volt.addEventListener("pointerdown", function (e) { down = true; volt.classList.add("drag"); try { volt.setPointerCapture(e.pointerId); } catch (x) {} set(e); });
      volt.addEventListener("pointermove", function (e) { if (down) set(e); });
      var end = function () { down = false; volt.classList.remove("drag"); };
      volt.addEventListener("pointerup", end);
      volt.addEventListener("pointercancel", end);
    }
  })();
})();
