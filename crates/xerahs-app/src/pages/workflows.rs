//! Workflows & hotkeys management page.

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::{nav::Route, store, ui};

pub fn workflows_page() -> impl IntoElement {
    scroll().flex_1().child(
        view()
            .p_5()
            .gap_4()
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
                                .rounded(px(6.0))
                                .bg(move || theme().background)
                                .border_1()
                                .border_color(move || theme().border)
                                .child(
                                    view()
                                        .gap_1()
                                        .child(
                                            text(item.name.clone())
                                                .text_size(px(13.0))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(move || theme().foreground),
                                        )
                                        .child(
                                            text(format!("Hotkey: {} · {}", item.hotkey, actions))
                                                .text_size(px(12.0))
                                                .text_color(move || theme().muted_foreground),
                                        ),
                                )
                                .child(ui::secondary_btn_reactive(
                                    format!("toggle-wf-{}", item.id),
                                    format!("Toggle {}", item.name),
                                    move || {
                                        if wf.get().enabled {
                                            "Enabled".into()
                                        } else {
                                            "Disabled".into()
                                        }
                                    },
                                    move || store::toggle_workflow(&id),
                                ))
                        },
                    ))),
            ),
    )
}
