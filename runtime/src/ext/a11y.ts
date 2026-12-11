// a11y extension: the keyboard patterns of the WAI-ARIA widgets that the
// components render, which the server cannot drive (it only sees events that
// are bound). Lazy-loaded, like vim: a page imports it the first time it renders
// a component that hints `a11y`; the core capsule stays within its budget.
//
// Speaks to the rest of the system only through the DOM: roles the components
// set, focus, and synthetic clicks on elements the server already bound, so a
// keyboard choice takes the same path as a click.

/** Version stamp logged by the loader. */
export const v = 1;

const KEY = "__rwA11y";

/** Install the document listeners once per document. */
export function i(doc: Document): void {
  if ((doc as any)[KEY]) return;
  (doc as any)[KEY] = true;
  doc.addEventListener("keydown", (e) => {
    const k = e as KeyboardEvent;
    const t = k.target as HTMLElement | null;
    if (t && t.getAttribute && t.getAttribute("role") === "tab") tabKey(k, t);
  });
}

/** The elements with `role` among `el`'s siblings (itself included). */
function peers(el: HTMLElement, role: string): HTMLElement[] {
  const p = el.parentNode as HTMLElement | null;
  if (!p) return [];
  return Array.from(p.children as ArrayLike<HTMLElement>).filter(
    (c) => c.getAttribute && c.getAttribute("role") === role,
  );
}

/** Tabs: Left/Right (wrapping), Home and End move to a tab and choose it
 * (automatic activation: the tab's own click binding sends the choice). */
function tabKey(k: KeyboardEvent, t: HTMLElement): void {
  const tabs = peers(t, "tab");
  const n = tabs.length;
  const at = tabs.indexOf(t);
  const to =
    k.key === "ArrowRight"
      ? (at + 1) % n
      : k.key === "ArrowLeft"
        ? (at - 1 + n) % n
        : k.key === "Home"
          ? 0
          : k.key === "End"
            ? n - 1
            : -1;
  if (to < 0 || at < 0) return;
  k.preventDefault();
  if (to === at) return;
  tabs[to].focus();
  tabs[to].click();
}
