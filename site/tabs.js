// Without this script every language is shown, one below another.
const list = document.querySelector('[role="tablist"]');
const tabs = [...list.children];
const show = (tab) => {
  for (const t of tabs) {
    const isShown = t === tab;
    t.setAttribute("aria-selected", isShown);
    t.tabIndex = isShown ? 0 : -1;
    document.getElementById(t.getAttribute("aria-controls")).hidden = !isShown;
  }
};
list.hidden = false;
list.addEventListener("click", (e) => { const t = e.target.closest('[role="tab"]'); if (t) show(t); });
list.addEventListener("keydown", (e) => {
  const step = { ArrowRight: 1, ArrowLeft: -1 }[e.key];
  if (!step) return;
  const next = tabs[(tabs.indexOf(document.activeElement) + step + tabs.length) % tabs.length];
  show(next);
  next.focus();
});
show(tabs[0]);
