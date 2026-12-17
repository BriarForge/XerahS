//! Consolidated main window (ShareX-Lite style): compact capture & pipeline toolbar
//! on top of the live searchable thumbnail-grid / list History view with Optimistic Undo.

use nsh_base::{button, theme};
use nsh_core::{element::open_url, prelude::*};
use xerahs_core::state::{AppCommand, CaptureSettingKey, UndoBannerState};

use crate::{
    store::{self, HistoryFilter, HistoryViewMode},
    ui,
};

fn pill_toggle(
    id: &'static str,
    label: &'static str,
    active: impl Fn() -> bool + Copy + 'static,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    button()
        .test_id(id)
        .accessibility_label(label)
        .h(px(26.0))
        .px_2p5()
        .rounded(px(99.0))
        .border_1()
        .border_color(move || {
            if active() {
                theme().primary
            } else {
                theme().border
            }
        })
        .bg(move || {
            if active() {
                theme().primary.opacity(0.14)
            } else {
                theme().background
            }
        })
        .hover(|s| s.opacity(0.85))
        .items_center()
        .justify_center()
        .on_press(on_press)
        .child(
            text(label)
                .text_size(px(12.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || {
                    if active() {
                        theme().primary
                    } else {
                        theme().muted_foreground
                    }
                }),
        )
}

fn header_toolbar() -> impl IntoElement {
    view()
        .px_4()
        .py_2()
        .gap_2()
        .flex_row()
        .flex_wrap()
        .items_center()
        .justify_between()
        .border_b_1()
        .border_color(move || theme().border)
        .bg(move || theme().card)
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(ui::command_primary_btn(AppCommand::CaptureRegion, || {
                    store::dispatch(AppCommand::CaptureRegion);
                }))
                .child(ui::command_secondary_btn(AppCommand::CaptureScreen, || {
                    store::dispatch(AppCommand::CaptureScreen);
                }))
                .child(ui::command_secondary_btn(AppCommand::CaptureWindow, || {
                    store::dispatch(AppCommand::CaptureWindow);
                }))
                .child(ui::secondary_btn_reactive(
                    "cmd-record-screen",
                    "Toggle Screen Recording",
                    || {
                        if store::is_recording_screen() {
                            "Stop Recording".into()
                        } else {
                            "Record (MP4)".into()
                        }
                    },
                    store::toggle_screen_recording,
                ))
                .child(ui::command_secondary_btn(AppCommand::OpenEditor, || {
                    store::dispatch(AppCommand::OpenEditor);
                })),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_1()
                .child(pill_toggle(
                    "history-view-grid",
                    "Grid",
                    || store::history_view_mode() == HistoryViewMode::Grid,
                    || store::set_history_view_mode(HistoryViewMode::Grid),
                ))
                .child(pill_toggle(
                    "history-view-grid-preview",
                    "Grid + Preview",
                    || store::history_view_mode() == HistoryViewMode::GridPreview,
                    || store::set_history_view_mode(HistoryViewMode::GridPreview),
                ))
                .child(pill_toggle(
                    "history-view-list-preview",
                    "List + Preview",
                    || store::history_view_mode() == HistoryViewMode::ListPreview,
                    || store::set_history_view_mode(HistoryViewMode::ListPreview),
                )),
        )
}

