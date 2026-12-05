# P1–P2 行为验收与补齐审计

> **2026-12-01 closure:** §1–§10 record the pre-implementation audit and the
> decisions taken for that round. The gaps listed in §9.1 are closed in the
> current tree; the final item-by-item evidence is
> [`p1-p3-acceptance.md`](p1-p3-acceptance.md), and the external oracle corpus
> is [`oracle.md`](oracle.md). See §11 for the closure summary.

> 范围：`docs/app-design.md` §5–§7、§9 的 Phase 1–2。**不做** P3（打包对话框/结果页）与 P4（对比模式、子集化、性能打磨）的扩张。
>
> 事实源：
> - 设计/验收标准：`docs/app-design.md` §5–§7、§9 Phase 1–2、`design/preview.html`、`src/ui/theme.ts`。
> - libass 行为参考：`libass/libass/ass_fontselect.c`、`ass_font.c`、`ass_fontconfig.c`（本仓库快照）。
> - VSFilter/GDI 行为参考：`xy-VSFilter/src/subtitles/libssf/Renderer.cpp`、`FontWrapper.cpp`（本仓库快照）。
> - crate API：`nsh-core`/`nsh-base` 0.7.2、`font-kit` 0.14、`fontdb` 0.24、`ttf-parser` 0.25 的本地 registry 源码。
>
> 本文件**不以各 README 的“已完成”表述为依据**，一切以源码 `file:line` 与可复现实验为准。

## 0. 环境与基线

- 工具链：`rustc 1.100.1`、`cargo 1.100.1`，edition 2024，edition 由 `app/Cargo.toml` 固定。
- `cargo check --all-targets --all-features --locked` 基线：通过（`Finished dev profile ... in 0.71s`）。
- 阻塞项：`nsh` CLI 不在 `PATH`，但已安装在 `%LOCALAPPDATA%\nsh\bin\nsh.exe`（`nsh 0.7.2`）；`scripts/check.ps1` 会回退到该路径。因此 `nsh check` / `nsh test` 均可运行且通过（见 §8、§9）。
- 状态图例：`✔ 已满足` / `✗ 未满足` / `◐ 部分满足` / `⊘ 本轮不实现（已记录缺口）`。

> 说明：§1 各表记录的是**本轮动手前**的审计基线（gap 证据）；本轮修复后的最终状态与证据见 §9。

## 1. P1–P2 可验收条目

### 1.1 §5.1 预览

| ID | 设计引用 | 当前实现证据 | 真实缺口 | 验收方式 | 状态 |
|---|---|---|---|---|---|
| P2-PREV-1 | §5.1「用 `register_font` 注册真实字体再渲染」 | `ui/app.rs:176-208` 预览 effect：`std::fs::read` → `register_font(bytes)` → `font_family`；`ui/app.rs:1592-1594` 用 `preview.family` | 无（已真实注册） | `nsh test` + 手工：选择系统字体显示真实字形 | ✔ |
| P2-PREV-2 | §5.1「预览文本可编辑；字号 16–64」 | `ui/app.rs:1543-1554` 可编辑 `input`；`1687-1711` 字号 ±4，`clamp(16,64)` | 无 | 单测边界 / `nsh test` | ✔ |
| P2-PREV-3 | §5.1「背景 light/dark/checker」 | `ui/app.rs:1568-1572`、`1713-1763`、`1765-1779` | 无 | `nsh test` 切换背景 | ✔ |
| P2-PREV-4 | §5.1「不再标注请求字体/实际字体，状态在标题下」 | `ui/app.rs:1529-1535` 标题仅显示 family，随后 `status_view` | 无该违规文案 | 代码审查 | ✔ |
| P2-PREV-5 | §5.1「TTC 不带 face index，预览默认字面并在信息里标注当前字面」 | `ui/app.rs:161-169` 生成 `TTC · 第 i / n 个字面` 提示；`metadata.rs:44-46` 记录 `face_index/face_count` | 预览实际只注册 face 0 的家族（见 SPK-1），非默认字面无法精确预览——**设计已接受该限制**，需在信息区明确“当前字面” | 代码审查 + SPK-1 | ◐（有提示，但预览面≠所选面时未强提示） |

### 1.2 §5.2 字体信息

| ID | 设计引用 | 当前实现证据 | 真实缺口 | 验收方式 | 状态 |
|---|---|---|---|---|---|
| P2-META-1 | §5.2 名称组：PostScript、版本、设计师、厂商、许可、版权 | `metadata.rs:104-122` 全部读取；`ui/app.rs:1794-1805` 展示 | 无（字段齐全） | `cargo test`（Windows 元数据测试 `platform.rs:404-429`） | ✔ |
| P2-META-2 | §5.2「只有样式非常规才显示字体样式；完整名称≠family 才显示」 | `ui/app.rs:1794` 恒显示“完整名称”；无“字体样式”行 | ✗ 无条件显示 | 代码审查 | ✗ |
| P2-META-3 | §5.2 字体组：字重（带常规/粗体描述）、字形数量、每 em 单位、上/下伸部、嵌入权限、文件格式、字面序号 | `metadata.rs` 有 `weight?`/`units_per_em`/`ascender`/`descender`/`fs_type`/`format`/`face_index`/`face_count`；`ui/app.rs:1807-1825` 展示但**无字重**字段且无“常规/粗体”描述 | `FontMetadata` 无 `weight` 字段；无 `weightCn` 描述 | 单测 + 代码审查 | ◐ |
| P2-META-4 | §5.2 名称/字体分组展示 | `ui/app.rs:1781-1826` 单层平铺，无“名称/字体”分组标题 | ✗ 无分组 | 代码审查 | ✗ |
| P2-META-5 | §5.2 扩展：可变字体 axes、颜色字体、脚本/语言覆盖 | `metadata.rs` 无 `fvar`/COLR/CPAL/script 读取；`FontMetadata` 无相关字段 | ✗ 完全缺失 | 单测（可变字体 fixture） | ✗ |

### 1.3 §5.3 字符覆盖

