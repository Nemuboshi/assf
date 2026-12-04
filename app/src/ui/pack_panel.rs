//! P3 packing dialog and result page.
//!
//! The panel owns only pack UI state and the actions behind the dialog; the
//! file work stays in `core::pack`. It is a separate module so the main shell
//! does not grow another copy of the table/inspector layout.

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use nsh_core::{
    file_dialog::{FileFilter, OpenDialog, SaveDialog},
    prelude::*,
};

use super::{
    theme::Theme,
    tokens::{KeyVariant, key_skin, shadow, stroke},
    widgets::{icon, icon_button, keycap},
};
use crate::core::{
    font::LookupStatus,
    metadata::read_metadata,
    pack::{
        ConflictPolicy, EntryStatus, PackFont, PackMode, PackProgress, PackReport, PackRequest,
        PackSource, now_timestamp, pack_with_progress,
    },
    platform::Backend,
};
use crate::ui::model::LoadedDoc;

/// Which part of the pack flow is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PackStage {
    Setup,
    Running,
    Done,
}

/// State for the pack dialog.
#[derive(Clone, Copy)]
pub(super) struct PackUi {
    open: Signal<bool>,
    stage: Signal<PackStage>,
    mode: Signal<PackMode>,
    destination: Signal<String>,
    manifest: Signal<bool>,
    conflict: Signal<ConflictPolicy>,
    embedded: Signal<bool>,
    selected: Signal<BTreeSet<String>>,
    fonts: Signal<Vec<PackFont>>,
    report: Signal<Option<PackReport>>,
    error: Signal<String>,
    progress: Signal<String>,
}

impl std::fmt::Debug for PackUi {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PackUi")
            .field("open", &self.open.get())
            .field("stage", &self.stage.get())
            .field("mode", &self.mode.get())
            .field("fonts", &self.fonts.get().len())
            .finish_non_exhaustive()
    }
}

impl PackUi {
    /// Creates the pack signals.
    pub(super) fn new() -> Self {
        Self {
            open: signal(false),
            stage: signal(PackStage::Setup),
            mode: signal(PackMode::Copy),
            destination: signal(String::new()),
            manifest: signal(true),
            conflict: signal(ConflictPolicy::Skip),
            embedded: signal(true),
            selected: signal(BTreeSet::new()),
            fonts: signal(Vec::new()),
            report: signal(None),
            error: signal(String::new()),
            progress: signal(String::new()),
        }
    }

    /// Whether the dialog is open.
    pub(super) fn is_open(&self) -> bool {
        self.open.get()
    }

    /// Builds the font list from the loaded documents and opens the dialog.
    pub(super) fn open_for(&self, docs: &[LoadedDoc], _backend: &str) {
        let fonts = collect_pack_fonts(docs);
        let selected = fonts
            .iter()
            .map(|font| font.source.key())
            .collect::<BTreeSet<_>>();
        let destination = default_destination(docs, PackMode::Copy);
        self.fonts.set(fonts);
        self.selected.set(selected);
        self.mode.set(PackMode::Copy);
        self.destination.set(destination);
        self.manifest.set(true);
        self.conflict.set(ConflictPolicy::Skip);
        self.embedded.set(true);
        self.stage.set(PackStage::Setup);
        self.report.set(None);
        self.error.set(String::new());
        self.progress.set(String::new());
        self.open.set(true);
    }

    /// Closes the dialog.
    pub(super) fn close(&self) {
        self.open.set(false);
        self.stage.set(PackStage::Setup);
        self.report.set(None);
        self.error.set(String::new());
    }

    /// The dialog and result page.
    pub(super) fn view(
        &self,
        theme: Memo<Theme>,
        docs: Signal<Vec<LoadedDoc>>,
        backend: Signal<Backend>,
        status: Signal<String>,
    ) -> impl IntoElement + use<> {
        let pack = *self;
        view()
            .absolute()
            .top(px(0.0))
            .left(px(0.0))
            .w_full()
            .h_full()
            .z_index(40)
            .items_center()
            .justify_center()
            .bg(move || theme.get().status_bar.alpha(0.44))
            .child(
                view()
                    .w(px(720.0))
                    .max_h(px(800.0))
                    .flex_col()
                    .rounded(px(18.0))
                    .border(px(stroke::INK))
                    .border_color(move || theme.get().ink)
                    .bg(move || theme.get().panel)
                    .overflow_hidden()
                    .shadow(shadow::OVERLAY)
                    .child(pack_header(pack, theme))
                    .child(package_content(pack, theme, docs, backend, status)),
            )
    }