fn filter_and_pipeline_bar() -> impl IntoElement {
    view()
        .px_4()
        .py_2()
        .gap_2()
        .border_b_1()
        .border_color(move || theme().border)
        .bg(move || theme().background)
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .flex_1()
                        .child(view().w(px(260.0)).child(ui::text_field(
                            "history-search",
                            "Filter captures by filename, kind, or URL...",
                            store::search_query,
                            |v| store::set_search_query(v.to_owned()),
                        )))
                        .child(pill_toggle(
                            "filter-all",
                            "All",
                            || store::history_filter() == HistoryFilter::All,
                            || store::set_history_filter(HistoryFilter::All),
                        ))
                        .child(pill_toggle(
                            "filter-images",
                            "Images",
                            || store::history_filter() == HistoryFilter::Images,
                            || store::set_history_filter(HistoryFilter::Images),
                        ))
                        .child(pill_toggle(
                            "filter-videos",
                            "Videos",
                            || store::history_filter() == HistoryFilter::Videos,
                            || store::set_history_filter(HistoryFilter::Videos),
                        ))
                        .child(pill_toggle(
                            "filter-uploaded",
                            "Uploaded",
                            || store::history_filter() == HistoryFilter::Uploaded,
                            || store::set_history_filter(HistoryFilter::Uploaded),
                        )),
                )
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(ui::badge(store::history_count_label))
                        .child(ui::badge(store::filename_preview)),
                ),
        )
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_1()
                .child(
                    text("After capture:")
                        .text_size(px(11.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || theme().muted_foreground)
                        .pr_1(),
                )
                .child(pill_toggle(
                    "toggle-save-image",
                    "Save",
                    || store::settings().save_image_after_capture,
                    || {
                        let cur = store::settings().save_image_after_capture;
                        store::set_capture_setting(CaptureSettingKey::SaveImage, !cur);
                    },
                ))
                .child(pill_toggle(
                    "toggle-copy-image",
                    "Copy Image",
                    || store::settings().copy_image_after_capture,
                    || {
                        let cur = store::settings().copy_image_after_capture;
                        store::set_capture_setting(CaptureSettingKey::CopyImage, !cur);
                    },
                ))
                .child(pill_toggle(
                    "toggle-open-editor",
                    "Open Editor",
                    || store::settings().open_editor_after_capture,
                    || {
                        let cur = store::settings().open_editor_after_capture;
                        store::set_capture_setting(CaptureSettingKey::OpenEditor, !cur);
                    },
                ))
                .child(pill_toggle(
                    "toggle-upload",
                    "Upload",
                    || store::settings().upload_after_capture,
                    || {
                        let cur = store::settings().upload_after_capture;
                        store::set_capture_setting(CaptureSettingKey::Upload, !cur);
                    },
                ))
                .child(pill_toggle(
                    "toggle-copy-url",
                    "Copy URL",
                    || store::settings().copy_url_after_upload,
                    || {
                        let cur = store::settings().copy_url_after_upload;
                        store::set_capture_setting(CaptureSettingKey::CopyUrl, !cur);
                    },
                )),
        )
}

fn undo_banner() -> impl IntoElement {
    when(
        || {
            matches!(
                store::undo_banner(),
                UndoBannerState::PendingHistoryRestore { .. }
            )
        },
        || {
            view()
                .mx_4()
                .mt_3()
                .flex_row()
                .items_center()
                .justify_between()
                .px_3()
                .py_2()
                .rounded(px(6.0))
                .bg(move || theme().accent)
                .border_1()
                .border_color(move || theme().border)
                .child(
                    text(move || match store::undo_banner() {
                        UndoBannerState::PendingHistoryRestore { entry, .. } => {
                            format!("Deleted {}", entry.filename)
                        }
                        UndoBannerState::Hidden => String::new(),
                    })
                    .text_size(px(13.0))
                    .text_color(move || theme().accent_foreground),
                )
                .child(
                    view()
                        .flex_row()
                        .gap_2()
                        .child(ui::command_primary_btn(
                            AppCommand::UndoHistoryDelete,
                            || store::dispatch(AppCommand::UndoHistoryDelete),
                        ))
                        .child(ui::secondary_btn_id(
                            "dismiss-undo-banner",
                            "Dismiss",
                            None,
                            store::dismiss_undo_banner,
                        )),
                )
        },
    )
}

