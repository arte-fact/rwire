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
export const v = 2;

const KEY = "__rwA11y";

interface Focus {
  /** The open trap or menu that holds the focus, if any. */
  cur: HTMLElement | null;
  /** What had the focus before it opened. */
  opener: HTMLElement | null;
}

/** Install the document listeners once per document. */
export function i(doc: Document): void {
  if ((doc as any)[KEY]) return;
  (doc as any)[KEY] = { cur: null, opener: null } as Focus;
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

/** Follow the open trap or menu: focus into one that appeared, give the focus
 * back to its opener when it went away. Called on every DOM change. */
export function sync(doc: Document): void {
  const f = (doc as any)[KEY] as Focus | undefined;
  if (!f) return;
  const open =
    (doc.querySelector("[data-trap]") as HTMLElement | null) ||
    (doc.querySelector("[data-focus-first]") as HTMLElement | null);
  if (open && open !== f.cur) {
    if (!f.cur) f.opener = doc.activeElement as HTMLElement | null;
    f.cur = open;
    const first = open.hasAttribute("data-trap")
      ? focusables(open)[0] || open
      : peersIn(open, "menuitem")[0];
    if (first) first.focus();
  } else if (!open && f.cur) {
    f.cur = null;
    const back = f.opener;
    f.opener = null;
    if (back && back.isConnected) back.focus();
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

/** The tab stops inside `root`, in document order. */
function focusables(root: HTMLElement): HTMLElement[] {
  const out: HTMLElement[] = [];
  const walk = (el: HTMLElement): void => {
    for (const c of Array.from(el.children as unknown as ArrayLike<HTMLElement>)) {
      const tab = c.getAttribute("tabindex");
      const stop =
        tab !== null
          ? tab !== "-1"
          : (FOCUSABLE.includes(c.tagName) && !c.hasAttribute("disabled")) ||
            (c.tagName === "A" && c.hasAttribute("href"));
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
  const f = (doc as any)[KEY] as Focus;
  if (!f.cur || !f.cur.hasAttribute("data-trap")) return;
  const stops = focusables(f.cur);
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
