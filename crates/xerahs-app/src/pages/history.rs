//! History page: searchable capture & upload history.

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::{nav::Route, store, ui};

pub fn history_page() -> impl IntoElement {
    scroll().flex_1().child(
        view()
            .p_6()
            .gap_5()
            .child(ui::page_header(
                Route::History.label(),
                Route::History.subtitle(),
            ))
            .child(
                ui::card()
                    .child(ui::text_field(
                        "Filter captures by filename or kind...",
                        String::new,
                        |v| store::set_search_query(v.to_owned()),
                    ))
                    .child(
                        view().gap_2().child(each(
                            store::history_entries,
                            |item| item.id.clone(),
                            |item, _| {
                                let entry = item.get_untracked();
                                let id = entry.id.clone();
                                view()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .p_3()
                                    .rounded(move || theme().radius)
                                    .bg(move || theme().background)
                                    .border_1()
                                    .border_color(move || theme().border)
                                    .child(
                                        view()
                                            .gap_1()
                                            .child(
                                                text(entry.filename.clone())
                                                    .text_sm()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(move || theme().foreground),
                                            )
                                            .child(
                                                text(format!(
                                                    "{} · {}x{} · {}",
                                                    entry.kind, entry.width, entry.height, entry.timestamp
                                                ))
                                                .text_xs()
                                                .text_color(move || theme().muted_foreground),
                                            ),
                                    )
                                    .child(ui::danger_btn("Delete", move || {
                                        store::remove_history_entry(&id);
                                    }))
                            },
                        )),
                    ),
            ),
    )
}
