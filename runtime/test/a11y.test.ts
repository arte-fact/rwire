// a11y extension: the keyboard patterns of the ARIA widgets the components
// render (#85 tabs; #86 dialogs and menus). The module installs on the mock
// document exactly as the loader would.
import { test, beforeEach } from "node:test";
import assert from "node:assert/strict";
import { makeDom, type MockDoc, type MockEl } from "./dom.ts";
import { i as installA11y, sync } from "../src/ext/a11y.ts";

let doc: MockDoc;

function press(target: MockEl, key: string, o: Record<string, unknown> = {}): boolean {
  let prevented = false;
  for (const fn of doc.listeners["keydown"] || [])
    fn({ key, target, preventDefault: () => (prevented = true), ...o });
  return prevented;
}

beforeEach(() => {
  doc = makeDom().document;
  (globalThis as any).document = doc;
  installA11y(doc as any);
});

/** A tablist of `n` tabs; returns them and the order they were clicked in. */
function tablist(n: number): { tabs: MockEl[]; clicked: number[] } {
  const list = doc.createElement("div");
  list.setAttribute("role", "tablist");
  const clicked: number[] = [];
  const tabs = Array.from({ length: n }, (_, k) => {
    const t = doc.createElement("button");
    t.setAttribute("role", "tab");
    t.addEventListener("click", () => clicked.push(k));
    list.appendChild(t);
    return t;
  });
  doc.body.appendChild(list);
  return { tabs, clicked };
}

test("arrow keys move to the next tab, focus it and choose it", () => {
  const { tabs, clicked } = tablist(3);
  assert.ok(press(tabs[0], "ArrowRight"), "the key is consumed");
  assert.equal(doc.activeElement, tabs[1]);
  assert.deepEqual(clicked, [1]);
  press(tabs[2], "ArrowRight");
  assert.equal(doc.activeElement, tabs[0], "Right wraps to the first tab");
  press(tabs[0], "ArrowLeft");
  assert.equal(doc.activeElement, tabs[2], "Left wraps to the last tab");
  assert.deepEqual(clicked, [1, 0, 2]);
});

test("Home and End jump to the first and last tab", () => {
  const { tabs, clicked } = tablist(4);
  press(tabs[2], "Home");
  press(tabs[0], "End");
  assert.deepEqual(clicked, [0, 3]);
});

test("other keys and other elements are left alone", () => {
  const { tabs, clicked } = tablist(2);
  assert.ok(!press(tabs[0], "a"));
  const other = doc.createElement("button");
  doc.body.appendChild(other);
  assert.ok(!press(other, "ArrowRight"));
  assert.deepEqual(clicked, []);
});

test("a second install handles each key once", () => {
  installA11y(doc as any);
  const { tabs, clicked } = tablist(3);
  press(tabs[0], "ArrowRight");
  assert.deepEqual(clicked, [1]);
});

/** A dialog with `data-trap` holding three buttons, after an opener button. */
function dialog(): { opener: MockEl; box: MockEl; items: MockEl[] } {
  const opener = doc.createElement("button");
  doc.body.appendChild(opener);
  const box = doc.createElement("div");
  box.setAttribute("role", "dialog");
  box.setAttribute("data-trap", "");
  const items = ["a", "b", "c"].map(() => {
    const b = doc.createElement("button");
    box.appendChild(b);
    return b;
  });
  return { opener, box, items };
}

test("an opened dialog takes focus, and gives it back when it closes", () => {
  const { opener, box, items } = dialog();
  opener.focus();
  doc.body.appendChild(box);
  sync(doc as any);
  assert.equal(doc.activeElement, items[0], "focus moves to the first control");
  box.removeAttribute("data-trap"); // closed: the server drops the marker
  sync(doc as any);
  assert.equal(doc.activeElement, opener, "focus returns to the opener");
});

test("Tab and Shift+Tab stay inside the open dialog", () => {
  const { box, items } = dialog();
  doc.body.appendChild(box);
  sync(doc as any);
  assert.ok(press(items[2], "Tab"), "Tab on the last control wraps");
  assert.equal(doc.activeElement, items[0]);
  assert.ok(press(items[0], "Tab", { shiftKey: true }), "Shift+Tab on the first wraps");
  assert.equal(doc.activeElement, items[2]);
  assert.ok(!press(items[1], "Tab"), "inside, Tab is the browser's");
});

