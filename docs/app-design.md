# ASSF — ASS 字幕字体检查器：产品、界面与实现设计

> 配套原型：[`design/preview.html`](../design/preview.html)（单文件、可离线打开、可拖入真实 .ass）
>
> **本版界面原则**：中文优先；最小字号 14px；默认不出现副标题和装饰性徽章；数字计数可用小胶囊，状态仍用文字加小圆点表达；重复的统计只保留在需要的位置。
>
> **当前皮肤**：HTML 预览已套用 `src/ui` 的 RicoUI 触感皮肤（厚墨色描边、硬底阴影、蓝色 keycap、纸面面板）；信息架构与 14px 下限不变，具体视觉 token 以 [`src/ui/theme.ts`](../src/ui/theme.ts) 为准。
>
> 字体查找机制的源码分析见：[`docs/font-discovery.md`](font-discovery.md)

---

## 0. 先调查：nsh 是什么

**nsh = Native Shell**（[longbridge/nsh](https://github.com/longbridge/nsh)，[nsh.dev](https://nsh.dev)），一个 Rust 写的跨平台原生 UI 框架。

- 一套代码覆盖 iOS、Android、macOS、Windows、Linux、Web、GPUI 和终端；每个平台用**自己的原生 UI** 渲染：iOS/Android 用系统 View，macOS 用 AppKit/Core Animation/CoreText，Windows 用 Win32 + Direct2D + DirectWrite，Linux 用 GTK 4 + Pango，Web 用 HTML/CSS。
- App 可以完全用 **Rust** 写（不携带 JS VM），也可以 TSX、或 TSX + Rust 扩展。Rust 端是 `#[component]` 函数 + signals + 类型化样式方法；TSX 端支持 Tailwind 风格的 class。
- 工具链是单个 `nsh` CLI：`nsh init --template rust|ts|mixed`、`nsh run`、`nsh test`、`nsh package --target ...`。
- 运行门槛：Windows 10 1809+、macOS 14+、Linux GTK 4.14+、iOS 15+、Android 8+。
- 版本状态：0.7.x，迭代很快；`nsh-base` 的 MSRV 已到 1.97。**注意**：crates.io 上的 `nsh` 是一个命令行 shell（0.4.x），不是这个框架；框架 crate 是 `nsh-core`、`nsh-base`、`nsh-platform-*`，CLI 从 nsh.dev 的发行版安装。

### 对本项目关键的能力

| 需求 | nsh 提供的能力 |
|---|---|
| 从资源管理器/Finder 拖入 .ass | `on_file_drag_enter` / `on_file_drag_leave` / `on_file_drop`，事件是 `FileDragEvent { uris, mime_types }`、`FileDropEvent { uris, mime_types, page_position }`；桌面端直接给 `file:` URL，Rust 不需要 JS 运行时 |
| 选择文件 | `pick_paths(OpenDialog::files().filter(...))`、`pick_save_path` |
| 字体表格 | `nsh_base::data_table()`：双向滚动、虚拟化、列宽拖拽/排序/固定列，`renderCell` 可画自定义单元格（结果文字、路径、复制按钮） |
| 字体详情/预览 | `Text` + `register_font(data)`：运行时注册任意 TTF/OTF/WOFF/WOFF2，返回 family name，随后 `font_family(..)` 即可用该字体渲染预览 |
| 打包对话框 | `Dialog` / `AlertDialog` / `Sheet`、`Toast`、`Menu` |
| 桌面窗口 | 自定义标题栏：`TitleBarStyle::Hidden`、`.window_drag(true)`、`title_bar()`、`window_control(..)` |
| 打开字体所在目录 | `reveal_path(path)`、`open_path(path)`；复制路径用剪贴板 API |
| 主题 | 语义 token + 浅色/深色；`nsh/base` 提供无样式行为，App 自己建立 `ui` 层 |

### 结论

nsh 适合这个应用：窗口、拖放、文件对话框、表格、Dialog、字体注册这些“重活”都有原生实现；字体枚举与匹配属于业务逻辑，放在 Rust 里自己做反而更可控。实现上建议**纯 Rust nsh app**，不引入 TSX/QuickJS，减少包体和平台差异。

风险：nsh 仍年轻，API 可能变动；Linux 依赖 GTK 4.14；Windows/macOS 的最低版本较高；`register_font` 不接收 TTC face index（预览一节会讲规避方式）。

---

## 1. 产品定义

**名字**：ASSF。

**一句话**：拖入 .ass，逐个字体告诉你“系统里有没有、实际用哪个文件、长什么样、怎么随片打包”。

**目标用户**

- 字幕组/压制组的 typeset、QC：发布前确认字体没有漏装。
- 字幕翻译/搬运：拿到别人的字幕，快速知道差哪些字体。
- 普通用户：播放时字体不对，想定位原因。

**核心任务（按优先级）**

1. 拖入 `.ass` / `.ssa` → 看到每个样式字体是否安装、文件名、完整路径。
2. 切换查找方式（libass / VSFilter-GDI / DirectWrite / CoreText / fontconfig），理解“为什么换台机器/换播放器就变了”。
3. 查看字体信息与真实预览。
4. 把实际用到的字体复制/打包到字幕旁边，让字幕在另一台电脑上也能正常显示。
5. 发现“字体装了但缺字”的情况。

**非目标**

- 不把字体安装进系统（只读、只复制）。
- 不编辑字幕、不渲染整段视频。
- 不替代 libass/VSFilter，只做“查找结果”的检查器。
- 不自动下载字体（后续可做，但涉及来源与合规）。

**关键产品判断**

“字体找到了”不够。VSFilter 走 GDI，字名不存在时也会静默换一个字体；libass 走 family/fullname/PostScript + 字符覆盖，缺字还会逐字追加 face。因此界面必须同时表达两件事：

- **安装状态**：请求的字体是否真的存在（已安装/别名/未安装/内嵌）。
- **渲染结果**：实际会用哪个 family、哪个文件、是否发生替换。

---

## 2. 信息架构

```
┌─────────────────────────────────────────────────────────────────────┐
│ ASSF  │  [Subs] Frieren - 01.ass                       ☾  ─ □ ✕    │
├─────────────────────────────────────────────────────────────────────┤
│ + 添加字幕   重新扫描        搜索…      libass（DirectWrite）▾  打包 │
├──────────────┬────────────────────────────────────┬─────────────────┤
│ 文件 (2)     │ 字幕中的字体                       │ Arial           │
│  ├ Frieren   │ ┌────────────────────────────────┐ │ ● 已安装 │
│  └ MV - 03   │ │字体              检查结果          字体文件│ │ ┌─ 预览 ──────┐ │
│              │ │Arial             已安装            arial.ttf│ │ │ The quick…  │ │
│ 筛选         │ │Default·常规·编码1  名称直接匹配      C:\Windows\Fonts│ │ └─────────────┘ │
│  全部 8      │ │…                                │ │ 字体信息 字符覆盖 查找对比 │
│  已安装 4    │ │                                 │ │ 名称 / 字体     │
│  别名 0      │ │                                 │ │ 文件路径 / 字体属性 │
│  未安装 2    │ └────────────────────────────────┘ │                 │
│  缺字 1      │                                    │                 │
│  字幕内嵌 1  │                                    │                 │
│ 查找设置     │                                    │                 │
├──────────────┴────────────────────────────────────┴─────────────────┤
│ 检查完成                        libass（DirectWrite） · Windows 11 │
└─────────────────────────────────────────────────────────────────────┘
```

三栏，桌面优先：

- **左栏（236px）**：文件、筛选、查找设置。文件项显示“8 个字体 · 2 个未安装”；多文件时栏头提供“聚合 / 单文件”切换，并有“全部文件”聚合项。
- **中栏（自适应）**：字体表默认三列“字体 / 检查结果 / 字体文件”；聚合模式增加“用于”列，显示文件数，hover 用 tooltip 列出文件名与各自状态。
- **右栏（372px）**：所选字体的预览、文件路径，以及“字体信息 / 字符覆盖 / 查找对比”三个页签。
- **无文件时**隐藏右栏与筛选，中间是全宽拖放区；空状态只保留选择文件与“打开示例”。

---

## 3. 核心动线

### 3.1 空状态 → 导入

```
启动
 ├─ 拖入 .ass / .ssa（可多文件）
 ├─ 点“选择字幕文件” → 系统文件对话框
 └─ 点“没有字幕？打开示例” → 直接看结果
        │
        ▼
   解析（本地，后台任务）
        │
        ├─ 失败：Toast + 保留空状态（“没有找到 [V4+ Styles] 样式”）
        └─ 成功：加入左侧文件列表；单文件选中第一个样式，多文件默认进“聚合”并选中第一组
                 │
                 ▼
           用默认查找方式自动检查
```

- 拖放目标：整个窗口；拖动经过时覆盖一层虚线框，显示文件名。
- 多文件：逐个解析，全部加入左栏；失败的文件单独 toast，不阻塞其它文件。批量导入 2 个以上时默认进入“聚合”，用户可切到“单文件”。
- 解析内容：`[V4+ Styles]`/`[V4 Styles]` 的 `Format`/`Style`、`[Events]` 的 `Dialogue`（统计每个样式的使用次数与文本）、`[Fonts]` 的 `fontname:`（标记内嵌字体）、`PlayResX/Y`。
- 编码：UTF-8/UTF-16 BOM；无 BOM 时先试 UTF-8，失败再按 GBK 解码（后续可加 Big5/Shift-JIS 检测）。

### 3.2 检查 → 读结果

```
自动检查
 ├─ libass（默认）：family/fullname/PostScript + 字符覆盖 + 逐字回退
 ├─ 解析结果写入缓存（按 backend 分组）
 └─ 表格按使用次数排序（不单独占一列）
        │
        ▼
用户扫表：检查结果 → 有问题的行 → 点行
        │
        ▼
右栏：预览 / 文件路径 / 字体信息 / 字符覆盖 / 查找对比
        │
        ├─ 复制路径
```

表格默认列：

| 列 | 内容 | 说明 |
|---|---|---|
| 字体 | family + 样式名 + 粗/斜 + 编码（竖排用 `@` 前缀表示） | 一个 ASS 样式一行；同 family 不同 Encoding 分行 |
| 检查结果 | 状态（已安装/别名/替换/未找到/缺字/字幕内嵌）+ 一行原因（“名称直接匹配”“未安装，已换用其他字体”“缺 3 个字，已用其他字体补足”） | 实际使用的字体在右栏查看；状态用彩色文字 + 小圆点 |
| 字体文件 | 文件名 + 目录（mono） | 核心需求；hover 出现复制按钮 |
| 用于（仅聚合） | `2 个` + 文件图标 | hover/focus 显示 tooltip：文件名 + 各自状态；单文件模式不显示此列 |

交互：

- 单击行选中，右栏更新；上下方向键移动；Enter 把焦点送到预览输入框。
- 表头点击排序（字体/检查结果）；搜索框按 family、文件名、路径、字幕文件名过滤。
- 左栏筛选：全部/已安装/别名/未安装/缺字/字幕内嵌；计数按当前聚合/单文件模式实时更新。
- 空结果不渲染表头与网格，只显示一张紧凑空状态卡片，避免横向滚动。
- 列宽在窄屏重新分配（见 §8 响应式），文件名和路径优先保证可读。

### 3.3 切换查找方式

```
查找方式 ▾
 ├─ 按 libass 查找（推荐）
 ├─ 按 VSFilter（GDI）查找（仅 Windows）
 ├─ 只使用 DirectWrite（仅 Windows）
 ├─ 只使用 CoreText（仅 macOS）
 └─ 只使用 fontconfig（仅 Linux）
        │
        ▼
关闭菜单 → 重新检查（进度条）→ 表格/计数/右栏全部更新
        │
        ▼
Toast：“已切换为按 VSFilter（GDI）查找”
```

规则：

- 当前平台不可用的项置灰，并用纯文字说明原因；点击给 toast，不切换。
- 切换只影响检查结果，不修改 .ass 文件。
- 右栏“查找对比”页固定展示**所有可用方式对当前字体的结果**，当前项高亮；这是解释“为什么不同”的核心界面。
- 默认值：`libass + 当前平台 provider`（Windows=DirectWrite，macOS=CoreText，Linux=fontconfig）。

### 3.4 打包字体

```
工具栏“打包字体”
        │
        ▼
打包对话框
 ├─ 字体列表（按文件去重，TTC 共享一份；显示被几个样式使用、同名文件、字幕内嵌）
 ├─ 保存到：<字幕目录>/fonts（默认）/ 更改…
 ├─ 方式：复制到 fonts 文件夹  |  压缩成 ZIP
 ├─ 选项：生成 manifest.json、同名文件跳过
 └─ 开始打包
        │
        ▼
进度（逐文件）→ 成功页
 ├─ “已复制 N 个字体 / 字体包已生成”
 ├─ 路径
 └─ 在文件夹中显示 / 完成
```

- 去重键：`文件路径 + face index`；同一 TTC 只复制一次。
- `manifest.json`：记录字幕、生成时间、backend、每条“样式 → family → 文件 → sha256 → 许可”，便于复现。
- 冲突：默认“同名文件跳过”，可选覆盖/重命名（后续）。
- 许可名称与 `fsType` 只作为字体属性显示；复制/打包不改变字体许可，界面不推断用途、不给出法律结论。
- 内嵌字体：在列表中用小字标“字幕内嵌”，打包时可选择“提取到 fonts 文件夹”。
- 未安装字体：不阻断打包；Phase 4 可在成功页提示清单（当前设计不默认生成）。

### 3.5 关闭/多文件

- 左栏文件项 hover 出现关闭按钮；单文件模式关闭当前文件后自动选中下一个；聚合模式保持聚合，剩 1 个文件时自动回单文件；全部关闭回到空状态。
- “重新扫描”清空当前 backend 的结果缓存并重跑；侧栏“重建系统字体索引”重扫系统字体（不等同于重新解析字幕）。

---

## 4. 状态语义（界面最重要的一张表）

| 状态 | 颜色 | 含义 | 结果/实际使用 | 典型来源 |
|---|---|---|---|---|
| 已安装 | 绿 | 请求的 family/fullname/PostScript/本地化名直接命中 | 命中的 face + “名称直接匹配” | 所有 backend |
| 别名 | 蓝 | 请求名未安装，但平台把它映射到另一个字体 | 被映射的 family + “名称映射为 X” | fontconfig 的 Arial→Liberation Sans；GDI FontSubstitutes |
| 替换 | 琥珀 | 请求字体未安装，按 Unicode 覆盖换到另一个字体 | 替换 family + “未安装，替换为 X” | libass get_fallback、CoreText cascade |
| 未找到 | 红 | 请求字体未安装，且最终只能用默认字体 | 默认 family + “未安装，使用默认字体” | 仅 DirectWrite 等“不完全回退”的 backend |
| 缺字 | 橙 | 字体已安装，但该样式使用的字符里有 cmap 缺字 | 主字体 + “缺 N 字，由 X 补足” | Comic Sans 显示日文 |
| 字幕内嵌 | 紫 | 字体来自 .ass 的 `[Fonts]` 附件 | 附件文件名 + “字幕内嵌字体” | libass/VSFilter 都会用内嵌字体 |

**注意“替换”和“未找到”的区别**：两者都表示“请求的字体没装”；前者是“有字体能覆盖这些字”，后者是“最终会落到默认字体”。对用户来说，筛选器把两者合并为“未安装”，但表格结果保留区别。

颜色只用于结果文字和小圆点，不做背景胶囊。

---

## 5. 右栏详情

### 5.1 预览

- 用 `register_font(字体文件 bytes)` 注册字体，再用 `text(..).font_family(返回的 family)` 渲染；这是真实字体，不是截图。
- 预览文本可编辑；预览字号 16–64（这是示例内容，不受 UI 最小 14px 限制）；背景 light/dark/checker（浅色、深色、透明棋盘）。
- 预览区只保留示例文字和背景控制；不再标注请求字体、实际字体或替换来源，状态在标题下显示。
- TTC：`register_font` 不带 face index。实现时先注册整个集合；若 nsh 只取到默认 face，则对该 face 做预览并在字体信息里明确标注“当前字面”，其余字面仅展示信息。后续可用 `ttf-parser` 解析轮廓 + Canvas 渲染做精确到字面的预览。

### 5.2 字体信息

分组展示（中文标签；字体名不重复，标题已经显示）：

- **名称**：PostScript 名称、版本、设计师、厂商、许可、版权；只有样式不是常规体时才显示“字体样式”，完整名称与 family 不同时才显示“完整名称”。
- **字体**：字重（带“常规/粗体”等描述）、字形数量、每 em 单位、上伸部/下伸部、嵌入权限、文件格式、字面序号。
- **扩展**：可变字体 axes、颜色字体、脚本/语言覆盖。

数据源：`ttf-parser`（`name`/`OS/2`/`head`/`maxp`/`cmap`/`post`；TTC 用 `fonts_in_collection` + `Face::parse(data, index)`）。不要从文件名推断。

### 5.3 字符覆盖

- 该样式所有 `Dialogue` 文本，去掉 `{...}` 特效标签后去重。
- 用字体 cmap 检查每个 codepoint；显示“已覆盖 309 / 312 个字符”、一条进度条和缺失字符方框（字符本身，不是徽章）。
- 脚本用一行纯文字（“拉丁字母、汉字、日文假名”），不用一排胶囊标签。
- 说明限制：不含连字、变体选择符、GSUB 替换；只回答“这个码位有没有字形”。
- libass 模式下，缺失字符会触发逐字回退（最多 10 个 face）；VSFilter 模式下依赖 GDI FontLink，结果随系统配置变化。

### 5.4 查找对比

固定列出当前平台可用的方式，逐行显示每种方式对当前字体的结果；当前方式高亮。

- VSFilter：`CreateFontIndirect` → GDI 字体映射器，charset 优先，静默替换。
- libass：FontSelector + provider（DirectWrite/CoreText/fontconfig）+ 名字打分 + 逐字回退。
- DirectWrite：仅系统集合的 family 匹配。
- fontconfig：`FcFontMatch` + 别名/替换规则。

---

## 6. Rust + nsh 实现架构

### 6.1 目录

```
src/
  lib.rs                 # nsh 根组件、窗口、全局状态
  ui/                    # App 自己的组件层（nsh/base 之上）
    tokens.rs            # 颜色、字号、间距、圆角、状态色
    button.rs input.rs table.rs status.rs tabs.rs dialog.rs toast.rs
  features/
    import/              # 拖放、文件对话框、解析入口
    analysis/            # 扫描任务、backend 切换、缓存
    inspector/           # 预览、字体信息、字符覆盖、查找对比
    pack/                # 复制/ZIP/manifest/冲突
  core/
    ass.rs               # .ass/.ssa 解析（styles/events/fonts/encoding）
    model.rs             # SubtitleDoc / FontRequest / FontFace / LookupResult
    provider/            # 系统字体枚举
      windows_dwrite.rs  # DirectWrite
      windows_gdi.rs     # GDI（CFG=windows）
      macos_coretext.rs  # CoreText（CFG=target_os=macos）
      linux_fontconfig.rs
      libass.rs          # libass 选择算法（纯 Rust 模拟）
    metadata.rs          # ttf-parser 读名称/OS2/cmap
    preview.rs           # register_font 缓存
    pack.rs              # 文件复制、zip、manifest、sha256
```

### 6.2 数据模型

```rust
struct SubtitleDoc {
    path: PathBuf,
    styles: Vec<StyleFontRequest>,
    events: usize,
    embedded: Vec<EmbeddedFont>,
}

struct StyleFontRequest {
    style_name: String,
    family: String,
    bold: bool,
    italic: bool,
    encoding: i32,       // ASS Encoding
    usage: usize,        // Dialogue 条数
    chars: BTreeSet<char>,
}

struct FontFace {
    family: String,
    subfamily: String,
    full_name: String,
    postscript_name: Option<String>,
    path: PathBuf,
    face_index: u32,
    face_count: u32,
    weight: u16,
    italic: bool,
    license: LicenseInfo,
    cmap: CharSet,       // 或按需查询
}

enum LookupStatus { Installed, Alias, Fallback, Missing, Glyph, Embedded }

struct LookupResult {
    status: LookupStatus,
    face: FontFace,          // 实际会用的 face
    glyph_fallback: Option<FontFace>,
    reason: String,          // 名称匹配 / 名称映射 / 编码替换 / 逐字回退
    coverage: Coverage,      // total, missing[]
}
```

### 6.3 字体 provider

建议做一个与 libass 同构的抽象，但每个 backend 是独立实现：

```rust
trait FontProvider {
    fn name(&self) -> &'static str;
    fn available(&self) -> bool;
    fn all_fonts(&self) -> Result<Vec<FontFace>>;
    fn match_family(&self, family: &str, style: &StyleFontRequest) -> Option<FontFace>;
    fn fallback_for(&self, family: &str, code: u32) -> Option<FontFace>;
    fn covers(&self, face: &FontFace, code: u32) -> bool;
}
```

| backend | 枚举 | 文件路径 | 字符覆盖 | 平台 |
|---|---|---|---|---|
| DirectWrite | `IDWriteFontCollection` / `IDWriteFontSet` | `IDWriteFontFaceReference` → `IDWriteFontFile` → `IDWriteLocalFontFileLoader::GetFilePathFromKey` | `IDWriteFont::HasCharacter` / `GetGlyphIndices` | Windows |
| GDI（VSFilter 模式） | `EnumFontFamiliesEx`（仅用于反查名字） | 由选中的 face 名反查 DirectWrite/注册表；GDI 本身不暴露文件 | `GetGlyphIndices` 仅作辅助 | Windows |
| CoreText | `CTFontCollectionCreateMatchingFontDescriptors` | `kCTFontURLAttribute` | `CFCharacterSet` / `CTFontGetGlyphsForCharacters` | macOS |
| fontconfig | `FcFontList` / `FcFontSort` | `FC_FILE` + `FC_INDEX` | `FC_CHARSET` | Linux（可选 macOS/Win） |
| libass（模拟） | 复用当前平台枚举 | 复用 | 复用 | 全平台 |

**libass 模式的打分**（与源码一致）：

1. 名字按 family → fullname → PostScript 顺序匹配；本地化名也算 family。
2. family 命中后按样式打分：斜体不匹配 1/4 分，字重差 `73*|Δ|/256`，伪粗体 +120。
3. 每个 face 都要通过 codepoint 覆盖检查；缺字继续找同 family 的其他变体。
4. 名字完全没命中时，调用 provider 的 `match_fonts` 懒加载该 family，再重试。
5. 仍无结果时用 `get_fallback(codepoint)`；最后落到 default font 路径。
6. 逐字回退：每个 `ASS_Font` 最多 10 个 face；缺失字符追加新 face。

**VSFilter/GDI 模式**：直接构造 `LOGFONTW`（`lfFaceName`、`lfCharSet = Encoding`、weight/italic/height），`CreateFontIndirectW` + `SelectObject`，用 `GetTextFaceW` 拿到 GDI 实际选中的 face 名，再反查文件。必须提示“GDI 不暴露选择原因，文件路径为反查结果”，且 GDI 几乎总能选到字体，所以该模式下“未找到”会表现为“替换”，而不是红色未找到。

### 6.4 并发与缓存

- 解析、系统字体枚举、cmap 检查都放在 `spawn` / `blocking`；UI 只读 signals。
- 每次扫描带 `generation`；切换 backend/重新扫描时递增，旧任务结果丢弃。
- 缓存：
  - 系统字体列表按 backend 缓存（进程内），可手动重建。
  - 每个 `SubtitleDoc` 缓存 `backend -> Vec<LookupResult>`。
  - 字符覆盖按 `(face_id, codepoint)` 缓存。
- fontconfig 首次 `FcFontSort` 可能很慢：显示“正在建立字体索引…”，允许取消；后续走缓存。

### 6.5 预览与注册字体

- 选中行时异步读取字体文件 bytes（`std::fs::read`），调用 `register_font(bytes).await`，把返回的 family 写入 signal。
- 字体注册是进程级、不可撤销；同一路径只注册一次，按 `(path, index)` 缓存 family。
- 预览失败（字体损坏、TTC 非默认字面）时显示“无法预览”，但不影响字体信息与打包。
- 不要把用户字体安装到系统；预览用内存注册即可。

### 6.6 打包

- 复制：`std::fs::create_dir_all(dest)`、`fs::copy`；Windows 长路径用 `\\?\` 前缀或 `dunce`。
- ZIP：`zip` crate；条目使用相对路径，禁止 `..`（zip slip）。
- manifest：

```json
{
  "subtitle": "Frieren - 01.ass",
  "generatedAt": "2026-11-30T09:20:00+08:00",
  "backend": "libass/directwrite",
  "fonts": [
    {
      "style": "Chinese",
      "requested": "Microsoft YaHei UI",
      "family": "Microsoft YaHei UI",
      "file": "msyh.ttc",
      "faceIndex": 0,
      "sha256": "…",
      "license": "Microsoft supplied font"
    }
  ]
}
```

- 冲突：默认跳过；结果页列出“已存在/已复制/失败”。
- 权限：只读目录、磁盘满、路径过长都要有明确错误，并提供“选择其他位置”。

### 6.7 编码与解析细节

- `.ass` 常见 UTF-8 BOM、UTF-16LE BOM、无 BOM 的 GBK/Big5/Shift-JIS。
- 先看 BOM；无 BOM 时先严格 UTF-8，失败后按 `chardetng` 猜测，再用 `encoding_rs` 解码；界面上允许手动切换编码（后续）。
- `Style:` 行按 `Format:` 的字段顺序解析；字体名里可能有逗号（少见），需要按字段数从右往左兜底。
- `Dialogue:` 的 Text 是最后一个字段，内部可能含逗号；`splitn` 而不是 `split`。
- 去除 `{...}` 标签后再统计字符；`\N`/`\n` 换行、`\h` 空格。
- `[Fonts]` 只解析 `fontname:` 行做“有内嵌字体”的标记；真正提取需要解码 UUencode 数据，作为 Phase 4。

---

## 7. 视觉系统

### 7.1 字号与密度

- **最小字号 14px**：不再使用 9–12px 的微型文字；中文辅助信息也必须 14px 起。
- 字号层级：正文/辅助 14px，小标题 16px，对话框标题 18px，详情标题 20px，空状态标题 24px。
- 桌面密度随字号调整：工具栏 36px 控件、表格行 68px（两行信息）、侧栏 32px 行高。
- 因为 14px 下放不下 6 列，主表只保留**字体 / 检查结果 / 字体文件**三列；对白数只用于排序，字符覆盖移到右栏。
- 触屏（如果未来跑 iOS/Android）要把可点区域放大到 44×44，表格改为 List；本设计先以桌面为主。

### 7.2 颜色 token（浅色/深色）

| 角色 | 浅色 | 深色 |
|---|---|---|
| 窗口/面板 | `#F7F9FD` | `#1D2433` |
| 侧栏 | `#EEF2F9` | `#171D2A` |
| 边框 | `#DBE0ED` | `#343F55` |
| 主文字 | `#101940` | `#EEF3FC` |
| 次文字 | `#38445C` | `#A0AEC7` |
| 强调色 | `#1957B7` | `#8BAED3` |
| 已安装 | `#115739` | `#71C19A` |
| 别名 | `#194C9D` | `#9BB9DD` |
| 替换 | `#966400` | `#F0C264` |
| 缺字 | `#B54708` | `#FFA06A` |
| 未找到 | `#96272F` | `#F8B7BA` |
| 内嵌 | `#5B3F9E` | `#C3A6FF` |

强调色同时用于 keycap 的 face/rim；状态色只用于结果文字、状态点与覆盖率。

### 7.3 字体与图标

- UI 字体：系统 UI（SF Pro / Segoe UI / PingFang / Inter）；路径用等宽（SF Mono / Cascadia Mono）。
- 预览字体：真实注册字体，fallback 栈按平台。
- 图标：内联 SVG（Lucide 风格），**不用字符/emoji 当图标**（nsh 设计指南明确要求）；图标 16px，状态点 6px。
- 圆角：控件 keycap 10px，卡片 16–18px，开关 26px，胶囊只用于计数。
- 边框：普通分隔 1px；卡片/对话框 2px ink。
- 阴影：主控件用 `0 3px 0` 硬底阴影，按下变 inset；卡片 `0 4px 0`；浮层/对话框再叠加一层环境阴影。
- 物理感：按钮由 rim + gradient face 两层组成，不用纯色大圆角代替。

### 7.4 动效

- 只解释变化：扫描条 1.1s 循环；对话框 160ms 进入；Toast 180ms 上浮；切换 backend 时表格短暂降透明度 + 进度条。
- 不做过场动画；`prefers-reduced-motion` / 原型 `?nomotion=1` 时全部关闭。

### 7.5 可访问性

- 所有可点元素有 hover/focus-visible/disabled 状态；焦点环 2px accent。
- 表格行 `role=row`、`aria-selected`，方向键移动；Enter 进入预览。
- 状态不只靠颜色：文字 + 小圆点，覆盖率带数字。
- 快捷键：`⌘/Ctrl+O` 打开、`⌘/Ctrl+R` 重扫、`⌘/Ctrl+P` 打包、`⌘/Ctrl+F` 搜索、`⌘/Ctrl+Shift+L` 主题、`↑/↓` 选行、`Esc` 关闭浮层。

---

## 8. 响应式

- >1360px：完整三栏（左 236 / 右 372），默认三列表格；聚合模式加“用于”列。
- 1100–1360px：三栏收窄（左 220 / 右 340），三列表格。
- 820–1100px：隐藏右栏（详情改为点击后的 Sheet/Overlay）；保留文件列表 + 三列表格。
- <820px：隐藏左栏；三列表格；做移动端时需要改成 List + 详情页（本设计暂不展开）。

原型在 1280 宽度下已验证文件名完整可读；完整路径在右栏显示。

---

## 9. 实施计划

### Phase 0 — 原型（本仓库）

- 可交互 HTML 原型；拖入真实 .ass 能解析样式与事件；字体结果为模拟数据。
- 验证信息层级、表格密度、打包流程、状态语义。

### Phase 1 — 能用的最小版本

- Rust + nsh 纯 Rust app；窗口、拖放、文件对话框。
- `.ass` 解析（UTF-8/UTF-16/GBK）；样式/事件/内嵌字体标记。
- libass 模拟 + 当前平台 provider（Windows DirectWrite / macOS CoreText / Linux fontconfig）。
- 表格、筛选、搜索、右栏字体信息、复制路径。
- 系统字体列表缓存与重建。

### Phase 2 — 详情与预览

- ttf-parser 字体信息；`register_font` 预览；字号/背景/示例文本。
- 字符覆盖（cmap）；缺失字符；字符集文字。
- 查找对比。
- GDI（VSFilter）模式（仅 Windows）。

### Phase 3 — 打包

- 复制到 `fonts/`、ZIP、manifest、sha256、冲突处理。
- 内嵌字体提取。
- 打包结果页与“在文件夹中显示”。

### Phase 4 — 打磨

- 大文件/大字体集的虚拟化与性能；fontconfig 首次索引进度/取消。
- 子集化/嵌入 ASS 附件（可选，需谨慎）。
- 对比模式（libass vs VSFilter 差异列表）。
- 自动化测试：解析 fixture、libass 打分 golden、打包 manifest、nsh headless 交互。

---

## 10. 风险与待确认

1. **nsh 成熟度**：0.7.x，API 可能变；锁定版本，先做 spike 验证拖放/表格/自定义标题栏/`register_font`。
2. **字体元数据**：许可名称与 `fsType` 只作为字体属性显示；不在 UI 中推断用户用途或给出法律结论。
3. **GDI 文件反查**：GDI 不暴露路径，按 face 名反查可能遇到同名/别名/多 face；结果要标注“反查”。
4. **libass 模拟保真度**：与真实 libass 可能因 provider 细节（本地化名、TTC、fontconfig 版本）不同；Phase 4 可加“用 ffmpeg/mpv 实测 libass 日志”做对照。
5. **TTC/可变字体**：路径 + index 是唯一定位；`register_font` 不支持 index；预览要标注 face。
6. **编码**：GBK/Big5/Shift-JIS 检测会误判；提供手动覆盖。
7. **性能**：fontconfig 全量 `FcFontSort` 慢；DirectWrite/CoreText 按 family 懒枚举更轻。大字体文件（几十 MB）预览读取要有上限/缓存。
8. **平台覆盖**：Linux 需要 GTK 4.14；Windows 10 1809+；macOS 14+。如果用户群体更老，需要评估 nsh 的平台要求。

---

## 11. HTML 原型说明

打开 [`design/preview.html`](../design/preview.html)（无需服务器）。

可交互：

- 拖入真实 `.ass` / `.ssa`（会解析样式、对白数、文本、`[Fonts]` 标记；字体查找结果为模拟）。
- 添加/关闭多个文件、打开示例、搜索、筛选、排序。
- 查找方式菜单：按 libass 查找 / 按 VSFilter（GDI）查找 / 只使用 DirectWrite / 只使用 CoreText / 只使用 fontconfig；不可用项置灰。
- 右栏：字体信息 / 字符覆盖 / 查找对比；预览文本、字号、背景切换。
- 打包：选择字体、复制/ZIP、进度、成功页。
- 主题切换、快捷键、空状态、扫描中状态。

预览参数（方便评审/截图）：

| 参数 | 作用 |
|---|---|
| `?platform=win\|mac\|linux` | 切换模拟平台（路径、可用 backend、字体） |
| `?theme=light\|dark` | 强制主题 |
| `?doc=2` | 选中第二个示例文件 |
| `?tab=meta\|glyph\|engines` | 打开指定详情页（`overview` 兼容为 `meta`） |
| `?select=Karaoke` | 按样式名选中一行 |
| `?backend=dwrite` | 指定查找方式 |
| `?dialog=pack&packmode=zip` | 打开打包对话框（可直接展示压缩模式） |
| `?menu=1` | 打开查找方式菜单 |
| `?dialog=empty` / `?empty=1` | 空状态 |
| `?nomotion=1` | 关闭动效（截图/录屏用） |

注意：原型中的字体路径、字体数量、匹配结果、字体信息都是示例数据；真实实现以 Rust provider 的返回为准。