| ID | 设计引用 | 当前实现证据 | 真实缺口 | 验收方式 | 状态 |
|---|---|---|---|---|---|
| P2-GLYPH-1 | §5.3「显示已覆盖 X/Y、进度条」 | `ui/app.rs:1627-1638` 仅一行 `字符覆盖 X / Y` 文本，无进度条 | ✗ 无进度条、无“已覆盖/缺 N”语义 | `nsh test` + 代码审查 | ◐ |
| P2-GLYPH-2 | §5.3「显示缺失字符方框（字符本身，不是徽章）」 | `Coverage.missing: Vec<char>` 已存在（`font.rs:167-173`），但 UI **从不渲染缺失字符**，只显示数量 | ✗ 未显示缺失字符 | `nsh test` 断言缺失字出现 | ✗ |
| P2-GLYPH-3 | §5.3「脚本用一行纯文字（拉丁字母、汉字、日文假名）」 | UI 无脚本分类逻辑 | ✗ 完全缺失 | 单测 Unicode script 分类 | ✗ |
| P2-GLYPH-4 | §5.3「统计自该样式的 N 条对白，去除特效标签；不含连字/变体」 | 字符收集 `ass.rs:231-260`（去 `{}`、`\N`/`\n`），但 `\h` 处理错误（见 §3.2） | ◐ 统计在，但 `\h` 误记为 `h` | 单测 | ◐ |
| P2-GLYPH-5 | §5.3「libass 逐字回退最多 10 face；VSFilter 依赖 FontLink」 | 只有单个 `fallback: Option<FontFace>`（`font.rs:114`），无逐字、无 10 face 上限语义 | ✗ 无逐字回退 | 单测 | ✗ |

### 1.4 §5.4 查找对比

| ID | 设计引用 | 当前实现证据 | 真实缺口 | 验收方式 | 状态 |
|---|---|---|---|---|---|
| P2-ENG-1 | §5.4「固定列出当前平台可用方式，逐行显示每种方式对当前字体的结果，当前项高亮」 | `ui/app.rs` **无查找对比面板**；只有工具栏 `backend_button`（`1010-1045`）在 `Platform`/`FontDb` 间切换 | ✗ 完全缺失 | `nsh test` | ✗ |
| P2-ENG-2 | §5.4 每行引擎：VSFilter GDI / libass+provider / DirectWrite / fontconfig | 无引擎枚举；`Backend` 仅 `Platform`/`FontDb`（`platform.rs:24-41`） | ✗ 引擎模型不足 | 代码审查 | ✗ |
| P2-ENG-3 | §3.3/§5.4「不可用项置灰并说明原因」 | `backend_button` 有 `disabled`（`platform.rs`/`ui/app.rs:1031`），但无“原因”文案 | ◐ | `nsh test` | ◐ |

### 1.5 §6 架构（P1 部分）

| ID | 设计引用 | 当前实现证据 | 真实缺口 | 验收方式 | 状态 |
|---|---|---|---|---|---|
| P1-ARCH-1 | §6.3 `FontProvider` 深模块窄接口 | `font.rs:484-490` trait 仅 `name`/`lookup`；`platform.rs:277-374` `ProviderSet` 封装 | 接口比设计更窄（无 `all_fonts`/`match_family`/`fallback_for`/`covers` 分离）——可接受，但引擎对比需要更多行为 | 代码审查 | ◐ |
| P1-ARCH-2 | §6.1/§6.2 模块分层（core 无 nsh 依赖；UI 读窄记录） | `core/*` 不 use `nsh`；`ui/model.rs` 纯记录；`ui/app.rs` 组合 | 无 | `cargo check` | ✔ |
| P1-ARCH-3 | §6.3 libass 打分与匹配语义 | 见 §2 对比：打分公式、fullname、逐字回退均不一致 | ✗（详见 §2） | 单测 | ✗ |
| P1-ARCH-4 | §6.4 并发/缓存（解析、枚举、cmap 在 spawn；generation 丢弃旧结果） | 枚举在 `ensure_provider`（同步，`ui/app.rs:697-717`）；元数据/预览在 `spawn`（`151-208`）；无 generation 版本号 | ◐ 无 generation；枚举在 UI 线程 | 代码审查 | ◐ |
| P1-ARCH-5 | §6.7 编码：BOM→UTF-16→严格 UTF-8→chardetng+encoding_rs | `encoding.rs:43-82` 完全一致 | 无 | `cargo test`（见 §4 切片 P） | ✔ |
| P1-ARCH-6 | §6.7 `.ass` 解析：Format 驱动、逗号字段、`[Fonts]` | `ass.rs:88-118` 分区；`138-204` Format 驱动；`105-116` `[Fonts]` | 逗号在 Fontname 内会错位（见 §3.1）；`\h` 误处理 | 单测（fixtures） | ◐ |

### 1.6 §7 视觉系统

| ID | 设计引用 | 当前实现证据 | 真实缺口 | 验收方式 | 状态 |
|---|---|---|---|---|---|
| P1-VIS-1 | §7.1 最小 14px | 全 UI 字号 ≥14（`ui/app.rs` 及 `theme.rs`） | 无 | 代码审查 | ✔ |
| P1-VIS-2 | §7.2 颜色 token（浅/深） | `ui/theme.rs:49-91` 覆盖所有状态色 | 无 | 代码审查 | ✔ |
| P1-VIS-3 | §7.3 图标用内联 SVG 而非字符/emoji | 当前用文字标签（“深色/浅色/—/＋”），无 emoji 图标；未引入 SVG 图标但有“A”字形 logo | ◐ 无 SVG 图标层（P1 可接受，P4 打磨） | 代码审查 | ◐ |
| P1-VIS-4 | §7.5 状态文字 + 小圆点，不只靠颜色 | `status_view`（`ui/app.rs:1454-1467`）圆点 + 文字 | 无 | 代码审查 | ✔ |
| P1-VIS-5 | §3.2 空结果不渲染表头/网格，紧凑空卡 | `table_view`（`ui/app.rs:1297-1317`）空时 `empty_table` | 无 | `nsh test` | ✔ |
| P1-VIS-6 | §3.2 多文件聚合“用于”列 + tooltip | `ui/app.rs:1435-1451`、`ui/model.rs:175-187` | 无 | 单测 `ui/model.rs:454-464` | ✔ |

### 1.7 §9 Phase 1–2 能力清单

