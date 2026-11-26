// The little panel behind ?lab: pick a cursor, a button hover and a text selection and see them at once.
(function () {
  var MM = window.MM;
  if (!MM) return;
  var rows = [["cursor", "Cursor"], ["btn", "Buttons"], ["sel", "Text selection"]];
  var box = document.createElement("div");
  box.className = "lab";
  var html = '<button class="lab-fold" type="button" aria-label="Fold">Options</button><div class="lab-body">';
  rows.forEach(function (r) {
    html += '<div class="lab-row"><span>' + r[1] + '</span><div>';
    MM.choices[r[0]].forEach(function (c) {
      html += '<button type="button" data-k="' + r[0] + '" data-v="' + c[0] + '">' + c[1] + (MM.defaults[r[0]] === c[0] ? " ·" : "") + '</button>';
    });
    html += '</div></div>';
  });
  html += '<p>The dot · marks what the site uses today.</p></div>';
  box.innerHTML = html;
  document.body.appendChild(box);

  function mark() {
    box.querySelectorAll("[data-k]").forEach(function (b) {
      b.classList.toggle("on", MM[b.getAttribute("data-k")] === b.getAttribute("data-v"));
    });
  }
  box.addEventListener("click", function (e) {
    var b = e.target.closest("[data-k]");
    if (b) { MM.set(b.getAttribute("data-k"), b.getAttribute("data-v")); mark(); return; }
    if (e.target.closest(".lab-fold")) box.classList.toggle("shut");
  });
  mark();
})();
