#!/usr/bin/env node
// Captures the design contract from design/preview.html with Playwright.
//
// Output (app/tests/visual/contract):
//   manifest.json                 what was captured, from which bytes
//   tokens.json                   theme.ts exports + preview CSS vars + geometry
//   states/<state>@<vp>@<theme>.png   full-viewport reference screenshot
//   states/<state>@<vp>@<theme>.json  bounding rects + computed styles + text
//
// Usage:
//   node capture.mjs [--only a,b] [--theme light|dark] [--viewport 1440x900]
//                    [--browser <chrome.exe>] [--out <dir>] [--quiet]

import { chromium } from "playwright";
import { createHash } from "node:crypto";
import { readFile, mkdir, readdir, writeFile, rm } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const repo = path.resolve(here, "../../..");
const previewPath = path.join(repo, "design/preview.html");
const themeTsPath = path.join(repo, "src", "ui", "theme.ts");
const config = JSON.parse(await readFile(path.join(here, "states.json"), "utf8"));

const argv = process.argv.slice(2);
const flag = (name, fallback = undefined) => {
  const index = argv.indexOf(`--${name}`);
  return index >= 0 && index + 1 < argv.length ? argv[index + 1] : fallback;
};
const has = (name) => argv.includes(`--${name}`);
const only = new Set((flag("only", "") || "").split(",").filter(Boolean));
const onlyTheme = flag("theme", "");
const onlyViewport = flag("viewport", "");
const browserPath = flag("browser", process.env.ASSF_VISUAL_BROWSER || "");
const outDir = path.resolve(flag("out", path.join(here, "contract")));
const quiet = has("quiet");
const tokensOnly = has("tokens-only");

const log = (...parts) => {
  if (!quiet) console.log(...parts);
};

const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");

async function listFiles(root, relative = "") {
  const entries = await readdir(path.join(root, relative), { withFileTypes: true });
  const files = [];
  for (const entry of entries) {
    const next = path.posix.join(relative, entry.name);
    if (entry.isDirectory()) files.push(...(await listFiles(root, next)));
    else files.push(next);
  }
  return files.sort();
}

function parseParams(text) {
  return Object.fromEntries(new URLSearchParams(text || "").entries());
}

async function prepare(page, state, theme) {
  const url = pathToFileURL(previewPath);
  const params = new URLSearchParams({ nomotion: "1", theme, ...parseParams(state.params) });
  url.search = params.toString();
  await page.goto(url.href, { waitUntil: "load" });
  await page.waitForSelector("#window");
  await page.evaluate(async () => {
    await document.fonts.ready;
    await new Promise((resolve) =>
      requestAnimationFrame(() => requestAnimationFrame(resolve)),
    );
  });
  for (const action of state.actions || []) {
    if (action.type === "click") {
      await page.locator(action.selector).first().click();
    } else if (action.type === "fill") {
      await page.locator(action.selector).first().fill(action.value);
    } else if (action.type === "hover") {
      await page.locator(action.selector).first().hover();
    } else if (action.type === "press") {
      await page.keyboard.press(action.key);
    } else if (action.type === "waitFor") {
      await page
        .locator(action.selector)
        .first()
        .waitFor({ state: action.state ?? "visible", timeout: action.timeout ?? 5000 });
    } else if (action.type === "wait") {
      await page.waitForTimeout(action.ms);
    } else if (action.type === "setInputFiles") {
      await page
        .locator(action.selector)
        .first()
        .setInputFiles(action.files.map((file) => path.join(here, file)));
    } else {
      throw new Error(`unknown action ${JSON.stringify(action)}`);
    }
  }
  await page.waitForTimeout(60);
  await page.evaluate(
    () => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))),
  );
}

async function measure(page) {
  return page.evaluate(
    ({ selectors, props, cssVars }) => {
      const win = document.querySelector("#window")?.getBoundingClientRect();
      if (!win) throw new Error("#window missing");
      const root = getComputedStyle(document.documentElement);
      const tokens = {};
      for (const name of cssVars) tokens[name] = root.getPropertyValue(name).trim();
      const elements = {};
      for (const [name, def] of Object.entries(selectors)) {
        const matches = Array.from(document.querySelectorAll(def.selector));
        const element = matches[def.index ?? 0];
        if (!element) {
          elements[name] = null;
          continue;
        }
        const rect = element.getBoundingClientRect();
        const computed = getComputedStyle(element);
        const style = {};
        for (const prop of props) style[prop] = computed.getPropertyValue(prop);
        elements[name] = {
          selector: def.selector,
          index: def.index ?? 0,
          rect: {
            x: Number((rect.x - win.x).toFixed(2)),
            y: Number((rect.y - win.y).toFixed(2)),
            width: Number(rect.width.toFixed(2)),
            height: Number(rect.height.toFixed(2)),
          },
          style,
          text: (element.textContent || "").replace(/\s+/g, " ").trim().slice(0, 200),
        };
      }
      return {
        window: {
          x: Number(win.x.toFixed(2)),
          y: Number(win.y.toFixed(2)),
          width: Number(win.width.toFixed(2)),
          height: Number(win.height.toFixed(2)),
        },
        viewport: { width: innerWidth, height: innerHeight, devicePixelRatio },
        document: {
          title: document.title,
          scrollWidth: document.documentElement.scrollWidth,
          scrollHeight: document.documentElement.scrollHeight,
        },
        tokens,
        elements,
      };
    },
    { selectors: config.selectors, props: config.styleProps, cssVars: config.cssVars },
  );
}

