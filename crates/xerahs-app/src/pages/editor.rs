//! Image Editor page: annotations, undo/redo, effects, and `.xann` sidecar save.

use nsh_base::theme;
use nsh_core::prelude::*;
use xerahs_core::editor::ImageEffectKind;

use crate::{nav::Route, store, ui};

const TOOLS: &[&str] = &["Select", "Rectangle", "Arrow", "Step", "Blur", "Pixelate", "Crop"];

pub fn editor_page() -> impl IntoElement {
    scroll().flex_1().child(
        view()
            .p_6()
            .gap_5()
            .child(ui::page_header(
                Route::Editor.label(),
                Route::Editor.subtitle(),
            ))
            .child(
                ui::card()
                    .child(ui::section_title("Annotation Tools"))
                    .child(
                        view()
                            .flex_row()
                            .gap_2()
                            .children(TOOLS.iter().copied().map(|tool| {
                                ui::secondary_btn(tool, move || store::set_active_tool(tool))
                            })),
                    )
                    .child(
                        view()
                            .flex_row()
                            .gap_2()
                            .child(ui::primary_btn("Add Rectangle", || {
                                store::editor_add_sample_rect();
                            }))
                            .child(ui::secondary_btn("Undo", || store::editor_undo()))
                            .child(ui::secondary_btn("Redo", || store::editor_redo()))
                            .child(ui::primary_btn("Save + .xann", || store::editor_mark_saved())),
                    )
                    .child(
                        view()
                            .flex_row()
                            .gap_2()
                            .child(ui::badge(move || -> SharedString {
                                let (count, undo, redo, dirty, tool, w, h) = store::editor_summary();
                                format!(
                                    "Tool: {tool} · {w}x{h} · {count} annotations · undo:{undo} redo:{redo} · {}",
                                    if dirty { "Unsaved" } else { "Saved" }
                                )
                                .into()
                            })),
                    ),
            )
            .child(
                ui::card()
                    .child(ui::section_title("Image Effects (EDITOR-EFFECTS-001)"))
                    .child(
                        view()
                            .flex_row()
                            .gap_2()
                            .child(ui::secondary_btn("Grayscale", || {
                                store::editor_apply_effect(ImageEffectKind::Grayscale, "Grayscale");
                            }))
                            .child(ui::secondary_btn("Invert", || {
                                store::editor_apply_effect(ImageEffectKind::Invert, "Invert");
                            }))
                            .child(ui::secondary_btn("Pixelate", || {
                                store::editor_apply_effect(ImageEffectKind::Pixelate(8), "Pixelate");
                            }))
                            .child(ui::secondary_btn("Box Blur", || {
                                store::editor_apply_effect(ImageEffectKind::BoxBlur(3), "Box Blur");
                            })),
                    ),
            )
            .child(
                ui::card()
                    .child(ui::section_title("Canvas Preview"))
                    .child(
                        view()
                            .h(px(220.0))
                            .rounded(move || theme().radius)
                            .bg(move || theme().muted)
                            .border_1()
                            .border_color(move || theme().border)
                            .items_center()
                            .justify_center()
                            .gap_2()
                            .child(
                                text(move || {
                                    let (w, h, rev, anns) = store::canvas_snapshot();
                                    format!(
                                        "Canvas {w}x{h} (rev {rev}) — {} vector annotation(s)",
                                        anns.len()
                                    )
                                })
                                .text_sm()
                                .text_color(move || theme().foreground),
                            )
                            .child(
                                text("ES-025 deterministic binary64 export engine active")
                                    .text_xs()
                                    .text_color(move || theme().muted_foreground),
                            ),
                    ),
            ),
    )
}
