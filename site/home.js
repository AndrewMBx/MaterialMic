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

  // ---- show things as they come into view ----
  var items = document.querySelectorAll(".rise");
  if (!("IntersectionObserver" in window) || window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
    items.forEach(function (e) { e.classList.add("in"); });
  } else {
    var io = new IntersectionObserver(function (es) {
      es.forEach(function (e) { if (e.isIntersecting) { e.target.classList.add("in"); io.unobserve(e.target); } });
    }, { rootMargin: "0px 0px -8% 0px" });
    items.forEach(function (e, i) { e.style.transitionDelay = (i % 3) * 70 + "ms"; io.observe(e); });
  }
})();
