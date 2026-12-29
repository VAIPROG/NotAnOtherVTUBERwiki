import test from "node:test";
import assert from "node:assert/strict";
import { locate, markup, readFields, writeFields } from "../skins/default/scripts/builder.js";

test("cursor and exact selection target only the requested block", () => {
  const first = markup("#time", false, "format: Y");
  const second = markup("age:years", true, "date: 2020-02-29");
  const article = first + "\nText\n" + second;
  const start = article.indexOf(second);
  assert.equal(locate(article, 1, 1).name, "#time");
  assert.equal(locate(article, start, article.length).module, true);
  assert.equal(locate(article, start + 1, article.length), null);
  assert.equal(locate(article, first.length + 1, first.length + 1), null);
  assert.equal(locate(second.slice(0, -1), 0, 0), null);
});

test("quoted input preserves links, braces, tabs and multiple lines", () => {
  const value = '[[Page|label]] {{a}} # "quote" \\ \n\tline';
  const yaml = writeFields([{ key: "1", value }]);
  assert.equal(readFields(locate(markup("quote", false, yaml), 0, 0).yaml).fields[0].value, value);
});

test("editing one field retains surrounding source and comments", () => {
  const source = "# intro\na: 'it''s' # note\nb: |\n  first\n  next\nc:\n  - a\n  - b\nd: old\n# end";
  const { fields, comments } = readFields(source);
  assert.deepEqual(
    fields.map((f) => f.value),
    ["it's", "first\nnext", "a, b", "old"],
  );
  const rows = fields.map((old) => ({ ...old, old }));
  rows[3].value = "new";
  assert.equal(writeFields(rows, comments), source.replace("old", '"new"'));
});

test("diagnostics point at the offending line", () => {
  assert.deepEqual(readFields("x: 1\n# comment\nx: 2"), { error: "duplicate", at: 3, key: "x" });
  for (const line of [
    "x: [1]",
    'x: "unfinished',
    "x: a: b",
    " nested: value",
    "x: &anchor",
    "ә".repeat(33) + ": value",
  ]) {
    assert.deepEqual(readFields("# start\n" + line), { error: "invalid", at: 2 });
  }
  assert.equal(readFields("日期：今天").fields[0].value, "今天");
});

test("keep inline comments on changed scalar fields", () => {
  for (const scalar of ["abc", "'abc'", '"abc"']) {
    const old = readFields("key: " + scalar + " # note").fields[0];
    assert.equal(writeFields([{ key: "key", value: "updated", old }]), 'key: "updated" # note');
  }
});
