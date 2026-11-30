import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import vm from "node:vm";

const head = readFileSync(new URL("../native/src/novel-head.html", import.meta.url), "utf8");
const script = head.match(/<script nonce="pixeval-reader">([\s\S]*?)<\/script>/)[1];

function open(anchor, paragraphs) {
  let y = 0, timer, last;
  const events = {};
  const window = {
    innerWidth: 400,
    get scrollY() { return y; },
    scrollTo(_, top) { y = top; },
    scrollBy(_, distance) { y += distance; },
    addEventListener(name, listener) { events[name] = listener; },
    nsh: { postMessage(data) { last = JSON.parse(data).anchor; } },
  };
  const body = {
    dataset: { document: 1, ...anchor },
    children: paragraphs.map(([top, height]) => ({
      getBoundingClientRect: () => ({ top: top - y, bottom: top + height - y, height }),
    })),
  };
  vm.runInNewContext(script, { window, document: { body, addEventListener() {} },
    setTimeout(f) { timer = f; return 1; }, clearTimeout() {} });
  events.load();
  return {
    position: () => y,
    save(position) { y = position; events.scroll(); timer(); return last; },
  };
}

test("a viewport in the gap retains its fractional position across reflow", () => {
  const blocks = [[16, 100], [136, 200], [350, 80]];
  const reader = open({ block: 0, offset: 0 }, blocks);
  const anchor = reader.save(126);
  assert.deepEqual(anchor, { block: 1, offset: -500 });
  assert.equal(open(anchor, blocks).position(), 126);
  assert.equal(open(anchor, [[20, 180], [240, 200]]).position(), 220);
  assert.equal(open({ block: 1, offset: 250 }, blocks).position(), 186);
  assert.equal(open(reader.save(8), blocks).position(), 8);
});
