//! Full-viewport interactive Image Editor:
//! - Compact top toolbar (tools, effects, undo/redo, zoom, save)
//! - Full remaining viewport `Canvas` with aspect-fit + zoom (`on_layout`)
//! - Live mouse drag-to-draw annotations (`on_press_down`, `on_mouse_move`, `on_mouse_up`)

use nsh_base::theme;
use nsh_core::{Bounds, Point, Size, canvas::{CanvasTextAlign, CanvasTextBaseline}, prelude::*};
use xerahs_core::{
    editor::{AnnotationKind, ImageEffectKind, step_format},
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
                        .child(ui::secondary_btn_id(
                            "editor-del-sel",
                            "Del",
                            None,
                            store::editor_delete_selected,
                        ))
                        .child(ui::secondary_btn_id(
                            "editor-z-fwd",
                            "Fwd",
                            None,
                            store::editor_bring_forward,
                        ))
                        .child(ui::secondary_btn_id(
                            "editor-z-back",
                            "Back",
                            None,
                            store::editor_send_backward,
                        ))
                        .child(ui::secondary_btn_id(
                            "editor-copy-image",
                            "Copy",
                            None,
                            store::editor_copy_image,
                        ))
                        .child(ui::secondary_btn_id(
                            "editor-upload-image",
                            "Upload",
                            None,
                            store::editor_upload_image,
                        ))
                        .child(ui::secondary_btn_id(
                            "editor-pin-image",
                            "Pin",
                            None,
                            || store::set_pin_window_open(true),
                        ))
                        .child(when(store::has_pending_editor_pipeline, || {
                            nsh_base::button()
                                .test_id("editor-finish-capture")
                                .accessibility_label("Finish annotating and run post-capture actions")
                                .h(px(28.0))
                                .px_3()
                                .items_center()
                                .justify_center()
                                .rounded(px(6.0))
                                .bg(move || theme().primary)
                                .hover(|s| s.bg(move || theme().primary.opacity(0.9)))
                                .active(|s| s.bg(move || theme().primary.opacity(0.8)))
                                .on_press(store::editor_finish_capture)
                                .child(
                                    text(store::pending_editor_finish_label)
                                        .text_size(px(12.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(move || theme().primary_foreground),
                                )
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
                            "Pixelate FX",
                            None,
                            || store::editor_apply_effect(ImageEffectKind::Pixelate(8), "Pixelate"),
                        ))
                        .child(ui::secondary_btn_id("fx-blur", "Box Blur", None, || {
                            store::editor_apply_effect(ImageEffectKind::BoxBlur(3), "Box Blur");
                        }))
                        .child(ui::secondary_btn_id("fx-sepia", "Sepia", None, || {
                            store::editor_apply_effect(ImageEffectKind::Sepia, "Sepia");
                        }))
                        .child(ui::secondary_btn_id("fx-bright", "Bright+", None, || {
                            store::editor_apply_effect(ImageEffectKind::Brightness(24), "Brightness +24");
                        }))
                        .child(ui::secondary_btn_id("fx-contrast", "Contrast+", None, || {
                            store::editor_apply_effect(ImageEffectKind::Contrast(32), "Contrast +32");
                        }))
                        .child(ui::secondary_btn_id("fx-border", "Border", None, || {
                            store::editor_apply_effect(ImageEffectKind::Border(4), "Border 4px");
                        }))
                        .child(ui::secondary_btn_id("fx-round", "Round", None, || {
                            store::editor_apply_effect(ImageEffectKind::RoundedCorners(16), "Rounded Corners");
                        }))
                        .child(ui::secondary_btn_id("canvas-rotate", "Rotate 90°", None, || {
                            store::editor_rotate_90_cw();
                        }))
                        .child(ui::secondary_btn_id("canvas-fliph", "Flip H", None, || {
                            store::editor_flip_horizontal();
                        }))
                        .child(ui::secondary_btn_id("canvas-flipv", "Flip V", None, || {
                            store::editor_flip_vertical();
                        })),
                ),
        )
        // Tertiary compact strip: Stroke / Step / Export Format + Zoom + live status badge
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
                            text("Style:")
                                .text_size(px(12.0))
                                .text_color(move || theme().muted_foreground),
                        )
                        .child(ui::tab_btn(
                            "stroke-2",
                            "2px",
                            || (store::editor_stroke_width() - 2.0).abs() < 0.5,
                            || store::set_editor_stroke_width(2.0),
                        ))
                        .child(ui::tab_btn(
                            "stroke-4",
                            "4px",
                            || (store::editor_stroke_width() - 4.0).abs() < 0.5,
                            || store::set_editor_stroke_width(4.0),
                        ))
                        .child(ui::tab_btn(
                            "step-num",
                            "123",
                            || store::editor_step_style() == "numeric",
                            || store::set_editor_step_style("numeric"),
                        ))
                        .child(ui::tab_btn(
                            "step-abc",
                            "ABC",
                            || store::editor_step_style() == "uppercaseLetter",
                            || store::set_editor_step_style("uppercaseLetter"),
                        ))
                        .child(ui::tab_btn(
                            "fmt-png",
                            "PNG",
                            || store::editor_export_format() == "png",
                            || store::set_editor_export_format("png"),
                        ))
                        .child(ui::tab_btn(
                            "fmt-jpg",
                            "JPG",
                            || store::editor_export_format() == "jpg",
                            || store::set_editor_export_format("jpg"),
                        ))
                        .child(ui::tab_btn(
                            "fmt-webp",
                            "WebP",
                            || store::editor_export_format() == "webp",
                            || store::set_editor_export_format("webp"),
                        )),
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
                        let (w, h, _rev, (vw, vh), zoom, src, anns, preview) =
                            store::canvas_render_data();
                        let (ox, oy, draw_w, draw_h, scale) =
                            store::compute_canvas_layout(vw, vh, w, h, zoom);
                        let dest = Bounds::new(
                            Point::new(px(ox), px(oy)),
                            Size::new(px(draw_w), px(draw_h)),
                        );
                        let mut p = Painter::new().draw_image_src(&src, dest);
                        let accent_red = theme().destructive.light;
                        let accent_blue = theme().primary.light;
                        let label_fg = theme().primary_foreground.light;
                        let active_tool = store::active_tool();
                        let step_style = store::editor_step_style();

                        for ann in anns {
                            let lw = (ann.stroke_width as f32).clamp(1.5, 12.0);
                            match ann.kind {
                                AnnotationKind::Rectangle => {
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
                                    p = p.stroke_color(accent_red).line_width(lw).stroke_rect(r);
                                }
                                AnnotationKind::Ellipse => {
                                    let cx = ox + ((ann.left + ann.right) * 0.5) as f32 * scale;
                                    let cy = oy + ((ann.top + ann.bottom) * 0.5) as f32 * scale;
                                    let rx = (((ann.right - ann.left) * 0.5) as f32 * scale).max(2.0);
                                    let ry = (((ann.bottom - ann.top) * 0.5) as f32 * scale).max(2.0);
                                    let radius = (rx + ry) * 0.5;
                                    p = p
                                        .begin_path()
                                        .arc(cx, cy, radius, 0.0_f32, std::f32::consts::TAU)
                                        .stroke_color(accent_red)
                                        .line_width(lw)
                                        .stroke();
                                }
                                AnnotationKind::Line { x0, y0, x1, y1 } => {
                                    p = p
                                        .begin_path()
                                        .move_to(ox + x0 as f32 * scale, oy + y0 as f32 * scale)
                                        .line_to(ox + x1 as f32 * scale, oy + y1 as f32 * scale)
                                        .stroke_color(accent_red)
                                        .line_width(lw)
                                        .stroke();
                                }
                                AnnotationKind::Highlighter => {
                                    let hx = ox + ann.left as f32 * scale;
                                    let hy = oy + ann.top as f32 * scale;
                                    let hw = ((ann.right - ann.left) as f32 * scale).max(2.0);
                                    let hh = ((ann.bottom - ann.top) as f32 * scale).max(2.0);
                                    p = p
                                        .fill_color(accent_blue.opacity(0.35))
                                        .fill_rect(hx, hy, hw, hh);
                                }
                                AnnotationKind::Text { x, y, ref content } => {
                                    let tx = ox + x as f32 * scale;
                                    let ty = oy + y as f32 * scale;
                                    p = p
                                        .fill_color(accent_red)
                                        .text_align(CanvasTextAlign::Left)
                                        .text_baseline(CanvasTextBaseline::Middle)
                                        .fill_text(content, tx, ty);
                                }
                                AnnotationKind::Spotlight => {
                                    let sx = ox + ann.left as f32 * scale;
                                    let sy = oy + ann.top as f32 * scale;
                                    let sw = ((ann.right - ann.left) as f32 * scale).max(2.0);
                                    let sh = ((ann.bottom - ann.top) as f32 * scale).max(2.0);
                                    let dim = theme().foreground.light.opacity(0.45);
                                    // Dim four bands around the spotlight window
                                    p = p
                                        .fill_color(dim)
                                        .fill_rect(ox, oy, draw_w, (sy - oy).max(0.0))
                                        .fill_rect(ox, sy + sh, draw_w, ((oy + draw_h) - (sy + sh)).max(0.0))
                                        .fill_rect(ox, sy, (sx - ox).max(0.0), sh)
                                        .fill_rect(sx + sw, sy, ((ox + draw_w) - (sx + sw)).max(0.0), sh);
                                }
                                AnnotationKind::Arrow { x0, y0, x1, y1 } => {
                                    p = draw_arrow(
                                        p,
                                        ox + x0 as f32 * scale,
                                        oy + y0 as f32 * scale,
                                        ox + x1 as f32 * scale,
                                        oy + y1 as f32 * scale,
                                        accent_red,
                                    );
                                }
                                AnnotationKind::Step { cx, cy, number } => {
                                    let sx = ox + cx as f32 * scale;
                                    let sy = oy + cy as f32 * scale;
                                    let label = step_format(number, &step_style);
                                    p = p
                                        .begin_path()
                                        .arc(sx, sy, 14.0_f32, 0.0_f32, std::f32::consts::TAU)
                                        .fill_color(accent_red)
                                        .fill()
                                        .fill_color(label_fg)
                                        .text_align(CanvasTextAlign::Center)
                                        .text_baseline(CanvasTextBaseline::Middle)
                                        .fill_text(&label, sx, sy);
                                }
                            }
                        }

                        if let Some((s, e)) = preview {
                            if active_tool == AnnotationTool::Arrow {
                                p = draw_arrow(
                                    p,
                                    ox + s[0] as f32 * scale,
                                    oy + s[1] as f32 * scale,
                                    ox + e[0] as f32 * scale,
                                    oy + e[1] as f32 * scale,
                                    accent_blue,
                                );
                            } else if active_tool != AnnotationTool::Select {
                                let l = s[0].min(e[0]) as f32;
                                let t = s[1].min(e[1]) as f32;
                                let rw = (s[0] - e[0]).abs() as f32;
                                let rh = (s[1] - e[1]).abs() as f32;
                                if rw > 1.0 && rh > 1.0 {
                                    let pr = Bounds::new(
                                        Point::new(px(ox + l * scale), px(oy + t * scale)),
                                        Size::new(px(rw * scale), px(rh * scale)),
                                    );
                                    p = p.stroke_color(accent_blue).line_width(2.0).stroke_rect(pr);
                                }
                            }
                        }
                        p
                    })
                    .flex_1()
                    .pointer_events(PointerEvents::None),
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

fn draw_arrow(p: Painter, x0: f32, y0: f32, x1: f32, y1: f32, color: Hsla) -> Painter {
    let dx = x1 - x0;
    let dy = y1 - y0;
    let len = (dx * dx + dy * dy).sqrt();
    if len < 2.0 {
        return p;
    }
    let ux = dx / len;
    let uy = dy / len;
    let head_len = 14.0_f32.min(len * 0.45);
    let head_w = 7.0_f32;
    let bx = x1 - ux * head_len;
    let by = y1 - uy * head_len;
    let px_n = -uy * head_w;
    let py_n = ux * head_w;

    p.begin_path()
        .move_to(x0, y0)
        .line_to(bx, by)
        .stroke_color(color)
        .line_width(3.0)
        .stroke()
        .begin_path()
        .move_to(x1, y1)
        .line_to(bx + px_n, by + py_n)
        .line_to(bx - px_n, by - py_n)
        .close_path()
        .fill_color(color)
        .fill()
}