| ID | 能力 | 当前实现证据 | 状态 |
|---|---|---|---|
| P1-CAP-1 | 窗口、拖放、文件对话框 | `ui/app.rs:241-262`（`on_file_drop`）、`681-695`（`pick_paths`）、`main.rs:17-29` | ✔ |
| P1-CAP-2 | `.ass` 解析（UTF-8/UTF-16/GBK；样式/事件/内嵌标记） | `ass.rs`、`encoding.rs` | ✔ |
| P1-CAP-3 | libass 模拟 + 平台 provider（DWrite/CoreText/fontconfig） | `font.rs`、`platform.rs`（详见 §2 差异） | ◐ |
| P1-CAP-4 | 表格/筛选/搜索/右栏字体信息/复制路径 | `ui/app.rs`、`ui/model.rs`、`ui/app.rs:1656-1684` | ✔ |
| P1-CAP-5 | 系统字体列表缓存与重建 | `platform.rs:349-363`、`ui/app.rs:860-886` | ✔ |
| P1-CAP-6 | ttf-parser 字体信息 | `metadata.rs` | ✔（缺可变/颜色/脚本扩展） |
| P2-CAP-7 | `register_font` 预览、字号/背景/示例 | `ui/app.rs:1536-1618` | ✔ |
| P2-CAP-8 | 字符覆盖（cmap）、缺失字符、字符集文字 | `font.rs` coverage 有；UI 显示见 §1.3 | ◐ |
| P2-CAP-9 | 查找对比 | 无 | ✗ |
| P2-CAP-10 | GDI（VSFilter）模式（仅 Windows） | 无（README 也承认） | ⊘（见 §5、§7） |

## 2. libass 行为对照（当前 `core/font.rs` / `core/platform.rs`）

### 2.1 参考实现（`ass_fontselect.c` / `ass_font.c`）

- **名字匹配优先级**：`find_font`（`ass_fontselect.c:709-811`）。对请求的每个 fullname：若 `matches_family_name`（`599-611`，含扩展 family）→ 用 `font_attributes_similarity` 打分；否则若 `matches_full_or_postscript_name`（`617-641`）→ **score = 0（立即命中）**。`n_fullname` 列表按优先级排序，一旦选中即停止（`774-776`）。
- **fullname vs PostScript 取舍**：`matches_full_or_postscript_name` 依据字体是否为 PostScript 轮廓（`check_postscript`，`585-594`）选择比较 fullname 还是 PostScript 名。
- **属性打分**：`font_attributes_similarity`（`651-673`）：
  - 斜体不匹配：请求斜体而候选非斜体 +1；请求非斜体而候选斜体 +4。
  - 字重：`a_weight = a.weight`；若 `req.weight > a.weight + 150` 且候选未被标记 Bold，则 `a_weight += 120`（伪粗体补偿）；`score += (73 * |a_weight - req.weight|) / 256`。
- **逐 face 字形检查**：`find_font:751-761` 对每个候选 face 调 `check_glyph(font, code)`（`701-707`），缺字则跳过该 face；否则选中。强调“同一 family 的不同变体覆盖可能不同”。
- **懒加载重试**：`select_font:850-862` 若 `name_match == false` 且无结果，调用 provider `match_fonts` 懒枚举该 family 后重试。
- **回退链**：`ass_font_select:885-942`：先按 family 选；失败用 `family_default`；再失败用 provider `get_fallback(codepoint)`；最后 `path_default`（默认字体）。
- **逐字回退**：`ass_font_get_index:708-773` 先在使用中的 face 找 glyph；找不到则 `add_face(fontsel, font, symbol)`（`499-550`）再选一个覆盖该码位的 face，最多 `ASS_FONT_MAX_FACES = 10`（`ass_font.h:37`）。
- **字重获取**：`ass_face_get_weight:605-633` 把 OS/2 `usWeightClass` 0–9 映射为 400/100/200/300/350/400/600/700/800/900；`0` 时按是否 Bold 给 400/700。
- **伪粗体/斜体**：`ass_font_get_glyph:806-811`：字面非斜体而 `desc.italic>55` → 斜体化；非 Bold 且 `desc.bold > face_weight+150` → 加粗。

### 2.2 当前实现

- 候选集 `candidates()`（`font.rs:353-366`）：只按 `families` 相等或 `post_script_name` 相等过滤；**不含 fullname**。
- 打分 `candidate_is_better`（`456-474`）以元组 `(missing_count, style_penalty, weight_penalty)` 比较：
  - `style_penalty` = `italic != request.italic`（对称 0/1，**无 1/4 非对称**）。
  - `weight_penalty` = `record.weight.abs_diff(requested_weight)`，`requested_weight` = Bold→700 否则 400（`452-454`，**无 73×Δ/256，无伪粗体 +120**）。
- 覆盖 `coverage()`（`368-384`）对整段 `chars` 统计缺字数；选择时**先按缺字最少**再用样式/字重（与 libass 相反：libass 先名字/属性打分，再逐 face 字形检查）。
- 回退 `fallback_for()`（`386-402`）：只取 fontdb `SansSerif` 单一 face；**无逐字、无多 face、无 10 上限**。
- 平台 provider `lookup_native`（`platform.rs:100-198`）：`select_family_by_name` → 族内逐 handle 用缺失数/样式/字重选优（`126-139`）；无 fullname/PostScript 全局匹配；`fallback_face` 只取 `FamilyName::SansSerif`（`200-211`）。

### 2.3 差异清单（需修正项）

| # | 差异 | libass | 当前 | 影响 |
|---|---|---|---|---|
| D1 | 斜体打分 | 1 / 4 非对称 | 0 / 1 对称 | 选择偏好不同 |
| D2 | 字重打分 | `73*|Δ|/256` + 伪粗体 +120 | `abs_diff` | 字重档位选择不同 |
| D3 | fullname 匹配 | 支持（且 PostScript/轮廓区分） | 未实现 | 全名请求落空→误判“未安装” |
| D4 | 打分与字形检查顺序 | 先名字/属性分，再逐 face 查字形，命中即止 | 先缺字最少，再属性 | 同族变体选择不同 |
| D5 | 逐字回退 | 逐码位追加 face，最多 10 | 单回退 face | 缺字结论/回退面不精确 |
| D6 | 默认回退链 | family_default → get_fallback(code) → path_default | 单一 SansSerif | “替换/未找到”语义偏差 |
| D7 | 本地化 family | family 列表含本地化名 | fontdb `families` 含本地化，但 `candidates()` 已用；平台 provider 仅精确族名 | 平台 provider 本地化名匹配弱 |
| D8 | provider 懒枚举重试 | match_fonts | 无 | 首次未命中 family 无法补 |

