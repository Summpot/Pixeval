import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import test from "node:test";

test("each mobile translation keeps the Chinese resource's parameters in all four languages", () => {
  const folder = new URL("../locales/", import.meta.url);
  const seen = new Set();
  const parameters = text => [...text.matchAll(/%\{(\w+)\}/g)].map(match => match[1]).sort();
  for (const name of readdirSync(folder).filter(name => name.endsWith(".json"))) {
    const catalog = JSON.parse(readFileSync(new URL(name, folder), "utf8"));
    assert.equal(catalog._version, 2, `${name} must declare NSH's multilingual catalog format`);
    for (const [key, entry] of Object.entries(catalog)) {
      if (key.startsWith("_")) continue;
      assert.ok(!seen.has(key), `Duplicate translation key ${key} in ${name}`);
      seen.add(key);
      for (const language of ["zh", "en", "fr", "ru"]) {
        assert.ok(typeof entry[language] === "string" && entry[language].trim(), `${key} in ${language}`);
        assert.deepEqual(parameters(entry[language]), parameters(entry.zh), `${key} in ${language}`);
      }
    }
  }
  assert.ok(seen.size);
});
