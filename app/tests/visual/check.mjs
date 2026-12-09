#!/usr/bin/env node
// Usage: node check.mjs [--quiet]

import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const repo = path.resolve(here, "../../..");
const outDir = path.join(here, "contract");
const quiet = process.argv.includes("--quiet");

const config = JSON.parse(await readFile(path.join(here, "states.json"), "utf8"));
const manifest = JSON.parse(await readFile(path.join(outDir, "manifest.json"), "utf8"));
const tokens = JSON.parse(await readFile(path.join(outDir, "tokens.json"), "utf8"));

const failures = [];
const checks = [];
const check = (name, condition, detail = "") => {
  checks.push({ name, ok: Boolean(condition), detail });
  if (!condition) failures.push({ name, detail });
};
const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");
const readJson = async (file) => JSON.parse(await readFile(file, "utf8"));

const previewBytes = await readFile(path.join(repo, "design/preview.html"));
const themeBytes = await readFile(path.join(repo, "src/ui/theme.ts"));
const previewHash = sha256(previewBytes);
const themeHash = sha256(themeBytes);

check("preview hash matches manifest", manifest.previewSha256 === previewHash, manifest.previewSha256);
check("preview hash matches tokens", tokens.source.previewSha256 === previewHash, tokens.source.previewSha256);
check("theme.ts hash matches manifest", manifest.themeTsSha256 === themeHash, manifest.themeTsSha256);
check("theme.ts hash matches tokens", tokens.source.themeTsSha256 === themeHash, tokens.source.themeTsSha256);

const expected = [];
for (const state of config.states) {
  const matrix = state.matrix || ["1440x900"];
  for (const viewport of config.viewports) {
    if (!matrix.includes(viewport.id)) continue;
    for (const theme of config.themes) expected.push(`${state.id}@${viewport.id}@${theme}`);
  }
}
check(
  "every declared state is captured",
  expected.every((file) => manifest.captured.includes(file)),
  `${manifest.captured.length}/${expected.length}`,
);

for (const slug of expected) {
  const stateFile = path.join(outDir, "states", `${slug}.json`);
  const sample = await readJson(stateFile);
  const wanted = tokens.cssVars[sample.theme];
  const mismatch = Object.keys(wanted).filter((key) => sample.tokens[key] !== wanted[key]);
  check(`${slug}: tokens match tokens.json`, mismatch.length === 0, mismatch.join(", "));
}

for (const slug of expected.filter((name) => name.startsWith("search-empty@"))) {
  const sample = await readJson(path.join(outDir, "states", `${slug}.json`));
  check(`${slug}: empty result has no table header`, sample.elements.thead === null);
  check(`${slug}: empty result has no data rows`, sample.elements.row === null);
  check(
    `${slug}: empty result does not scroll sideways`,
    sample.elements.tableWrap?.style?.["overflow-x"] === "hidden",
  );
  check(
    `${slug}: empty result explains how to clear search`,
    sample.elements.tableWrap?.text?.includes("清除搜索"),
  );
}

const light = tokens.cssVars.light;
const dark = tokens.cssVars.dark;
const palette = tokens.themeTs.palette;
const paletteMirror = [
  ["--ink", palette.ink],
  ["--bg", palette.paper],
  ["--sidebar", palette.paper],
  ["--panel", palette.white],
  ["--inset", palette.paperDeep],
  ["--text", palette.ink],
  ["--text-3", palette.muted],
  ["--accent", palette.blueFace],
  ["--accent-strong", palette.blueBase],
  ["--green", palette.greenFace],
  ["--red", palette.redFace],
];
for (const [variable, value] of paletteMirror) {
  check(
    `theme.ts palette mirrors ${variable} (light)`,
    light[variable]?.toLowerCase() === value.toLowerCase(),
    `${light[variable]} vs ${value}`,
  );
}
check(
  "dark contract has a full token set",
  Object.entries(dark).every(([key, value]) => key === "--preview-size" || value !== ""),
  "",
);
check(
  "light and dark define the same variables",
  Object.keys(light).sort().join() === Object.keys(dark).sort().join(),
  "",
);

const breakpoints = ["(max-height: 840px)", "(max-width: 1100px)", "(max-width: 1360px)", "(max-width: 820px)"];
check(
  "documented breakpoints are still present",
  breakpoints.every((query) => tokens.breakpoints.includes(query)),
  tokens.breakpoints.join(", "),
);

for (const viewport of config.viewports) {
  const geometry = tokens.geometryByViewport[viewport.id];
  check(`${viewport.id}: geometry measured`, Boolean(geometry), "");
  if (!geometry) continue;
  const sample = await readJson(path.join(outDir, "states", `aggregate@${viewport.id}@light.json`));
  const elements = sample.elements;
  const pairs = [
    ["titlebarHeight", "titlebar", "height"],
    ["toolbarHeight", "toolbar", "height"],
    ["summaryHeight", "summary", "height"],
    ["tableHeaderHeight", "thead", "height"],
    ["statusbarHeight", "statusbar", "height"],
    ["sidebarWidth", "sidebar", "width"],
    ["searchWidth", "search", "width"],
  ];
  for (const [token, element, field] of pairs) {
    const measured = elements[element]?.rect?.[field];
    check(
      `${viewport.id}: ${token} equals the captured ${element} ${field}`,
      Math.abs((geometry[token] ?? 0) - (measured ?? 0)) <= 0.51,
      `${geometry[token]} vs ${measured}`,
    );
  }
  const visibleInspector =
    elements.inspector !== null && elements.inspector?.style?.["display"] !== "none";
  check(
    `${viewport.id}: inspector geometry matches visibility`,
    visibleInspector
      ? Math.abs((geometry.inspectorWidth ?? 0) - (elements.inspector?.rect?.width ?? 0)) <= 0.51
      : (geometry.inspectorWidth ?? 0) === 0,
    `${geometry.inspectorWidth}`,
  );
  check(
    `${viewport.id}: row min-height is the design token`,
    geometry.rowMinHeight === "68px" || geometry.rowMinHeight === "64px",
    geometry.rowMinHeight,
  );
}

for (const file of manifest.files) {
  const bytes = await readFile(path.join(outDir, file.path));
  check(`manifest hash: ${file.path}`, sha256(bytes) === file.sha256, "");
}

if (!quiet) {
  for (const entry of checks) {
    if (!entry.ok) console.error(`FAIL ${entry.name}${entry.detail ? `: ${entry.detail}` : ""}`);
  }
}
const failed = failures.length;
console.log(
  `${checks.length} checks, ${checks.length - failed} passed, ${failed} failed`,
);
if (failed > 0) process.exitCode = 1;