fn history_grid_view() -> impl IntoElement {
    view()
        .flex_row()
        .flex_wrap()
        .gap_3()
        .child(each(
            store::history_entries,
            |item| item.id.clone(),
            |item, _| {
                let entry = item.get_untracked();
                let id_sel = entry.id.clone();
                let id_border = entry.id.clone();
                let id_copy = entry.id.clone();
                let id_reveal = entry.id.clone();
                let id_edit = entry.id.clone();
                let id_del = entry.id.clone();
                let del_id = format!("delete-{}", entry.id);
                let thumb = store::history_thumbnail(entry.file_path.as_deref());
                let url_label = entry.url.clone();

                let preview: AnyElement = if let Some(src) = thumb {
                    image(src)
                        .w_full()
                        .h(px(124.0))
                        .object_fit(ResizeMode::Cover)
                        .rounded(px(4.0))
                        .into_element()
                } else {
                    view()
                        .w_full()
                        .h(px(124.0))
                        .rounded(px(4.0))
                        .bg(move || theme().muted)
                        .items_center()
                        .justify_center()
                        .child(
                            text(format!("{} · {}×{}", entry.kind, entry.width, entry.height))
                                .text_size(px(11.0))
                                .text_color(move || theme().muted_foreground),
                        )
                        .into_element()
                };

                let mut card = view()
                    .w(px(236.0))
                    .p_2p5()
                    .gap_2()
                    .rounded(px(8.0))
                    .bg(move || theme().card)
                    .border_1()
                    .border_color(move || {
                        if store::selected_history_entry().is_some_and(|e| e.id == id_border) {
                            theme().primary
                        } else {
                            theme().border
                        }
                    })
                    .child(
                        button()
                            .test_id(&format!("select-{}", entry.id))
                            .accessibility_label(format!("Select {}", entry.filename))
                            .w_full()
                            .on_press(move || store::select_history_entry(id_sel.clone()))
                            .child(preview),
                    )
                    .child(
                        view()
                            .gap_0p5()
                            .child(
                                text(entry.filename.clone())
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(move || theme().foreground)
                                    .truncate(),
                            )
                            .child(
                                text(format!(
                                    "{} · {}×{} · {}",
                                    entry.kind, entry.width, entry.height, entry.timestamp
                                ))
                                .text_size(px(11.0))
                                .text_color(move || theme().muted_foreground)
                                .truncate(),
                            ),
                    );

                if let Some(u) = url_label {
                    card = card.child(
                        text(u)
                            .text_size(px(11.0))
                            .text_color(move || theme().primary)
                            .truncate(),
                    );
                }

                card.child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap_1()
                        .child(ui::secondary_btn_reactive(
                            format!("copy-{}", entry.id),
                            format!("Copy link or path for {}", entry.filename),
                            move || {
                                if item.get().url.is_some() {
                                    "Copy URL".into()
                                } else {
                                    "Copy".into()
                                }
                            },
                            move || store::history_copy_target(&id_copy),
                        ))
                        .child(ui::secondary_btn_reactive(
                            format!("reveal-{}", entry.id),
                            format!("Reveal {}", entry.filename),
                            || "Reveal".into(),
                            move || store::history_reveal(&id_reveal),
                        ))
                        .child(ui::secondary_btn_reactive(
                            format!("edit-{}", entry.id),
                            format!("Edit {}", entry.filename),
                            || "Edit".into(),
                            move || store::history_open_in_editor(&id_edit),
                        ))
                        .child(ui::danger_btn(
                            del_id,
                            "Delete",
                            format!("Delete {}", entry.filename),
                            move || store::remove_history_entry(&id_del),
                        )),
                )
            },
        ))
}