    fn toggle_font(&self, key: &str) {
        let key = key.to_owned();
        self.selected.update(|selected| {
            if !selected.remove(&key) {
                let _ = selected.insert(key);
            }
        });
    }

    fn select_all(&self, all: bool) {
        if all {
            self.selected.set(
                self.fonts
                    .get()
                    .iter()
                    .map(|font| font.source.key())
                    .collect(),
            );
        } else {
            self.selected.set(BTreeSet::new());
        }
    }

    fn toggle_embedded(&self) {
        let include = !self.embedded.get();
        self.embedded.set(include);
        self.selected.update(|selected| {
            for font in self.fonts.get() {
                if matches!(font.source, PackSource::Embedded { .. }) {
                    let key = font.source.key();
                    if include {
                        let _ = selected.insert(key);
                    } else {
                        let _ = selected.remove(&key);
                    }
                }
            }
        });
    }

    fn set_mode(&self, mode: PackMode, docs: &[LoadedDoc]) {
        self.mode.set(mode);
        self.destination.set(default_destination(docs, mode));
    }

    fn choose_destination(&self, mode: PackMode) {
        let destination = self.destination;
        match mode {
            PackMode::Copy => {
                let picked = pick_paths(OpenDialog::folders());
                drop(spawn(async move {
                    match picked.await {
                        Ok(Some(paths)) => {
                            if let Some(path) = paths.first() {
                                destination.set(path.display().to_string());
                            }
                        }
                        Ok(None) => {}
                        Err(error) => destination.set(format!("无法选择文件夹：{error}")),
                    }
                }));
            }
            PackMode::Zip => {
                let suggested = self
                    .destination
                    .get()
                    .rsplit(['/', '\\'])
                    .next()
                    .unwrap_or("fonts.zip")
                    .to_owned();
                let directory = self
                    .destination
                    .get()
                    .rsplit_once(['/', '\\'])
                    .map_or_else(|| PathBuf::from("."), |(parent, _)| PathBuf::from(parent));
                let picked = pick_save_path(
                    SaveDialog::new()
                        .file_name(suggested)
                        .filter(FileFilter::new("ZIP", ["zip"]))
                        .directory(directory),
                );
                drop(spawn(async move {
                    match picked.await {
                        Ok(Some(path)) => destination.set(path.display().to_string()),
                        Ok(None) => {}
                        Err(error) => destination.set(format!("无法选择保存位置：{error}")),
                    }
                }));
            }
        }
    }

    fn start(&self, docs: &[LoadedDoc], backend: &str, status: Signal<String>) {
        let selected = self.selected.get();
        let fonts = self
            .fonts
            .get()
            .into_iter()
            .filter(|font| selected.contains(&font.source.key()))
            .collect::<Vec<_>>();
        if fonts.is_empty() {
            self.error.set("至少选择一个字体".to_owned());
            return;
        }
        let output = self.destination.get().trim().to_owned();
        if output.is_empty() {
            self.error.set("请选择保存位置".to_owned());
            return;
        }
        let subtitle = docs.first().map_or_else(
            || "subtitle.ass".to_owned(),
            |doc| doc.doc.file_name.clone(),
        );
        let mode = self.mode.get();
        let request = PackRequest {
            subtitle,
            backend: backend.to_owned(),
            output: PathBuf::from(&output),
            mode,
            conflict: self.conflict.get(),
            manifest: self.manifest.get(),
            generated_at: now_timestamp(),
            fonts,
        };
        self.error.set(String::new());
        self.stage.set(PackStage::Running);
        self.progress.set("正在打包…".to_owned());
        status.set("正在打包…".to_owned());
        let pack = *self;
        let request = Arc::new(request);
        drop(set_timeout(Duration::from_millis(0), move || {
            pack.run(request.as_ref(), status);
        }));
    }

