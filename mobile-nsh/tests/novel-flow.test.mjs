import test from "node:test";
import assert from "node:assert/strict";
import { adjacentNovels, novelFlow } from "../novel-flow.ts";

test("list neighbours retain the displayed order and exact work IDs", () => {
  const items = [
    {kind:"novel", id:"9007199254740994", title:"乙"},
    {kind:"artwork", id:"7", title:"图"},
    {kind:"novel", id:"9007199254740993", title:"甲"},
    {kind:"novel", id:"9007199254740994", title:"重复"},
    {kind:"novel", id:"2", title:"丙"},
  ];
  const flow = novelFlow("31", items[2], items);
  assert.equal(flow.uid, "31");
  assert.deepEqual(adjacentNovels(flow, items[2].id), {
    previous: {id:items[0].id, title:"乙"}, next: {id:"2", title:"丙"},
  });
  assert.equal(adjacentNovels(flow, items[0].id).previous, undefined);
  assert.equal(adjacentNovels(flow, "2").next, undefined);
  assert.deepEqual(adjacentNovels(flow, "another-series-work"), {});
  assert.equal(novelFlow(undefined, items[2], items), undefined);
  assert.equal(novelFlow("31", items[1], items), undefined);
  assert.equal(novelFlow("31", items[2], [items[0]]), undefined);
});
