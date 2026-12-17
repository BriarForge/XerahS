//! Upload destinations management page.

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::{nav::Route, store, ui};

pub fn destinations_page() -> impl IntoElement {
    scroll().flex_1().child(
        view()
            .p_6()
            .gap_5()
            .child(ui::page_header(
                Route::Destinations.label(),
                Route::Destinations.subtitle(),
            ))
            .child(
                ui::card()
                    .child(ui::section_title("Configured Destinations"))
                    .child(view().gap_2().child(each(
                        store::destinations,
                        |d| d.id.clone(),
                        |d, _| {
                            let item = d.get_untracked();
                            let id = item.id.clone();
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
                                            text(item.name.clone())
                                                .text_sm()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(move || theme().foreground),
                                        )
                                        .child(
                                            text(format!("{} · {}", item.kind, item.endpoint))
                                                .text_xs()
                                                .text_color(move || theme().muted_foreground),
                                        ),
                                )
                                .child(ui::secondary_btn(
                                    if item.is_default { "Default" } else { "Set Default" },
                                    move || store::set_default_destination(&id),
                                ))
                        },
                    ))),
            ),
    )
}
