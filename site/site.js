// Shows the texts in the visitor's language.
(function () {
  var en = (navigator.language || "").toLowerCase().indexOf("en") === 0;
  if (!en) return;
  document.documentElement.lang = "en";
  document.querySelectorAll("[data-en]").forEach(function (el) { el.textContent = el.getAttribute("data-en"); });
})();