fn history_list_view() -> impl IntoElement {
    view().gap_2().child(each(
        store::history_entries,
        |item| item.id.clone(),
        |item, _| {
            let entry = item.get_untracked();
            let id_sel = entry.id.clone();
            let id_border = entry.id.clone();
            let id_copy = entry.id.clone();
            let id_reveal = entry.id.clone();
            let id_edit = entry.id.clone();
            let id_del = entry.id.clone();
            let del_id = format!("delete-{}", entry.id);
            let thumb = store::history_thumbnail(entry.file_path.as_deref());

            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_2()
                .p_2p5()
                .rounded(px(6.0))
                .bg(move || theme().card)
                .border_1()
                .border_color(move || {
                    if store::selected_history_entry().is_some_and(|e| e.id == id_border) {
                        theme().primary
                    } else {
                        theme().border
                    }
                })
                .child(
                    button()
                        .test_id(&format!("select-{}", entry.id))
                        .accessibility_label(format!("Select {}", entry.filename))
                        .flex_1()
                        .min_w_0()
                        .on_press(move || store::select_history_entry(id_sel.clone()))
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap_2p5()
                                .flex_1()
                                .min_w_0()
                                .when_some(thumb, |v, src| {
                                    v.child(
                                        image(src)
                                            .w(px(48.0))
                                            .h(px(34.0))
                                            .object_fit(ResizeMode::Cover)
                                            .rounded(px(4.0)),
                                    )
                                })
                                .child(
                                    view()
                                        .gap_0p5()
                                        .flex_1()
                                        .min_w_0()
                                        .child(
                                            text(entry.filename.clone())
                                                .text_size(px(12.0))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(move || theme().foreground)
                                                .truncate(),
                                        )
                                        .child(
                                            text(move || {
                                                let cur = item.get();
                                                format!(
                                                    "{} · {}×{} · {}",
                                                    cur.kind, cur.width, cur.height, cur.timestamp
                                                )
                                            })
                                            .text_size(px(11.0))
                                            .text_color(move || theme().muted_foreground)
                                            .truncate(),
                                        ),
                                ),
                        ),
                )
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .child(ui::secondary_btn_reactive(
                            format!("copy-{}", entry.id),
                            format!("Copy link or path for {}", entry.filename),
                            move || {
                                if item.get().url.is_some() {
                                    "Copy URL".into()
                                } else {
                                    "Copy".into()
                                }
                            },
                            move || store::history_copy_target(&id_copy),
                        ))
                        .child(ui::secondary_btn_reactive(
                            format!("reveal-{}", entry.id),
                            format!("Reveal {}", entry.filename),
                            || "Reveal".into(),
                            move || store::history_reveal(&id_reveal),
                        ))
                        .child(ui::secondary_btn_reactive(
                            format!("edit-{}", entry.id),
                            format!("Edit {}", entry.filename),
                            || "Edit".into(),
                            move || store::history_open_in_editor(&id_edit),
                        ))
                        .child(ui::danger_btn(
                            del_id,
                            "Delete",
                            format!("Delete {}", entry.filename),
                            move || store::remove_history_entry(&id_del),
                        )),
                )
        },
    ))
}

fn preview_pane() -> impl IntoElement {
    view()
        .flex_1()
        .min_w(px(320.0))
        .p_4()
        .bg(move || theme().background)
        .child(dynamic(move || {
            let Some(entry) = store::selected_history_entry() else {
                return view()
                    .flex_1()
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(move || theme().border)
                    .bg(move || theme().card)
                    .items_center()
                    .justify_center()
                    .child(
                        text("Select a capture to preview")
                            .text_size(px(13.0))
                            .text_color(move || theme().muted_foreground),
                    )
                    .into_element();
            };

            let id_copy = entry.id.clone();
            let id_reveal = entry.id.clone();
            let id_edit = entry.id.clone();
            let id_del = entry.id.clone();
            let img_src = store::history_full_preview(entry.file_path.as_deref());
            let url_opt = entry.url.clone();
            let has_url = url_opt.is_some();

            let visual: AnyElement = if let Some(src) = img_src {
                image(src)
                    .flex_1()
                    .w_full()
                    .h_full()
                    .object_fit(ResizeMode::Contain)
                    .into_element()
            } else {
                view()
                    .flex_1()
                    .w_full()
                    .items_center()
                    .justify_center()
                    .child(
                        text(format!("{} · {}×{}", entry.kind, entry.width, entry.height))
                            .text_size(px(13.0))
                            .text_color(move || theme().muted_foreground),
                    )
                    .into_element()
            };

            let mut meta = view()
                .gap_1()
                .child(
                    text(entry.filename.clone())
                        .test_id("preview-pane-filename")
                        .text_size(px(14.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().foreground)
                        .truncate(),
                )
                .child(
                    text(format!(
                        "{} · {}×{} · {}",
                        entry.kind, entry.width, entry.height, entry.timestamp
                    ))
                    .text_size(px(12.0))
                    .text_color(move || theme().muted_foreground),
                );

            if let Some(ref p) = entry.file_path {
                meta = meta.child(
                    text(p.clone())
                        .text_size(px(11.0))
                        .text_color(move || theme().muted_foreground)
                        .truncate(),
                );
            }
            if let Some(u) = url_opt {
                let u_open = u.clone();
                meta = meta.child(
                    button()
                        .on_press(move || {
                            let _ = open_url(&u_open);
                        })
                        .hover(|s| s.opacity(0.8))
                        .child(
                            text(u)
                                .text_size(px(12.0))
                                .underline()
                                .text_color(move || theme().primary)
                                .truncate(),
                        ),
                );
            }

            view()
                .flex_1()
                .gap_3()
                .p_4()
                .rounded(px(8.0))
                .border_1()
                .border_color(move || theme().border)
                .bg(move || theme().card)
                .child(
                    view()
                        .flex_1()
                        .min_h(px(220.0))
                        .p_2()
                        .rounded(px(6.0))
                        .bg(move || theme().muted)
                        .items_center()
                        .justify_center()
                        .child(visual),
                )
                .child(meta)
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .child(ui::primary_btn_id(
                            "preview-copy",
                            if has_url { "Copy URL" } else { "Copy Path" },
                            None,
                            move || store::history_copy_target(&id_copy),
                        ))
                        .child(ui::secondary_btn_id(
                            "preview-reveal",
                            "Reveal",
                            None,
                            move || store::history_reveal(&id_reveal),
                        ))
                        .child(ui::secondary_btn_id(
                            "preview-edit",
                            "Open in Editor",
                            None,
                            move || store::history_open_in_editor(&id_edit),
                        ))
                        .child(ui::danger_btn(
                            "preview-delete".to_owned(),
                            "Delete",
                            "Delete selected capture",
                            move || store::remove_history_entry(&id_del),
                        )),
                )
                .into_element()
        }))
}

