import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import vm from "node:vm";

const head = readFileSync(new URL("../native/src/novel-head.html", import.meta.url), "utf8");
const script = head.match(/<script nonce="pixeval-reader">([\s\S]*?)<\/script>/)[1];

function open(anchor, paragraphs, maxScroll = Infinity) {
  let y = 0, timer, nextFrame, last, scroll;
  const events = {};
  const style = { textContent: "initial" };
  const window = {
    innerWidth: 400,
    innerHeight: 600,
    requestAnimationFrame(callback) { nextFrame = callback; },
    addEventListener(name, listener) { events[name] = listener; },
    nsh: { postMessage(data) { last = JSON.parse(data).anchor; } },
  };
  const body = {
    get scrollTop() { return y; },
    set scrollTop(top) { y = Math.min(maxScroll, Math.max(0, top)); },
    addEventListener(name, listener) { if (name === "scroll") scroll = listener; },
    dataset: { document: 1, ...anchor },
    children: paragraphs.map((_, index) => ({
      getBoundingClientRect() {
        const [top, height] = paragraphs[index];
        return { top: top - y, bottom: top + height - y, height };
      },
    })),
  };
  vm.runInNewContext(script, { window, document: { body, getElementById: () => style, addEventListener() {} },
    setTimeout(f) { timer = f; return 1; }, clearTimeout() {} });
  events.load();
  return {
    position: () => y,
    save(position) { y = position; scroll(); timer?.(); return last; },
    resetOuterViewport() { window.scrollY = 0; events.scroll?.(); timer?.(); return last; },
    appearance(document, css) {
      events.message({ data: JSON.stringify({ document, css }) });
      return style.textContent;
    },
    layout(height, limit) { maxScroll = limit; window.innerHeight = height; events.resize(); nextFrame(); },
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

test("theme changes reflow the same chapter and ignore a previous chapter's message", () => {
  const paragraphs = [[16, 100], [136, 200]];
  const reader = open({ block: 0, offset: 0 }, paragraphs);
  assert.deepEqual(reader.save(186), { block: 1, offset: 250 });
  paragraphs[1] = [240, 240];
  assert.equal(reader.appearance(2, "stale"), "initial");
  assert.equal(reader.position(), 186);
  assert.equal(reader.appearance(1, "changed"), "changed");
  assert.equal(reader.position(), 300);
});

test("a clamped WebView restore survives the final height-only layout", () => {
  const reader = open({ block: 1, offset: 250 }, [[16, 100], [136, 200]], 30);
  assert.equal(reader.position(), 30);
  assert.equal(reader.save(30), undefined);
  reader.layout(300, 500);
  assert.equal(reader.position(), 186);
  assert.equal(reader.resetOuterViewport(), undefined);
  assert.equal(reader.position(), 186);
  assert.deepEqual(reader.save(0), { block: 0, offset: 0 });
});
