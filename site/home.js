// Material Mic website: language, theme and the reveal-on-scroll. No libraries.
(function () {
  var root = document.documentElement;
  function get(k) { try { return localStorage.getItem(k); } catch (e) { return null; } }
  function put(k, v) { try { localStorage.setItem(k, v); } catch (e) {} }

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

  // ---- buttons: the state layer sweeps in from where the pointer came in (and out where it left) ----
  var SWEEP = ".btn, .icon-btn, .nav a";
  function edge(e, from) {
    var b = e.target.closest ? e.target.closest(SWEEP) : null;
    if (!b || (from && b.contains(from))) return;
    var r = b.getBoundingClientRect();
    b.style.setProperty("--mx", e.clientX - r.left + "px");
    b.style.setProperty("--my", e.clientY - r.top + "px");
  }
  document.addEventListener("pointerover", function (e) { edge(e, e.relatedTarget); }, { passive: true });
  document.addEventListener("pointerout", function (e) { edge(e, e.relatedTarget); }, { passive: true });

  // ---- selected text: rounded, themed boxes that animate in (the browser's own highlight is hidden) ----
  (function () {
    if (!window.getSelection || !document.createRange) return;
    var layer = document.createElement("div");
    layer.className = "sel";
    layer.setAttribute("aria-hidden", "true");
    document.body.appendChild(layer);
    document.documentElement.classList.add("sel-on");
    var boxes = [], queued = false;

    function lines(range) {
      var out = [];
      var top = window.scrollY - 700, bottom = window.scrollY + window.innerHeight + 700;
      var walker = document.createTreeWalker(range.commonAncestorContainer.nodeType === 3 ? range.commonAncestorContainer.parentNode : range.commonAncestorContainer, NodeFilter.SHOW_TEXT, {
        acceptNode: function (n) {
          if (!n.nodeValue || !n.nodeValue.trim()) return NodeFilter.FILTER_REJECT;
          var p = n.parentNode;
          if (p.closest && p.closest(".sel, .cur, script, style, [aria-hidden='true']")) return NodeFilter.FILTER_REJECT;
          return range.intersectsNode(n) ? NodeFilter.FILTER_ACCEPT : NodeFilter.FILTER_REJECT;
        }
      });
      var n, count = 0;
      while ((n = walker.nextNode()) && count < 600) {
        var part = document.createRange();
        part.selectNodeContents(n);
        if (n === range.startContainer) part.setStart(n, range.startOffset);
        if (n === range.endContainer) part.setEnd(n, range.endOffset);
        var rects = part.getClientRects();
        for (var i = 0; i < rects.length; i++) {
          var r = rects[i];
          if (r.width < 1 || r.height < 1) continue;
          var y = r.top + window.scrollY;
          if (y > bottom || y + r.height < top) continue;
          out.push({ x: r.left + window.scrollX, y: y, w: r.width, h: r.height });
          count++;
        }
      }
      // Pieces on the same line become one box.
      out.sort(function (a, b) { return a.y - b.y || a.x - b.x; });
      var merged = [];
      out.forEach(function (r) {
        var m = merged[merged.length - 1];
        if (m && Math.abs(m.y - r.y) < 4 && r.x <= m.x + m.w + 6) {
          var right = Math.max(m.x + m.w, r.x + r.w);
          m.w = right - m.x; m.h = Math.max(m.h, r.h);
        } else merged.push({ x: r.x, y: r.y, w: r.w, h: r.h });
      });
      return merged;
    }

    function draw() {
      queued = false;
      var sel = window.getSelection();
      if (!sel || sel.rangeCount === 0 || sel.isCollapsed) { layer.classList.add("off"); return; }
      var active = document.activeElement;
      if (active && /^(INPUT|TEXTAREA)$/.test(active.tagName)) { layer.classList.add("off"); return; }
      var rs = lines(sel.getRangeAt(0));
      layer.classList.remove("off");
      for (var i = 0; i < rs.length; i++) {
        var b = boxes[i];
        if (!b) { b = document.createElement("i"); layer.appendChild(b); boxes[i] = b; }
        b.style.display = "";
        b.style.left = rs[i].x - 3 + "px"; b.style.top = rs[i].y - 1 + "px";
        b.style.width = rs[i].w + 6 + "px"; b.style.height = rs[i].h + 2 + "px";
      }
      for (var j = rs.length; j < boxes.length; j++) boxes[j].style.display = "none";
    }
    function later() { if (!queued) { queued = true; requestAnimationFrame(draw); } }
    document.addEventListener("selectionchange", later);
    window.addEventListener("resize", later);
    window.addEventListener("scroll", function () { if (!layer.classList.contains("off")) later(); }, { passive: true });
  })();
})();