> 结论：当前实现是“可用近似”，与 libass 在 D1–D6 上**有实质行为差异**，会产生不同的 family 内选面、全名匹配与缺字回退结论。README 不应声称 libass 保真。

## 3. 解析/编码细节审计

### 3.1 Style 逗号字段
`ass.rs:195-204 split_fields` 用 `splitn(count, ',')` 从左切。假设 Fontname 含逗号（设计 §6.7 明确“字体名里可能有逗号，少见”），字段整体右移，Encoding 取到错误值或解析失败。Dialogue 的 Text 是最后一列，`splitn` 正确（`ass.rs:170-193`）。

### 3.2 `\h`
`ass.rs:231-260 dialogue_chars`：遇 `\` 取下一个字符，若“非空白且非 N/n”则计入。`\h`（ASS 硬空格 U+00A0）会被当成字母 `h` 计入，制造不存在的“缺字”。`\N`/`\n` 已正确跳过；`\,`/`\;`/`\{`/`\}` 等转义应保留字面字符。

### 3.3 编码
`encoding.rs:43-82`：BOM → UTF-8 BOM 严格解码；UTF-16LE/BE → `decode_utf16`（`84-108`）；无 BOM 先严格 UTF-8；否则 `chardetng`（`Iso2022JpDetection::Deny`）+ `encoding_rs`。与 §6.7 一致。需用真实 GBK/Big5/Shift-JIS 字节验证检测是否稳定（见 §4 切片 P）。

## 4. 关键未知项 spike（命令 / 观察数据 / 推荐）

### SPK-1 本机字体索引与 lookup 耗时、TTC 多字面行为

工具：临时独立 crate（`fontdb 0.24` + `ttf-parser 0.25`，`cargo run --offline`，数据采集后已移除），Windows 11 本机。

观察数据（Windows 11，本机）：
```
fontdb load_system_fonts: 928.3365ms
fontdb face count: 1015
query Arial:               115.8µs -> Arial
query Microsoft YaHei:      85.3µs -> Microsoft YaHei
query SimSun:               77.2µs -> SimSun
query Times New Roman:      77.2µs -> Times New Roman
query Noto Sans CJK SC:     75.7µs -> MISS
query Meiryo:               98.9µs -> Meiryo

=== msyh.ttc === fonts_in_collection: 2
  face[0] family="Microsoft YaHei"    full="Microsoft YaHei"    ps="MicrosoftYaHei"
  face[1] family="Microsoft YaHei UI" full="Microsoft YaHei UI" ps="MicrosoftYaHeiUI"
=== simsun.ttc === fonts_in_collection: 2
  face[0] family="SimSun"  face[1] family="NSimSun"
=== cambria.ttc === fonts_in_collection: 2
  face[0] family="Cambria" face[1] family="Cambria Math"
```
结论/推荐：
- 全量索引约 0.93s、1015 face 可接受（一次性，缓存在进程内）。单次 family lookup 75–116µs，满足交互。
- TTC 同名文件多字面（msyh.ttc=YaHei/YaHei UI），**字体名不同、face index 不同**。
- 结合源码（SPK-2）：`register_font(data)` 只 `Face::parse(data, 0)` 取 face 0 family。因此预览 msyh.ttc 时 family 返回 `Microsoft YaHei`（face 0）；请求 “Microsoft YaHei UI”（face 1）无法用返回 family 精确渲染。**推荐**：预览保留“注册整文件 + 提示当前字面”；在字体信息里当 `face_index != 0` 时明确“预览可能为集合默认字面”。精确到字面预览需 `ttf-parser` 轮廓 + Canvas（P4，不在本轮）。

### SPK-2 `register_font` 对 TTC/多字面的实际行为（源码判定）

证据：
- `<nsh-core 0.7.2>/src/element/ambient.rs:1012` `register_font(data: impl Into<Vec<u8>>) -> Answer<Result<String,String>>`——**只接收字节，无 face index**。
- `<nsh-platform-windows 0.7.2>/src/text.rs:2270-2283` 平台 `register_font`：`ttf_parser::Face::parse(data, 0)` 只校验/取名 face 0；`add_font(data)`。
- `<nsh-platform-windows 0.7.2>/src/text.rs:177-257` `add_font`：`IDWriteFontSetBuilder::AddFontFile(&file)`（整文件加入集合，集合字体可能曝露面），同时 `AddFontMemResourceEx` 给 GDI，且该处 `Face::parse(data, 0)` 只取 face 0 的 family 给 GDI 家族集合。
推荐：见 SPK-1。**能由实验判定，无需反问**。

### SPK-3 `on_file_drop` 与 tabs / dialog API 能力（源码判定）

证据：
- `<nsh-core>/src/element/builder.rs:1841` `on_file_drop(listener: impl IntoListener<events::FileDropEvent>)`；`events.rs:16-33` `FileDropEvent { uris: Vec<String>, mime_types: Vec<String>, page_position: Option<Point>, files: Vec<PickedFile> }`。桌面端 `uris` 为 `file:` URL。当前已用 `file_url_path` 解析（`ui/app.rs:248-257`）。
- `tabs`：`nsh-base 0.7.2/src/tabs.rs:167` 有 `#[component] Tabs(TabsProps)`（`97-123` props：orientation/indicator/accessibilityLabel/children）+ `Tab`。但它是 nsh-base 的 `#[component]` 风格，**app 当前只依赖 `nsh-core`**，未依赖 `nsh-base`。
- `dialog`：`nsh-base 0.7.2/src/navigation.rs:38 pub fn dialog() -> Modal`；`nsh-core element/ambient.rs:672` 有 `dialog(Dialog)` 调用（`nsh-core ops.rs:3404 struct Dialog`）。
推荐：
- 拖放：能力充分，沿用现状。
- 右栏三页签（字体信息/字符覆盖/查找对比）：**不引入 nsh-base 依赖**，用与现有 `mode_button`（`ui/app.rs:1047-1080`）一致的轻量分段按钮 + signal 切换；符合 §5 信息架构且零新依赖。
- 打包对话框属 P3，本轮不建 modal；打包仍走工具栏动作（现状 `pack_fonts` `ui/app.rs:888-927`）。

