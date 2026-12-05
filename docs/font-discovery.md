# 系统字体查找：xy-VSFilter 与 libass 对比分析

> 分析基线（浅克隆，仅作参考）：
>
> - **xy-VSFilter**（pinterf fork）：`4911cac`，2026-03-25
> - **libass**：`841c525`，2026-11-21
>
> 两个仓库与各自的 `.codegraph/` 索引均已在根 `.gitignore` 中忽略。本文所有 `path:line` 都相对于各自的仓库根目录。

---

## 0. 结论速览

| | xy-VSFilter | libass |
|---|---|---|
| 找字体的主体 | **Windows GDI**（`CreateFontIndirect` → 字体映射器） | **libass 自己的 FontSelector + 平台 provider** |
| 是否维护字体数据库 | 否 | 是（`ASS_FontInfo[]`，含 family/fullname/PS name/weight/style/path/index/字形覆盖） |
| 是否检查字形覆盖 | 否 | 是（每个 face 都可通过 provider 查 codepoint） |
| 缺字回退 | 无显式逻辑，交给 GDI（`.notdef` 或系统 FontLink） | 按 codepoint 逐字追加 face，最多 10 个 face/字符串 |
| 跨平台 | 仅 Win32 | Linux/BSD（fontconfig）、Windows（DirectWrite，可选 fontconfig）、macOS/iOS（CoreText） |
| 关键差异 | 依赖系统“猜”字体 | 自己“算”字体，平台只负责枚举与取数据 |

一句话：**VSFilter 把“找字体”外包给了 GDI；libass 把“找字体”抽象成了可插拔的字体提供者，并自己实现匹配与逐字回退。**

---

## 1. libass：平台无关的字体选择器

### 1.1 总体结构

```
ASS 样式 / \fn 标签
        │  family, bold, italic, vertical
        ▼
ass_font_get_index()                 ← 先查该 ASS_Font 已有的 face（≤10）
        │ 缺字
        ▼
ass_font_select()                    ← 回退链
        ├─ select_font(请求 family) ──► find_font() ──► font_infos[]（名称 + 样式打分 + 字形覆盖）
        │        └─ 未命中 ──► default provider.match_fonts(name) 懒加载 ──► 重试
        ├─ select_font(default_family)
        ├─ default provider.get_fallback(family, codepoint)
        └─ default_font 文件路径（最后兜底）
        │
        ▼
provider 返回 path 或内存流 ──► FreeType（FT_New_Face / FT_Open_Face）──► HarfBuzz
```

核心抽象在 `libass/ass_fontselect.h:158-168` 的 `ASS_FontProviderFuncs`：`get_data`、`check_postscript`、`check_glyph`、`destroy_font`、`destroy_provider`、`match_fonts`、`get_substitutions`、`get_fallback`、`get_font_index`。平台相关的一切（枚举、名称、字符集、字形覆盖、字体数据）都通过这组回调进入同一个选择器。

### 1.2 数据库条目

`ASS_FontInfo`（`libass/ass_fontselect.c:55-83`）保存：

- `families[]` / `fullnames[]`：本地化名称列表（UTF-8），可能有多个
- `postscript_name`：唯一名，也用于在 TTC 中定位 face
- `style_flags`（斜体/粗体）与 `weight`（TrueType 100–900）
- `path` + `index`，或内存字体流（`path == NULL` 时用 provider 的 `get_data`）
- `extended_family`：排版家族（如 "Arial Black" 的 extended family 是 "Arial"），用于回退时仍留在同一超级家族
- `provider`、`priv`：回调上下文

`ASS_FontSelector`（`libass/ass_fontselect.c:85-104`）持有全局 `font_infos` 数组、默认 provider、内嵌字体 provider、默认 family / 默认字体路径。

所有 provider 最终都调用 `ass_font_provider_add_font()`（`libass/ass_fontselect.c:384`）。如果 provider 没有提供 `families`，它会用 FreeType 打开字体文件，读取 SFNT `name` 表（family/fullname）并计算 weight/style flags（`libass/ass_fontselect.c:393-431`、`:253-351`）。因此**名称元数据是统一的，平台只提供“有哪些字体、数据在哪、覆盖哪些字”**。

### 1.3 选择算法（路径无关的部分）