    fn run(&self, request: &PackRequest, status: Signal<String>) {
        let progress = self.progress;
        let result = pack_with_progress(request, &mut |event| {
            progress.set(match event {
                PackProgress::Started { total } => format!("正在打包 {total} 个字体…"),
                PackProgress::Font { index, total, name } => {
                    format!("{index} / {total} · {name}")
                }
                PackProgress::Manifest => "正在写入 manifest.json…".to_owned(),
                PackProgress::Done => "打包完成".to_owned(),
            });
        });
        match result {
            Ok(report) => {
                let summary = if report.failed == 0 {
                    format!("已写入 {} 个字体", report.files)
                } else {
                    format!("已写入 {} 个字体，{} 个失败", report.files, report.failed)
                };
                self.report.set(Some(report));
                self.stage.set(PackStage::Done);
                self.progress.set(summary.clone());
                status.set(summary);
            }
            Err(error) => {
                self.stage.set(PackStage::Setup);
                self.error.set(error.to_string());
                status.set(format!("打包失败：{error}"));
            }
        }
    }

    fn reveal(&self, status: Signal<String>) {
        let Some(report) = self.report.get() else {
            return;
        };
        let path = report.output;
        drop(spawn(async move {
            match reveal_path(path).await {
                Ok(()) => {}
                Err(error) => status.set(format!("无法在文件夹中显示：{error}")),
            }
        }));
    }
}

fn collect_pack_fonts(docs: &[LoadedDoc]) -> Vec<PackFont> {
    let mut fonts: Vec<PackFont> = Vec::new();
    let mut embedded_names: Vec<String> = Vec::new();
    for doc in docs {
        for result in &doc.results {
            let style = result.style.style_name.clone();
            if result.status == LookupStatus::Embedded {
                let Some(embedded) = doc
                    .doc
                    .embedded_fonts
                    .iter()
                    .find(|font| font.name.eq_ignore_ascii_case(&result.style.family))
                else {
                    continue;
                };
                if !embedded.has_data() {
                    continue;
                }
                let key = format!("embedded:{}", embedded.name);
                if embedded_names
                    .iter()
                    .any(|name| name.eq_ignore_ascii_case(&embedded.name))
                {
                    if let Some(font) = fonts
                        .iter_mut()
                        .find(|font| font.source.key().eq_ignore_ascii_case(&key))
                        && !font.styles.contains(&style)
                    {
                        font.styles.push(style);
                    }
                } else {
                    embedded_names.push(embedded.name.clone());
                    let mut font = PackFont::embedded(
                        embedded.name.clone(),
                        embedded.data.clone(),
                        vec![style],
                    );
                    font.requested.clone_from(&result.style.family);
                    font.family.clone_from(&embedded.name);
                    fonts.push(font);
                }
            } else if let Some(path) = result.face.path.clone() {
                let key = format!("file:{}", path.display());
                if let Some(font) = fonts
                    .iter_mut()
                    .find(|font| font.source.key().eq_ignore_ascii_case(&key))
                {
                    if let PackSource::File { face_indices, .. } = &mut font.source
                        && !face_indices.contains(&result.face.face_index)
                    {
                        face_indices.push(result.face.face_index);
                    }
                    if !font.styles.contains(&style) {
                        font.styles.push(style);
                    }
                } else {
                    let license = read_metadata(&result.face)
                        .map_or_else(|_| String::new(), |metadata| metadata.license);
                    let mut font =
                        PackFont::file_faces(path, vec![result.face.face_index], vec![style]);
                    font.requested.clone_from(&result.style.family);
                    font.family.clone_from(&result.face.family);
                    font.license = license;
                    fonts.push(font);
                }
            }
        }
    }
    fonts.sort_by(|left, right| {
        left.source
            .suggested_name()
            .to_lowercase()
            .cmp(&right.source.suggested_name().to_lowercase())
    });
    fonts
}

fn default_destination(docs: &[LoadedDoc], mode: PackMode) -> String {
    let parent = docs
        .first()
        .and_then(|doc| doc.doc.path.parent())
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
    match mode {
        PackMode::Copy => parent.join("fonts").display().to_string(),
        PackMode::Zip => {
            let stem = docs
                .first()
                .and_then(|doc| Path::new(&doc.doc.file_name).file_stem())
                .and_then(std::ffi::OsStr::to_str)
                .unwrap_or("subtitles");
            parent
                .join(format!("{stem}.fonts.zip"))
                .display()
                .to_string()
        }
    }
}

