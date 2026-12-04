// The Rust root tested from TypeScript: `nsh test` runs this file in a
// headless runner it builds with the crate, and `open(".")` starts the root
// (`nsh.json` "root").
import { expect, open, test } from "nsh/test";

test("starts empty with the tactile title bar and theme action", async () => {
  const app = await open(".");
  await app.setViewport(1440, 900);
  await app.wait(500);
  expect(app.texts()).toContain("ASSF");
  expect(app.texts()).toContain("拖入字幕，检查字体");
  expect(app.texts()).toContain("选择字幕文件");
  expect(app.texts()).toContain("查找设置");
  expect(app.texts()).toContain("重新建立字体索引");
  await app.press("切换浅色/深色");
  expect(app.texts()).toContain("已切换为深色模式");
});