1. **按字形请求字体**：渲染时每个字符调用 `ass_font_get_index()`（`libass/ass_font.c:708`）。它先遍历该 `ASS_Font` 已加载的 face；找不到字形就调用 `add_face()`（`libass/ass_font.c:741`）再加载一个 face，`ASS_FONT_MAX_FACES` 限制为 10（`libass/ass_font.h:37`）。这就是 libass 的**逐字符回退**。
2. **进入选择器**：`ass_font_select()`（`libass/ass_fontselect.c:885`）依次尝试：
   1. 请求的 family；
   2. 初始化时给的 `default_family`；
   3. 默认 provider 的 `get_fallback(priv, lib, family, codepoint)`；
   4. 初始化时给的 `default_font` 路径。
3. **名称 + 样式匹配**：`select_font()`（`:813`）先让 provider 做 `get_substitutions`（如 `sans-serif → Arial`），然后进入 `find_font()`（`:709`）：
   - 候选名按优先级遍历；每个名字与数据库中的 **family** 做大小写不敏感比较（`:599`）；
   - 若 family 命中，用 `font_attributes_similarity()`（`:651`）打分：斜体不匹配 1 或 4 分，字重差 `73*|Δ|/256`，伪粗体再补 120；
   - 若 **fullname / PostScript name** 命中，直接 0 分（`:617`）；两者取哪个由字体是否为 PostScript 轮廓决定（`check_postscript()`）；
   - 每个候选 face 都必须通过 `check_glyph(font, code)`（`:760`）——即使 family 匹配，没有该字形也会继续找同家族的其它变体；
   - 0 分立即停止；否则取最小分；某个候选名一旦有结果就不再尝试后面的名字。
4. **按需枚举**：如果名字完全没命中（`name_match == false`），调用默认 provider 的 `match_fonts(name)` 把该名字的字体补进数据库，然后重试一次（`:850-862`）。DirectWrite / CoreText 走这条路；fontconfig 通常不需要，因为它在初始化时就全量扫描。
5. **字体覆盖回退**：主 family 找不到字形时，调用 provider 的 `get_fallback()` 拿到一个“能覆盖该 codepoint 的家族”，再用 `match_extended_family = true` 选择（`:909-921`）——这一步允许落到同超级家族的不同字重/宽度变体。
6. **打开字体**：有 path 用 `FT_New_Face(path, index)`；内存字体用 `FT_Open_Face` 流。若 provider 给了 PostScript name 而 index 不确定（CoreText 就是 `index = -1`），`ass_face_open()` 会遍历 TTC 的每个 face，按 PostScript name 精确匹配（`libass/ass_font.c:391-437`）。

### 1.4 三个平台 provider

#### 1.4.1 fontconfig（Linux/BSD，也可用于 Windows/macOS）

`libass/ass_fontconfig.c`

- **初始化即全量扫描**：`ass_fontconfig_add_provider()`（`:360`）创建 `FcConfig`，优先加载调用方传入的配置（`FcConfigParseAndLoad`，`:376`），失败则 `FcInitLoadConfig()`（`:381`），再 `FcConfigBuildFonts()`（`:385`），最后 `scan_fonts()`（`:399`）。
- **枚举**：`scan_fonts()` 用 `FcFontSort(config, pat, FcFalse, ...)`（`:110`，`trim=FcFalse` 返回所有系统字体）拿到全量列表；逐条读取：
  - `FC_OUTLINE` 过滤非轮廓字体（`:130`）
  - `FC_SLANT` / `FC_WEIGHT` / `FC_INDEX`（`:135-139`）
  - `FC_FILE` 作为 path（`:189`）
  - 多个 `FC_FAMILY` / `FC_FULLNAME`（`:194-207`）
  - `FC_POSTSCRIPT_NAME`（`:210`）
  - `FC_CHARSET` 用于 `check_glyph`（`:55-72`）
  - fontconfig 的字重刻度需要转换成 TrueType 刻度（`:141-183`）
- **别名/替换**：`get_substitutions()`（`:314`）对请求名跑 `FcConfigSubstitute`，把 `Arial → Liberation Sans`、`sans-serif → DejaVu Sans` 之类的映射展开成候选 fullname 列表。
- **缺字回退**：`get_fallback()`（`:263`）缓存一次 `sans-serif` 的 `FcFontSort(..., FcTrue, &charset, ...)`（`:249`），用返回的字符集并集判断“系统里到底有没有这个字”，再按排序找第一个覆盖该 codepoint 的家族。
- 字体通过 `path` 直接交给 FreeType，不复制数据。

