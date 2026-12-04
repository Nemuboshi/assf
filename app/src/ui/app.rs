//! The nsh application shell: state, import/analysis actions and the native
//! views that render the table, sidebar and inspector.

use std::{
    cell::RefCell,
    collections::HashMap,
    path::{Path, PathBuf},
    rc::Rc,
};

use nsh_core::{
    access::file_url_path,
    element::{desktop::window as app_window, input},
    file_dialog::{FileFilter, OpenDialog},
    prelude::*,
};

use crate::core::{
    ass::parse_ass,
    encoding::decode_subtitle,
    font::analyze_doc,
    metadata::{FontMetadata, read_metadata},
    model::SourceEncoding,
    platform::{Backend, EngineOutcome, ProviderSet},
};

use super::{
    chrome::{
        aggregate_row, backend_menu_item, backend_picker, brand_mark, doc_row, drop_zone,
        filter_button, mode_button, reactive_key_button, search_field, toggle_theme_button,
    },
    inspector::{InspectorTab, coverage_tab, engines_tab, metadata_tab, tab_bar},
    model::{Counts, Filter, LoadedDoc, TableRow, build_table},
    pack_panel::PackUi,
    table::{status_view, table_summary, table_view},
    theme::Theme,
    tokens::{
        KeyVariant, Layout, MONO_FAMILY, os_label, radius, shadow, size as token_size, stroke,
    },
    widgets::icon,
};

/// Preview background choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PreviewBg {
    Light,
    Dark,
    Grid,
}

impl PreviewBg {
    const fn next(self) -> Self {
        match self {
            Self::Light => Self::Dark,
            Self::Dark => Self::Grid,
            Self::Grid => Self::Light,
        }
    }
}

#[derive(Clone, Copy)]
struct PreviewState {
    family: Signal<String>,
    error: Signal<String>,
    note: Signal<String>,
    text: Signal<String>,
    size: Signal<f32>,
    bg: Signal<PreviewBg>,
    metadata: Signal<Option<FontMetadata>>,
    metadata_error: Signal<String>,
}

/// One native window and the app state behind it.
#[derive(Clone)]
pub struct Ui {
    docs: Signal<Vec<LoadedDoc>>,
    active: Signal<Option<usize>>,
    aggregate: Signal<bool>,
    filter: Signal<Filter>,
    query: Signal<String>,
    selected: Signal<Option<String>>,
    dark: Signal<bool>,
    status: Signal<String>,
    font_count: Signal<usize>,
    backend: Signal<Backend>,
    platform_available: Signal<bool>,
    gdi_available: Signal<bool>,
    preview_family: Signal<String>,
    preview_error: Signal<String>,
    preview_note: Signal<String>,
    preview_text: Signal<String>,
    preview_size: Signal<f32>,
    preview_bg: Signal<PreviewBg>,
    metadata: Signal<Option<FontMetadata>>,
    metadata_error: Signal<String>,
    inspector_tab: Signal<InspectorTab>,
    backend_menu: Signal<bool>,
    engines: Signal<Vec<EngineOutcome>>,
    provider: Rc<RefCell<Option<ProviderSet>>>,
    rows: Memo<Vec<TableRow>>,
    counts: Memo<Counts>,
    viewport: Memo<Size<Points>>,
    selected_row: Memo<Option<TableRow>>,
    theme: Memo<Theme>,
    pack: PackUi,
}

impl Default for Ui {
    fn default() -> Self {
        Self::new()
    }
}

