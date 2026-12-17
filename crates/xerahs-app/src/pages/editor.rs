//! Image Editor page: live NSH `Canvas` (using `Painter::draw_image_src`),
//! typed `AnnotationTool` bar, effects, undo/redo, and `.xann` sidecar save.

use nsh_base::theme;
use nsh_core::{Bounds, Point, Size, element::ImageSrc, prelude::*};
use xerahs_core::{
    editor::ImageEffectKind,
    state::{AnnotationTool, AppCommand},
};

use crate::{nav::Route, store, ui};

pub fn editor_page() -> impl IntoElement {
    scroll().flex_1().child(
        view()
            .p_5()
            .gap_4()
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
                            .gap_1()
                            .children(AnnotationTool::ALL.iter().copied().map(|tool| {
                                ui::tab_btn(
                                    tool.id(),
                                    tool.label(),
                                    move || store::active_tool() == tool,
                                    move || store::set_active_tool(tool),
                                )
                            })),
                    )
                    .child(
                        view()
                            .flex_row()
                            .gap_2()
                            .child(ui::command_primary_btn(AppCommand::EditorAddRect, || {
                                store::dispatch(AppCommand::EditorAddRect);
                            }))
                            .child(ui::command_secondary_btn(AppCommand::EditorUndo, || {
                                store::dispatch(AppCommand::EditorUndo);
                            }))
                            .child(ui::command_secondary_btn(AppCommand::EditorRedo, || {
                                store::dispatch(AppCommand::EditorRedo);
                            }))
                            .child(ui::command_primary_btn(AppCommand::EditorSave, || {
                                store::dispatch(AppCommand::EditorSave);
                            })),
                    )
                    .child(
                        view()
                            .flex_row()
                            .gap_2()
                            .child(ui::badge(move || -> SharedString {
                                let (count, undo, redo, save_state, tool, w, h) =
                                    store::editor_summary();
                                format!(
                                    "{} · {w}x{h} · {count} annotations · undo:{undo} redo:{redo} · {}",
                                    tool.label(),
                                    save_state.label()
                                )
                                .into()
                            })),
                    ),
            )
            .child(
                ui::card()
                    .child(ui::section_title("Image Effects"))
                    .child(
                        view()
                            .flex_row()
                            .gap_2()
                            .child(ui::secondary_btn_id(
                                "fx-grayscale",
                                "Grayscale",
                                None,
                                || store::editor_apply_effect(ImageEffectKind::Grayscale, "Grayscale"),
                            ))
                            .child(ui::secondary_btn_id("fx-invert", "Invert", None, || {
                                store::editor_apply_effect(ImageEffectKind::Invert, "Invert");
                            }))
                            .child(ui::secondary_btn_id(
                                "fx-pixelate",
                                "Pixelate",
                                None,
                                || store::editor_apply_effect(ImageEffectKind::Pixelate(8), "Pixelate"),
                            ))
                            .child(ui::secondary_btn_id(
                                "fx-blur",
                                "Box Blur",
                                None,
                                || store::editor_apply_effect(ImageEffectKind::BoxBlur(3), "Box Blur"),
                            )),
                    ),
            )
            .child(
                ui::card()
                    .child(ui::section_title("Live Canvas"))
                    .child(
                        view()
                            .h(px(240.0))
                            .rounded(px(6.0))
                            .bg(move || theme().muted)
                            .border_1()
                            .border_color(move || theme().border)
                            .overflow_hidden()
                            .child(
                                canvas(move || {
                                    let (w, h, _rev, rgba, anns) = store::canvas_render_data();
                                    let src = ImageSrc::rgba(w, h, rgba);
                                    let dest = Bounds::new(
                                        Point::new(px(12.0), px(12.0)),
                                        Size::new(px(360.0), px(216.0)),
                                    );
                                    let mut p = Painter::new()
                                        .draw_image_src(&src, dest)
                                        .stroke_color(theme().destructive.light)
                                        .line_width(2.0);
                                    let sx = 360.0 / (w.max(1) as f32);
                                    let sy = 216.0 / (h.max(1) as f32);
                                    for ann in anns {
                                        let r = Bounds::new(
                                            Point::new(
                                                px(12.0 + ann.left as f32 * sx),
                                                px(12.0 + ann.top as f32 * sy),
                                            ),
                                            Size::new(
                                                px(((ann.right - ann.left) as f32 * sx).max(2.0)),
                                                px(((ann.bottom - ann.top) as f32 * sy).max(2.0)),
                                            ),
                                        );
                                        p = p.stroke_rect(r);
                                    }
                                    p
                                })
                                .flex_1(),
                            ),
                    )
                    .child(
                        text(move || {
                            let (w, h, rev, _, anns) = store::canvas_render_data();
                            format!("Canvas {w}x{h} (rev {rev}) — {} vector annotation(s)", anns.len())
                        })
                        .test_id("editor-canvas-meta")
                        .text_size(px(12.0))
                        .text_color(move || theme().muted_foreground),
                    ),
            ),
    )
}
