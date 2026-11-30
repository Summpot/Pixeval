import assert from "node:assert/strict";
import test from "node:test";
import {markerWriter} from "../novel-marker.ts";

const tick=()=>new Promise(resolve=>setTimeout(resolve,12));
test("rapid turns coalesce and late writes cannot overwrite a newer page",async()=>{
  const writes=[],reports=[];
  let release;
  const blocked=new Promise(resolve=>{release=resolve;});
  const writer=markerWriter(async page=>{writes.push(page);if(page===2)await blocked;},e=>reports.push(e),1);
  writer.change(1);writer.change(2);await tick();
  writer.change(7);await tick();writer.change(9);await tick();
  assert.deepEqual(writes,[2]);release();await tick();
  assert.deepEqual(writes,[2,9]);assert.deepEqual(reports,[""]);
  writer.change(11);writer.close();await tick();
  assert.deepEqual(writes,[2,9]);
});
test("a failed write can be retried and leaving suppresses delayed feedback",async()=>{
  const reports=[];let attempts=0;
  const writer=markerWriter(async()=>{if(++attempts===1)throw Error("offline");},e=>reports.push(e),1);
  writer.change(3);await tick();
  assert.match(reports[0],/offline/);
  writer.change(3);await tick();
  assert.deepEqual(reports.slice(1),[""]);
  writer.close();writer.change(4);await tick();assert.equal(attempts,2);
});
