import assert from "node:assert/strict";
import { runInNewContext } from "node:vm";
import test from "node:test";
import { routeLinks } from "../spotlight-links.ts";

test("a press on an article's Pixiv link goes to the native detail exactly once", () => {
  const posted = [];
  let click;
  runInNewContext(routeLinks, {
    URL, document: {addEventListener: (_, listener) => { click = listener; }},
    window: {nsh: {postMessage: value => posted.push(value)}},
  });
  function press(href, trusted) {
    let prevented = false;
    click({isTrusted:trusted, target:{closest: () => ({href})},
      preventDefault: () => { prevented = true; }, stopImmediatePropagation() {}});
    return prevented;
  }
  const work = "https://www.pixiv.net/artworks/9007199254740993";
  assert.equal(press(work, true), true);
  assert.equal(press(work, false), false);
  assert.equal(press("https://www.pixivision.net/en/a/21", true), false);
  assert.equal(press("https://www.pixiv.net.example.org/artworks/1", true), false);
  assert.deepEqual(posted, [work]);
});
