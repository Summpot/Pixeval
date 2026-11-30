import assert from "node:assert/strict";
import test from "node:test";
import { webLink } from "../pixiv-web-link.ts";

test("the public manga series URL includes the resolved author and preserves both IDs", () => {
  const target = { kind: "manga-series", id: "9007199254740993" };
  assert.equal(webLink(target, "9007199254740995"), "https://www.pixiv.net/user/9007199254740995/series/9007199254740993");
  for (const missing of [undefined, "0", "-1", ""]) assert.equal(webLink(target, missing), "");
  assert.equal(webLink({kind: "novel", id: "12/3"}), "");
});
