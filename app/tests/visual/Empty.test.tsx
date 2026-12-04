// Native visual harness: empty state at both appearances.
//
// Run through `app/tests/visual/native/run.ps1`, which starts `nsh test
// --target windows` in `app/` so screenshot paths resolve under
// `tests/visual/native/`.
import { expect, open, test } from "nsh/test";

test("native visual: empty", async () => {
  const app = await open("../..");
  // Headless hosts draw nothing: the default `nsh test` pass skips these
  // screenshots; `native/run.ps1` runs them with `--target windows`.
  try {
    await app.screenshot();
  } catch {
    return;
  }
  await app.setViewport(1440, 900);
  await app.wait(15000);
  expect(app.texts()).toContain("拖入字幕，检查字体");
  expect(app.texts()).toContain("选择字幕文件");
  expect(app.texts()).toContain("拖入 .ass / .ssa 开始检查。");
  await app.screenshot("tests\\visual\\native\\empty@1440x900@light.png");
  await app.press("id:theme-toggle");
  await app.wait(300);
  await app.screenshot("tests\\visual\\native\\empty@1440x900@dark.png");
  await app.press("id:theme-toggle");
  await app.wait(300);
  await app.press("text:没有字幕？打开示例");
  await app.wait(1000);
  expect(app.texts()).toContain("示例 - MV - 03.ass");
  await app.screenshot("tests\\visual\\native\\demo@1440x900@light.png");
});