async function openPage(browser, viewport, theme) {
  const context = await browser.newContext({
    viewport: { width: viewport.width, height: viewport.height },
    deviceScaleFactor: config.deviceScaleFactor,
    colorScheme: theme,
    locale: config.locale,
    timezoneId: config.timezone,
    reducedMotion: "reduce",
    forcedColors: "none",
  });
  const page = await context.newPage();
  return { context, page };
}

async function captureState(browser, state, viewport, theme) {
  const { context, page } = await openPage(browser, viewport, theme);
  try {
    await prepare(page, state, theme);
    const measured = await measure(page);
    const slug = `${state.id}@${viewport.id}@${theme}`;
    const pngPath = path.join(outDir, "states", `${slug}.png`);
    const jsonPath = path.join(outDir, "states", `${slug}.json`);
    await page.screenshot({ path: pngPath, animations: "disabled", caret: "hide" });
    await writeFile(
      jsonPath,
      `${JSON.stringify(
        {
          state: state.id,
          covers: state.covers ?? null,
          params: state.params ?? "",
          actions: state.actions ?? [],
          theme,
          viewport: viewport.id,
          ...measured,
        },
        null,
        2,
      )}\n`,
    );
    log(`  ${slug}`);
    return slug;
  } finally {
    await context.close();
  }
}

async function collectTokens(browser) {
  const themeTs = await import(pathToFileURL(themeTsPath).href);
  const cssVars = {};
  const geometryByViewport = {};
  for (const theme of config.themes) {
    for (const viewport of config.viewports) {
      const { context, page } = await openPage(browser, viewport, theme);
      try {
        await prepare(page, { params: "" }, theme);
        const measured = await measure(page);
        if (theme === "light" && viewport.id === "1440x900") {
          cssVars.light = measured.tokens;
        }
        if (theme === "dark" && viewport.id === "1440x900") {
          cssVars.dark = measured.tokens;
        }
        if (theme === "light") {
          const e = measured.elements;
          const rect = (name) => (e[name] ? e[name].rect : null);
          const style = (name) => (e[name] ? e[name].style : null);
          const aggregateColumns = style("thead")?.["grid-template-columns"] ?? null;
          await prepare(page, { params: "doc=2" }, theme);
          const single = await measure(page);
          const singleColumns = single.elements.thead?.style["grid-template-columns"] ?? null;
          geometryByViewport[viewport.id] = {
            window: measured.window,
            titlebarHeight: rect("titlebar")?.height ?? null,
            toolbarHeight: rect("toolbar")?.height ?? null,
            summaryHeight: rect("summary")?.height ?? null,
            tableHeaderHeight: rect("thead")?.height ?? null,
            rowHeight: rect("row")?.height ?? null,
            rowMinHeight: style("row")?.["min-height"] ?? null,
            statusbarHeight: rect("statusbar")?.height ?? null,
            sidebarWidth: rect("sidebar")?.width ?? null,
            inspectorWidth: rect("inspector")?.width ?? null,
            workspacePadding: style("workspace")
              ? {
                  top: style("workspace")["padding-top"],
                  right: style("workspace")["padding-right"],
                  bottom: style("workspace")["padding-bottom"],
                  left: style("workspace")["padding-left"],
                  columnGap: style("workspace")["column-gap"],
                }
              : null,
            searchWidth: rect("search")?.width ?? null,
            searchHeight: rect("search")?.height ?? null,
            aggregateColumns,
            singleColumns,
            rowBorderBottom: style("row")?.["border-bottom-width"] ?? null,
            tableHeaderBorderBottom: style("thead")?.["border-bottom-width"] ?? null,
            panelBorderWidth: style("sidebar")?.["border-left-width"] ?? null,
            panelBorderColor: style("sidebar")?.["border-left-color"] ?? null,
            panelRadius: style("sidebar")?.["border-top-left-radius"] ?? null,
            panelShadow: style("sidebar")?.["box-shadow"] ?? null,
            titleFontSize: style("thName")?.["font-size"] ?? null,
            titleFontWeight: style("thName")?.["font-weight"] ?? null,
            bodyFontSize: style("reqMeta")?.["font-size"] ?? null,
            bodyLineHeight: style("reqMeta")?.["line-height"] ?? null,
            monoFontFamily: style("fileDir")?.["font-family"] ?? null,
            uiFontFamily: style("window")?.["font-family"] ?? null,
            summaryBackground: style("summary")?.["background-color"] ?? null,
            summaryBorderBottom: style("summary")?.["border-bottom-width"] ?? null,
            selectedRowBackground: style("rowSelected")?.["background-color"] ?? null,
            statusbarBackground: style("statusbar")?.["background-color"] ?? null,
            statusbarTextColor: style("statusbar")?.["color"] ?? null,
            previewSurfaceHeight: rect("previewSurface")?.height ?? null,
            tabsHeight: rect("tab")?.height ?? null,
            buttonGradient: style("addButton")?.["background-image"] ?? null,
            buttonShadow: style("addButton")?.["box-shadow"] ?? null,
            buttonRadius: style("addButton")?.["border-top-left-radius"] ?? null,
            primaryGradient: style("packButton")?.["background-image"] ?? null,
            primaryShadow: style("packButton")?.["box-shadow"] ?? null,
          };
        }
      } finally {
        await context.close();
      }
    }
  }

  const previewHtml = await readFile(previewPath, "utf8");
  const breakpoints = Array.from(
    new Set(
      Array.from(previewHtml.matchAll(/@media\s*\(max-(width|height):\s*(\d+)px\)/g)).map(
        (match) => `(max-${match[1]}: ${match[2]}px)`,
      ),
    ),
  ).sort();

  return {
    source: {
      preview: "design/preview.html",
      themeTs: "src/ui/theme.ts",
      previewSha256: sha256(await readFile(previewPath)),
      themeTsSha256: sha256(await readFile(themeTsPath)),
    },
    themeTs: {
      palette: themeTs.palette,
      radius: themeTs.radius,
      border: themeTs.border,
      surface: themeTs.surface,
      typography: themeTs.typography,
      focusRing: themeTs.focusRing,
      disabledStyle: themeTs.disabledStyle,
      field: themeTs.field,
      button: themeTs.button,
      toggle: themeTs.toggle,
    },
    cssVars,
    breakpoints,
    geometryByViewport,
  };
}

