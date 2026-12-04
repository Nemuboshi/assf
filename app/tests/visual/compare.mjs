#!/usr/bin/env node
// Compares two capture sets (PNG + state JSON) and writes a JSON and HTML
// report. Intended for native-app goldens: `app/tests/visual/golden/native`
// against a fresh run. Design-contract screenshots are preview references;
// comparing them pixel-for-pixel with native output is not meaningful (fonts,
// window chrome and real font lookup data differ), so the contract check
// compares tokens and box geometry instead.
//
// Usage:
//   node compare.mjs --golden <dir> --actual <dir> [--out <dir>]
//                    [--threshold 0.1] [--max-ratio 0.0005] [--max-pixels 40]

import pixelmatch from "pixelmatch";
import { PNG } from "pngjs";
import { createHash } from "node:crypto";
import { mkdir, readFile, readdir, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const argv = process.argv.slice(2);
const flag = (name, fallback) => {
  const index = argv.indexOf(`--${name}`);
  return index >= 0 && index + 1 < argv.length ? argv[index + 1] : fallback;
};
const goldenDir = path.resolve(flag("golden", path.join(here, "golden", "native")));
const actualDir = path.resolve(flag("actual", path.join(here, ".run", "native")));
const outDir = path.resolve(flag("out", path.join(here, ".run", "reports")));
const threshold = Number(flag("threshold", "0.1"));
const maxRatio = Number(flag("max-ratio", "0.0005"));
const maxPixels = Number(flag("max-pixels", "40"));

async function pngs(root) {
  const entries = await readdir(root, { withFileTypes: true });
  const found = [];
  for (const entry of entries) {
    const full = path.join(root, entry.name);
    if (entry.isDirectory()) {
      for (const nested of await pngs(full)) found.push(path.join(entry.name, nested));
    } else if (entry.name.endsWith(".png")) {
      found.push(entry.name);
    }
  }
  return found.sort();
}

const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");

const goldenFiles = await pngs(goldenDir);
const actualFiles = await pngs(actualDir);
const actualSet = new Set(actualFiles);
const allFiles = Array.from(new Set([...goldenFiles, ...actualFiles])).sort();

const results = [];
let failed = false;
await mkdir(outDir, { recursive: true });

for (const file of allFiles) {
  const goldenPath = path.join(goldenDir, file);
  const actualPath = path.join(actualDir, file);
  if (!actualSet.has(file)) {
    results.push({ file, status: "missing-actual" });
    failed = true;
    continue;
  }
  if (!goldenFiles.includes(file)) {
    results.push({ file, status: "new-actual" });
    failed = true;
    continue;
  }
  const [goldenBytes, actualBytes] = await Promise.all([
    readFile(goldenPath),
    readFile(actualPath),
  ]);
  if (sha(goldenBytes) === sha(actualBytes)) {
    results.push({ file, status: "identical", diffPixels: 0, ratio: 0 });
    continue;
  }
  const golden = PNG.sync.read(goldenBytes);
  const actual = PNG.sync.read(actualBytes);
  if (golden.width !== actual.width || golden.height !== actual.height) {
    results.push({
      file,
      status: "size-mismatch",
      golden: { width: golden.width, height: golden.height },
      actual: { width: actual.width, height: actual.height },
    });
    failed = true;
    continue;
  }
  const diff = new PNG({ width: golden.width, height: golden.height });
  const diffPixels = pixelmatch(
    golden.data,
    actual.data,
    diff.data,
    golden.width,
    golden.height,
    { threshold, includeAA: false, alpha: 1, diffColor: [220, 38, 38] },
  );
  const total = golden.width * golden.height;
  const ratio = diffPixels / total;
  const diffRel = path.join("diff", file);
  await mkdir(path.dirname(path.join(outDir, diffRel)), { recursive: true });
  await writeFile(path.join(outDir, diffRel), PNG.sync.write(diff));
  const pass = diffPixels <= maxPixels && ratio <= maxRatio;
  if (!pass) failed = true;
  results.push({
    file,
    status: pass ? "within-threshold" : "differs",
    diffPixels,
    totalPixels: total,
    ratio,
    diff: diffRel,
    threshold,
  });
}

const summary = {
  golden: path.relative(here, goldenDir),
  actual: path.relative(here, actualDir),
  threshold,
  maxRatio,
  maxPixels,
  compared: results.length,
  identical: results.filter((result) => result.status === "identical").length,
  withinThreshold: results.filter((result) => result.status === "within-threshold").length,
  differs: results.filter((result) => result.status === "differs").length,
  failed: results.filter((result) =>
    ["differs", "missing-actual", "new-actual", "size-mismatch"].includes(result.status),
  ).length,
  results,
};
await writeFile(path.join(outDir, "diff.json"), `${JSON.stringify(summary, null, 2)}\n`);

const rows = results
  .map((result) => {
    const state = result.status;
    const pixelText =
      result.diffPixels === undefined
        ? "—"
        : `${result.diffPixels} (${(result.ratio * 100).toFixed(3)}%)`;
    const link =
      result.diff === undefined
        ? ""
        : `<a href="${result.diff.replaceAll("\\", "/")}">diff</a>`;
    return `<tr class="${state === "identical" || state === "within-threshold" ? "pass" : "fail"}"><td>${result.file}</td><td>${state}</td><td>${pixelText}</td><td>${link}</td></tr>`;
  })
  .join("\n");

const html = `<!doctype html>
<meta charset="utf-8">
<title>ASSF visual diff</title>
<style>
  body { font: 14px/1.5 system-ui, sans-serif; margin: 24px; color: #101940; }
  table { border-collapse: collapse; width: 100%; }
  th, td { border-bottom: 1px solid #dbe0ed; padding: 6px 10px; text-align: left; }
  tr.pass td { color: #115739; } tr.fail td { color: #96272f; font-weight: 600; }
  code { font-family: ui-monospace, Consolas, monospace; }
</style>
<h1>ASSF visual diff</h1>
<p>${summary.identical} identical · ${summary.withinThreshold} within threshold · ${summary.differs} differ · ${summary.failed} failed
(threshold ${threshold}, max ratio ${(maxRatio * 100).toFixed(4)}%, max pixels ${maxPixels})</p>
<p><a href="diff.json">diff.json</a></p>
<table><thead><tr><th>State</th><th>Status</th><th>Diff pixels</th><th></th></tr></thead>
<tbody>${rows}</tbody></table>
`;
await writeFile(path.join(outDir, "diff.html"), html);

console.log(
  `${summary.compared} compared, ${summary.identical} identical, ${summary.withinThreshold} within threshold, ${summary.failed} failed`,
);
console.log(`report: ${path.join(outDir, "diff.html")}`);
if (failed) process.exitCode = 1;