### SPK-4 GDI 文件反查可行性（注册表 + ttf-parser 判定）

工具：PowerShell 读 `HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts`。

观察数据：
```
registry font entries: 225
Arial (TrueType)                                   -> arial.ttf
Cambria & Cambria Math (TrueType)                  -> cambria.ttc
Microsoft YaHei & Microsoft YaHei UI (TrueType)    -> msyh.ttc
SimSun & NSimSun (TrueType)                        -> simsun.ttc
Meiryo & Meiryo Italic & Meiryo UI & Meiryo UI Italic (TrueType) -> meiryo.ttc
（无重复 Value；一个 TTC 值里合并多个字面名）
```
结论：
- 反查“face 名 → 文件”可行：注册表（含 `HKCU` 每用户安装）给出 标签→文件名。
- **但注册表不提供 face index**：一个 TTC 的多个字面合并在一个值里（`Microsoft YaHei & Microsoft YaHei UI -> msyh.ttc`）。要得到具体 index，必须用 `ttf-parser` 打开文件、把 family 名匹配到 index。
- GDI 本身不暴露路径，且会静默替换，`GetTextFaceW` 拿到的实际 face 名再反查会遇“同名多文件/多字面”歧义，必须标“反查结果”。
- 本仓库 `libssf` 快照的 `Renderer.cpp` 实际用 `lfCharSet = DEFAULT_CHARSET`（`166`），非 `Encoding`，与经典 VSFilter（按 Encoding→charset）不同；且快照中未出现 `GetTextFaceW`（`FontWrapper.cpp` 只 `GetTextMetrics`）。见 §5。

## 5. VSFilter / GDI 语义审计（`Renderer.cpp` / `FontWrapper.cpp`）

证据：
- `Renderer.cpp:164-176` 构造 `LOGFONT`：`lfCharSet = DEFAULT_CHARSET`、`lfFaceName = style.font.face`、`lfHeight`、`lfWeight`、`lfItalic`、`lfUnderline/lfStrikeOut`、`lfOutPrecision = OUT_TT_PRECIS`、`lfPitchAndFamily = DEFAULT_PITCH|FF_DONTCARE`。
- `Renderer.cpp:178-189` `m_fc.Create(m_hDC, lf)`；失败则 `lfFaceName = "Arial"` 再建，再失败 `ASSERT(0)` 继续——**GDI 几乎总能选到字体，缺字体表现为静默替换**。
- `Renderer.cpp:750-778 FontCache::Create`：以 `(face,height,weight,italic/underline/strike)` 为 key，`CreateFontIndirect(&lf)`（快照此处有 `if (hFont) { ASSERT(0); return NULL; }` 的反常分支，属该裁剪仓库缺陷，不代表上游语义）。
- `FontWrapper.cpp:27-45` `SelectFont` + `GetTextMetrics`；**无 `GetTextFaceW`**（上游 classic VSFilter 用 `GetTextFaceW` 取实际 face 名后反查）。
- 经典语义（设计 §6.3/§5.4）：`lfCharSet = Encoding` 映射，charset 优先；`GetTextFaceW` 得实际 face 名；文件为**反查**结果，同名/别名/多 face 不确定。

与本项目冲突点：
- 设计 §6.3 说 `lfCharSet = Encoding`，而本仓库 `libssf` 快照写死 `DEFAULT_CHARSET`。二者语义不同（Encoding→ANSI_CHARSET/GB2312/… vs 系统默认）。若实现 VSFilter 模式需明确以哪个为准。
- GDI“几乎总能选到”，所以 VSFilter 模式下“未找到”会退化为“替换/别名”，UI 不得显示红色“未找到”。

## 6. 需你决定（产品/偏好，非实验可判定）

| 选项 | 说明 | 利 | 弊 | 我的推荐 |
|---|---|---|---|---|
| VSFilter/GDI 模式本轮是否实现 | 用 `CreateFontIndirectW`+`GetTextFaceW` 选面后反查文件 | 覆盖 Windows 主要播放器语义；满足 §5.4 对照 | 需 Windows-only 依赖（`windows` crate）+ FFI；反查不确定；与 libssf 的 `DEFAULT_CHARSET` 冲突需定口径 | **本轮不实现**，按 P2 完成度记录缺口与前置条件；理由见 §7。若你要本轮实现，请确认：以 `Encoding→charset`（经典）还是 `DEFAULT_CHARSET`（本仓快照）为准 |
| 是否引入 `nsh-base` 依赖 | 用其 `Tabs` 组件做右栏页签 | 标准 WAI-ARIA tab 行为 | 增加依赖面；当前仅依赖 nsh-core | **不引入**，用轻量分段按钮 |
| 全名/PostScript 匹配的广度 | fontdb 不暴露 fullname，需读 name 表建索引（成本） | 匹配更贴近 libass | 启动或首次命中变慢 | 在**平台 provider（默认 DWrite/CoreText）做全名匹配**；fontdb 后备保留 family+PostScript，并在 README 记录 fontdb 无 fullname 索引的限制 |

## 7. 切片计划（按风险高→低，先失败测试后实现）

- **切片 P（解析/编码）**：为 GBK/Big5/Shift-JIS/UTF-16/BOM/V4/V4+/逗号字段/`[Fonts]` 建真实 fixture + 测试；先跑失败；修 `\h`、逗号 Fontname。
- **切片 M（字体匹配）**：新建纯 `core/matching.rs` 实现 libass 打分（D1/D2）、全名/PostScript 语义（D3）、逐 face 字形检查（D4）；先以 golden 数值失败，再修正；平台 provider 接入全名匹配；逐字回退（D5）改为多 face 聚合（≤10），回退链（D6）。
- **切片 U（P2 UI）**：右栏三页签：字体信息（分组 + 条件行 + 扩展）、字符覆盖（进度条 + 缺失字符方框 + 脚本文字）、查找对比（引擎行 + 当前高亮 + 不可用原因）。用 `nsh test`/单测覆盖核心逻辑。
- **切片 G（GDI/VSFilter）**：**本轮不实现**（见 §6）；在 `app/README.md` 写清缺口与后续条件，不静默省略。

