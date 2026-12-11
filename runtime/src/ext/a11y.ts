// a11y extension: the keyboard and focus patterns of the WAI-ARIA widgets that
// the components render, which the server cannot drive (it only sees events
// that are bound). Lazy-loaded, like vim: a page imports it the first time it
// renders a component that hints `a11y`; the core capsule stays within budget.
//
// Speaks to the rest of the system only through the DOM:
// - roles the components set (tab, menuitem);
// - `data-trap` on an open dialog: focus moves in, Tab stays inside, and focus
//   goes back to the opener when the marker goes away (the server drops it on
//   close); `data-focus-first` on an open menu: its first item takes focus;
// - synthetic clicks on elements the server already bound, so a keyboard
//   choice takes the same path as a click. Escape is the core's `data-kbd`.

/** Version stamp logged by the loader. */
export const v = 3;

const KEY = "__rwA11y";

/** An open trap or menu, and what had the focus before it opened. Overlays
 * nest (a menu in a dialog), so they stack: each gives the focus back to its
 * own opener. */
interface Layer {
  el: HTMLElement;
  opener: HTMLElement | null;
}

/** Install the document listeners once per document. */
export function i(doc: Document): void {
  if ((doc as any)[KEY]) return;
  (doc as any)[KEY] = [] as Layer[];
  // Escape with several overlays open closes the innermost: the last
  // [data-kbd="escape"] in document order (a nested overlay renders after its
  // host). Capture phase, ahead of the core's hook, which clicks the first.
  doc.addEventListener(
    "keydown",
    (e) => {
      const k = e as KeyboardEvent;
      if (k.key !== "Escape") return;
      const all = doc.querySelectorAll('[data-kbd="escape"]');
      if (all.length < 2) return;
      k.preventDefault();
      if (k.stopImmediatePropagation) k.stopImmediatePropagation();
      (all[all.length - 1] as HTMLElement).click();
    },
    true,
  );
  doc.addEventListener("keydown", (e) => {
    const k = e as KeyboardEvent;
    const t = k.target as HTMLElement | null;
    if (!t || !t.getAttribute) return;
    const role = t.getAttribute("role");
    if (role === "tab") tabKey(k, t);
    else if (role === "menuitem") menuKey(k, t);
    if (k.key === "Tab") trapTab(doc, k, t);
  });
  if (typeof MutationObserver !== "undefined")
    new MutationObserver(() => sync(doc)).observe(doc.body, {
      subtree: true,
      childList: true,
      attributes: true,
      attributeFilter: ["data-trap", "data-focus-first"],
    });
  sync(doc);
}

/** Follow the open traps and menus: focus into one that appeared, give the
 * focus back to its opener when it went away. Called on every DOM change. */
export function sync(doc: Document): void {
  const stack = (doc as any)[KEY] as Layer[] | undefined;
  if (!stack) return;
  const open = [
    ...Array.from(doc.querySelectorAll("[data-trap]")),
    ...Array.from(doc.querySelectorAll("[data-focus-first]")),
  ] as HTMLElement[];
  // Closed layers leave the stack; the innermost one gives its focus back.
  for (let k = stack.length - 1; k >= 0; k--) {
    if (open.includes(stack[k].el)) continue;
    const [gone] = stack.splice(k, 1);
    if (k === stack.length && gone.opener && gone.opener.isConnected) gone.opener.focus();
  }
  for (const el of open) {
    if (stack.some((l) => l.el === el)) continue;
    stack.push({ el, opener: doc.activeElement as HTMLElement | null });
    const first = el.hasAttribute("data-trap")
      ? focusables(el)[0] || el
      : peersIn(el, "menuitem")[0];
    if (first) first.focus();
  }
}

/** The elements with `role` among `el`'s siblings (itself included). */
function peers(el: HTMLElement, role: string): HTMLElement[] {
  const p = el.parentNode as HTMLElement | null;
  return p ? peersIn(p, role) : [];
}

/** The children of `parent` with `role`. */
function peersIn(parent: HTMLElement, role: string): HTMLElement[] {
  return Array.from(parent.children as unknown as ArrayLike<HTMLElement>).filter(
    (c) => c.getAttribute && c.getAttribute("role") === role,
  );
}

/** The index a navigation key moves to in a list of `n`, or -1. */
function step(key: string, at: number, n: number, next: string, prev: string): number {
  if (key === next) return (at + 1) % n;
  if (key === prev) return (at - 1 + n) % n;
  if (key === "Home") return 0;
  if (key === "End") return n - 1;
  return -1;
}

/** Tabs: Left/Right (wrapping), Home and End move to a tab and choose it
 * (automatic activation: the tab's own click binding sends the choice). */
function tabKey(k: KeyboardEvent, t: HTMLElement): void {
  const tabs = peers(t, "tab");
  const at = tabs.indexOf(t);
  const to = step(k.key, at, tabs.length, "ArrowRight", "ArrowLeft");
  if (to < 0 || at < 0) return;
  k.preventDefault();
  if (to === at) return;
  tabs[to].focus();
  tabs[to].click();
}

/** Menus: Up/Down (wrapping), Home and End move between the items. */
function menuKey(k: KeyboardEvent, t: HTMLElement): void {
  const items = peers(t, "menuitem");
  const at = items.indexOf(t);
  const to = step(k.key, at, items.length, "ArrowDown", "ArrowUp");
  if (to < 0 || at < 0) return;
  k.preventDefault();
  items[to].focus();
}

const FOCUSABLE = ["BUTTON", "INPUT", "SELECT", "TEXTAREA"];

/** The tab stops inside `root`, in document order: not disabled, not a hidden
 * input, not inside an inert, hidden or aria-hidden subtree, and rendered (a
 * `display:none` element has no client rects). */
function focusables(root: HTMLElement): HTMLElement[] {
  const out: HTMLElement[] = [];
  const walk = (el: HTMLElement): void => {
    for (const c of Array.from(el.children as unknown as ArrayLike<HTMLElement>)) {
      if (
        c.hasAttribute("inert") ||
        c.hasAttribute("hidden") ||
        c.getAttribute("aria-hidden") === "true"
      )
        continue;
      const tab = c.getAttribute("tabindex");
      const stop =
        (tab !== null
          ? tab !== "-1"
          : (FOCUSABLE.includes(c.tagName) &&
              !c.hasAttribute("disabled") &&
              !(c.tagName === "INPUT" && c.getAttribute("type") === "hidden")) ||
            (c.tagName === "A" && c.hasAttribute("href"))) &&
        (!c.getClientRects || c.getClientRects().length > 0);
      if (stop) out.push(c);
      walk(c);
    }
  };
  walk(root);
  return out;
}

/** In an open dialog, Tab past the last stop (or Shift+Tab before the first)
 * wraps around instead of leaving it. */
function trapTab(doc: Document, k: KeyboardEvent, t: HTMLElement): void {
  const stack = (doc as any)[KEY] as Layer[];
  const top = stack[stack.length - 1];
  if (!top || !top.el.hasAttribute("data-trap")) return;
  const stops = focusables(top.el);
  if (!stops.length) {
    k.preventDefault();
    return;
  }
  const at = stops.indexOf(t);
  const wrap = k.shiftKey ? at <= 0 : at < 0 || at === stops.length - 1;
  if (!wrap) return;
  k.preventDefault();
  (k.shiftKey ? stops[stops.length - 1] : stops[0]).focus();
}
