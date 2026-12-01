// Links to the same page of the manual in the other language, in the bar at the top. Every book
// has the same copy of this file.
(() => {
  const names = { en: "English", de: "Deutsch" };
  const found = location.pathname.match(/\/(en|de)\//);
  if (!found) {
    return;
  }
  const other = found[1] === "en" ? "de" : "en";
  const link = document.createElement("a");
  link.href = location.pathname.replace(`/${found[1]}/`, `/${other}/`) + location.hash;
  link.textContent = names[other];
  link.hreflang = other;
  link.lang = other;
  link.className = "language-switch";
  document.querySelector(".right-buttons")?.prepend(link);
})();
