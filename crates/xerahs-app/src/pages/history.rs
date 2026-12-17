//! History page: searchable capture history with Optimistic Undo and empty state (`desktop-native-ui`).

use nsh_base::theme;
use nsh_core::prelude::*;
use xerahs_core::state::{AppCommand, UndoBannerState};

use crate::{nav::Route, store, ui};

pub fn history_page() -> impl IntoElement {
    scroll().flex_1().child(
        view()
            .p_5()
            .gap_4()
            .child(ui::page_header(
                Route::History.label(),
                Route::History.subtitle(),
            ))
            .child(when(
                || matches!(store::undo_banner(), UndoBannerState::PendingHistoryRestore { .. }),
                || {
                    view()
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
            ))
            .child(
                ui::card()
                    .child(ui::text_field(
                        "history-search",
                        "Filter captures by filename or kind...",
                        String::new,
                        |v| store::set_search_query(v.to_owned()),
                    ))
                    .child(when(
                        || store::history_entries().is_empty(),
                        || {
                            ui::empty_state(
                                "No captures yet",
                                "Take a region or screen capture to populate your local history.",
                                "empty-capture-cta",
                                "Capture Region",
                                || store::dispatch(AppCommand::CaptureRegion),
                            )
                        },
                    ))
                    .child(
                        view().gap_2().child(each(
                            store::history_entries,
                            |item| item.id.clone(),
                            |item, _| {
                                let entry = item.get_untracked();
                                let id_copy = entry.id.clone();
                                let id_reveal = entry.id.clone();
                                let id_edit = entry.id.clone();
                                let id_del = entry.id.clone();
                                let del_id = format!("delete-{}", entry.id);
                                view()
                                    .flex_row()
                                    .flex_wrap()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .p_3()
                                    .rounded(px(6.0))
                                    .bg(move || theme().background)
                                    .border_1()
                                    .border_color(move || theme().border)
                                    .child(
                                        view()
                                            .gap_1()
                                            .child(
                                                text(entry.filename.clone())
                                                    .text_size(px(13.0))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(move || theme().foreground),
                                            )
                                            .child(
                                                text(format!(
                                                    "{} · {}x{} · {}",
                                                    entry.kind, entry.width, entry.height, entry.timestamp
                                                ))
                                                .text_size(px(12.0))
                                                .text_color(move || theme().muted_foreground),
                                            ),
                                    )
                                    .child(
                                        view()
                                            .flex_row()
                                            .items_center()
                                            .gap_2()
                                            .child(ui::secondary_btn_reactive(
                                                format!("copy-{}", entry.id),
                                                format!("Copy path for {}", entry.filename),
                                                || "Copy".into(),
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
                                                move || {
                                                    store::remove_history_entry(&id_del);
                                                },
                                            )),
                                    )
                            },
                        )),
                    ),
            ),
    )
}
