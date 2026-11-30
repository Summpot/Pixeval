import test from "node:test";
import assert from "node:assert/strict";
import {pageNumbers} from "../page-ranges.ts";

test("download single pages, ranges, and overlapping selections only once", () => {
  assert.deepEqual(pageNumbers("6",6),[6]);
  assert.deepEqual(pageNumbers("4，1、3-5, 2 – 3",6),[1,2,3,4,5]);
  for (const input of ["", "0", "-1", "2.1", "1-", "2-1", "1-7", "99", "1,,2"])
    assert.throws(() => pageNumbers(input,6));
});