#### 1.4.2 DirectWrite（Windows）

`libass/ass_directwrite.c` + 手写的 COM 声明 `libass/dwrite_c.h`

- **不扫描**：`ass_directwrite_add_provider()`（`:1053`）只创建 `IDWriteFactory` 和 `IDWriteGdiInterop`；桌面版通过 `LoadLibraryW(L"Dwrite.dll")` 动态加载（`:1065`），WinRT 版直接链接。
- **懒枚举**：某个 family 第一次查不到时，`match_fonts()`（`:846`）才去枚举：
  - **桌面 Windows**：`EnumFontFamiliesW(hdc, faceName, font_enum_proc, ...)`（`:914`），回调里：
    - 跳过 `RASTER_FONTTYPE`（`:726`）
    - 用 `CreateFontIndirectW` + `SelectObject` 选出一个真实 GDI 字体（`:743`）
    - `GetTextFaceW` 校验 GDI 没有偷偷换成别的字体（`:752`）
    - `IDWriteGdiInterop::CreateFontFaceFromHdc` 转成 `IDWriteFontFace`（`:770`）——这样能保留 TTC 中的 face index，也能覆盖只在 GDI 里可见的字体
    - `add_font_face()` 注册，字体数据由 `IDWriteFontFileStream` 提供
  - **WinRT/UWP（无 GDI）**：`IDWriteFontSet::GetMatchingFonts`，分别按 `WIN32_FAMILY_NAME`、`FULL_NAME`、`POSTSCRIPT_NAME` 三种属性过滤（`:933-954`）；更老的 Win8 用 `CreateFontFromLOGFONT`（`:978`）。
  - 只接受本地字体（`DWRITE_LOCALITY_LOCAL`）且非合成（`GetSimulations() == 0`）的 face（`:798-804`）。
- **元数据来源**：provider 只填 `postscript_name` 和 `extended_family`（`libass/ass_directwrite_info_template.h:16-50`），family/fullname/weight 仍由 FreeType 从字体文件读取（见 1.2），保证与其它平台一致。
- **缺字回退**：`get_fallback()`（`:509`）非常巧妙——用 Arial 建一个 `IDWriteTextFormat`，对目标 codepoint 建 `IDWriteTextLayout`，用一个只记录字体的假 renderer `Draw()`（`:544`），让 DirectWrite 自己的字体回退逻辑告诉 libass 它选了哪个字体；再用 `HasCharacter` 验证（`:559`），最后取出该字体的 family 名。
- **泛用家族替换**：`sans-serif → Arial`、`serif → Times New Roman`、`monospace → Courier New`（`:33-37`）。

#### 1.4.3 CoreText（macOS/iOS）

`libass/ass_coretext.c`

- **不扫描**：`ass_coretext_add_provider()`（`:309`）只返回一个空 provider。
- **懒枚举**：`match_fonts()`（`:180`）用 `CTFontCollectionCreateWithFontDescriptors`，同时按 **family name / display name / PostScript name** 三种属性各建一个 descriptor，`kCTFontCollectionRemoveDuplicatesOption` 去重后取匹配的字体（`:188-237`）。
- 每个字体记录 path（`kCTFontURLAttribute`）、PostScript name、family name，字符集用 `kCTFontCharacterSetAttribute` 得到的 `CFCharacterSet` 做 `check_glyph`（`:73-84`）。
- **缺字回退**：`get_fallback()`（`:254`）直接用 `CTFontCreateForString()`（`:277`）——系统 cascade list 就是 Apple 的字体回退实现。
- 字体 index 固定为 `-1`，由 FreeType 按 PostScript name 在 TTC 里找 face。

#### 1.4.4 内嵌字体 / 目录字体

- 脚本附件通过 `ass_add_font()` 进入 `ASS_Library`，`ass_embedded_fonts_add_provider()`（`libass/ass_fontselect.c:1016`）把它们作为独立的 provider 注册；内存字体没有 path，用 `get_data` 流式读取。
- `ass_set_fonts_dir()` 指定的目录会在初始化时被 `load_fonts_from_dir()`（`:163`）扫描并当作内嵌字体加载。
- 内嵌字体与系统字体在同一个 `font_infos` 里参与匹配；因为先注册，同分时通常优先。
- **列表不会自动刷新**：`ass_fonts_update()` 目前是空实现（`libass/ass_render_api.c:186`）；运行时新装字体需要重新调用 `ass_set_fonts()` 重建 selector（fontconfig 还得重建缓存）。

