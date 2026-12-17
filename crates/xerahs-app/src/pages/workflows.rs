//! Workflows & press-to-record global hotkeys management page (ShareX-Lite UX).

use nsh_base::{button, theme};
use nsh_core::prelude::*;

use crate::{nav::Route, store, ui};

const WORKFLOW_ACTIONS: &[(&str, &str)] = &[
    ("annotation", "Annotate"),
    ("save", "Save"),
    ("image-clipboard", "Copy Image"),
    ("upload", "Upload"),
    ("url-clipboard", "Copy URL"),
];

fn action_pill(wf_id: String, action: &'static str, label: &'static str) -> impl IntoElement {
    let id_active_border = wf_id.clone();
    let id_active_bg = wf_id.clone();
    let id_active_fg = wf_id.clone();
    let id_click = wf_id.clone();
    let test_id = format!("wf-act-{wf_id}-{action}");

    button()
        .test_id(&test_id)
        .accessibility_label(format!("Toggle {label} for {wf_id}"))
        .h(px(24.0))
        .px_2p5()
        .rounded(px(99.0))
        .border_1()
        .border_color(move || {
            if store::workflow_has_action(&id_active_border, action) {
                theme().primary
            } else {
                theme().border
            }
        })
        .bg(move || {
            if store::workflow_has_action(&id_active_bg, action) {
                theme().primary.opacity(0.14)
            } else {
                theme().card
            }
        })
        .hover(|s| s.opacity(0.85))
        .items_center()
        .justify_center()
        .on_press(move || store::toggle_workflow_action(&id_click, action))
        .child(
            text(label)
                .text_size(px(11.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || {
                    if store::workflow_has_action(&id_active_fg, action) {
                        theme().primary
                    } else {
                        theme().muted_foreground
                    }
                }),
        )
}

pub fn workflows_page() -> impl IntoElement {
    let capture_ref = element_ref();
    let capture_ref_row = capture_ref.clone();

    scroll().flex_1().child(
        view()
            .p_5()
            .gap_4()
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(ui::page_header(
                        Route::Workflows.label(),
                        Route::Workflows.subtitle(),
                    ))
                    .child(
                        view()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(ui::secondary_btn_id(
                                "add-wf-region",
                                "+ Region",
                                None,
                                || {
                                    store::add_custom_workflow(
                                        "Custom Region",
                                        "RectangleRegion",
                                        vec!["save".to_owned(), "image-clipboard".to_owned()],
                                    )
                                },
                            ))
                            .child(ui::secondary_btn_id(
                                "add-wf-window",
                                "+ Window",
                                None,
                                || {
                                    store::add_custom_workflow(
                                        "Active Window",
                                        "ActiveWindow",
                                        vec!["save".to_owned(), "image-clipboard".to_owned()],
                                    )
                                },
                            ))
                            .child(ui::secondary_btn_id(
                                "reset-default-workflows",
                                "Reset Defaults",
                                None,
                                store::reset_default_workflows,
                            )),
                    ),
            )
            .child(
                // Dedicated focusable key-capture target (same pattern as ShareX-Lite):
                // clicking any workflow's shortcut button focuses this node with KeyCapture::All
                // so pressing Ctrl+Shift+X records the chord directly without typing text.
                view()
                    .test_id("hotkey-capture-target")
                    .focusable(true)
                    .element_ref(&capture_ref)
                    .capture_keys(move || {
                        if store::is_recording_hotkeys() {
                            KeyCapture::All
                        } else {
                            KeyCapture::None
                        }
                    })
                    .on_key_down(move |ev: &KeyEvent| {
                        let Some(wf_id) = store::recording_workflow_id_untracked() else {
                            return;
                        };
                        if ev.key == "Escape" {
                            store::stop_recording_hotkey();
                            return;
                        }
                        if matches!(ev.key.as_str(), "Backspace" | "Delete")
                            && !ev.modifiers.ctrl
                            && !ev.modifiers.alt
                            && !ev.modifiers.shift
                            && !ev.modifiers.cmd
                        {
                            store::clear_workflow_hotkey(&wf_id);
                            return;
                        }
                        let (chord, completed) = store::hotkey_from_key_event(ev);
                        if !completed {
                            store::set_recording_preview(chord);
                            return;
                        }
                        if let Some(hotkey) = chord {
                            store::set_workflow_hotkey(&wf_id, hotkey);
                            store::stop_recording_hotkey();
                        }
                    })
                    .on_key_up(move |ev: &KeyEvent| {
                        if !store::is_recording_hotkeys() {
                            return;
                        }
                        let (chord, completed) = store::hotkey_from_key_event(ev);
                        if !completed {
                            store::set_recording_preview(chord);
                        }
                    })
                    .px_3()
                    .py_2()
                    .rounded(px(6.0))
                    .bg(move || {
                        if store::is_recording_hotkeys() {
                            theme().primary.opacity(0.12)
                        } else {
                            theme().card
                        }
                    })
                    .border_1()
                    .border_color(move || {
                        if store::is_recording_hotkeys() {
                            theme().primary
                        } else {
                            theme().border
                        }
                    })
                    .child(
                        text(move || {
                            if let Some(id) = store::recording_workflow_id() {
                                let preview = store::recording_preview()
                                    .unwrap_or_else(|| "Press your key combination now…".to_owned());
                                SharedString::from(format!(
                                    "Recording hotkey for {id}: {preview}  (Esc cancels · Backspace clears)"
                                ))
                            } else {
                                SharedString::from(
                                    "Click any shortcut button, then press your key combination (for example Ctrl+Shift+X). Changes bind system-wide immediately.",
                                )
                            }
                        })
                        .text_size(px(12.0))
                        .text_color(move || {
                            if store::is_recording_hotkeys() {
                                theme().primary
                            } else {
                                theme().muted_foreground
                            }
                        }),
                    ),
            )
            .child(
                ui::card()
                    .child(ui::section_title("Global Hotkeys"))
                    .child(view().gap_2().child(each(
                        store::workflows,
                        |wf| wf.id.clone(),
                        move |wf, _| {
                            let item = wf.get_untracked();
                            let id_rec_check = item.id.clone();
                            let id_rec_border = item.id.clone();
                            let id_rec_bg = item.id.clone();
                            let id_rec_fg = item.id.clone();
                            let id_rec_lbl = item.id.clone();
                            let id_rec_click = item.id.clone();
                            let id_rec_manual = item.id.clone();
                            let id_input = item.id.clone();
                            let id_change = item.id.clone();
                            let id_status = item.id.clone();
                            let id_status_bg = item.id.clone();
                            let id_status_fg = item.id.clone();
                            let id_clear = item.id.clone();
                            let id_run = item.id.clone();
                            let id_toggle = item.id.clone();
                            let id_remove = item.id.clone();
                            let rm_btn_id = format!("remove-wf-{}", item.id);
                            let rm_btn_a11y = format!("Remove {}", item.name);
                            let is_custom = item.id.starts_with("custom-");
                            let capture_ref_btn = capture_ref_row.clone();
                            let wf_id_pills = item.id.clone();

                            let mut action_bar = view()
                                .flex_row()
                                .flex_wrap()
                                .items_center()
                                .gap_1()
                                .pt_1()
                                .child(
                                    text("After capture:")
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(move || theme().muted_foreground)
                                        .pr_1(),
                                );
                            for &(act_key, act_label) in WORKFLOW_ACTIONS {
                                action_bar =
                                    action_bar.child(action_pill(wf_id_pills.clone(), act_key, act_label));
                            }

                            view()
                                .gap_2()
                                .p_3()
                                .rounded(px(6.0))
                                .bg(move || theme().background)
                                .border_1()
                                .border_color(move || {
                                    if store::recording_workflow_id().as_deref()
                                        == Some(id_rec_border.as_str())
                                    {
                                        theme().primary
                                    } else {
                                        theme().border
                                    }
                                })
                                .child(
                                    view()
                                        .flex_row()
                                        .flex_wrap()
                                        .items_center()
                                        .justify_between()
                                        .gap_3()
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
                                                    text(item.job.clone())
                                                        .text_size(px(11.0))
                                                        .text_color(move || theme().muted_foreground),
                                                ),
                                        )
                                        .child(
                                            view()
                                                .flex_row()
                                                .items_center()
                                                .gap_2()
                                                .child(
                                                    // Click-to-record shortcut button
                                                    button()
                                                        .test_id(&format!("record-wf-{}", item.id))
                                                        .accessibility_label(format!(
                                                            "Record hotkey for {}",
                                                            item.name
                                                        ))
                                                        .min_w(px(156.0))
                                                        .h(px(28.0))
                                                        .px_3()
                                                        .items_center()
                                                        .justify_center()
                                                        .rounded(px(6.0))
                                                        .bg(move || {
                                                            if store::recording_workflow_id()
                                                                .as_deref()
                                                                == Some(id_rec_bg.as_str())
                                                            {
                                                                theme().primary
                                                            } else {
                                                                theme().secondary
                                                            }
                                                        })
                                                        .border_1()
                                                        .border_color(move || {
                                                            if store::recording_workflow_id()
                                                                .as_deref()
                                                                == Some(id_rec_check.as_str())
                                                            {
                                                                theme().primary
                                                            } else {
                                                                theme().border
                                                            }
                                                        })
                                                        .on_press(move || {
                                                            store::start_recording_hotkey(
                                                                &id_rec_click,
                                                            );
                                                            if store::is_recording_hotkeys() {
                                                                capture_ref_btn.focus();
                                                            }
                                                        })
                                                        .child(
                                                            text(move || {
                                                                if store::recording_workflow_id()
                                                                    .as_deref()
                                                                    == Some(id_rec_lbl.as_str())
                                                                {
                                                                    SharedString::from(
                                                                        store::recording_preview()
                                                                            .unwrap_or_else(|| {
                                                                                "Press a hotkey…"
                                                                                    .to_owned()
                                                                            }),
                                                                    )
                                                                } else {
                                                                    let hk = store::workflow_hotkey(
                                                                        &id_rec_lbl,
                                                                    );
                                                                    if hk.trim().is_empty() {
                                                                        SharedString::from("None")
                                                                    } else {
                                                                        SharedString::from(hk)
                                                                    }
                                                                }
                                                            })
                                                            .text_size(px(12.0))
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(move || {
                                                                if store::recording_workflow_id()
                                                                    .as_deref()
                                                                    == Some(id_rec_fg.as_str())
                                                                {
                                                                    theme().primary_foreground
                                                                } else {
                                                                    theme().foreground
                                                                }
                                                            }),
                                                        ),
                                                )
                                                .child(
                                                    view()
                                                        .test_id(&format!(
                                                            "hotkey-status-{}",
                                                            item.id
                                                        ))
                                                        .px_2()
                                                        .py_1()
                                                        .rounded(px(4.0))
                                                        .bg(move || {
                                                            let st = store::hotkey_registration(
                                                                &id_status_bg,
                                                            );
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
                                                                    store::hotkey_registration(
                                                                        &id_status,
                                                                    )
                                                                    .badge_label(),
                                                                )
                                                            })
                                                            .text_size(px(11.0))
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(move || {
                                                                let st = store::hotkey_registration(
                                                                    &id_status_fg,
                                                                );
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
                                                    format!("clear-wf-{}", item.id),
                                                    format!("Clear hotkey for {}", item.name),
                                                    || "Clear".into(),
                                                    move || store::clear_workflow_hotkey(&id_clear),
                                                ))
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
                                                ))
                                                .when(is_custom, move |v| {
                                                    let id_rm = id_remove.clone();
                                                    v.child(ui::danger_btn(
                                                        rm_btn_id.clone(),
                                                        "Remove",
                                                        rm_btn_a11y.clone(),
                                                        move || store::remove_workflow(&id_rm),
                                                    ))
                                                }),
                                        ),
                                )
                                .child(action_bar)
                                .child(when(
                                    move || {
                                        store::recording_workflow_id().as_deref()
                                            == Some(id_rec_manual.as_str())
                                    },
                                    {
                                        let id_input = id_input.clone();
                                        let id_change = id_change.clone();
                                        let item_id = item.id.clone();
                                        let item_name = item.name.clone();
                                        move || {
                                            let id_input = id_input.clone();
                                            let id_change = id_change.clone();
                                            view()
                                                .flex_row()
                                                .items_center()
                                                .gap_2()
                                                .pt_1()
                                                .child(
                                                    text("Or type manually:")
                                                        .text_size(px(12.0))
                                                        .text_color(move || {
                                                            theme().muted_foreground
                                                        }),
                                                )
                                                .child(view().w(px(180.0)).child(
                                                    ui::text_field_owned(
                                                        format!("hotkey-input-{item_id}"),
                                                        format!("Manual hotkey for {item_name}"),
                                                        "e.g. Ctrl+Shift+X",
                                                        move || store::workflow_hotkey(&id_input),
                                                        move |v| {
                                                            store::set_workflow_hotkey(
                                                                &id_change,
                                                                v.to_owned(),
                                                            )
                                                        },
                                                    ),
                                                ))
                                                .child(ui::secondary_btn_reactive(
                                                    format!("done-rec-{item_id}"),
                                                    format!("Done recording {item_name}"),
                                                    || "Done".into(),
                                                    store::stop_recording_hotkey,
                                                ))
                                        }
                                    },
                                ))
                        },
                    ))),
            ),
    )
}
