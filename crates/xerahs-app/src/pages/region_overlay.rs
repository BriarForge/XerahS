//! Native NSH multi-monitor fullscreen Region Capture Overlays (`REGION-CAPTURE-001`).
//!
//! Opens one `WindowLevel::AboveDock` + `WindowMode::FullScreen` + `WindowFrameStyle::None`
//! overlay per connected display via `open_window`, so each monitor displays its own exact
//! 1:1 frozen physical pixels without cross-monitor squashing or DPI mismatch.

use std::cell::RefCell;

use nsh_core::{
    Bounds, Point, Size,
    canvas::{CanvasTextAlign, CanvasTextBaseline},
    desktop::{DisplayId, WindowAttributes, WindowFrameStyle, WindowKind, WindowLevel, WindowMode},
    element::desktop::{WindowRef, open_window, window as app_window},
    prelude::*,
};

use crate::store;

thread_local! {
    static OVERLAY_WINDOWS: RefCell<Vec<WindowRef>> = const { RefCell::new(Vec::new()) };
}

/// Closes and clears all currently open region overlay windows.
pub fn close_region_overlay_windows() {
    let windows: Vec<WindowRef> = OVERLAY_WINDOWS.with(|cell| cell.borrow_mut().drain(..).collect());
    for w in windows {
        w.close();
    }
}

/// Opens one fullscreen `AboveDock` region overlay window per display.
pub fn open_region_overlay_windows(display_ids: &[Option<DisplayId>]) {
    close_region_overlay_windows();
    let mut opened = Vec::with_capacity(display_ids.len());
    for (idx, display_id) in display_ids.iter().copied().enumerate() {
        let mut attrs = WindowAttributes::for_kind(WindowKind::Panel);
        attrs.frame = Some(WindowFrameStyle::None);
        attrs.level = Some(WindowLevel::AboveDock);
        attrs.resizable = Some(false);
        attrs.movable = Some(false);
        attrs.closable = Some(true);
        attrs.close_on_escape = Some(true);

        let mut win = app_window()
            .id(format!("region-overlay-{idx}"))
            .title("XerahS Region Capture")
            .kind(WindowKind::Panel)
            .default_mode(WindowMode::FullScreen)
            .attributes(attrs)
            .on_open_change(|ev| {
                if !ev.open {
                    store::cancel_region_overlay();
                }
            })
            .on_close_press(|_| store::cancel_region_overlay())
            .content(move || overlay_content(idx));

        if let Some(did) = display_id {
            win = win.display(did);
        }

        if let Some(wref) = open_window(win) {
            opened.push(wref);
        }
    }
    OVERLAY_WINDOWS.with(|cell| {
        *cell.borrow_mut() = opened;
    });
}

