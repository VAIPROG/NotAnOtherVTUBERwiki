import assert from "node:assert/strict";
import test from "node:test";
import { readFileSync } from "node:fs";
import { blockWithSelection, markedRange, markerColor } from "../skins/default/scripts/formats.js";

test("carry enclosing marks and colors when turning the selection into a block", () => {
  for (const [open, close] of [
    ["**", "**"],
    ["==violet|", "=="],
    ["==twilight|", "=="],
    ["==mint|", "=="],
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

test("accept RGB hex only and select contrasting ink", () => {
  assert.deepEqual(markerColor(" 80edc4 "), { hex: "#80EDC4", ink: "#000" });
  assert.deepEqual(markerColor("#020033"), { hex: "#020033", ink: "#fff" });
  for (const bad of ["#111", "#123456ff", "red", "000000;display:none", "#12345g"]) {
    assert.equal(markerColor(bad), null);
  }
  assert.deepEqual(markedRange("==#80EDC4|Atlas==", 10, 15), [0, 17]);
});

test("every preset has distinct light and dark styles and preserves the selected text", () => {
  const read = (name) => readFileSync(new URL("../skins/default/" + name, import.meta.url), "utf8");
  const palette = read("_formats.html").split('data-group="colors"')[1].split("</section>")[0];
  const css = read("layout.html");
  const styles = new Set();
  for (const [, name] of palette.matchAll(/data-mark="==([a-z]+)\|"/g)) {
    const rules = css.split("\n").filter((line) => line.includes(".content mark.mark-" + name + " {"));
    assert.equal(rules.length, 3, name);
    styles.add(rules[0].split("{")[1]);
    const open = "==" + name + "|";
    const text = open + "Atlas==";
    assert.deepEqual(markedRange(text, open.length, open.length + 5), [0, text.length]);
  }
  assert.equal(styles.size, 16);
});