fn pack_header(pack: PackUi, theme: Memo<Theme>) -> impl IntoElement {
    let skin = key_skin(KeyVariant::Primary, false);
    view()
        .px(px(20.0))
        .py(px(16.0))
        .flex_row()
        .items_start()
        .gap(px(12.0))
        .bg(move || theme.get().sidebar)
        .border_b(px(stroke::INK))
        .border_b_color(move || theme.get().ink)
        .child(
            view()
                .w(px(38.0))
                .h(px(38.0))
                .items_center()
                .justify_center()
                .rounded(px(10.0))
                .bg_linear(deg(150.0))
                .gradient_from(skin.face_top)
                .gradient_to(skin.face)
                .border(px(stroke::INK))
                .border_color(move || theme.get().ink)
                .shadow(shadow::key(skin.base))
                .child(icon(icon::BOX, 19.0, skin.label)),
        )
        .child(
            view()
                .flex_1()
                .flex_col()
                .gap(px(3.0))
                .child(
                    text("打包字体")
                        .text_size(px(18.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme.get().text),
                )
                .child(
                    text("把字幕用到的字体放到字幕旁边，换台电脑也能正常显示。")
                        .text_size(px(14.0))
                        .text_color(move || theme.get().text_muted),
                ),
        )
        .child(icon_button(
            icon::CLOSE,
            "关闭",
            key_skin(KeyVariant::Ghost, false),
            move || pack.close(),
        ))
}

fn package_content(
    pack: PackUi,
    theme: Memo<Theme>,
    docs: Signal<Vec<LoadedDoc>>,
    backend: Signal<Backend>,
    status: Signal<String>,
) -> impl IntoElement {
    dynamic(move || match pack.stage.get() {
        PackStage::Setup => setup_view(pack, theme, docs, backend, status).into_element(),
        PackStage::Running => view()
            .flex_col()
            .gap(px(12.0))
            .p(px(20.0))
            .child(
                text(move || pack.progress.get())
                    .text_size(px(16.0))
                    .text_color(move || theme.get().text),
            )
            .child(
                view()
                    .h(px(8.0))
                    .w_full()
                    .rounded_full()
                    .bg(move || theme.get().border)
                    .child(
                        view()
                            .h(px(8.0))
                            .w_full()
                            .rounded_full()
                            .bg(move || theme.get().accent),
                    ),
            )
            .into_element(),
        PackStage::Done => done_view(pack, theme, status).into_element(),
    })
}

#[allow(
    clippy::too_many_lines,
    reason = "one declarative setup form: list, destination, mode, options and start"
)]
fn setup_view(
    pack: PackUi,
    theme: Memo<Theme>,
    docs: Signal<Vec<LoadedDoc>>,
    backend: Signal<Backend>,
    status: Signal<String>,
) -> impl IntoElement {
    let fonts = pack.fonts;
    view()
        .flex_col()
        .gap(px(12.0))
        .px(px(20.0))
        .py(px(14.0))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .child(
                    text("字体文件")
                        .text_size(px(14.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme.get().text),
                )
                .child(
                    text(move || {
                        let selected = pack.selected.get().len();
                        let total = pack.fonts.get().len();
                        format!("已选 {selected} / {total}")
                    })
                    .text_size(px(14.0))
                    .text_color(move || theme.get().text_muted),
                )
                .child(view().flex_1())
                .child(link_button("全选", theme, {
                    move || pack.select_all(true)
                }))
                .child(link_button("全不选", theme, {
                    move || pack.select_all(false)
                })),
        )
        .child(
            view()
                .h(px(340.0))
                .w_full()
                .rounded(px(8.0))
                .border(px(1.0))
                .border_color(move || theme.get().border_strong)
                .bg(move || theme.get().panel)
                .overflow_hidden()
                .child(
                    scroll().flex_1().child(
                        view().flex_col().children(
                            fonts
                                .get()
                                .into_iter()
                                .map(move |font| font_row(&font, pack, theme)),
                        ),
                    ),
                ),
        )
        .child(
            text("目标")
                .text_size(px(14.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme.get().text_secondary),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .child(
                    text("保存到")
                        .text_size(px(14.0))
                        .text_color(move || theme.get().text_secondary),
                )
                .child(
                    view()
                        .flex_1()
                        .h(px(34.0))
                        .px(px(10.0))
                        .items_center()
                        .rounded(px(8.0))
                        .border_1()
                        .border_color(move || theme.get().border_strong)
                        .bg(move || theme.get().panel)
                        .child(
                            text(move || pack.destination.get())
                                .text_size(px(14.0))
                                .text_color(move || theme.get().text),
                        ),
                )
                .child(round_button("更改…", false, theme, move || {
                    pack.choose_destination(pack.mode.get());
                })),
        )
        .child(
            text("方式")
                .text_size(px(14.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme.get().text_secondary),
        )
        .child(
            view()
                .flex_row()
                .rounded(px(8.0))
                .border(px(1.0))
                .border_color(move || theme.get().border_strong)
                .overflow_hidden()
                .child(segmented(
                    "复制到 fonts 文件夹",
                    true,
                    pack.mode,
                    PackMode::Copy,
                    theme,
                    {
                        move || {
                            let snapshot = docs.get();
                            pack.set_mode(PackMode::Copy, &snapshot);
                        }
                    },
                ))
                .child(segmented(
                    "压缩成 ZIP",
                    false,
                    pack.mode,
                    PackMode::Zip,
                    theme,
                    {
                        move || {
                            let snapshot = docs.get();
                            pack.set_mode(PackMode::Zip, &snapshot);
                        }
                    },
                )),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(16.0))
                .child(toggle("生成 manifest.json", pack.manifest, theme, {
                    move || pack.manifest.set(!pack.manifest.get())
                }))
                .child(toggle(
                    "包含字幕内嵌字体",
                    pack.embedded,
                    theme,
                    move || pack.toggle_embedded(),
                )),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(6.0))
                .child(
                    text("同名文件")
                        .text_size(px(14.0))
                        .text_color(move || theme.get().text_secondary),
                )
                .children(
                    [
                        (ConflictPolicy::Skip, "跳过"),
                        (ConflictPolicy::Overwrite, "覆盖"),
                        (ConflictPolicy::Rename, "重命名"),
                    ]
                    .into_iter()
                    .map({
                        move |(policy, label)| {
                            conflict_button(label, policy, pack.conflict, theme, {
                                move || pack.conflict.set(policy)
                            })
                        }
                    }),
                ),
        )
        .child(
            when(
                move || !pack.error.get().is_empty(),
                move || {
                    text(move || pack.error.get())
                        .text_size(px(14.0))
                        .text_color(move || theme.get().red)
                },
            )
            .otherwise(|| ()),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .child(
                    text(move || {
                        let selected = pack.selected.get().len();
                        format!("{selected} 个文件")
                    })
                    .text_size(px(14.0))
                    .text_color(move || theme.get().text_muted),
                )
                .child(view().flex_1())
                .child(round_button("取消", false, theme, move || pack.close()))
                .child(round_button("开始打包", true, theme, {
                    move || {
                        let snapshot = docs.get();
                        let label = backend.get().label().to_owned();
                        pack.start(&snapshot, &label, status);
                    }
                })),
        )
}

