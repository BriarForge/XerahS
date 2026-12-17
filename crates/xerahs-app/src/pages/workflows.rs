//! Workflows & configurable global hotkeys management page.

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
                    .child(ui::section_title("Global Hotkeys"))
                    .child(
                        text(
                            "Type any shortcut (for example: Ctrl+Shift+X, Print, Ctrl+Alt+R). \
                             Enabled workflows bind system-wide immediately and persist automatically.",
                        )
                        .text_size(px(12.0))
                        .text_color(move || theme().muted_foreground),
                    )
                    .child(view().gap_2().child(each(
                        store::workflows,
                        |wf| wf.id.clone(),
                        |wf, _| {
                            let item = wf.get_untracked();
                            let id_input = item.id.clone();
                            let id_change = item.id.clone();
                            let id_status = item.id.clone();
                            let id_status_bg = item.id.clone();
                            let id_status_fg = item.id.clone();
                            let id_run = item.id.clone();
                            let id_toggle = item.id.clone();
                            let actions = item.after_capture.join(" → ");
                            view()
                                .flex_row()
                                .flex_wrap()
                                .items_center()
                                .justify_between()
                                .gap_3()
                                .p_3()
                                .rounded(px(6.0))
                                .bg(move || theme().background)
                                .border_1()
                                .border_color(move || theme().border)
                                .child(
                                    view()
                                        .flex_1()
                                        .min_w(px(200.0))
                                        .gap_1()
                                        .child(
                                            text(item.name.clone())
                                                .text_size(px(13.0))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(move || theme().foreground),
                                        )
                                        .child(
                                            text(format!("{} · {}", item.job, actions))
                                                .text_size(px(12.0))
                                                .text_color(move || theme().muted_foreground),
                                        ),
                                )
                                .child(
                                    view()
                                        .flex_row()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            view().w(px(164.0)).child(ui::text_field_owned(
                                                format!("hotkey-input-{}", item.id),
                                                format!("Hotkey for {}", item.name),
                                                "e.g. Ctrl+Shift+X",
                                                move || store::workflow_hotkey(&id_input),
                                                move |v| {
                                                    store::set_workflow_hotkey(
                                                        &id_change,
                                                        v.to_owned(),
                                                    )
                                                },
                                            )),
                                        )
                                        .child(
                                            view()
                                                .test_id(&format!("hotkey-status-{}", item.id))
                                                .px_2()
                                                .py_1()
                                                .rounded(px(4.0))
                                                .bg(move || {
                                                    let st = store::hotkey_registration(&id_status_bg);
                                                    if st.is_error() {
                                                        theme().destructive.opacity(0.16)
                                                    } else if st.is_active() {
                                                        theme().primary.opacity(0.16)
                                                    } else {
                                                        theme().muted
                                                    }
                                                })
                                                .child(
                                                    text(move || {
                                                        SharedString::from(
                                                            store::hotkey_registration(&id_status)
                                                                .badge_label(),
                                                        )
                                                    })
                                                    .text_size(px(11.0))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(move || {
                                                        let st = store::hotkey_registration(&id_status_fg);
                                                        if st.is_error() {
                                                            theme().destructive
                                                        } else if st.is_active() {
                                                            theme().primary
                                                        } else {
                                                            theme().muted_foreground
                                                        }
                                                    }),
                                                ),
                                        )
                                        .child(ui::secondary_btn_reactive(
                                            format!("run-wf-{}", item.id),
                                            format!("Run {}", item.name),
                                            || "Run".into(),
                                            move || store::run_workflow(&id_run),
                                        ))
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
                                            move || store::toggle_workflow(&id_toggle),
                                        )),
                                )
                        },
                    ))),
            ),
    )
}
