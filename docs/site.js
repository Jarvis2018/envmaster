const langToggle = document.getElementById("lang-toggle");
if (langToggle) {
  const rememberLanguage = () => {
    try { localStorage.setItem("envmaster.siteLang", langToggle.dataset.lang); } catch {}
  };
  langToggle.addEventListener("mousedown", rememberLanguage);
  langToggle.addEventListener("click", rememberLanguage);
}

const scopeButtons = document.querySelectorAll("[data-scope]");
const variableLists = document.querySelectorAll("[data-variables]");
const scopeTitle = document.getElementById("scope-title");
const variableCount = document.querySelector(".variable-count");
for (const button of scopeButtons) {
  button.addEventListener("click", () => {
    if (button.getAttribute("aria-pressed") === "true") return;
    const scope = button.dataset.scope;
    for (const item of scopeButtons) item.setAttribute("aria-pressed", String(item === button));
    const label = button.querySelector("span");
    scopeTitle.textContent = label ? label.textContent : "";
    document.getElementById("global-details").hidden = scope !== "global";
    document.getElementById("group-details").hidden = scope === "global";
    for (const list of variableLists) {
      list.hidden = list.dataset.variables !== scope;
      if (!list.hidden) variableCount.textContent = String(list.children.length);
    }
  });
}
