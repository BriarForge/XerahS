//! Workflows & hotkeys management page.

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::{nav::Route, store, ui};

pub fn workflows_page() -> impl IntoElement {
    scroll().flex_1().child(
        view()
            .p_6()
            .gap_5()
            .child(ui::page_header(
                Route::Workflows.label(),
                Route::Workflows.subtitle(),
            ))
            .child(
                ui::card()
                    .child(ui::section_title("Configured Workflows"))
                    .child(view().gap_2().child(each(
                        store::workflows,
                        |wf| wf.id.clone(),
                        |wf, _| {
                            let item = wf.get_untracked();
                            let id = item.id.clone();
                            let actions = item.after_capture.join(" → ");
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
                                            text(format!("Hotkey: {} · {}", item.hotkey, actions))
                                                .text_xs()
                                                .text_color(move || theme().muted_foreground),
                                        ),
                                )
                                .child(ui::secondary_btn(
                                    if item.enabled { "Enabled" } else { "Disabled" },
                                    move || store::toggle_workflow(&id),
                                ))
                        },
                    ))),
            ),
    )
}