### 1.5 平台差异小结

| | fontconfig | DirectWrite | CoreText |
|---|---|---|---|
| 枚举时机 | 初始化时全量 | 首次请求该 family 时 | 首次请求该 family 时 |
| 枚举 API | `FcFontSort` | `EnumFontFamiliesW` / `IDWriteFontSet` | `CTFontCollection` |
| 名称来源 | FcPattern | DirectWrite 属性 + FreeType | CoreText 属性 + FreeType |
| 字形覆盖 | `FcCharSet` | `HasCharacter` / `GetGlyphIndices` | `CFCharacterSet` |
| 缺字回退 | 缓存的 sans-serif 排序表 | `IDWriteTextLayout::Draw` 试探 | `CTFontCreateForString` |
| 字体数据 | 文件路径 | 文件路径 / DWrite 流 | 文件路径 |
| 备注 | 可选、可配 `fonts.conf` | 桌面版借 GDI 枚举，WinRT 版走 FontSet | 无扫描、完全按需 |

---

## 2. xy-VSFilter：把字体查找完全交给 GDI

### 2.1 从 ASS 样式到 LOGFONT

VSFilter 没有字体数据库。它把 ASS 样式直接翻译成 `LOGFONTW`：

- `STSStyle::SetDefault()` 默认 `fontName = "Arial"`、`charSet = DEFAULT_CHARSET`（`src/subtitles/STS.cpp:3629-3631`）。
- ASS 的 `Encoding` 字段直接写进 `charSet`（`src/subtitles/STS.cpp:2010`）；负值映射为 `DEFAULT_CHARSET`。
- `operator<<=(LOGFONTW&, const STSStyleBase&)`（`src/subtitles/STS.cpp:3719-3731`）：
  - `lfFaceName = style.fontName`（`wcsncpy_s` 截断到 `LF_FACESIZE`）
  - `lfCharSet = style.charSet`
  - `lfHeight` 按屏幕 DPI 从点数换算：`-MulDiv(fontSize, LOGPIXELSY, 72)`
  - `lfWeight` / `lfItalic` / `lfUnderline` / `lfStrikeOut`
- `CMyFont::CMyFont()`（`src/subtitles/RTS.cpp:116-137`）补上 `OUT_TT_PRECIS`、`CLIP_DEFAULT_PRECIS`、`ANTIALIASED_QUALITY`，然后：

```cpp
if (!CreateFontIndirect(&lf)) {
    _tcscpy(lf.lfFaceName, _T("Arial"));
    VERIFY(CreateFontIndirect(&lf));
}
```

`CMyFont` 通过 `FwCMyFont` flyweight 按 `STSStyle` 缓存（`src/subtitles/RTS.h:42-50`）；同一行里每个样式段共享一个 `HFONT`。

### 2.2 `CreateFontIndirect` 之后：GDI 字体映射器

VSFilter 不枚举字体、不查询字体表、不检查字形覆盖。源码中（排除 `thirdparty`）没有 `EnumFontFamilies`、`GetGlyphIndices`、`GetFontData`、`GetTextFace` 的调用，唯一的字体入口就是 `CreateFontIndirect`。

之后发生的事全部在 Windows 内部：

1. **字体映射器**根据 `lfFaceName`、`lfCharSet`、`lfWeight`、`lfItalic`、`lfPitchAndFamily`、`OUT_TT_PRECIS` 在系统字体表中找最接近的物理字体。系统字体表来自：
   - 系统/用户字体注册表（`HKLM`/`HKCU\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts`）
   - 通过 `AddFontResource`（系统字体表）或 `AddFontMemResourceEx`（进程私有）安装的字体
   - 字体替换（`...\FontSubstitutes`）与字体链接（`...\FontLink\SystemLink`，如果该 GDI 路径应用）
2. **`lfCharSet` 是强匹配条件**：如果请求的 face 没有该字符集，GDI 会换成支持该字符集的字体。这就是 `Arial + Encoding=134 (GB2312)` 仍能显示中文的原因——同时也意味着**字体外观被静默替换**。
3. `CreateFontIndirect` 只在参数非法/资源不足时返回 `NULL`；**字体名不存在不会失败**。因此 `RTS.cpp:126-130` 的“失败就换 Arial”分支实际上几乎不会执行，真正起作用的是 GDI 的隐式替换。