impl Ui {
    /// Builds state and loads the system font index once.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "state construction wires the provider, preview cache and reactive effects in one place"
    )]
    pub fn new() -> Self {
        let provider = Rc::new(RefCell::new(None::<ProviderSet>));
        let font_count = signal(0_usize);
        let backend_value = Backend::FontDb;
        let platform_available_value = true;
        let docs = signal(Vec::<LoadedDoc>::new());
        let active = signal(None::<usize>);
        let aggregate = signal(false);
        let filter = signal(Filter::All);
        let query = signal(String::new());
        let selected = signal(None::<String>);
        let dark = signal(false);
        let backend = signal(backend_value);
        let platform_available = signal(platform_available_value);
        let gdi_available = signal(false);
        let preview_family = signal(String::new());
        let preview_error = signal(String::new());
        let preview_note = signal(String::new());
        let preview_text = signal(String::from("Aa 永字八法 123"));
        let preview_size = signal(28.0_f32);
        let preview_bg = signal(PreviewBg::Light);
        let metadata = signal(None::<FontMetadata>);
        let metadata_error = signal(String::new());
        let inspector_tab = signal(InspectorTab::Meta);
        let backend_menu = signal(false);
        let engines = signal(Vec::<EngineOutcome>::new());
        let preview_cache: Rc<RefCell<HashMap<(PathBuf, u32), String>>> =
            Rc::new(RefCell::new(HashMap::new()));
        let detail_generation = Rc::new(std::cell::Cell::new(0_u64));
        let table = computed(move || {
            build_table(
                &docs.get(),
                active.get(),
                aggregate.get(),
                filter.get(),
                &query.get(),
            )
        });
        let rows = computed(move || table.get().rows);
        let all_rows = computed(move || table.get().all_rows);
        let counts = computed(move || table.get().counts);
        let viewport = computed(window);
        let selected_row = computed(move || {
            let key = selected.get()?;
            all_rows.get().into_iter().find(|row| row.key == key)
        });
        let theme = computed(move || Theme::for_dark(dark.get()));
        let selected_for_metadata = selected_row;
        let metadata_signal = metadata;
        let metadata_error_signal = metadata_error;
        let note_signal = preview_note;
        effect(move || {
            let row = selected_for_metadata.get();
            metadata_signal.set(None);
            metadata_error_signal.set(String::new());
            note_signal.set(String::new());
            let Some(row) = row else {
                return;
            };
            match read_metadata(&row.face) {
                Ok(meta) => {
                    if meta.face_count > 1 {
                        note_signal.set(format!(
                            "TTC · 第 {} / {} 个字面",
                            meta.face_index.saturating_add(1),
                            meta.face_count
                        ));
                    }
                    metadata_signal.set(Some(meta));
                }
                Err(error) => metadata_error_signal.set(error.to_string()),
            }
        });
        let selected_for_text = selected_row;
        let text_signal = preview_text;
        effect(move || {
            if let Some(row) = selected_for_text.get() {
                let sample = row.request.sample.clone();
                text_signal.set(if sample.is_empty() {
                    row.family
                } else {
                    sample
                });
            }
        });
        let selected_for_engines = selected_row;
        let provider_for_engines = Rc::clone(&provider);
        let engines_signal = engines;
        effect(move || {
            let row = selected_for_engines.get();
            let guard = provider_for_engines.borrow();
            let outcomes = match (row, guard.as_ref()) {
                (Some(row), Some(provider)) => provider.compare(&row.request, &[]),
                _ => Vec::new(),
            };
            drop(guard);
            engines_signal.set(outcomes);
        });
        let selected_for_preview = selected_row;
        let family_for_preview = preview_family;
        let error_for_preview = preview_error;
        let cache_for_preview = Rc::clone(&preview_cache);
        let preview_generation = Rc::clone(&detail_generation);
        effect(move || {
            let row = selected_for_preview.get();
            let token = preview_generation.get().wrapping_add(1);
            preview_generation.set(token);
            family_for_preview.set(String::new());
            error_for_preview.set(String::new());
            let Some(row) = row else {
                return;
            };
            let Some(path) = row.face.path else {
                return;
            };
            let key = (path.clone(), row.face.face_index);
            if let Some(cached) = cache_for_preview.borrow().get(&key) {
                family_for_preview.set(cached.clone());
                return;
            }
            let cache = Rc::clone(&cache_for_preview);
            let generation = Rc::clone(&preview_generation);
            spawn(async move {
                let bytes = std::fs::read(&path);
                if generation.get() != token {
                    return;
                }
                match bytes {
                    Ok(bytes) => match register_font(bytes).await {
                        Ok(family) => {
                            cache.borrow_mut().insert(key, family.clone());
                            family_for_preview.set(family);
                        }
                        Err(error) => error_for_preview.set(error),
                    },
                    Err(error) => error_for_preview.set(error.to_string()),
                }
            });
        });
        let status_text = "拖入 .ass / .ssa 开始检查".to_owned();
        let pack = PackUi::new();
        let ui = Self {
            docs,
            active,
            aggregate,
            filter,
            query,
            selected,
            dark,
            status: signal(status_text),
            font_count,
            backend,
            platform_available,
            gdi_available,
            preview_family,
            preview_error,
            preview_note,
            preview_text,
            preview_size,
            preview_bg,
            metadata,
            metadata_error,
            inspector_tab,
            backend_menu,
            engines,
            provider,
            rows,
            counts,
            viewport,
            selected_row,
            theme,
            pack,
        };
        ui.warm_start();
        ui
    }

    /// Loads the system font index after the first frame, then any fixture
    /// documents a visual test asked for.
    ///
    /// The window paints its empty state before the (blocking) font index is
    /// built, so a cold start never shows an unpainted window. Debug builds
    /// may name subtitle files in `ASSF_VISUAL_FIXTURES` (semicolon-separated
    /// paths): they take the same import path as drag/drop. Release builds do
    /// not compile that hook.
    fn warm_start(&self) {
        #[cfg(debug_assertions)]
        let fixtures = std::env::var("ASSF_VISUAL_FIXTURES").map_or_else(
            |_| Vec::new(),
            |value| {
                value
                    .split(';')
                    .filter(|path| !path.is_empty())
                    .map(PathBuf::from)
                    .collect()
            },
        );
        #[cfg(not(debug_assertions))]
        let fixtures: Vec<PathBuf> = Vec::new();
        let ui = self.clone();
        spawn(async move {
            next_frame().await;
            if !ui.ensure_provider() {
                return;
            }
            if fixtures.is_empty() {
                let count = ui.font_count.get();
                ui.status.set(format!("系统字体索引已加载：{count} 个"));
            } else {
                ui.import_paths(fixtures);
            }
        });
    }

    /// The responsive layout for the current native window.
    fn layout(&self) -> Layout {
        let size = self.viewport.get();
        Layout::for_window(size.width.0, size.height.0)
    }

    /// The root view of the window.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "the window root is one declarative stack: title bar, toolbar, panes, status bar, pack overlay and backend menu"
    )]
    pub fn root(&self) -> impl IntoElement + use<> {
        let drop_ui = self.clone();
        let theme = self.theme;
        let pack = self.pack;
        let overlay_ui = self.clone();
        let docs = self.docs;
        let backend = self.backend;
        let status = self.status;
        let menu = self.backend_menu;
        let menu_backend = self.backend;
        let platform_available = self.platform_available;
        let gdi_available = self.gdi_available;
        view()
            .flex_1()
            .flex_col()
            .relative()
            .bg(move || theme.get().background)
            .on_key_down(move |event: &KeyEvent| {
                if event.key.as_ref() == "Escape" && menu.get() {
                    menu.set(false);
                }
            })
            .on_file_drop(move |event: &FileDropEvent| {
                let paths = event
                    .uris
                    .iter()
                    .filter_map(|uri| file_url_path(uri))
                    .collect::<Vec<_>>();
                if !paths.is_empty() {
                    drop_ui.import_paths(paths);
                }
            })
            .child(dynamic({
                let ui = self.clone();
                move || {
                    let layout = ui.layout();
                    ui.header(layout).into_element()
                }
            }))
            .child(dynamic({
                let ui = self.clone();
                move || {
                    let layout = ui.layout();
                    ui.toolbar(layout).into_element()
                }
            }))
            .child(dynamic({
                let ui = self.clone();
                move || {
                    let layout = ui.layout();
                    ui.body(layout).into_element()
                }
            }))
            .child(self.status_bar())
            .child(when(
                move || pack.is_open(),
                move || overlay_ui.pack.view(theme, docs, backend, status),
            ))
            .child(
                when(move || menu.get(), {
                    let close_ui = self.clone();
                    let close_ui_2 = self.clone();
                    let pick_ui = self.clone();
                    let pick_ui_2 = self.clone();
                    let pick_ui_3 = self.clone();
                    move || {
                        view()
                            .absolute()
                            .inset_0()
                            .on_press(move || close_ui.backend_menu.set(false))
                            .child(
                                view()
                                    .absolute()
                                    .top(px(122.0))
                                    .right(px(16.0))
                                    .w(px(440.0))
                                    .p(px(6.0))
                                    .flex_col()
                                    .rounded(px(14.0))
                                    .border(px(stroke::INK))
                                    .border_color(move || theme.get().ink)
                                    .bg(move || theme.get().panel)
                                    .shadow(shadow::OVERLAY)
                                    .child(
                                        text("查找方式")
                                            .px(px(10.0))
                                            .py(px(8.0))
                                            .text_size(px(14.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(move || theme.get().text_secondary),
                                    )
                                    .child(backend_menu_item(
                                        Backend::Platform,
                                        menu_backend,
                                        platform_available,
                                        theme,
                                        {
                                            let ui = pick_ui.clone();
                                            move |backend| {
                                                ui.set_backend(backend);
                                                ui.backend_menu.set(false);
                                            }
                                        },
                                    ))
                                    .child(backend_menu_item(
                                        Backend::Gdi,
                                        menu_backend,
                                        gdi_available,
                                        theme,
                                        {
                                            let ui = pick_ui_2.clone();
                                            move |backend| {
                                                ui.set_backend(backend);
                                                ui.backend_menu.set(false);
                                            }
                                        },
                                    ))
                                    .child(backend_menu_item(
                                        Backend::FontDb,
                                        menu_backend,
                                        platform_available,
                                        theme,
                                        {
                                            let ui = pick_ui_3.clone();
                                            move |backend| {
                                                ui.set_backend(backend);
                                                ui.backend_menu.set(false);
                                            }
                                        },
                                    ))
                                    .child(
                                        text("切换只影响检查结果，不修改字幕文件。")
                                            .px(px(10.0))
                                            .py(px(8.0))
                                            .text_size(px(14.0))
                                            .text_color(move || theme.get().text_muted),
                                    ),
                            )
                            .on_press(move || close_ui_2.backend_menu.set(false))
                    }
                })
                .otherwise(|| ()),
            )
    }

    fn header(&self, layout: Layout) -> impl IntoElement + use<> {
        let theme = self.theme;
        let docs = self.docs;
        let active = self.active;
        let aggregate = self.aggregate;
        let dark = self.dark;
        let ui = self.clone();
        view()
            .h(px(token_size::TITLE_BAR))
            .flex_row()
            .items_center()
            .px(px(layout.pad_x))
            .gap(px(10.0))
            .bg(move || theme.get().panel)
            .border_b(px(stroke::HAIRLINE))
            .border_b_color(move || theme.get().border_strong)
            .child(brand_mark(theme, dark))
            .child(
                text("ASSF")
                    .text_size(px(14.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(move || theme.get().text),
            )
            .child(
                when(move || !docs.get().is_empty(), {
                    let theme = self.theme;
                    move || {
                        view()
                            .w(px(1.0))
                            .h(px(16.0))
                            .bg(move || theme.get().border_strong)
                    }
                })
                .otherwise(|| ()),
            )
            .child(
                text(move || document_title(&docs.get(), active.get(), aggregate.get()))
                    .text_size(px(14.0))
                    .text_color(move || theme.get().text_secondary)
                    .max_w(px(460.0))
                    .truncate(),
            )
            .child(view().flex_1())
            .child(toggle_theme_button(dark, theme, move || ui.toggle_theme()))
    }

    fn toolbar(&self, layout: Layout) -> impl IntoElement + use<> {
        let theme = self.theme;
        let docs = self.docs;
        let dark = self.dark;
        let query = self.query;
        let backend = self.backend;
        let backend_menu = self.backend_menu;
        let ui_add = self.clone();
        let ui_rescan = self.clone();
        let ui_pack = self.clone();
        let ui_menu = self.clone();
        view()
            .h(px(token_size::TOOL_BAR))
            .flex_row()
            .items_center()
            .px(px(layout.pad_x))
            .gap(px(6.0))
            .bg(move || theme.get().panel)
            .border_b(px(stroke::HAIRLINE))
            .border_b_color(move || theme.get().border_strong)
            .child(reactive_key_button(
                "添加字幕",
                Some(icon::PLUS),
                KeyVariant::Secondary,
                dark,
                || true,
                move || ui_add.add_files(),
            ))
            .child(reactive_key_button(
                "重新扫描",
                Some(icon::REFRESH),
                KeyVariant::Secondary,
                dark,
                move || !docs.get().is_empty(),
                move || ui_rescan.rescan(),
            ))
            .child(view().flex_1())
            .child(when(
                move || layout.search > 0.0,
                move || search_field(query, theme, layout.search),
            ))
            .child(backend_picker(
                backend,
                dark,
                theme,
                backend_menu,
                move || ui_menu.backend_menu.set(!ui_menu.backend_menu.get()),
            ))
            .child(reactive_key_button(
                "打包字体",
                Some(icon::BOX),
                KeyVariant::Primary,
                dark,
                move || !docs.get().is_empty(),
                move || ui_pack.open_pack(),
            ))
    }

    #[allow(
        clippy::too_many_lines,
        reason = "the shell layout is one declarative grid; splitting it would make the pane structure harder to follow"
    )]
    fn body(&self, layout: Layout) -> impl IntoElement + use<> {
        let theme = self.theme;
        let docs = self.docs;
        view()
            .flex_1()
            .flex_row()
            .gap(px(layout.gap))
            .px(px(layout.pad_x))
            .py(px(layout.pad_y))
            .bg(move || theme.get().background)
            .child(
                when(move || layout.shows_sidebar(), {
                    let ui = self.clone();
                    move || ui.sidebar(layout)
                })
                .otherwise(|| ()),
            )
            .child(self.main(layout))
            .child(
                when(
                    move || !docs.get().is_empty() && layout.shows_inspector(),
                    {
                        let ui = self.clone();
                        move || ui.inspector(layout)
                    },
                )
                .otherwise(|| ()),
            )
    }

    #[allow(
        clippy::too_many_lines,
        reason = "the sidebar is one declarative vertical stack; splitting it would scatter the mode, file and filter hierarchy"
    )]
    fn sidebar(&self, layout: Layout) -> impl IntoElement + use<> {
        let theme = self.theme;
        let docs = self.docs;
        let aggregate = self.aggregate;
        let filter = self.filter;
        let counts = self.counts;
        let active = self.active;
        let font_count = self.font_count;
        let ui = self.clone();
        let doc_rows = each(docs, |doc: &LoadedDoc| doc.doc.path.clone(), {
            let ui = ui.clone();
            move |doc, index| {
                let item = doc.get();
                let row_ui = ui.clone();
                doc_row(item, index.get(), aggregate, active, theme, move || {
                    row_ui.select_doc(index.get());
                })
            }
        });
        view()
            .w(px(layout.sidebar))
            .flex_shrink(0.0)
            .flex_col()
            .gap(px(10.0))
            .p(px(12.0))
            .rounded(px(radius::PANEL))
            .border(px(stroke::INK))
            .border_color(move || theme.get().ink)
            .bg(move || theme.get().sidebar)
            .shadow(shadow::PANEL)
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        text("文件")
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(move || theme.get().text),
                    )
                    .child(
                        text(move || docs.get().len().to_string())
                            .text_size(px(14.0))
                            .text_color(move || theme.get().text_muted),
                    )
                    .child(view().flex_1())
                    .child(
                        when(move || docs.get().len() > 1, {
                            let ui = ui.clone();
                            move || {
                                let aggregate_ui = ui.clone();
                                let single_ui = ui.clone();
                                view()
                                    .flex_row()
                                    .gap(px(2.0))
                                    .p(px(2.0))
                                    .rounded(px(8.0))
                                    .bg(move || theme.get().inset)
                                    .child(mode_button(
                                        "聚合",
                                        true,
                                        aggregate,
                                        theme,
                                        move || {
                                            aggregate_ui.set_aggregate(true);
                                        },
                                    ))
                                    .child(mode_button(
                                        "单文件",
                                        false,
                                        aggregate,
                                        theme,
                                        move || {
                                            single_ui.set_aggregate(false);
                                        },
                                    ))
                            }
                        })
                        .otherwise(|| ()),
                    ),
            )
            .child(
                when(move || docs.get().len() > 1, {
                    let ui = ui.clone();
                    move || {
                        let aggregate_ui = ui.clone();
                        aggregate_row(docs, aggregate, counts, theme, move || {
                            aggregate_ui.set_aggregate(true);
                        })
                    }
                })
                .otherwise(|| ()),
            )
            .child(doc_rows)
            .child(
                when(move || docs.get().is_empty(), {
                    let theme = self.theme;
                    move || {
                        text("拖入 .ass / .ssa 开始检查。")
                            .px(px(8.0))
                            .py(px(4.0))
                            .text_size(px(14.0))
                            .text_color(move || theme.get().text_muted)
                    }
                })
                .otherwise(|| ()),
            )
            .child(
                when(move || !docs.get().is_empty(), {
                    let filter_ui = ui.clone();
                    move || {
                        let filter_rows =
                            view()
                                .flex_col()
                                .gap(px(2.0))
                                .children(Filter::ALL.into_iter().map({
                                    let filter_ui = filter_ui.clone();
                                    move |filter_id| {
                                        let select_ui = filter_ui.clone();
                                        filter_button(filter_id, filter, counts, theme, move || {
                                            select_ui.set_filter(filter_id);
                                        })
                                    }
                                }));
                        view()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                view()
                                    .flex_row()
                                    .items_center()
                                    .child(
                                        text("筛选")
                                            .text_size(px(14.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(move || theme.get().text_secondary),
                                    )
                                    .child(view().flex_1())
                                    .child(
                                        text(move || {
                                            counts.get().for_filter(Filter::All).to_string()
                                        })
                                        .text_size(px(14.0))
                                        .text_color(move || theme.get().text_muted),
                                    ),
                            )
                            .child(filter_rows)
                    }
                })
                .otherwise(|| ()),
            )
            .child(view().flex_1())
            .child(
                view()
                    .flex_col()
                    .gap(px(8.0))
                    .p(px(12.0))
                    .rounded(px(12.0))
                    .border(px(stroke::HAIRLINE))
                    .border_color(move || theme.get().border_strong)
                    .bg(move || theme.get().panel)
                    .shadow(shadow::PANEL)
                    .child(
                        text("查找设置")
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(move || theme.get().text),
                    )
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .child(
                                text("系统字体")
                                    .text_size(px(14.0))
                                    .text_color(move || theme.get().text_muted),
                            )
                            .child(view().flex_1())
                            .child(
                                text(move || font_count_label(font_count.get()))
                                    .text_size(px(14.0))
                                    .text_color(move || theme.get().text_secondary),
                            ),
                    )
                    .child(
                        view().on_press(move || ui.rebuild_index()).child(
                            text("重新建立字体索引")
                                .text_size(px(14.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(move || theme.get().accent_text),
                        ),
                    ),
            )
    }

    fn main(&self, layout: Layout) -> impl IntoElement + use<> {
        let theme = self.theme;
        let docs = self.docs;
        let rows = self.rows;
        let selected = self.selected;
        let aggregate = self.aggregate;
        let dark = self.dark;
        let ui = self.clone();
        view()
            .flex_1()
            .min_w(px(0.0))
            .flex_col()
            .rounded(px(radius::PANEL))
            .border(px(stroke::INK))
            .border_color(move || theme.get().ink)
            .bg(move || theme.get().panel)
            .overflow_hidden()
            .shadow(shadow::PANEL)
            .child(
                when(move || docs.get().is_empty(), {
                    move || {
                        let on_zone_ui = ui.clone();
                        let on_button_ui = ui.clone();
                        let on_demo_ui = ui.clone();
                        drop_zone(
                            theme,
                            dark,
                            move || on_zone_ui.add_files(),
                            move || on_button_ui.add_files(),
                            move || on_demo_ui.open_demo(),
                        )
                    }
                })
                .otherwise(move || {
                    view()
                        .flex_1()
                        .flex_col()
                        .child(table_summary(theme, aggregate))
                        .child(table_view(rows, aggregate, selected, theme, layout))
                }),
            )
    }

    fn inspector(&self, layout: Layout) -> impl IntoElement + use<> {
        let theme = self.theme;
        let selected_row = self.selected_row;
        let tab = self.inspector_tab;
        let engines = self.engines;
        let backend = self.backend;
        let preview = PreviewState {
            family: self.preview_family,
            error: self.preview_error,
            note: self.preview_note,
            text: self.preview_text,
            size: self.preview_size,
            bg: self.preview_bg,
            metadata: self.metadata,
            metadata_error: self.metadata_error,
        };
        view()
            .w(px(layout.inspector))
            .flex_shrink(0.0)
            .flex_col()
            .rounded(px(radius::PANEL))
            .border(px(stroke::INK))
            .border_color(move || theme.get().ink)
            .bg(move || theme.get().panel)
            .overflow_hidden()
            .shadow(shadow::PANEL)
            .child(dynamic(move || {
                selected_row.get().map_or_else(
                    || inspector_empty(theme).into_element(),
                    |row| inspector_body(row, theme, preview, tab, engines, backend).into_element(),
                )
            }))
    }

    fn status_bar(&self) -> impl IntoElement + use<> {
        let theme = self.theme;
        let status = self.status;
        let backend = self.backend;
        view()
            .h(px(token_size::STATUS_BAR))
            .flex_row()
            .items_center()
            .px(px(16.0))
            .gap(px(12.0))
            .bg(move || theme.get().status_bar)
            .border_t(px(stroke::INK))
            .border_t_color(move || theme.get().status_bar)
            .child(
                text(move || status.get())
                    .text_size(px(14.0))
                    .text_color(move || theme.get().status_bar_text),
            )
            .child(view().flex_1())
            .child(
                text(move || format!("{} · {}", backend.get().display_label(), os_label()))
                    .text_size(px(14.0))
                    .text_color(move || theme.get().status_bar_text),
            )
    }

    fn add_files(&self) {
        let ui = self.clone();
        let picked = pick_paths(
            OpenDialog::files()
                .multiple(true)
                .filter(FileFilter::new("字幕", ["ass", "ssa"])),
        );
        spawn(async move {
            match picked.await {
                Ok(Some(paths)) => ui.import_paths(paths),
                Ok(None) => {}
                Err(error) => ui.status.set(format!("无法打开文件对话框：{error}")),
            }
        });
    }

    fn ensure_provider(&self) -> bool {
        if self.provider.borrow().is_some() {
            return true;
        }
        match ProviderSet::load() {
            Ok(provider) => {
                let backend = provider.backend();
                let count = provider.face_count();
                let platform = provider.platform_available();
                let gdi = provider.gdi_available();
                *self.provider.borrow_mut() = Some(provider);
                self.backend.set(backend);
                self.platform_available.set(platform);
                self.gdi_available.set(gdi);
                self.font_count.set(count);
                true
            }
            Err(error) => {
                self.status.set(error.to_string());
                false
            }
        }
    }

    fn import_paths(&self, paths: Vec<PathBuf>) {
        if !self.ensure_provider() {
            return;
        }
        let mut added = Vec::new();
        let mut errors = Vec::new();
        let provider_guard = self.provider.borrow();
        let Some(provider) = provider_guard.as_ref() else {
            self.status.set("系统字体索引不可用".to_owned());
            return;
        };
        for path in paths {
            match read_and_analyze(&path, provider) {
                Ok(loaded) => added.push(loaded),
                Err(error) => errors.push(error),
            }
        }
        drop(provider_guard);
        if added.is_empty() {
            self.status.set(if errors.is_empty() {
                "没有可载入的字幕".to_owned()
            } else {
                errors.join(" · ")
            });
            return;
        }
        let start = self.docs.get().len();
        let mut docs = self.docs.get();
        docs.extend(added);
        self.docs.set(docs);
        self.active.set(Some(start));
        self.aggregate.set(self.docs.get().len() > 1);
        self.selected.set(self.first_row_key());
        self.status.set(if errors.is_empty() {
            format!("已载入 {} 个字幕", self.docs.get().len())
        } else {
            format!(
                "已载入 {} 个字幕；{}",
                self.docs.get().len(),
                errors.join(" · ")
            )
        });
    }

    fn open_demo(&self) {
        if !self.ensure_provider() {
            return;
        }
        let provider_guard = self.provider.borrow();
        let Some(provider) = provider_guard.as_ref() else {
            self.status.set("系统字体索引不可用".to_owned());
            return;
        };
        let path = PathBuf::from("示例 - MV - 03.ass");
        let parsed = parse_ass(
            include_str!("../../assets/demo.ass"),
            path,
            SourceEncoding::UTF_8,
        );
        let doc = match parsed {
            Ok(doc) => doc,
            Err(error) => {
                self.status.set(error.to_string());
                return;
            }
        };
        let results = analyze_doc(provider, &doc);
        drop(provider_guard);
        let start = self.docs.get().len();
        let mut docs = self.docs.get();
        docs.push(LoadedDoc::new(doc, results));
        self.docs.set(docs);
        self.active.set(Some(start));
        self.aggregate.set(self.docs.get().len() > 1);
        self.selected.set(self.first_row_key());
        self.status.set("已打开示例字幕".to_owned());
    }

    fn first_row_key(&self) -> Option<String> {
        build_table(
            &self.docs.get(),
            self.active.get(),
            self.aggregate.get(),
            self.filter.get(),
            &self.query.get(),
        )
        .rows
        .first()
        .map(|row| row.key.clone())
    }

    fn select_doc(&self, index: usize) {
        self.active.set(Some(index));
        self.aggregate.set(false);
        self.selected.set(self.first_row_key());
        self.status.set("已切换到单文件列表".to_owned());
    }

    fn set_aggregate(&self, aggregate: bool) {
        if aggregate && self.docs.get().len() < 2 {
            return;
        }
        self.aggregate.set(aggregate);
        self.selected.set(self.first_row_key());
        self.status.set(if aggregate {
            "已切换到全部文件".to_owned()
        } else {
            "已切换到单文件列表".to_owned()
        });
    }

    fn set_filter(&self, filter: Filter) {
        self.filter.set(filter);
        self.selected.set(self.first_row_key());
        self.status.set(format!("筛选：{}", filter.label()));
    }

    fn rescan(&self) {
        if !self.ensure_provider() || self.reanalyze().is_none() {
            self.status.set("系统字体索引不可用".to_owned());
            return;
        }
        self.status.set("已重新扫描".to_owned());
    }

    fn reanalyze(&self) -> Option<(usize, Backend)> {
        let provider_guard = self.provider.borrow();
        let provider = provider_guard.as_ref()?;
        let docs = self
            .docs
            .get()
            .into_iter()
            .map(|loaded| LoadedDoc::new(loaded.doc.clone(), analyze_doc(provider, &loaded.doc)))
            .collect::<Vec<_>>();
        let summary = (provider.face_count(), provider.backend());
        drop(provider_guard);
        self.docs.set(docs);
        self.selected.set(self.first_row_key());
        Some(summary)
    }

    fn set_backend(&self, backend: Backend) {
        if backend == Backend::FontDb && self.docs.get().is_empty() {
            self.backend.set(backend);
            self.status
                .set(format!("已切换字体后端：{}", backend.label()));
            return;
        }
        if !self.ensure_provider() {
            if backend == Backend::FontDb {
                self.backend.set(backend);
                self.status
                    .set(format!("已切换字体后端：{}", backend.label()));
            } else {
                self.status.set("该平台字体后端不可用".to_owned());
            }
            return;
        }
        let changed = self
            .provider
            .borrow_mut()
            .as_mut()
            .is_some_and(|provider| provider.set_backend(backend));
        if !changed {
            self.status.set("该平台字体后端不可用".to_owned());
            return;
        }
        if let Some((count, active)) = self.reanalyze() {
            self.backend.set(active);
            self.font_count.set(count);
            self.status
                .set(format!("已切换字体后端：{}", active.label()));
        }
    }

    fn rebuild_index(&self) {
        if !self.ensure_provider() {
            return;
        }
        let rebuilt = self
            .provider
            .borrow_mut()
            .as_mut()
            .map(ProviderSet::rebuild);
        match rebuilt {
            Some(Ok(())) => {
                if let Some((count, active)) = self.reanalyze() {
                    self.backend.set(active);
                    self.platform_available.set(
                        self.provider
                            .borrow()
                            .as_ref()
                            .is_some_and(ProviderSet::platform_available),
                    );
                    self.gdi_available.set(
                        self.provider
                            .borrow()
                            .as_ref()
                            .is_some_and(ProviderSet::gdi_available),
                    );
                    self.font_count.set(count);
                    self.status.set(format!("字体索引已重建：{count} 个"));
                }
            }
            Some(Err(error)) => self.status.set(error.to_string()),
            None => self.status.set("系统字体索引不可用".to_owned()),
        }
    }

    fn open_pack(&self) {
        let docs = self.docs.get();
        if docs.is_empty() {
            self.status.set("先载入字幕".to_owned());
            return;
        }
        self.pack.open_for(&docs, self.backend.get().label());
        self.status.set("选择要打包的字体".to_owned());
    }

    fn toggle_theme(&self) {
        let dark = !self.dark.get();
        self.dark.set(dark);
        set_color_scheme(if dark {
            Appearance::Dark
        } else {
            Appearance::Light
        });
        self.status.set(if dark {
            "已切换为深色模式".to_owned()
        } else {
            "已切换为浅色模式".to_owned()
        });
    }
}