pub fn capture_page() -> impl IntoElement {
    view()
        .flex_1()
        .bg(move || theme().background)
        .child(header_toolbar())
        .child(filter_and_pipeline_bar())
        .child(undo_banner())
        .child(
            view()
                .flex_1()
                .child(dynamic(move || match store::history_view_mode() {
                    HistoryViewMode::Grid => scroll()
                        .flex_1()
                        .child(
                            view()
                                .p_4()
                                .gap_3()
                                .child(when(
                                    || store::history_entries().is_empty(),
                                    || {
                                        ui::empty_state(
                                            "No captures yet",
                                            "Take a region or screen capture to populate your consolidated history.",
                                            "empty-capture-cta",
                                            "Capture Region",
                                            || store::dispatch(AppCommand::CaptureRegion),
                                        )
                                    },
                                ))
                                .child(history_grid_view()),
                        )
                        .into_element(),
                    HistoryViewMode::GridPreview => view()
                        .flex_1()
                        .flex_row()
                        .child(
                            scroll()
                                .w(px(520.0))
                                .border_r_1()
                                .border_color(move || theme().border)
                                .child(
                                    view()
                                        .p_4()
                                        .gap_3()
                                        .child(when(
                                            || store::history_entries().is_empty(),
                                            || {
                                                ui::empty_state(
                                                    "No captures yet",
                                                    "Take a region or screen capture to populate your consolidated history.",
                                                    "empty-capture-cta",
                                                    "Capture Region",
                                                    || store::dispatch(AppCommand::CaptureRegion),
                                                )
                                            },
                                        ))
                                        .child(history_grid_view()),
                                ),
                        )
                        .child(preview_pane())
                        .into_element(),
                    HistoryViewMode::ListPreview => view()
                        .flex_1()
                        .flex_row()
                        .child(
                            scroll()
                                .w(px(380.0))
                                .border_r_1()
                                .border_color(move || theme().border)
                                .child(
                                    view()
                                        .p_3()
                                        .gap_2()
                                        .child(when(
                                            || store::history_entries().is_empty(),
                                            || {
                                                ui::empty_state(
                                                    "No captures yet",
                                                    "Take a region or screen capture to populate your consolidated history.",
                                                    "empty-capture-cta",
                                                    "Capture Region",
                                                    || store::dispatch(AppCommand::CaptureRegion),
                                                )
                                            },
                                        ))
                                        .child(history_list_view()),
                                ),
                        )
                        .child(preview_pane())
                        .into_element(),
                })),
        )
}
