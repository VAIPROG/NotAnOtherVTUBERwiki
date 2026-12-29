import assert from "node:assert/strict";
import test from "node:test";
import { readFileSync } from "node:fs";
import { blockWithSelection, markedRange } from "../skins/default/scripts/formats.js";

test("carry enclosing marks and colors when turning the selection into a block", () => {
  for (const [open, close] of [
    ["**", "**"],
    ["==violet|", "=="],
    ["((", "))"],
    ["~~**", "**~~"],
  ]) {
    const text = open + "test" + close;
    assert.deepEqual(markedRange(text, open.length, open.length + 4), [0, text.length]);
  }
  assert.deepEqual(markedRange("**a** and b", 2, 3), [0, 5]);
  assert.deepEqual(markedRange("**a", 2, 3), [2, 3]);
});

test("never discard the selected text when adding a block", () => {
  assert.equal(blockWithSelection("> [!TIP]\n> ", "a\nb"), "> [!TIP]\n> a\n> b");
  assert.equal(blockWithSelection(":::details\n\n:::", "$&"), ":::details\n$&\n:::");
  assert.equal(blockWithSelection("---", "title"), "title\n---");
});

test("every sample has a command and all toolbar formats are covered", () => {
  const read = (name) => readFileSync(new URL("../skins/default/" + name, import.meta.url), "utf8");
  const commands = new Set(Array.from(read("edit.html").matchAll(/data-format="([\w-]+)"/g), (m) => m[1]));
  const seen = new Set();
  for (const [tag, id] of read("_formats.html").matchAll(/<button [^>]*data-item="([\w-]+)"[^>]*>/g)) {
    assert(!seen.has(id), id);
    seen.add(id);
    assert(commands.delete(id) || /data-(line|mark|insert|builder)/.test(tag), id);
  }
  assert.deepEqual([...commands], []);
});
