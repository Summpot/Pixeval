import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import test from "node:test";

const app = new URL("../", import.meta.url);
const read = path => readFileSync(new URL(path, app), "utf8");

function luminance(hex) {
  assert.match(hex, /^#[0-9a-f]{6}$/i, "Expected an opaque sRGB color");
  const [r, g, b] = hex.slice(1).match(/../g).map(component => {
    const n = Number.parseInt(component, 16) / 255;
    return n <= 0.04045 ? n / 12.92 : ((n + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrast(a, b) {
  const x = luminance(a);
  const y = luminance(b);
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
}

for (const mode of ["light", "dark"]) {
  test(`${mode} theme separates surfaces and provides AA text and control contrast`, () => {
    const vars = JSON.parse(read("nsh.json")).theme.cssVars;
    const palette = vars[mode];
    assert.ok(Number.parseFloat(vars.theme.radius) > 0, "Expected a positive corner radius");
    function check(ink, surface, minimum) {
      const ratio = contrast(palette[ink], palette[surface]);
      assert.ok(ratio >= minimum,
        `${mode} ${ink} on ${surface}: ${ratio.toFixed(3)}:1, requires ${minimum}:1`);
    }
    for (const surface of ["card", "secondary", "muted", "accent", "primary", "destructive", "success", "warning"]) {
      check(surface + "-foreground", surface, 4.5);
    }
    check("foreground", "background", 4.5);
    check("foreground", "field", 4.5);
    check("muted-foreground", "card", 4.5);
    check("muted-foreground", "field", 4.5);
    check("destructive", "background", 4.5);
    check("destructive", "card", 4.5);
    check("input", "field", 3);
    check("primary", "muted", 3); // Progress indicator against its track.
    check("primary", "accent", 3); // Selected chip border against its fill.
    for (const control of ["input", "border", "primary", "destructive"]) {
      for (const surface of ["card", "background"]) check(control, surface, 3);
    }
    for (const surface of ["background", "field", "muted"]) {
      assert.notEqual(palette.card.toLowerCase(), palette[surface].toLowerCase(), `card and ${surface}`);
    }
  });
}

test("each icon name maps to its own bundled monochrome 24 × 24 SVG", () => {
  const source = read("ui/icon.tsx");
  const assetDir = new URL("assets/icons/", app);
  const assets = readdirSync(assetDir).filter(name => name.endsWith(".svg")).sort();
  assert.ok(assets.length >= 35, `Only ${assets.length} icons`);
  const imports = new Map([...source.matchAll(
    /import\s+(\w+)\s+from\s*["']\.\.\/assets\/icons\/([\w-]+\.svg)["']/g
  )].map(([, local, file]) => [local, file]));
  const map = source.match(/\bconst\s+icons\s*=\s*\{([^}]*)\}/s);
  assert.ok(map, "Missing the static icon map");
  const mapped = [];
  for (const property of map[1].split(",").map(prop => prop.trim()).filter(Boolean)) {
    const match = /^["']?([\w-]+)["']?(?:\s*:\s*(\w+))?$/.exec(property);
    assert.ok(match, `Invalid icon map property: ${property}`);
    const [, name, imported = name] = match;
    const file = imports.get(imported);
    assert.equal(file, name + ".svg", `Incorrect icon mapping for ${name}`);
    mapped.push(file);
  }
  assert.deepEqual(mapped.sort(), assets, "Every SVG should be mapped exactly once");
  for (const name of assets) {
    const svg = readFileSync(new URL(name, assetDir), "utf8");
    assert.match(svg, /<svg\b[^>]*\bviewBox=["']0 0 24 24["']/, name);
    assert.match(svg, /<(?:path|circle|line|polyline|polygon|rect|ellipse)\b/, name);
    const paint = [...svg.matchAll(/\b(?:fill|stroke)=["']([^"']+)["']/g)]
      .map(match => match[1].toLowerCase()).filter(color => color !== "none");
    assert.equal(new Set(paint).size, 1, `${name} needs one tintable stroke color`);
    assert.match(svg, /\bstroke=["'](?!none["'])[^"']+["']/, name);
  }
});

// Maximum outstanding JSX uses per legacy screen at the start of the redesign.
// The strict run is available throughout migration. Remove this list for Phase 6.
const legacy = {
  "about.tsx": 11, "account-profile.tsx": 5, "accounts.tsx": 6, "App.tsx": 40,
  "artwork-gallery.tsx": 5, "blocked-users.tsx": 5, "bookshelf.tsx": 2, "bulk-works.tsx": 8,
  "cache-settings.tsx": 5, "collections.tsx": 2, "comment-composer.tsx": 9, "comments.tsx": 8,
  "discovery.tsx": 12, "download-pages.tsx": 5, "download-queue.tsx": 9, "download-settings.tsx": 4,
  "editor-actions.tsx": 2, "export-folder.tsx": 4, "gallery.tsx": 1, "help.tsx": 1,
  "home-cards.tsx": 11, "image-search.tsx": 10, "navigation.tsx": 8, "network-routes.tsx": 4,
  "novel-appearance.tsx": 9, "novel-contents.tsx": 5, "novel-neighbours.tsx": 3, "page-picker.tsx": 3,
  "pixiv-links.tsx": 16, "proxy-settings.tsx": 3, "reader-playback.tsx": 5, "reader-sheet.tsx": 1,
  "reader.tsx": 7, "relations.tsx": 5, "request-settings.tsx": 6, "search-filters.tsx": 4,
  "search.tsx": 7, "settings-transfer.tsx": 4, "share-file.tsx": 5, "spotlight.tsx": 1,
  "subscriptions.tsx": 16, "work-activity.tsx": 3, "work-filter.tsx": 4,
};

function* businessPages(directory = "") {
  const excluded = new Set([".nsh", "android", "assets", "ios", "locales", "native", "node_modules",
    "target", "tests", "tools", "ui"]);
  for (const entry of readdirSync(new URL(directory, app), { withFileTypes: true })) {
    const path = directory + entry.name;
    if (entry.isDirectory() && !(directory === "" && excluded.has(entry.name))) {
      yield* businessPages(path + "/");
    } else if (entry.isFile() && path.endsWith(".tsx")) yield path;
  }
}

function primitiveUses(source) {
  const bindings = new Set();
  for (const [, items] of source.matchAll(/import\s*\{([^{}]*)\}\s*from\s*["']nsh\/base["']/g)) {
    for (const item of items.split(",")) {
      const match = /^(Button|Input)(?:\s+as\s+(\w+))?$/.exec(item.trim());
      if (match) bindings.add(match[2] ?? match[1]);
    }
  }
  for (const [, ns] of source.matchAll(/import\s*\*\s*as\s+(\w+)\s*from\s*["']nsh\/base["']/g)) {
    bindings.add(ns + ".Button");
    bindings.add(ns + ".Input");
  }
  return [...source.matchAll(/<([\w.]+)(?=[\s/>])/g)].filter(([, name]) => bindings.has(name)).length;
}

test("business screens use shared buttons and fields for new UI", t => {
  const outstanding = [];
  const violations = [];
  for (const file of businessPages()) {
    const count = primitiveUses(read(file));
    if (count) outstanding.push(count);
    const allowed = process.env.PIXEVAL_STRICT_UI === "1" ? 0 : legacy[file] ?? 0;
    if (count > allowed) violations.push(`${file}: found ${count}, allowed ${allowed}`);
  }
  t.diagnostic(`${outstanding.reduce((n, count) => n + count, 0)} legacy JSX uses in ${outstanding.length} screens`);
  assert.deepEqual(violations, []);
});
