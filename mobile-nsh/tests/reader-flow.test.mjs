import test from "node:test";
import assert from "node:assert/strict";
import { adjacentWorks, readerFlow } from "../reader-flow.ts";

test("list neighbours retain the displayed order and exact work IDs", () => {
  const items = [
    {kind:"novel", id:"9007199254740994", title:"乙"},
    {kind:"artwork", id:"7", title:"图"},
    {kind:"novel", id:"9007199254740993", title:"甲"},
    {kind:"novel", id:"9007199254740994", title:"重复"},
    {kind:"novel", id:"2", title:"丙"},
  ];
  const flow = readerFlow("31", items[2], items);
  assert.equal(flow.uid, "31");
  assert.deepEqual(adjacentWorks(flow, items[2].id), {
    previous: {id:items[0].id, title:"乙"}, next: {id:"2", title:"丙"},
  });
  assert.equal(adjacentWorks(flow, items[0].id).previous, undefined);
  assert.equal(adjacentWorks(flow, "2").next, undefined);
  assert.deepEqual(adjacentWorks(flow, "another-series-work"), {});
  assert.equal(readerFlow(undefined, items[2], items), undefined);
  assert.equal(readerFlow("31", items[1], items), undefined);
  assert.equal(readerFlow("31", items[2], [items[0]]), undefined);
});

test("paged works skip animations, novels, and duplicate IDs in the displayed order", () => {
  const first = {kind:"artwork", id:"9007199254740995", title:"漫画"};
  const last = {kind:"artwork", id:"9007199254740993", title:"插画"};
  const animation = {...last, animated:true, id:"2"};
  const items = [first, animation, {...last,kind:"novel"}, last, first];
  const flow = readerFlow("31", last, items);
  assert.deepEqual(adjacentWorks(flow, last.id).previous, {id:first.id, title:first.title});
  assert.deepEqual(adjacentWorks(flow, first.id).next, {id:last.id, title:last.title});
  assert.equal(readerFlow("31", animation, items), undefined);
});
