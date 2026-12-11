// a11y extension: the keyboard patterns of the ARIA widgets the components
// render (#85 tabs; #86 dialogs and menus). The module installs on the mock
// document exactly as the loader would.
import { test, beforeEach } from "node:test";
import assert from "node:assert/strict";
import { makeDom, type MockDoc, type MockEl } from "./dom.ts";
import { i as installA11y } from "../src/ext/a11y.ts";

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