fn read_and_analyze(path: &Path, provider: &ProviderSet) -> Result<LoadedDoc, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("{}：{error}", path.display()))?;
    let decoded = decode_subtitle(&bytes).map_err(|error| error.to_string())?;
    let doc = parse_ass(&decoded.text, path.to_path_buf(), decoded.encoding)
        .map_err(|error| error.to_string())?;
    let results = analyze_doc(provider, &doc);
    Ok(LoadedDoc::new(doc, results))
}

fn font_count_label(count: usize) -> String {
    if count == 0 {
        "未加载".to_owned()
    } else {
        format!("{count} 个")
    }
}

fn document_title(docs: &[LoadedDoc], active: Option<usize>, aggregate: bool) -> String {
    if aggregate && docs.len() > 1 {
        format!("全部文件 · {} 个字幕", docs.len())
    } else {
        active
            .and_then(|index| docs.get(index))
            .map_or_else(String::new, |loaded| loaded.doc.file_name.clone())
    }
}

fn inspector_empty(theme: Memo<Theme>) -> impl IntoElement {
    view()
        .flex_1()
        .items_center()
        .justify_center()
        .p(px(24.0))
        .child(
            text("选择一个字体\n查看信息和预览")
                .text_size(px(14.0))
                .text_color(move || theme.get().text_muted),
        )
}