## 8. 检查与阻塞（运行记录）

全部在 `app/` 执行；`scripts/check.ps1`（仓库根）串联 fmt/check/clippy/test/doc/`nsh check`/`nsh test`/deslop，本轮全部通过：

- `cargo fmt --check` ✔
- `cargo check --all-targets --all-features --locked` ✔
- `cargo clippy --all-targets --all-features --locked -- -D warnings` ✔
- `cargo test --all-features --locked` ✔（37 lib + 5 font_matching + 7 parsing = 49）
- `RUSTDOCFLAGS=-D warnings cargo doc --no-deps --all-features --locked` ✔
- `nsh check` ✔（`✓ checked nsh-app-assf`）
- `nsh test` ✔（`50 tests: 50 passed, 0 failed`，含 `App.test.tsx` 无头 UI 测试）
- `deslop-please --lang rust` ✔（`deslop-please: ok`）
- `cargo deny check` ✔（advisories/bans/licenses/sources ok）
- `cargo audit`：按 `docs/supply-chain.md` 记录的三条传输依赖 advisory 忽略后 ✔（仅 `sha2 0.11.2 yanked` warning）；裸跑会因 `RUSTSEC-2026-0620`（`curve25519-dalek`，经 `nsh-updater` 传输）报 1 漏洞，属既有传输依赖，本轮未新增任何依赖。
- `cargo machete` ✔（无未使用依赖）

`nsh` 0.7.2 位于 `%LOCALAPPDATA%\nsh\bin\nsh.exe`（不在 PATH；`check.ps1` 已处理该回退）。

## 9. 本轮实现与验收证据表

本轮按 §7 的切片落地了 P（解析/编码）、M（字体匹配）、U（P2 UI）；G（GDI/VSFilter）按 §6 决定**不在本轮实现**并记录缺口。以下为最终验收状态与证据。

| 条目 | 最终状态 | 测试 / 命令证据 | 观察结果 |
|---|---|---|---|
| P1-ARCH-5 编码 BOM/UTF-16/GBK/Big5/Shift-JIS | ✔ | `tests/parsing.rs`（gbk/big5/shiftjis/utf16le_bom/utf8_bom fixtures）+ `core::encoding` 单测 | 7/7 fixture + 6 encoding 单测通过；真实 GBK/Big5/Shift-JIS 字节全部正确解码 |
| P1-ARCH-6 解析（V4/V4+、逗号字段、`[Fonts]`、`\h`） | ✔ | `tests/parsing.rs::v4_ssa_fixture/comma_in_fontname_fixture`、`core::ass::tests::comma_in_fontname_keeps_columns/hard_space_escape_is_not_a_glyph` | 逗号 Fontname 收回到正确列；`\h` 不再计为字母；V4/V4+ 均解析 |
| P1-ARCH-3 libass 打分（斜体 1/4、字重 73*Δ/256、伪粗 +120） | ✔ | `core::matching::tests::italic_mismatch_is_asymmetric/weight_penalty_follows_73_over_256/full_name_counts_for_truetype_and_postscript_only_for_cff` | 数值与 `ass_fontselect.c:651-673` 一致（例：粗体×400→51，700→0） |
| P1-ARCH-3b fullname/PostScript 语义（D3） | ◐ | `matching::matches_full_or_postscript` 单测；`tests/font_matching.rs::ttc_second_face_resolves_by_its_own_family` | 平台 provider（DWrite/CoreText）在解析出的 family 内按全名匹配；fontdb 无 fullname 索引（见 §9 缺口） |
| P1-CAP-3 libass 模拟 + 平台 provider | ◐ | `cargo test`；`tests/font_matching.rs` 5 项 | family/full/PS 名称语义与打分修正到位；单 face 回退而非逐字 ≤10 face（见缺口） |
| P2-META-1 名称组 | ✔ | `core::metadata` + `nsh test`；`metadata.rs:73-123` | PostScript/版本/设计师/厂商/许可/版权齐全 |
| P2-META-2 条件行（字体样式/完整名称） | ✔ | `inspector.rs::metadata_groups`；代码审查 | 非常规体才显示“字体样式”，完整名≠family 才显示“完整名称” |
| P2-META-3 字体组（含字重描述） | ✔ | `metadata.rs` 新增 `weight`；`inspector.rs::metadata_groups/weight_cn` | 字重 `{n}（常规/粗体…）`、字形/UPM/升降部/嵌入/格式/字面齐全 |
| P2-META-4 名称/字体分组 | ✔ | `inspector.rs::meta_group` | 名称 / 字体 / 扩展三组渲染 |
| P2-META-5 可变字体 / 颜色字体 / 脚本覆盖 | ✔ | `metadata.rs` 新增 `is_variable/color_font/scripts`（`ttf-parser` `fvar`/`colr`/代表字判定） | 三者在“扩展”组显示 |
| P2-GLYPH-1 已覆盖 X/Y + 进度条 | ✔ | `inspector.rs::coverage_tab`；`nsh test` 编译/渲染 | 摘要 + 进度条 |
| P2-GLYPH-2 缺失字符方框（字符本身）+ U+ 提示 | ✔ | `inspector.rs::char_chip` | 最多 80 个字符块，溢出 `+N`，tooltip `U+XXXX` |
| P2-GLYPH-3 脚本文字一行 | ✔ | `core::script` 单测（`script_line_orders_and_joins` 等） | “拉丁字母、汉字、日文假名…” |
| P2-GLYPH-4 统计口径（去标签、`\h`） | ✔ | `core::ass::tests` + `tests/parsing.rs` | 去除 `{...}`、`\N/\n/\h` 不计入字形 |
| P2-GLYPH-5 逐字回退 ≤10 face | ◐ | `core::font` 单 face 回退；`tests/font_matching.rs::arial_glyph_gap_reports_missing_and_fallback` | 缺失字精确；回退为单个最佳 face，而非逐码位多 face（见缺口） |
| P2-ENG-1 查找对比面板（逐引擎 + 当前高亮） | ✔ | `platform::ProviderSet::compare` + `inspector.rs::engines_tab/engine_row` | 列出 libass（当前平台）、fontdb、VSFilter 及其余平台，当前项高亮 |
| P2-ENG-2/3 不可用项置灰 + 原因 | ✔ | `EngineOutcome{available,note}` | “当前平台不可用”+原因 |
| P1-VIS-1/2/4/5/6、P1-CAP-1/2/4/5、P2-PREV-1..5 | ✔ | `nsh test`（`App.test.tsx`）+ 既有单测 + 代码审查 | 无回归；50 项 `nsh test` 全过 |
| P2-CAP-10 GDI/VSFilter 模式 | ⊘ | 见 §5/§6；`app/README.md` 记录缺口 | 本轮不实现，原因与后续条件已记录 |

