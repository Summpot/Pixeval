import test from "node:test";
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {emoji,parts,stamps} from "../comment-media.ts";

test("all desktop comment tokens resolve to the same image and unknown text survives", () => {
  const file=readFileSync(new URL("../../src/Pixeval/Common/PixivReplyEmoji.cs",import.meta.url),"utf8");
  const tokens=[...file.matchAll(/^\s*(\w+)\s*=\s*(\d+)/gm)].map(([,name,id]) => [
    "("+name.toLowerCase()+")", "https://s.pximg.net/common/images/emoji/"+id+".png",
  ]);
  assert.deepEqual(emoji.map(e=>[e.token,e.url]),tokens);
  assert.deepEqual(parts("甲(heart)(other)🙂").filter(p=>p.url).map(p=>p.value),["(heart)"]);
  assert.equal(parts("甲(heart)(other)🙂").map(p=>p.value).join(""),"甲(heart)(other)🙂");
  assert.equal(new Set(stamps.map(s=>s.id)).size,40);
  assert.ok(stamps.every(s=>s.url.endsWith("/"+s.id+"_s.jpg")));
});