#[allow(
    clippy::needless_pass_by_value,
    reason = "the row is consumed into the static inspector view so every captured closure owns its own text"
)]
#[allow(
    clippy::too_many_lines,
    reason = "the inspector keeps the preview, metadata and path actions in one scrollable column"
)]
fn inspector_body(
    row: TableRow,
    theme: Memo<Theme>,
    preview: PreviewState,
    tab: Signal<InspectorTab>,
    engines: Signal<Vec<EngineOutcome>>,
    backend: Signal<Backend>,
) -> impl IntoElement {
    let path = row.face.path.clone();
    let copy_path = path.clone();
    let has_path = copy_path.is_some();
    let path_text = path
        .as_ref()
        .map_or_else(String::new, |value| value.display().to_string());
    let coverage = row.coverage.clone();
    let glyph_fallbacks = row.glyph_fallbacks.clone();
    let unresolved = row.unresolved.clone();
    let chars = row.chars.clone();
    let usage = row.usage;
    let family = row.family.clone();
    let status = row.status;
    view()
        .flex_1()
        .flex_col()
        .child(
            view()
                .px(px(18.0))
                .pt(px(16.0))
                .pb(px(12.0))
                .border_b(px(stroke::HAIRLINE))
                .border_b_color(move || theme.get().border_strong)
                .child(
                    text(family)
                        .text_size(px(20.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme.get().text)
                        .truncate(),
                )
                .child(view().mt(px(4.0)).child(status_view(status, theme))),
        )
        .child(
            view()
                .mx(px(18.0))
                .mt(px(12.0))
                .rounded(px(12.0))
                .border(px(stroke::HAIRLINE))
                .border_color(move || theme.get().border_strong)
                .overflow_hidden()
                .bg(move || theme.get().inset)
                .child(
                    view()
                        .h(px(token_size::PREVIEW))
                        .w_full()
                        .relative()
                        .overflow_hidden()
                        .items_center()
                        .justify_center()
                        .p(px(16.0))
                        .bg(move || preview_bg_color(preview.bg.get(), theme))
                        .child(when(
                            move || preview.bg.get() == PreviewBg::Grid,
                            move || checker_background(theme),
                        ))
                        .child(
                            text(move || preview.text.get())
                                .text_size(move || px(preview.size.get()))
                                .font_family(move || SharedString::from(preview.family.get()))
                                .text_color(move || preview_fg_color(preview.bg.get(), theme)),
                        ),
                )
                .child(
                    view()
                        .h(px(44.0))
                        .px(px(10.0))
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .border_t(px(stroke::HAIRLINE))
                        .border_t_color(move || theme.get().border)
                        .bg(move || theme.get().panel)
                        .child(
                            input()
                                .flex_1()
                                .h_full()
                                .border(px(0.0))
                                .bg(move || theme.get().panel)
                                .text_size(px(14.0))
                                .text_color(move || theme.get().text)
                                .value(move || preview.text.get())
                                .placeholder("预览文字")
                                .on_change(move |value: &str| preview.text.set(value.to_owned())),
                        )
                        .child(size_button("−", -4.0_f32, preview, theme))
                        .child(
                            text(move || format!("{:.0}", preview.size.get()))
                                .text_size(px(14.0))
                                .text_color(move || theme.get().text_muted),
                        )
                        .child(size_button("+", 4.0_f32, preview, theme))
                        .child(view().flex_1())
                        .child(bg_cycle_button(preview, theme)),
                ),
        )
        .child(when(
            move || !preview.note.get().is_empty() || !preview.error.get().is_empty(),
            move || {
                view().px(px(18.0)).pt(px(8.0)).child(
                    text(move || {
                        let error = preview.error.get();
                        if error.is_empty() {
                            preview.note.get()
                        } else {
                            error
                        }
                    })
                    .text_size(px(14.0))
                    .text_color(move || {
                        if preview.error.get().is_empty() {
                            theme.get().text_muted
                        } else {
                            theme.get().red
                        }
                    }),
                )
            },
        ))
        .child(
            view()
                .px(px(18.0))
                .py(px(10.0))
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .child(
                    text("文件")
                        .text_size(px(14.0))
                        .text_color(move || theme.get().text_muted),
                )
                .child(
                    text(path_text)
                        .flex_1()
                        .font_family(MONO_FAMILY)
                        .text_size(px(14.0))
                        .text_color(move || theme.get().text_secondary)
                        .truncate(),
                )
                .child(when(move || has_path, {
                    let copy = copy_path;
                    move || {
                        view()
                            .w(px(26.0))
                            .h(px(26.0))
                            .items_center()
                            .justify_center()
                            .rounded(px(4.0))
                            .border(px(stroke::HAIRLINE))
                            .border_color(move || theme.get().border)
                            .bg(move || theme.get().panel)
                            .hover(move |style| style.bg(theme.get().inset))
                            .on_press({
                                let copy = copy.clone();
                                move || {
                                    if let Some(path) = copy.clone() {
                                        spawn(async move {
                                            let _ = set_clipboard(path.display().to_string()).await;
                                        });
                                    }
                                }
                            })
                            .child(icon(icon::COPY, 14.0, theme.get().text_muted))
                            .label("复制路径")
                    }
                })),
        )
        .child(tab_bar(tab, theme))
        .child(
            scroll()
                .flex_1()
                .child(view().px(px(18.0)).py(px(14.0)).child(dynamic(move || {
                    match tab.get() {
                        InspectorTab::Meta => {
                            metadata_tab(preview.metadata, preview.metadata_error, theme)
                                .into_element()
                        }
                        InspectorTab::Glyph => coverage_tab(
                            &coverage,
                            &chars,
                            usage,
                            &glyph_fallbacks,
                            &unresolved,
                            theme,
                        )
                        .into_element(),
                        InspectorTab::Engines => {
                            engines_tab(engines, backend, theme).into_element()
                        }
                    }
                }))),
        )
}

fn size_button(
    label: &'static str,
    delta: f32,
    preview: PreviewState,
    theme: Memo<Theme>,
) -> impl IntoElement {
    view()
        .w(px(28.0))
        .h(px(28.0))
        .items_center()
        .justify_center()
        .rounded(px(7.0))
        .border_1()
        .border_color(move || theme.get().border_strong)
        .on_press(move || {
            preview.size.update(|value| {
                *value = (*value + delta).clamp(16.0, 64.0);
            });
        })
        .child(
            text(label)
                .text_size(px(14.0))
                .text_color(move || theme.get().text),
        )
}

fn bg_cycle_button(preview: PreviewState, theme: Memo<Theme>) -> impl IntoElement {
    view()
        .w(px(26.0))
        .h(px(26.0))
        .items_center()
        .justify_center()
        .rounded(px(6.0))
        .hover(move |style| style.bg(theme.get().inset))
        .on_press(move || {
            let next = preview.bg.get().next();
            preview.bg.set(next);
        })
        .child(dynamic(move || {
            let markup = match preview.bg.get() {
                PreviewBg::Light => icon::GRID,
                PreviewBg::Dark => icon::SUN,
                PreviewBg::Grid => icon::MOON,
            };
            icon(markup, 15.0, theme.get().text_muted).into_element()
        }))
        .label("切换预览背景")
}

fn checker_background(theme: Memo<Theme>) -> impl IntoElement {
    view()
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .w_full()
        .h_full()
        .children((0..5).map(move |row| {
            view().flex_row().children((0..10).map(move |col| {
                let dark = ((row ^ col) & 1) == 1;
                view().w(px(40.0)).h(px(30.0)).bg(move || {
                    if dark {
                        theme.get().inset
                    } else {
                        theme.get().panel
                    }
                })
            }))
        }))
}

fn preview_bg_color(bg: PreviewBg, theme: Memo<Theme>) -> Rgba {
    let theme = theme.get();
    match bg {
        PreviewBg::Light | PreviewBg::Grid => theme.panel,
        PreviewBg::Dark => theme.text,
    }
}

fn preview_fg_color(bg: PreviewBg, theme: Memo<Theme>) -> Rgba {
    let theme = theme.get();
    match bg {
        PreviewBg::Light | PreviewBg::Grid => theme.text,
        PreviewBg::Dark => theme.panel,
    }
}

/// The root component mounted by `nsh run`, `nsh package` and `cargo run`.
#[component]
pub fn App() -> impl IntoElement {
    let ui = Ui::new();
    app_window().id("main").content(move || ui.root())
}