### 2.3 字形轮廓与度量

选中 `HFONT` 后：

- 全局只有一个 `HDC`：`CreateCompatibleDC(NULL)`（`src/subtitles/RTS.cpp:1680`），`MM_TEXT` 映射模式。
- 轮廓：`CText::CreatePath()`（`src/subtitles/RTS.cpp:646-695`）用 GDI 路径 API：
  ```cpp
  BeginPath(g_hDC);
  TextOutW(g_hDC, 0, 0, str, len);
  EndPath(g_hDC);
  GetPath(...);   // PathData::BeginPath/EndPath, src/subtitles/Rasterizer.cpp:2982-3007
  ```
  即**字形轮廓由 GDI 生成**（TrueType/OpenType 的 GDI 栅格化/轮廓提取），VSFilter 只负责拿到多边形再做自己的填充、模糊、缩放。纯位图字体没有轮廓，`GetPath` 会得到空路径，因此 VSFilter 实际上只能渲染可缩放的字体。
- 宽度：`GetTextExtentPoint32W()`（`RTS.cpp:672`、`:718`）。
- 上下沿：`GetTextMetrics()` 的 `tmAscent`/`tmDescent`（`RTS.cpp:133-135`）。
- 每个 `CText`（同样式的一段文字）只选一次字体；`\fn` 切换样式段才会换 `HFONT`。**没有逐字符的字体切换**。

> 补充：`src/subtitles/libssf/` 里还有一套旧渲染器（也被链接进 VSFilter），同样走 `LOGFONT → CreateFontIndirect → BeginPath/TextOutW/GetPath`（`src/subtitles/libssf/Renderer.cpp:164-189`、`:750-818`），本质相同，主 ASS 渲染路径是 `RTS.cpp` 的 `CRenderedTextSubtitle`。

### 2.4 内嵌字体

ASS 的 `[Fonts]` 附件在解析时由 `LoadFont()`（`src/subtitles/STS.cpp:1798-1870`）处理：

1. 优先 `AddFontMemResourceEx()`（`:1831-1841`）——把字体装进**当前进程**的 GDI 字体表；这类字体进程私有且不可枚举（微软文档），但可以被 `CreateFontIndirect` 按名字选中；
2. 失败则把数据写成临时 `.ttf`（文件名用数据校验和），再 `AddFontResource(fn)`（`:1866`）——这是**会话级**安装，会影响其它进程；
3. 没有对应的移除逻辑，字体在进程/会话生命周期内一直存在。

`src/dsutil/FontInstaller.cpp` 里还有一个更规范的 `FR_PRIVATE` 版本（`AddFontResourceEx(..., FR_PRIVATE, ...)` 并在析构时移除，`:59-93`），但仓库内没有调用点，属于遗留代码。

### 2.5 缺字体 / 缺字时的行为

- **缺字体**：不会报错；GDI 按 charset/weight/italic 选一个替代字体，VSFilter 无从得知，日志里也没有记录。
- **缺字**：VSFilter 不做 `GetGlyphIndices` 之类的检查；GDI 通常画 `.notdef`（方框/空白）。若系统配置了 FontLink 且当前 GDI 调用路径应用了字体链接，可能由链接字体补字，但这完全取决于机器配置，且 VSFilter 无法感知。
- **确定性**：同一个 ASS 在不同 Windows 版本、不同字体安装、不同系统语言/字符集设置下，选到的物理字体可能不同；排版宽度也随之变化。

---

## 3. 逐项对比