fn font_row(font: &PackFont, pack: PackUi, theme: Memo<Theme>) -> impl IntoElement + use<> {
    let key = font.source.key();
    let selected = pack.selected;
    let key_for_state = key.clone();
    let key_for_check = key.clone();
    let key_for_press = key;
    let same_name = is_same_name(&pack.fonts.get(), font);
    let embedded = matches!(font.source, PackSource::Embedded { .. });
    let name = font.source.suggested_name();
    let family = font.family.clone();
    let styles = font.styles.len();
    let faces = match &font.source {
        PackSource::File { face_indices, .. } => face_indices.len(),
        PackSource::Embedded { .. } => 1,
    };
    view()
        .flex_row()
        .items_center()
        .gap(px(10.0))
        .px(px(10.0))
        .py(px(8.0))
        .border_b_1()
        .border_b_color(move || theme.get().border)
        .on_press(move || pack.toggle_font(&key_for_press))
        .child(
            view()
                .w(px(18.0))
                .h(px(18.0))
                .items_center()
                .justify_center()
                .rounded(px(4.0))
                .border(px(2.0))
                .border_color(move || theme.get().border_strong)
                .bg(move || {
                    if selected.get().contains(&key_for_state) {
                        theme.get().accent
                    } else {
                        theme.get().panel
                    }
                })
                .child(when(
                    move || selected.get().contains(&key_for_check),
                    move || icon(icon::CHECK, 12.0, theme.get().panel),
                )),
        )
        .child(icon(icon::FONT, 16.0, theme.get().text_muted))
        .child(
            view()
                .flex_1()
                .flex_col()
                .gap(px(2.0))
                .child(
                    text(name)
                        .text_size(px(14.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme.get().text),
                )
                .child(
                    text(format!("{family} · {styles} 个样式 · {faces} 个字面"))
                        .text_size(px(14.0))
                        .text_color(move || theme.get().text_muted),
                ),
        )
        .child(when(
            move || same_name,
            move || {
                text("同名")
                    .text_size(px(14.0))
                    .text_color(move || theme.get().amber)
            },
        ))
        .child(when(
            move || embedded,
            move || {
                text("字幕内嵌")
                    .text_size(px(14.0))
                    .text_color(move || theme.get().purple)
            },
        ))
}

fn is_same_name(fonts: &[PackFont], font: &PackFont) -> bool {
    let name = font.source.suggested_name().to_lowercase();
    fonts
        .iter()
        .filter(|candidate| candidate.source.suggested_name().to_lowercase() == name)
        .count()
        > 1
}

fn done_view(pack: PackUi, theme: Memo<Theme>, status: Signal<String>) -> impl IntoElement {
    let report = pack.report;
    let summary = move || {
        report.get().map_or_else(String::new, |report| {
            if report.failed == 0 {
                format!(
                    "已写入 {} 个字体{}",
                    report.files,
                    if report.skipped > 0 {
                        format!("，跳过 {}", report.skipped)
                    } else {
                        String::new()
                    }
                )
            } else {
                format!("已写入 {} 个字体，{} 个失败", report.files, report.failed)
            }
        })
    };
    view()
        .flex_col()
        .gap(px(10.0))
        .p(px(18.0))
        .child(
            text(summary())
                .text_size(px(20.0))
                .font_weight(FontWeight::BOLD)
                .text_color(move || theme.get().text),
        )
        .child(
            text(move || {
                report
                    .get()
                    .map_or_else(String::new, |report| report.output.display().to_string())
            })
            .text_size(px(14.0))
            .text_color(move || theme.get().text_muted),
        )
        .child(
            view()
                .max_h(px(300.0))
                .overflow_hidden()
                .rounded(px(10.0))
                .border_1()
                .border_color(move || theme.get().border_strong)
                .child(
                    scroll().child(view().flex_col().children(report.get().map_or_else(
                        Vec::new,
                        |report| {
                            report
                                .entries
                                .into_iter()
                                .map(|entry| result_row(entry, theme))
                                .collect()
                        },
                    ))),
                ),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .child(view().flex_1())
                .child(round_button("在文件夹中显示", false, theme, {
                    move || pack.reveal(status)
                }))
                .child(round_button("完成", true, theme, move || pack.close())),
        )
}

fn result_row(entry: crate::core::pack::PackEntry, theme: Memo<Theme>) -> impl IntoElement {
    let error = entry.error.clone();
    let has_error = error.is_some();
    let (label, color) = match entry.status {
        EntryStatus::Copied => ("已复制", theme.get().green),
        EntryStatus::Skipped => ("已跳过", theme.get().amber),
        EntryStatus::Overwritten => ("已覆盖", theme.get().green),
        EntryStatus::Renamed => ("已重命名", theme.get().blue),
        EntryStatus::Failed => ("失败", theme.get().red),
    };
    view()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .px(px(10.0))
        .py(px(7.0))
        .border_b_1()
        .border_b_color(move || theme.get().border)
        .child(
            text(entry.file)
                .flex_1()
                .text_size(px(14.0))
                .text_color(move || theme.get().text),
        )
        .child(text(label).text_size(px(14.0)).text_color(move || color))
        .child(when(
            move || has_error,
            move || {
                text(error.clone().unwrap_or_default())
                    .text_size(px(14.0))
                    .text_color(move || theme.get().red)
            },
        ))
}

fn segmented(
    label: &'static str,
    copy: bool,
    mode: Signal<PackMode>,
    value: PackMode,
    theme: Memo<Theme>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let active = move || (mode.get() == PackMode::Copy) == copy;
    view()
        .flex_1()
        .h(px(34.0))
        .px(px(12.0))
        .items_center()
        .justify_center()
        .bg(move || {
            if active() {
                theme.get().accent_weak
            } else {
                theme.get().panel
            }
        })
        .on_press(move || {
            let _ = value;
            on_press();
        })
        .child(text(label).text_size(px(14.0)).text_color(move || {
            if active() {
                theme.get().accent_text
            } else {
                theme.get().text_secondary
            }
        }))
}

fn toggle(
    label: &'static str,
    value: Signal<bool>,
    theme: Memo<Theme>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap(px(6.0))
        .on_press(on_press)
        .child(
            view()
                .w(px(18.0))
                .h(px(18.0))
                .items_center()
                .justify_center()
                .rounded(px(4.0))
                .border(px(2.0))
                .border_color(move || theme.get().border_strong)
                .bg(move || {
                    if value.get() {
                        theme.get().accent
                    } else {
                        theme.get().panel
                    }
                })
                .child(when(
                    move || value.get(),
                    move || icon(icon::CHECK, 12.0, theme.get().panel),
                )),
        )
        .child(
            text(label)
                .text_size(px(14.0))
                .text_color(move || theme.get().text_secondary),
        )
}

fn conflict_button(
    label: &'static str,
    value: ConflictPolicy,
    current: Signal<ConflictPolicy>,
    theme: Memo<Theme>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let active = move || current.get() == value;
    view()
        .h(px(28.0))
        .px(px(9.0))
        .items_center()
        .justify_center()
        .rounded(px(7.0))
        .border_1()
        .border_color(move || {
            if active() {
                theme.get().accent
            } else {
                theme.get().border
            }
        })
        .bg(move || {
            if active() {
                theme.get().accent_weak
            } else {
                theme.get().panel
            }
        })
        .on_press(on_press)
        .child(text(label).text_size(px(14.0)).text_color(move || {
            if active() {
                theme.get().accent_text
            } else {
                theme.get().text_muted
            }
        }))
}

fn round_button(
    label: &'static str,
    primary: bool,
    _theme: Memo<Theme>,
    on_press: impl Fn() + 'static,
) -> View {
    let skin = key_skin(
        if primary {
            KeyVariant::Primary
        } else {
            KeyVariant::Secondary
        },
        false,
    );
    keycap(label, None, skin, 34.0, 14.0, on_press)
}

fn link_button(
    label: &'static str,
    theme: Memo<Theme>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    view()
        .h(px(24.0))
        .px(px(6.0))
        .items_center()
        .justify_center()
        .rounded(px(6.0))
        .on_press(on_press)
        .child(
            text(label)
                .text_size(px(14.0))
                .text_color(move || theme.get().accent_text),
        )
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeSet, path::PathBuf};

    use super::{PackSource, collect_pack_fonts, is_same_name};
    use crate::core::{
        face::{Coverage, FontFace, FontSource},
        fallback::GlyphPlan,
        font::{LookupResult, LookupStatus},
        model::{EmbeddedFont, SourceEncoding, StyleFontRequest, SubtitleDoc},
    };
    use crate::ui::model::LoadedDoc;

    fn style(name: &str, family: &str) -> StyleFontRequest {
        StyleFontRequest {
            style_name: name.to_owned(),
            family: family.to_owned(),
            bold: false,
            italic: false,
            encoding: 1,
            usage: 1,
            chars: BTreeSet::new(),
            char_order: Vec::new(),
            sample: String::new(),
        }
    }

    fn result(
        style: StyleFontRequest,
        path: Option<PathBuf>,
        face_index: u32,
        status: LookupStatus,
    ) -> LookupResult {
        LookupResult {
            face: FontFace {
                family: style.family.clone(),
                subfamily: "Regular".to_owned(),
                full_name: style.family.clone(),
                postscript_name: String::new(),
                path,
                face_index,
                weight: 400,
                italic: false,
                source: if status == LookupStatus::Embedded {
                    FontSource::Embedded
                } else {
                    FontSource::System
                },
            },
            style,
            status,
            fallback: None,
            glyph_plan: GlyphPlan::default(),
            reason: String::new(),
            coverage: Coverage::complete(0),
        }
    }

    fn doc(results: Vec<LookupResult>, embedded: Vec<EmbeddedFont>) -> LoadedDoc {
        let styles = results.iter().map(|result| result.style.clone()).collect();
        LoadedDoc::new(
            SubtitleDoc {
                path: PathBuf::from("demo.ass"),
                file_name: "demo.ass".to_owned(),
                styles,
                dialogue_count: 1,
                embedded_fonts: embedded,
                source_encoding: SourceEncoding::UTF_8,
            },
            results,
        )
    }

    #[test]
    fn dedups_styles_for_the_same_file() {
        let path = PathBuf::from("C:/Windows/Fonts/arial.ttf");
        let docs = vec![doc(
            vec![
                result(
                    style("Default", "Arial"),
                    Some(path.clone()),
                    0,
                    LookupStatus::Installed,
                ),
                result(
                    style("Note", "Arial"),
                    Some(path),
                    0,
                    LookupStatus::Installed,
                ),
            ],
            Vec::new(),
        )];
        let fonts = collect_pack_fonts(&docs);
        assert_eq!(fonts.len(), 1);
        if let Some(font) = fonts.first() {
            assert_eq!(font.styles.len(), 2);
            assert!(matches!(
                font.source,
                PackSource::File { ref face_indices, .. } if face_indices == &vec![0]
            ));
        }
    }

    #[test]
    fn merges_ttc_face_indices_into_one_file_entry() {
        let path = PathBuf::from("C:/Windows/Fonts/msyh.ttc");
        let docs = vec![doc(
            vec![
                result(
                    style("A", "Microsoft YaHei"),
                    Some(path.clone()),
                    0,
                    LookupStatus::Installed,
                ),
                result(
                    style("B", "Microsoft YaHei UI"),
                    Some(path),
                    1,
                    LookupStatus::Installed,
                ),
            ],
            Vec::new(),
        )];
        let fonts = collect_pack_fonts(&docs);
        assert_eq!(fonts.len(), 1);
        if let Some(font) = fonts.first() {
            assert!(matches!(
                font.source,
                PackSource::File { ref face_indices, .. } if face_indices == &vec![0, 1]
            ));
        }
    }

    #[test]
    fn selects_embedded_fonts_with_data() {
        let docs = vec![doc(
            vec![result(
                style("Default", "Embedded Test"),
                None,
                0,
                LookupStatus::Embedded,
            )],
            vec![EmbeddedFont::with_data(
                "Embedded Test".to_owned(),
                b"font".to_vec(),
            )],
        )];
        let fonts = collect_pack_fonts(&docs);
        assert_eq!(fonts.len(), 1);
        if let Some(font) = fonts.first() {
            assert!(matches!(
                font.source,
                PackSource::Embedded { ref name, ref data }
                    if name == "Embedded Test" && data == b"font"
            ));
        }
    }

    #[test]
    fn marker_without_data_is_not_packable() {
        let docs = vec![doc(
            vec![result(
                style("Default", "Marker"),
                None,
                0,
                LookupStatus::Embedded,
            )],
            vec![EmbeddedFont::new("Marker".to_owned())],
        )];
        assert_eq!(collect_pack_fonts(&docs), Vec::new());
    }

    #[test]
    fn same_file_name_from_different_paths_is_flagged() {
        let first = super::PackFont::file(PathBuf::from("a/font.ttf"), 0, vec!["A".to_owned()]);
        let second = super::PackFont::file(PathBuf::from("b/font.ttf"), 0, vec!["B".to_owned()]);
        assert!(is_same_name(&[first.clone(), second], &first));
    }
}
