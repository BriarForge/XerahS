//! Full-viewport interactive Image Editor:
//! - Compact top toolbar (tools, effects, undo/redo, zoom, save)
//! - Full remaining viewport `Canvas` with aspect-fit + zoom (`on_layout`)
//! - Live mouse drag-to-draw annotations (`on_press_down`, `on_mouse_move`, `on_mouse_up`)

use nsh_base::theme;
use nsh_core::{Bounds, Point, Size, element::ImageSrc, prelude::*};
use xerahs_core::{
    editor::ImageEffectKind,
    state::{AnnotationTool, AppCommand},
};

use crate::{store, ui};

pub fn editor_page() -> impl IntoElement {
    view()
        .flex_1()
        .bg(move || theme().background)
        // Compact desktop toolbar (tools + actions)
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .px_4()
                .py_2()
                .gap_2()
                .bg(move || theme().card)
                .border_b_1()
                .border_color(move || theme().border)
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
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
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .child(ui::command_secondary_btn(AppCommand::EditorAddRect, || {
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
                ),
        )
        // Secondary compact strip: Effects + Zoom controls + live status badge
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .px_4()
                .py_1()
                .gap_2()
                .bg(move || theme().background)
                .border_b_1()
                .border_color(move || theme().border)
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap_1()
                        .child(
                            text("Effects:")
                                .text_size(px(12.0))
                                .text_color(move || theme().muted_foreground),
                        )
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
                        .child(ui::secondary_btn_id("fx-blur", "Box Blur", None, || {
                            store::editor_apply_effect(ImageEffectKind::BoxBlur(3), "Box Blur");
                        })),
                )
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .child(ui::secondary_btn_id("zoom-out", "−", None, || {
                            store::editor_zoom_by(0.8);
                        }))
                        .child(ui::secondary_btn_id("zoom-fit", "Fit", None, || {
                            store::editor_zoom_reset();
                        }))
                        .child(ui::secondary_btn_id("zoom-in", "+", None, || {
                            store::editor_zoom_by(1.25);
                        }))
                        .child(ui::badge(move || -> SharedString {
                            let (count, undo, redo, save_state, tool, w, h) =
                                store::editor_summary();
                            let z = (store::editor_zoom() * 100.0).round() as u32;
                            format!(
                                "{} · {w}x{h} · {z}% · {count} ann · u:{undo}/r:{redo} · {}",
                                tool.label(),
                                save_state.label()
                            )
                            .into()
                        })),
                ),
        )
        // Full-viewport interactive Canvas workspace (fills 100% of remaining space)
        .child(
            view()
                .flex_1()
                .bg(move || theme().muted.opacity(0.6))
                .overflow_hidden()
                .on_layout(|bounds: &Bounds<Points>| {
                    store::set_editor_viewport(bounds.size.width.0, bounds.size.height.0);
                })
                .on_press_down(|ev: &PressEvent| {
                    store::editor_pointer_down(ev.position.x.0, ev.position.y.0);
                })
                .on_mouse_move(|ev: &MouseEvent| {
                    store::editor_pointer_move(ev.position.x.0, ev.position.y.0);
                })
                .on_mouse_up(|ev: &MouseEvent| {
                    store::editor_pointer_up(ev.position.x.0, ev.position.y.0);
                })
                .child(
                    canvas(move || {
                        let (w, h, _rev, (vw, vh), zoom, rgba, anns, preview) =
                            store::canvas_render_data();
                        let (ox, oy, draw_w, draw_h, scale) =
                            store::compute_canvas_layout(vw, vh, w, h, zoom);
                        let src = ImageSrc::rgba(w, h, rgba);
                        let dest = Bounds::new(
                            Point::new(px(ox), px(oy)),
                            Size::new(px(draw_w), px(draw_h)),
                        );
                        let mut p = Painter::new()
                            .draw_image_src(&src, dest)
                            .stroke_color(theme().destructive.light)
                            .line_width(2.5);

                        for ann in anns {
                            let r = Bounds::new(
                                Point::new(
                                    px(ox + ann.left as f32 * scale),
                                    px(oy + ann.top as f32 * scale),
                                ),
                                Size::new(
                                    px(((ann.right - ann.left) as f32 * scale).max(2.0)),
                                    px(((ann.bottom - ann.top) as f32 * scale).max(2.0)),
                                ),
                            );
                            p = p.stroke_rect(r);
                        }

                        if let Some((s, e)) = preview {
                            let l = s[0].min(e[0]) as f32;
                            let t = s[1].min(e[1]) as f32;
                            let rw = (s[0] - e[0]).abs() as f32;
                            let rh = (s[1] - e[1]).abs() as f32;
                            if rw > 1.0 && rh > 1.0 {
                                let pr = Bounds::new(
                                    Point::new(px(ox + l * scale), px(oy + t * scale)),
                                    Size::new(px(rw * scale), px(rh * scale)),
                                );
                                p = p.stroke_color(theme().primary.light).line_width(2.0).stroke_rect(pr);
                            }
                        }
                        p
                    })
                    .flex_1(),
                ),
        )
        // Subtle bottom hint bar
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .px_4()
                .py_1()
                .bg(move || theme().card)
                .border_t_1()
                .border_color(move || theme().border)
                .child(
                    text(move || {
                        let (w, h, rev, _, _, _, anns, _) = store::canvas_render_data();
                        format!("Canvas {w}x{h} (rev {rev}) — {} vector annotation(s)", anns.len())
                    })
                    .test_id("editor-canvas-meta")
                    .text_size(px(12.0))
                    .text_color(move || theme().muted_foreground),
                )
                .child(
                    text("Drag directly on the canvas to draw annotations · Fit scales to window")
                        .text_size(px(11.0))
                        .text_color(move || theme().muted_foreground),
                ),
        )
}
