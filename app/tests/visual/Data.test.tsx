// Native visual harness: the aggregate, single-file, inspector and menu
// states with the preview-equivalent fixtures loaded through
// `ASSF_VISUAL_FIXTURES` (see `run.ps1`).
import { expect, open, test } from "nsh/test";

const shot = (name: string) => `tests\\visual\\native\\${name}.png`;

test("native visual: data", async () => {
  const app = await open("../..");
  // Headless hosts draw nothing: the default `nsh test` pass skips these
  // screenshots; `native/run.ps1` runs them with `--target windows`.
  try {
    await app.screenshot();
  } catch {
    return;
  }
  await app.setViewport(1440, 900);
  await app.wait(20000);
  expect(app.texts()).toContain("全部文件中的字体");
  await app.screenshot(shot("aggregate@1440x900@light"));

  await app.press("id:doc-0");
  await app.screenshot(shot("single@1440x900@light"));

  await app.press("id:字符覆盖");
  await app.screenshot(shot("single-glyph@1440x900@light"));

  await app.press("id:查找对比");
  await app.screenshot(shot("single-engines@1440x900@light"));

  await app.press("id:字体信息");
  await app.press("id:backend-picker");
  await app.screenshot(shot("backend-menu@1440x900@light"));

  await app.keyboard.press("escape");
  await app.type("id:search", "zzzz-no-such-font");
  await app.screenshot(shot("search-empty@1440x900@light"));
  await app.clear("id:search");

  await app.press("text:全部文件");
  await app.press("id:打包字体");
  await app.screenshot(shot("pack-setup@1440x900@light"));
  await app.press("text:取消");
  await app.press("id:theme-toggle");
  await app.wait(300);
  await app.screenshot(shot("aggregate@1440x900@dark"));
});