| 维度 | xy-VSFilter | libass |
|---|---|---|
| 平台 | Win32 only | Linux/BSD、Windows、macOS/iOS |
| 字体发现 | GDI 字体映射器，隐式 | 显式枚举 + 自建数据库 |
| 枚举 API | 无（`CreateFontIndirect` 内部完成） | `FcFontSort` / `EnumFontFamiliesW` / `IDWriteFontSet` / `CTFontCollection` |
| 数据库 | 无 | `ASS_FontInfo[]`，含名称、字重、样式、路径、index、覆盖 |
| 名称匹配 | 只传 `lfFaceName` | family / fullname / PostScript name 三层 |
| 本地化名称 | 依赖 GDI 的 face 名 | 多语言 family/fullname 列表 |
| 样式匹配 | GDI 近似匹配 | 显式打分（斜体 1/4 分、字重 73/256、伪粗体 +120） |
| 字形覆盖检查 | 无 | 每个 face 可查 codepoint |
| 缺字回退 | 无显式逻辑；GDI `.notdef` 或 FontLink | 逐字符追加 face（≤10），provider 给 fallback 家族 |
| 缺字体回退 | GDI 静默替换；`Arial` 分支基本不触发 | 请求 family → default family → provider fallback → default font path |
| 内嵌字体 | `AddFontMemResourceEx` / `AddFontResource`（进程/会话级） | 内存字体加入同一数据库，进程内 FreeType |
| 运行时新装字体 | GDI 字体表即时可见 | 需重建 selector；`ass_fonts_update` 是 stub |
| 字形来源 | GDI `BeginPath/TextOutW/GetPath` | FreeType 轮廓 + HarfBuzz 整形 |
| 度量 | `GetTextExtentPoint32W` / `GetTextMetrics` | FreeType 度量 + 自己的布局 |
| TTC | GDI 内部处理，VSFilter 不可见 | path + index，或 PostScript name 定位 |
| 竖排 `@` | 原样传给 GDI（GDI 识别 `@` 前缀） | 剥离 `@` 前缀并置 `vertical`（`ass_parse.c:91-97`） |
| ASS `Encoding` | 直接映射 `lfCharSet`，影响 GDI 选字 | 不参与选字体，仅用于 bidi 基准方向（`ass_shaper.c:1157`） |
| 名称长度 | `LF_FACESIZE` 截断 | 无此限制 |
| 性能 | 依赖 GDI 全局字体缓存，单次选择快 | fontconfig 初始化全量扫描较慢；DW/CT 按 family 懒加载 |
| 可测试性 | 依赖真实 Windows 字体环境 | 可用 provider 注入自定义字体，易测试 |

---

## 4. 对自研实现的启示

1. **采用 libass 的分层**：`FontSelector`（名称/样式/覆盖率匹配）与 `FontProvider`（平台枚举）分离。平台层只回答三个问题：有哪些字体、字体数据在哪、某个 face 是否覆盖某个 codepoint。
2. **名称要存三层**：family、fullname、PostScript name；再额外存 extended family（排版家族），否则 `Arial Black` 之类在回退时无法回到 `Arial`。
3. **必须按字形而非按字符串选字体**：同一 family 的 regular/bold/italic 覆盖可能不同；缺字时按 codepoint 追加 face，并设上限防止字体爆炸（libass 是 10）。
4. **Windows 上优先 DirectWrite**：按 family 懒枚举（`EnumFontFamiliesEx` 或 `IDWriteFontSet`），比 fontconfig 全量扫描快；同时保留 GDI 作为老字体（Type1/仅 GDI 可见字体）的补充。若只做 Win32，也可以像 VSFilter 一样直接用 GDI，但要接受“选到什么字体不可知”的代价。
5. **Linux 上用 fontconfig**，但注意 `FcFontSort` 全量排序很贵；可以按 family 做 `FcFontMatch` 懒查询，或用 `FcFontList` + 缓存。
6. **TTC / 字体集合**：路径 + index 是唯一定位方式；拿不到 index 时用 PostScript name 遍历 face（libass 的做法）。
7. **符号字体与 charset**：ASS 的 `Encoding` 在 GDI 世界是选字依据，在 FreeType 世界不是；需要单独处理 symbol cmap（libass 的 `ass_charmap_magic`）和 `@` 竖排前缀。
8. **内嵌字体不要装进系统**：libass 的做法（内存流 + 进程内 FreeType）可避免 `AddFontResource` 的会话级副作用和清理问题。
9. **记录选择结果**：libass 每次选择都会打日志（`fontselect: (family, bold, italic) -> path, index, psname`），这对排查“为什么这台机器字体不对”极其重要；VSFilter 完全没有这类信息。

## 4.1 缓存的漂移边界

本应用没有任何落盘字体缓存，所有缓存都是**进程生命周期**的：

| 缓存 | 位置 | 失效方式 |
|---|---|---|
| 字体文件字节 / name 表 / 覆盖率 | `core::face_cache::FaceCache` | 进程退出 |
| family → handle 列表 | `PlatformProvider::family_cache` | 进程退出 |
| 名称探测结果 | `core::provider::name_probe::NameProbe` | 进程退出 |
| fontdb 覆盖率 | `SystemFontProvider::coverage_cache` | 进程退出 / `rebuild` |
| 预览文本 | `ui::app` | 进程退出 |