const browser = await chromium.launch({
  executablePath: browserPath || undefined,
  headless: true,
});
let failed = false;
try {
  log(`preview: ${previewPath}`);
  log(`output:  ${outDir}`);
  log(`browser: ${await browser.version()}`);
  await mkdir(outDir, { recursive: true });
  if (!tokensOnly) {
    await rm(path.join(outDir, "states"), { recursive: true, force: true });
    await mkdir(path.join(outDir, "states"), { recursive: true });
  }

  const viewports = config.viewports.filter(
    (viewport) => !onlyViewport || viewport.id === onlyViewport,
  );
  const themes = config.themes.filter((theme) => !onlyTheme || theme === onlyTheme);
  const states = config.states.filter((state) => !only.size || only.has(state.id));
  const captured = [];
  for (const state of tokensOnly ? [] : states) {
    const matrix = state.matrix || ["1440x900"];
    for (const viewport of viewports) {
      if (!matrix.includes(viewport.id)) continue;
      for (const theme of themes) {
        try {
          captured.push(await captureState(browser, state, viewport, theme));
        } catch (error) {
          failed = true;
          console.error(`FAILED ${state.id}@${viewport.id}@${theme}: ${error.message}`);
        }
      }
    }
  }

  log("collecting tokens…");
  const tokens = await collectTokens(browser);
  await writeFile(path.join(outDir, "tokens.json"), `${JSON.stringify(tokens, null, 2)}\n`);

  const files = await listFiles(outDir);
  if (!tokensOnly) {
    const manifest = {
    schema: 1,
    generator: "app/tests/visual/capture.mjs",
    preview: "design/preview.html",
    previewSha256: sha256(await readFile(previewPath)),
    themeTs: "src/ui/theme.ts",
    themeTsSha256: sha256(await readFile(themeTsPath)),
    statesConfig: "app/tests/visual/states.json",
    statesConfigSha256: sha256(await readFile(path.join(here, "states.json"))),
    playwright: JSON.parse(await readFile(path.join(here, "node_modules/playwright/package.json"), "utf8")).version,
    browser: await browser.version(),
    deviceScaleFactor: config.deviceScaleFactor,
    locale: config.locale,
    timezone: config.timezone,
    nomotion: true,
    themes,
    viewports: viewports.map((viewport) => viewport.id),
    captured,
    files: await Promise.all(
      files
        .filter((file) => file !== "manifest.json")
        .map(async (file) => {
          const bytes = await readFile(path.join(outDir, file));
          return { path: file, bytes: bytes.length, sha256: sha256(bytes) };
        }),
    ),
  };
  await writeFile(path.join(outDir, "manifest.json"), `${JSON.stringify(manifest, null, 2)}\n`);
    log(`done: ${captured.length} captures, ${manifest.files.length} files`);
  } else {
    log("done: tokens.json only");
  }
} finally {
  await browser.close();
}
if (failed) process.exitCode = 1;