fn overlay_content(monitor_idx: usize) -> impl IntoElement {
    let focus_ref = element_ref();
    focus_ref.focus();
    let focus_later = focus_ref.clone();
    set_timeout(std::time::Duration::from_millis(4), move || {
        focus_later.focus();
    });

    view()
        .test_id(&format!("region-overlay-surface-{monitor_idx}"))
        .w_full()
        .h_full()
        .cursor(Cursor::Crosshair)
        .focusable(true)
        .element_ref(&focus_ref)
        .capture_keys(|| KeyCapture::All)
        .on_layout(move |bounds: &Bounds<Points>| {
            store::set_region_overlay_viewport(
                monitor_idx,
                bounds.size.width.0,
                bounds.size.height.0,
            );
        })
        .on_key_down(|ev: &KeyEvent| match ev.key.as_str() {
            "Escape" => store::cancel_region_overlay(),
            "Enter" => store::confirm_region_overlay(),
            "ArrowLeft" => {
                store::nudge_region_overlay(if ev.modifiers.shift { -10.0 } else { -1.0 }, 0.0)
            }
            "ArrowRight" => {
                store::nudge_region_overlay(if ev.modifiers.shift { 10.0 } else { 1.0 }, 0.0)
            }
            "ArrowUp" => {
                store::nudge_region_overlay(0.0, if ev.modifiers.shift { -10.0 } else { -1.0 })
            }
            "ArrowDown" => {
                store::nudge_region_overlay(0.0, if ev.modifiers.shift { 10.0 } else { 1.0 })
            }
            _ => {}
        })
        .on_press_down(move |ev: &PressEvent| {
            store::region_overlay_pointer_down(monitor_idx, ev.position.x.0, ev.position.y.0);
        })
        .on_mouse_move(move |ev: &MouseEvent| {
            store::region_overlay_pointer_move(monitor_idx, ev.position.x.0, ev.position.y.0);
        })
        .on_mouse_up(move |ev: &MouseEvent| {
            store::region_overlay_pointer_up(monitor_idx, ev.position.x.0, ev.position.y.0);
        })
        .child(
            canvas(move || {
                let Some((ov, is_hovered)) = store::region_overlay_render_data(monitor_idx) else {
                    return Painter::new();
                };
                let (vw, vh) = ov.viewport;
                let dest = Bounds::new(Point::new(px(0.0), px(0.0)), Size::new(px(vw), px(vh)));
                let mut p = Painter::new().draw_image_src(&ov.backdrop, dest);

                let scrim = Hsla::black().opacity(0.45);
                let accent = hsla(0.603, 0.91, 0.60, 1.0);
                let white = Hsla::white().opacity(0.95);
                let badge_bg = Hsla::black().opacity(0.85);

                if let Some((x0, y0, x1, y1)) = ov.selection_logical() {
                    let sw = (x1 - x0).max(1.0);
                    let sh = (y1 - y0).max(1.0);
                    // Dim the four bands outside the selected region
                    p = p
                        .fill_color(scrim)
                        .fill_rect(0.0, 0.0, vw, y0.max(0.0))
                        .fill_rect(0.0, y1, vw, (vh - y1).max(0.0))
                        .fill_rect(0.0, y0, x0.max(0.0), sh)
                        .fill_rect(x1, y0, (vw - x1).max(0.0), sh);

                    // High-contrast selection border (outer white contrast + bright blue accent)
                    let outer_bounds = Bounds::new(
                        Point::new(px((x0 - 1.0).max(0.0)), px((y0 - 1.0).max(0.0))),
                        Size::new(px(sw + 2.0), px(sh + 2.0)),
                    );
                    let sel_bounds =
                        Bounds::new(Point::new(px(x0), px(y0)), Size::new(px(sw), px(sh)));
                    p = p
                        .stroke_color(white)
                        .line_width(1.0)
                        .stroke_rect(outer_bounds)
                        .stroke_color(accent)
                        .line_width(2.0)
                        .stroke_rect(sel_bounds);

                    // Live pixel dimensions pill
                    let (pw, ph) = ov.selection_pixel_size();
                    let label = format!("{pw} × {ph}");
                    let bx = x0.clamp(8.0, (vw - 110.0).max(8.0));
                    let by = if y0 > 32.0 { y0 - 26.0 } else { y0 + 8.0 };
                    p = p
                        .fill_color(badge_bg)
                        .fill_rect(bx, by, 96.0, 22.0)
                        .fill_color(white)
                        .text_align(CanvasTextAlign::Center)
                        .text_baseline(CanvasTextBaseline::Middle)
                        .fill_text(&label, bx + 48.0, by + 11.0);
                } else {
                    // Subtle full-screen dim; draw high-contrast crosshair + instruction pill on active/hovered display
                    p = p
                        .fill_color(Hsla::black().opacity(0.26))
                        .fill_rect(0.0, 0.0, vw, vh);
                    if is_hovered {
                        let (mx, my) = ov.pointer;
                        p = p
                            .begin_path()
                            .move_to(mx, 0.0)
                            .line_to(mx, vh)
                            .move_to(0.0, my)
                            .line_to(vw, my)
                            .stroke_color(Hsla::black().opacity(0.45))
                            .line_width(3.0)
                            .stroke()
                            .begin_path()
                            .move_to(mx, 0.0)
                            .line_to(mx, vh)
                            .move_to(0.0, my)
                            .line_to(vw, my)
                            .stroke_color(white.opacity(0.85))
                            .line_width(1.0)
                            .stroke();

                        let hx = (vw * 0.5 - 170.0).max(8.0);
                        p = p
                            .fill_color(badge_bg)
                            .fill_rect(hx, 16.0, 340.0, 26.0)
                            .fill_color(white)
                            .text_align(CanvasTextAlign::Center)
                            .text_baseline(CanvasTextBaseline::Middle)
                            .fill_text("Drag to capture region · Esc to cancel", vw * 0.5, 29.0);
                    }
                }
                p
            })
            .w_full()
            .h_full()
            .pointer_events(PointerEvents::None),
        )
}
