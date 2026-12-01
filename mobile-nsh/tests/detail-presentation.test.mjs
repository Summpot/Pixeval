import assert from "node:assert/strict";
import test from "node:test";
import { detailPresentation } from "../detail-presentation.ts";

const author = {title:"Artist", target:{kind:"user", id:"9007199254740993"}};
const work = {kind:"artwork", id:"31"};
const old = {title:"Work", summary:"3 pages", links:[author], tags:[]};

test("old information and linked authors survive when structured fields are absent", () => {
  const result = detailPresentation(work, old);
  assert.equal(result.summary, "3 pages");
  assert.equal(result.authorId, author.target.id);
  assert.deepEqual(result.links, [author]);
  const user = detailPresentation(author.target, {...old, links:[], about:"A < B & C"});
  assert.equal(user.authorId, author.target.id);
  assert.equal(user.description, "A < B & C");
  assert.equal(user.summary, "3 pages");
});

test("structured metadata, decoded captions and explicit author IDs take precedence", () => {
  const item = {...old, authorName:"Aya", authorId:"9007199254740995", totalView:"0"};
  const result = detailPresentation(work, item);
  assert.equal(result.authorId, item.authorId);
  assert.deepEqual(result.links, []);
  assert.equal(result.summary, undefined);
  assert.equal(detailPresentation(author.target, {...old, stats:[{label:"Manga",value:"0"}]}).summary, undefined);
  const user = {...old, followed:false, about:"<script>hidden()</script>"};
  assert.equal(detailPresentation(author.target, user).description, undefined);
  assert.equal(detailPresentation(author.target, {...user, caption:"Sea"}).description, "Sea");
  for (const kind of ["novel-series", "manga-series"]) {
    assert.equal(detailPresentation({kind,id:"7"}, item).avatarName, "Aya");
    assert.equal(detailPresentation({kind,id:"7"}, old).avatarName, "Work");
  }
});
