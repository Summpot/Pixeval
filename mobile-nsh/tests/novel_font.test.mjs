import assert from "node:assert/strict";
import fs from "node:fs";
import test from "node:test";
import vm from "node:vm";

const source = fs.readFileSync(new URL("../native/src/novel-font.js", import.meta.url), "utf8");

function chapter(cached, failCache = false) {
  const messages = [], saved = [];
  let listener;
  const request = (work) => {
    const handle = {};
    queueMicrotask(() => work(handle));
    return handle;
  };
  const db = {
    close() {},
    transaction() {
      const tx = {
        objectStore() {
          return {
            get: () => request(r => { r.result = cached; r.onsuccess(); }),
            put(bytes) { saved.push([...new Uint8Array(bytes)]); queueMicrotask(() => tx.oncomplete()); }
          };
        }
      };
      return tx;
    }
  };
  const window = {addEventListener(type, fn) { if (type === "message") listener = fn; }};
  class FontFace {
    constructor(name, bytes) { this.bytes = [...new Uint8Array(bytes)]; }
    async load() {
      if (this.bytes[0] !== 79) throw new Error("invalid font");
      return this;
    }
  }
  vm.runInNewContext(source, {
    window, document: {body: {dataset: {document: "42"}}}, FontFace, atob, setTimeout, clearTimeout,
    indexedDB: {open: () => request(r => { r.result = db; failCache ? r.onerror() : r.onsuccess(); })},
    send: m => messages.push(m.fontpart)
  });
  return {load: window.pixevalReaderFont, messages, saved, part(doc, index, offset, bytes) {
    listener({data: JSON.stringify({document: doc, fontpart: index, offset, total: 4,
      bytes: Buffer.from(bytes).toString("base64")})});
  }};
}

test("cached reader font opens without host messages", async () => {
  const c = chapter(Uint8Array.of(79, 84, 84, 79).buffer);
  assert.deepEqual((await c.load()).bytes, [79, 84, 84, 79]);
  assert.deepEqual(c.messages, []);
});

for (const blocked of [false, true]) {
  test(`reader recovers from ${blocked ? "unavailable" : "corrupt"} cache using only current ordered chunks`, async () => {
    const c = chapter(Uint8Array.of(0).buffer, blocked);
    const font = c.load();
    assert.equal(c.load(), font);
    await new Promise(setImmediate);
    assert.deepEqual(c.messages, [0]);
    c.part(41, 0, 0, [99, 99]);
    c.part(42, 1, 2, [99, 99]);
    c.part(42, 0, 0, [79, 84]);
    c.part(42, 0, 0, [99, 99]);
    c.part(42, 1, 2, [84, 79]);
    assert.deepEqual((await font).bytes, [79, 84, 84, 79]);
    assert.deepEqual(c.messages, [0, 1]);
    await new Promise(setImmediate);
    assert.deepEqual(c.saved, blocked ? [] : [[79, 84, 84, 79]]);
  });
}
