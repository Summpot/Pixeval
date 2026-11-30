import assert from "node:assert/strict";
import test from "node:test";
import { applySelection } from "../bulk-operation.ts";

const uid = "1234567890123456";
const art = {kind:"artwork", id:"1234567890123457"};
const novel = {kind:"novel", id:art.id};
const prior = {active:true, private:false, tags:["original"]};
const noop = () => {};

test("a timed-out write is confirmed by reading back all original and appended tags", async () => {
  let current = prior, writes = 0;
  const api = {
    read: async () => current,
    update: async (account, target, value) => {
      assert.equal(account, uid);
      assert.deepEqual(target, art);
      ++writes; current = value;
      throw new Error("lost response");
    },
  };
  const run = () => applySelection(uid, [art], "private", " new\nnew\noriginal", api, () => false, noop);
  assert.deepEqual((await run()).remaining, []);
  assert.deepEqual(current, {active:true, private:true, tags:["original","new"]});
  assert.equal((await run()).done, 1);
  assert.equal(writes, 1);
});

test("unconfirmed work remains selected and a later stopped item stays untouched", async () => {
  let reads = 0, updates = 0, stop = false;
  const result = await applySelection(uid, [art, novel], "private", "extra", {
    read: async () => ++reads === 1 ? prior : {active:true,private:true,tags:["extra"]},
    update: async () => { ++updates; },
  }, () => stop, () => { stop = true; });
  assert.equal(reads, 2); assert.equal(updates, 1);
  assert.equal(result.errors, 1); assert.equal(result.done, 0);
  assert.deepEqual(result.remaining, ["artwork:"+art.id, "novel:"+art.id]);
});

test("already queued downloads succeed and retry targets contain only failed work", async () => {
  const api = {download: async (account, target) => {
    assert.equal(account, uid);
    if (target.kind === "novel") throw Error("unavailable");
    return false;
  }};
  const result = await applySelection(uid, [art,novel], "download", "", api, () => false, noop);
  assert.equal(result.done, 1); assert.equal(result.errors, 1);
  assert.equal(result.firstError, "unavailable"); assert.deepEqual(result.remaining, ["novel:"+art.id]);
});

test("leaving during a bulk write keeps uncertain work selected and signals a bookmark refresh", async () => {
  let closed = false, reads = 0, writes = 0;
  const result = await applySelection(uid, [art, novel], "private", "", {
    read: async () => {
      if (++reads === 1) return prior;
      throw Error("offline");
    },
    update: async () => { ++writes; closed = true; throw Error("lost response"); },
  }, () => closed, noop);
  assert.equal(writes, 1);
  assert.equal(result.bookmarkWriteAttempted, true);
  assert.equal(result.done, 0);
  assert.deepEqual(result.remaining, ["artwork:"+art.id, "novel:"+novel.id]);
});