### 9.1 未完成项、原因与下一步

- **逐字回退 ≤10 face（D5/P2-GLYPH-5）**：当前返回“单个最佳回退 face”。原因：需按码位跨字体聚合 face 集并限制 10 个，涉及对全量 face 逐一查 cmap 的性能预算与缓存设计。下一步：在 `core::font` 增加 `glyph_faces(missing) -> Vec<FontFace>`（贪心覆盖 + 上限 10 + `(path,index)` 去重），并以 `nsh test` 覆盖多 face 场景。
- **fontdb 全名匹配（D3/D7）**：fontdb 0.24 的 `FaceInfo` 只暴露 family 与 PostScript 名，不暴露 full name。原因：为避免启动期对 ~1015 个字体文件重复读 name 表（SPK-1 实测全量装配 ~0.93s，再读 name 表会显著变慢）。下一步：在 `SystemFontProvider::load` 增量构建并缓存 `id -> full_names`（可用 `with_face_data` + 惰性/后台），或在首次全名未命中时懒建。
- **GDI/VSFilter（P2-CAP-10）**：**决策已定（下轮实现）**——见 §10。用户已确认：以经典 VSFilter 的 `Encoding→charset` 为准，并批准为 GDI 引入 Windows-only 依赖（`windows` crate + FFI）。本轮（P1/P2 主体）不实现，但方案与约束已写清（§10），不静默省略。
- **可变字体轴向控制**：仅显示是否可变，未展开各轴范围（P4 项，设计本就不在 P2 强制）。

## 10. 决策记录（2026-12-01）与下轮 GDI/VSFilter 实施设计

### 10.1 已定决策

1. VSFilter/GDI 模式：**下轮实现**（本轮 P1/P2 主体不含）。
2. 字符集：以**经典 VSFilter 的 `Encoding→charset`** 为准（不是本仓 `libssf` 快照的 `DEFAULT_CHARSET`）。
3. **批准引入 Windows-only 依赖**（`windows` crate + FFI）用于 GDI。

### 10.2 关键约束：`unsafe_code = "forbid"`

`app/Cargo.toml` 的 `[lints.rust] unsafe_code = "forbid"` 是**不可覆盖**的硬性规则，因此**不能**在 `nsh-app-assf` 内直接写 `unsafe {}` 调用 GDI FFI，也不能削弱该 lint 表。

下轮方案：新增一个**仅 Windows 构建的小型安全包装 crate**（如 `app/gdi-font/`，作为 app 的 `cfg(windows)` 依赖），在其内部完成 `unsafe` FFI，对外只暴露安全函数，例如：

```rust
// gdi-font（仅 windows）对外安全 API
pub fn select_face(family: &str, charset: u8, weight: u16, italic: bool) -> Option<String>;
```

- `nsh-app-assf` 侧保持 `unsafe_code=forbid` 不变，只调用 `gdi-font` 的安全函数。
- `gdi-font` 单独设定 lint 并记录内部 `unsafe` 的 reason（或在该 crate 内局部 `#![allow(unsafe_code)]` 并写入 `docs/deslop.md`/`docs/lint-exceptions.md`），不污染主 crate 的 lint 表。
- 该依赖放在 `[target.'cfg(target_os = "windows")'.dependencies]`，macOS/Linux 不引入。

### 10.3 `Encoding→charset` 映射（ASS Encoding 即 Windows charset 字节）

| ASS Encoding | Windows charset | 常量 |
|---|---|---|
| 0 | 0x00 | ANSI_CHARSET |
| 1 | 0x01 | DEFAULT_CHARSET |
| 2 | 0x02 | SYMBOL_CHARSET |
| 128 | 0x80 | SHIFTJIS_CHARSET |
| 129 | 0x81 | HANGUL_CHARSET |
| 130 | 0x82 | JOHAB_CHARSET |
| 134 | 0x86 | GB2312_CHARSET |
| 136 | 0x88 | CHINESEBIG5_CHARSET |
| 161 | 0xA1 | GREEK_CHARSET |
| 162 | 0xA2 | TURKISH_CHARSET |
| 163 | 0xA3 | VIETNAMESE_CHARSET |
| 177 | 0xB1 | HEBREW_CHARSET |
| 178 | 0xB2 | ARABIC_CHARSET |
| 186 | 0xBA | BALTIC_CHARSET |
| 204 | 0xCC | RUSSIAN_CHARSET |
| 222 | 0xDE | THAI_CHARSET |
| 238 | 0xEE | EASTEUROPE_CHARSET |
| 255 | 0xFF | OEM_CHARSET |
| 其他/负值 | 0x01 | DEFAULT_CHARSET（自动） |

### 10.4 GDI 选择与文件反查流程

