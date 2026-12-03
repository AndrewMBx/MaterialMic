// Look-and-feel choices for the website (cursor, button hover, text selection).
// The defaults below are what everybody sees. To try the others, open the page with ?lab (a small panel appears);
// what you pick there is remembered in your browser only. A link like ?cursor=snap&btn=squish also works.
(function () {
  var DEFAULTS = { cursor: "snapflat", btn: "followsquish", sel: "soft" };
  var CHOICES = {
    cursor: [["trail", "Trail"], ["ring", "Ring"], ["grow", "Grow"], ["snap", "Snap"], ["snapsoft", "Snap soft"], ["snapflat", "Snap flat"], ["snapdot", "Snap + dot"],
      ["underline", "Underline"], ["magnet", "Magnet"], ["label", "Label"], ["morph", "Morph"], ["shape", "Shape"], ["invert", "Invert"],
      ["comet", "Comet"], ["arrow", "Arrow"], ["native", "Normal"]],
    btn: [["fade", "Fade"], ["sweep", "Sweep"], ["squish", "Squish"], ["follow", "Follow"], ["followsquish", "Follow + squish"]],
    sel: [["soft", "Rounded"], ["native", "Normal"]]
  };
  var root = document.documentElement;
  var saved = {};
  try { saved = JSON.parse(localStorage.getItem("mm-opts") || "{}") || {}; } catch (e) {}
  var query = {};
  try {
    var q = new URLSearchParams(location.search);
    Object.keys(DEFAULTS).forEach(function (k) { if (q.get(k)) query[k] = q.get(k); });
    if (q.has("lab")) query.lab = true;
  } catch (e) {}

  function valid(k, v) { return CHOICES[k].some(function (c) { return c[0] === v; }); }
  var MM = { defaults: DEFAULTS, choices: CHOICES, lab: !!query.lab };
  Object.keys(DEFAULTS).forEach(function (k) {
    MM[k] = valid(k, query[k]) ? query[k] : valid(k, saved[k]) ? saved[k] : DEFAULTS[k];
  });
  function apply() {
    root.setAttribute("data-cursor", MM.cursor);
    root.setAttribute("data-btn", MM.btn);
    root.setAttribute("data-sel", MM.sel);
  }
  MM.set = function (k, v) {
    if (!DEFAULTS.hasOwnProperty(k) || !valid(k, v)) return;
    MM[k] = v;
    saved[k] = v;
    try { localStorage.setItem("mm-opts", JSON.stringify(saved)); } catch (e) {}
    apply();
    document.dispatchEvent(new CustomEvent("mm-change", { detail: { key: k } }));
  };
  window.MM = MM;
  apply();

  if (MM.lab) {
    var s = document.createElement("script");
    s.src = "/lab.js";
    s.defer = true;
    document.head.appendChild(s);
  }
})();