test("a disabled control is not a tab stop of the trap", () => {
  const { box, items } = dialog();
  items[2].setAttribute("disabled", "");
  doc.body.appendChild(box);
  sync(doc as any);
  press(items[1], "Tab");
  assert.equal(doc.activeElement, items[0], "the last enabled control wraps");
});

/** A menu with `data-focus-first` and three items, a divider in between. */
function menu(): MockEl[] {
  const m = doc.createElement("div");
  m.setAttribute("role", "menu");
  m.setAttribute("data-focus-first", "");
  const items = [0, 1, 2].map((k) => {
    if (k === 2) m.appendChild(doc.createElement("hr"));
    const b = doc.createElement("button");
    b.setAttribute("role", "menuitem");
    m.appendChild(b);
    return b;
  });
  doc.body.appendChild(m);
  return items;
}

test("an opened menu focuses its first item; Up and Down move between items", () => {
  const items = menu();
  sync(doc as any);
  assert.equal(doc.activeElement, items[0]);
  assert.ok(press(items[0], "ArrowDown"));
  assert.equal(doc.activeElement, items[1]);
  press(items[1], "ArrowDown");
  assert.equal(doc.activeElement, items[2], "the divider is skipped");
  press(items[2], "ArrowDown");
  assert.equal(doc.activeElement, items[0], "Down wraps");
  press(items[0], "ArrowUp");
  assert.equal(doc.activeElement, items[2], "Up wraps");
  press(items[2], "Home");
  assert.equal(doc.activeElement, items[0]);
});

test("the trap skips hidden inputs and anything inert, hidden or without a box", () => {
  const { box, items } = dialog();
  const hiddenInput = doc.createElement("input");
  hiddenInput.setAttribute("type", "hidden");
  box.appendChild(hiddenInput);
  for (const attr of ["inert", "hidden", "aria-hidden"]) {
    const wrap = doc.createElement("div");
    wrap.setAttribute(attr, attr === "aria-hidden" ? "true" : "");
    wrap.appendChild(doc.createElement("button"));
    box.appendChild(wrap);
  }
  const boxless = doc.createElement("button") as any;
  boxless.getClientRects = () => [];
  box.appendChild(boxless);
  doc.body.appendChild(box);
  sync(doc as any);
  press(items[2], "Tab");
  assert.equal(doc.activeElement, items[0], "the last real stop is the third button");
  press(items[0], "Tab", { shiftKey: true });
  assert.equal(doc.activeElement, items[2]);
});

test("a nested overlay gives the focus back to its own opener", () => {
  const { opener, box, items } = dialog();
  opener.focus();
  doc.body.appendChild(box);
  sync(doc as any);
  assert.equal(doc.activeElement, items[0]);
  // A menu opens from the dialog's second button.
  items[1].focus();
  const m = doc.createElement("div");
  m.setAttribute("role", "menu");
  m.setAttribute("data-focus-first", "");
  const item = doc.createElement("button");
  item.setAttribute("role", "menuitem");
  m.appendChild(item);
  box.appendChild(m);
  sync(doc as any);
  assert.equal(doc.activeElement, item);
  m.removeAttribute("data-focus-first");
  sync(doc as any);
  assert.equal(doc.activeElement, items[1], "the menu returns focus inside the dialog");
  box.removeAttribute("data-trap");
  sync(doc as any);
  assert.equal(doc.activeElement, opener, "the dialog returns focus to its opener");
});

test("Escape closes the innermost overlay", () => {
  const clicked: string[] = [];
  for (const name of ["modal-close", "menu-backdrop"]) {
    const b = doc.createElement("button");
    b.setAttribute("data-kbd", "escape");
    b.addEventListener("click", () => clicked.push(name));
    doc.body.appendChild(b);
  }
  assert.ok(press(doc.body as any, "Escape"));
  assert.deepEqual(clicked, ["menu-backdrop"], "the later (nested) overlay closes first");
});