1. 构造 `LOGFONTW`：`lfFaceName = request.family`，`lfCharSet = charset(encoding)`，`lfWeight = bold?700:400`，`lfItalic`，`lfHeight = -48`，`lfOutPrecision = OUT_TT_PRECIS`，`lfQuality = ANTIALIASED_QUALITY`，`lfPitchAndFamily = DEFAULT_PITCH|FF_DONTCARE`。
2. `CreateFontIndirectW` → `SelectObject` → `GetTextFaceW` 得到 GDI **实际选中**的 face 名 → `DeleteObject`。
3. 反查文件：用现有 `font-kit` `SystemSource` 对实际 face 名 `select_family_by_name` → 逐面按 weight/italic 选最佳 → 取 `(path, index)`；失败回退注册表 `HKLM/HKCU \...\CurrentVersion\Fonts` 的「标签→文件」+ `ttf-parser` 解析 index。**结果一律标注“反查”。**
4. 状态语义（设计 §4）：GDI 几乎总能选到字体，故**不出现红色“未找到”**；`request.family ≠ 实际 face` → 别名/替换；覆盖不足 → 缺字（依赖 GDI FontLink，随机器变化）。

### 10.5 边界与验收

- 保持 `FontProvider` 深模块：新增 `Backend::Gdi`（仅 `cfg(windows)` 可用），在 `ProviderSet` 内接入；`ProviderSet::compare()` 在 Windows 增加一条可用的 VSFilter 行，其余非 Windows 平台仍显示“仅 Windows”。
- 测试（下轮）：`cfg(windows)` 单测——`Arial→arial.ttf` 反查成功、请求不存在字体仍返回某 face 且标“替换”、`Encoding→charset` 映射 golden；`nsh test` 覆盖切换到 GDI 后端后的 UI 文案；`ProviderSet::compare` 含 VSFilter 行。
- 全部完成后按 AGENTS 重跑 `scripts/check.ps1` 与 `scripts/check-full.ps1`。


## 11. Closure (P1/P2/P3, 2026-12-01)

The following §9.1 gaps are no longer open:

- **D5 / P2-GLYPH-5**: `core::fallback` now builds the ordered face list libass
  uses: the main face plus up to nine appended faces, with unresolved
  characters preserved. `tests/golden/libass/ten_faces.json` is the external
  proof: libass appends 9 faces and leaves U+1820/U+12CD unresolved; ASSF
  matches the same sequence and the same unresolved set.
- **D3 / D7**: `fontdb` now builds a full-name index from each face's `name`
  table at load (245–350 ms for 1015 faces). The platform provider's first name
  miss asks DirectWrite metadata through `app/gdi-font` and caches the result;
  it does not walk every face. The `arial_full_name` libass golden covers the
  full-name path.
- **D8**: `PlatformProvider::find_face_cached` is the lazy `match_fonts` retry;
  `fontdb` resolves full names through the eager index.
- **D6**: both providers have a default family (`Arial` on Windows), then the
  provider fallback (`DirectWrite` `MapCharacters` for the platform provider,
  a script→family heuristic for `fontdb`), then unresolved. The missing-family
  libass golden checks the default-then-YaHei-UI sequence.
- **P2-CAP-10 / GDI**: classic `Encoding→charset` VSFilter/GDI selection is
  implemented in `app/gdi-font` and exposed as `Backend::Gdi`; the GDI golden
  test checks six native selections, localized names, and reverse-resolved
  files. GDI has no per-glyph FontLink plan; that provider difference is locked
  by `gdi_has_no_per_glyph_fontlink_plan`.
- **P2-META-5**: variable axes are read from `fvar` and shown as ranges; the
  Bahnschrift golden cross-checks them with fontTools.
- **P3**: the packer now has the dialog/result page, copy/ZIP, reproducible
  manifest, conflict policy, `[Fonts]` extraction, long-path/zip-slip/read-only/
  disk-full failure paths. Evidence is in `docs/p1-p3-acceptance.md` §3.

Still intentionally out of scope: P4 (comparison mode, subsetting,
virtualization, per-axis preview controls). Import/analysis remains on the UI
thread because nsh's platform font source is not `Send`; the measured provider
load is 230–263 ms and async detail jobs use a generation token. This is a
recorded performance budget, not a claim of background work.

## Measured: keep the `FaceCache` file bytes

`FaceCache` holds parsed font file bytes for the process lifetime. This was
questioned — a Windows API (`IDWriteFont::HasCharacter`) can answer coverage
without any cache — and then measured. **Keep the cache.**

Same machine, `tests/perf_probe.rs`, `--test-threads=1`, release:

| Design | Resident font bytes | Cold lookup | Warm lookup |
|---|---|---|---|
| Cache bytes (current) | 81.2 MB / 14 files | 36 ms | 5 ms |
| Cache answers only, re-read per ask | 0 MB | 119 ms | 8 ms |

Dropping the bytes saves 81 MB but makes a cold lookup 3.3x slower, because
`std::fs::read` of a CJK face costs 7–17 ms while everything downstream is
cheap: `ttf_parser::Face::parse` is 0.008–0.063 ms and 100 `glyph_index`
queries are 0.01–0.04 ms. The API path is not cheaper either — DirectWrite
`fallback_family` costs 0.01–0.12 ms per character, the same order as a cache
hit. **The file read is the only cost that matters, so the bytes are exactly
what the cache should hold.**

The 81 MB is a real cost and the reason it is paid is fan-out: one lookup over
four families touched 14 font files. A bounded/LRU byte cache would cap this
without giving up the read saving; it is not implemented.

## Measured: DirectWrite name lookup

`find_face` used to walk every family and every face, fetching three localized
strings per face, and then walk again for PostScript names. On a zh-CN system
it also **never matched any CJK font**: DirectWrite reports the family as
`宋体` and the English `SimSun` appears in no DirectWrite string, only in the
file's name table.

`find_face` now asks DirectWrite's own family index first
(`IDWriteFontCollection::FindFamilyName`, exposed by `dwrote` as
`font_family_by_name`). Only a name that is not a family falls through to face
metadata, and that fallback is now one pass instead of two.

Measured on the same machine, release:

| Request | Before | After |
|---|---|---|
| `SimSun` | 2775 ms, `None` | 32 ms, `宋体` |
| `Microsoft YaHei` | ~2.5 s, `None` | 15 ms, `微软雅黑` |
| `Arial` | ~2.5 s at the fallback | 1.5 ms |
| unknown family | 2517 ms | 1656 ms |

The family index matches every localized name, so English and localized
requests resolve to the same file; `directwrite_family_index_resolves_localized_and_english_names`
locks that. A genuine miss still costs one metadata pass, because an unknown
name may be a full or PostScript name and only per-face strings answer that.
