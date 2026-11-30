import test from "node:test";
import assert from "node:assert/strict";
import {sortLoaded} from "../work-layout.ts";

test("local work order preserves server ties and compares publication instants", () => {
  const items = [
    {id:"a", bookmarks:9, published:"2025-01-01T01:00:00+02:00"},
    {id:"b", bookmarks:12, published:"2025-01-01T00:00:00Z"},
    {id:"c", bookmarks:9, published:""},
  ];
  const ids = order => sortLoaded(items, order).map(item => item.id).join("");
  assert.equal(ids("popularity"), "bac");
  assert.equal(ids("newest"), "bac");
  assert.equal(ids("oldest"), "abc");
  assert.equal(ids("feed"), "abc");
});
