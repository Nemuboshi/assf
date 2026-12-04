# ASSF

ASS 字幕字体检查器（设计 + Rust 应用）：**Rust + [Native Shell (nsh)](https://nsh.dev)** 的跨平台桌面应用。

拖入 `.ass` / `.ssa`，检查每个样式使用的字体是否安装、实际会用到哪个字体文件与路径，并支持批量文件的聚合/单文件查看、查看字体元数据/预览、把字体复制或打包到字幕目录。

## 内容

| 文件 | 说明 |
|---|---|
| [`docs/font-discovery.md`](docs/font-discovery.md) | xy-VSFilter 与 libass 如何查找系统字体的源码分析 |
| [`docs/app-design.md`](docs/app-design.md) | 产品定义、界面与动线、Rust/nsh 架构、实施计划 |
| [`docs/p1-p2-audit.md`](docs/p1-p2-audit.md) | P1–P2 审计、libass/VSFilter 行为对照、关键 spike 数据与 2026-12-01 关闭记录 |
| [`docs/p1-p3-acceptance.md`](docs/p1-p3-acceptance.md) | P1–P3 逐项验收证据表与命令结果 |
| [`docs/oracle.md`](docs/oracle.md) | libass/GDI/fontTools/registry/fc-match 外部真值语料、实验数据与 provider 差异 |
| [`design/preview.html`](design/preview.html) | 可交互 HTML 原型（单文件、离线打开） |
| [`app/`](app/) | Rust + nsh 应用（Phase 1 + Phase 2 + Phase 3） |
| [`AGENTS.md`](AGENTS.md) | 实现约束、严格 lint、deslop 规则 |

## 预览

直接用浏览器打开 `design/preview.html`。支持拖入单个或批量字幕、在“聚合 / 单文件”之间切换、用 tooltip 查看字体用在哪些字幕里、切换查找方式、查看详情/预览、打包对话框和深浅主题；字体查找结果为模拟数据。

可用 URL 参数切换平台/状态，例如：

```
design/preview.html?platform=win
design/preview.html?platform=mac&theme=dark
design/preview.html?dialog=pack&packmode=zip
design/preview.html?tab=engines&backend=dwrite&select=JP%20Sign
```

完整参数见设计文档第 11 节。

## Rust 应用

[`app/`](app/) 是实际的 Rust + nsh 应用，不是原型：`nsh-core` / `nsh-base` / `nsh-platform-*` 固定 0.8.1，Rust 使用最新 stable（当前 1.100.1），Edition 2024。

```powershell
cargo run --manifest-path app/Cargo.toml   # Windows/macOS/Linux 原生窗口
# 或
nsh run app
```

当前实现覆盖 Phase 1 + Phase 2 + Phase 3：平台 provider 通过 `font-kit` 使用 DirectWrite / CoreText / fontconfig，`fontdb` 作为通用回退；libass 兼容的名称/样式打分、逐字回退（≤10 face）、fontdb 全名索引、provider 首次未命中懒重试、GDI/VSFilter（经典 Encoding→charset）后端；字体元数据/可变轴、TTC 字面提示、可调预览、右栏三页签、打包对话框（复制/ZIP、manifest、sha256、冲突策略、`[Fonts]` 提取、结果页与“在文件夹中显示”）已完成。逐条验收证据见 [`docs/p1-p3-acceptance.md`](docs/p1-p3-acceptance.md)，外部真值与实验见 [`docs/oracle.md`](docs/oracle.md)，详见 [app/README.md](app/README.md)。

### 严格检查

```powershell
# 必跑：fmt / check / clippy / test / doc / nsh check / nsh test / deslop-please
pwsh scripts/check.ps1

# 加上 cargo-deny / cargo-audit / cargo-machete
pwsh scripts/check-full.ps1
```

Clippy 使用 `all + pedantic + nursery + cargo` 以及 `unwrap/expect/panic/todo/as/indexing/arithmetic` 等严格限制；唯一例外是 NSH 传递依赖无法统一的 `multiple_crate_versions`，记录在 [docs/lint-exceptions.md](docs/lint-exceptions.md)。

架构检查使用 [deslop-please](https://github.com/deterministic-machines/deslop-please)：deep modules、narrow interfaces，禁止机械搬代码或静默 allowlist；规则见 [AGENTS.md](AGENTS.md)。

## 参考仓库

`xy-VSFilter/` 与 `libass/` 是浅克隆的只读参考，连同各自的 `.codegraph/` 索引一起被 `.gitignore` 忽略，不参与本仓库构建。

## NSH UI kit（RicoUI 风格）

`src/ui/` 是一组可直接放进 NSH TSX 应用的组件，复刻 RicoUI 的厚描边、硬阴影和实体按压：

- [`src/ui/theme.ts`](src/ui/theme.ts) — 统一的颜色、圆角、边框、渐变、阴影、按钮 skins、开关样式
- [`src/ui/Button.tsx`](src/ui/Button.tsx) — 6 种 variant × 3 种 size，按压/聚焦/禁用由 signal 驱动
- [`src/ui/BellButton.tsx`](src/ui/BellButton.tsx) — 用 View 绘制铃铛的通知按钮（组件库示例，不进入 app 预览）
- [`src/ui/FlipSwitch.tsx`](src/ui/FlipSwitch.tsx) — 用 View 搭建的横向摇杆开关（组件库示例；app 用标题栏切换深浅）
- [`src/ui/Showcase.tsx`](src/ui/Showcase.tsx) — 三个组件的展示页

全部只用 `View` / `Text` / `signal` / `computed`，不使用 DOM、SVG 或 React Hooks；所有视觉 token 集中在 `theme.ts`。


当前 [`design/preview.html`](design/preview.html) 已套用这套皮肤：工具栏按钮、卡片面板和弹窗都使用 `src/ui/theme.ts` 的同一套颜色/圆角/阴影规则。




供应链例外（均为 nsh 0.8.1 传递依赖）记录在 [`docs/supply-chain.md`](docs/supply-chain.md)。