**因此不存在漂移**：每次启动都重新枚举系统字体。唯一的“过期”场景是进程运行期间用户安装了新字体，这由标题栏的重建索引按钮显式解决 —— `rebuild` 直接丢弃旧索引并从系统重新加载，而不是修补旧缓存。

这条不变量是刻意的：一旦引入跨重启的字体索引文件，就必须同时设计版本号、字体验证（mtime/size）、失效与迁移策略，否则布局、样式匹配和回退会跟着陈旧的字体表漂移。要加的话，先补齐这套机制，再改本节。

---

## 5. 关键代码索引

### libass

| 主题 | 位置 |
|---|---|
| 公共入口 `ass_set_fonts` | `libass/ass_render_api.c:148` |
| provider 选择顺序（coretext → directwrite → fontconfig） | `libass/ass_fontselect.c:1043-1060` |
| 选择器初始化 | `libass/ass_fontselect.c:1071` |
| 字体数据库条目 | `libass/ass_fontselect.c:55` |
| 添加字体 / 缺名称时用 FreeType 读取 | `libass/ass_fontselect.c:384` |
| 名称 + 样式匹配 | `libass/ass_fontselect.c:599-673`、`:709` |
| 按需 `match_fonts` | `libass/ass_fontselect.c:850` |
| 回退链 | `libass/ass_fontselect.c:885-941` |
| 逐字符追加 face | `libass/ass_font.c:499-550`、`:708-773` |
| TTC 按 PostScript name 定位 | `libass/ass_font.c:391-437` |
| fontconfig 全量扫描 | `libass/ass_fontconfig.c:91` |
| fontconfig 别名 | `libass/ass_fontconfig.c:314` |
| fontconfig fallback | `libass/ass_fontconfig.c:263` |
| DirectWrite 初始化 | `libass/ass_directwrite.c:1053` |
| DirectWrite GDI 枚举 | `libass/ass_directwrite.c:718-916` |
| DirectWrite FontSet 枚举 | `libass/ass_directwrite.c:787-816`、`:933-954` |
| DirectWrite fallback 试探 | `libass/ass_directwrite.c:509-589` |
| CoreText 按需枚举 | `libass/ass_coretext.c:180-252` |
| CoreText fallback | `libass/ass_coretext.c:254-292` |
| 内嵌字体 provider | `libass/ass_fontselect.c:1016`、`:163` |
| `@` 竖排前缀 | `libass/ass_parse.c:91` |
| Encoding 只影响 bidi 方向 | `libass/ass_shaper.c:1157` |

### xy-VSFilter

| 主题 | 位置 |
|---|---|
| ASS Encoding → `lfCharSet` | `src/subtitles/STS.cpp:2010` |
| 默认样式（Arial / DEFAULT_CHARSET） | `src/subtitles/STS.cpp:3629-3631` |
| `STSStyle → LOGFONTW` | `src/subtitles/STS.cpp:3719-3731` |
| `CMyFont` / `CreateFontIndirect` | `src/subtitles/RTS.cpp:116-137` |
| 字体缓存（flyweight） | `src/subtitles/RTS.h:42-50` |
| 全局 HDC | `src/subtitles/RTS.cpp:51`、`:1680` |
| GDI 路径取轮廓 | `src/subtitles/RTS.cpp:646-695` |
| `GetPath` 实现 | `src/subtitles/Rasterizer.cpp:2982-3007` |
| 文本宽度/度量 | `src/subtitles/RTS.cpp:133-135`、`:672`、`:718` |
| 内嵌字体加载 | `src/subtitles/STS.cpp:1798-1870` |
| 私有的 `FR_PRIVATE` 安装器（未使用） | `src/dsutil/FontInstaller.cpp:59-93` |
| 旧 libssf 渲染器 | `src/subtitles/libssf/Renderer.cpp:164-189`、`:750-818` |

---

## 附：用 codegraph 复查

```powershell
cd libass
codegraph explore "how are system fonts found and selected"
codegraph callers ass_font_select
codegraph node match_fonts

cd ..\xy-VSFilter
codegraph node CMyFont
codegraph explore "font path rendering"
```

索引规模：xy-VSFilter `3,418` 文件 / `95,170` 节点（含大量 `thirdparty`），libass `80` 文件 / `1,805` 节点。
