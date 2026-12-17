//! OpenBot-inspired iridescent radial beam ring sweep (`theme-sweep.ts`) for Update Download ("in")
//! and Update Restart ("out" + 600 ms hold) rendered natively at 60 FPS on an NSH `Canvas`.

use std::cell::RefCell;
use std::time::{Duration, Instant};

use nsh_base::theme;
use nsh_core::{Bounds, Point, Size, canvas::{CanvasTextAlign, CanvasTextBaseline}, prelude::*};

/// Beam sweep duration matching OpenBot's `BEAM_MS = 1400`.
const BEAM_MS: f32 = 1400.0;
/// Hold after outward Restart beam matching OpenBot's `RESTART_HOLD_MS = 600`.
const RESTART_HOLD_MS: u64 = 600;

#[derive(Clone, Default)]
struct UpdateBeamState {
    active: bool,
    direction_out: bool,
    progress: f32,
    elapsed_s: f32,
    holding: bool,
    label: String,
    viewport: (f32, f32),
}

fn beam_signal() -> Signal<UpdateBeamState> {
    global::<UpdateBeamState>()
}

thread_local! {
    static ACTIVE_RUN_ID: RefCell<u64> = const { RefCell::new(0) };
}

pub fn is_active() -> bool {
    beam_signal().with(|s| s.active)
}

pub fn set_viewport(w: f32, h: f32) {
    if w > 10.0 && h > 10.0 {
        beam_signal().update(|s| s.viewport = (w, h));
    }
}

/// Starts the OpenBot radial beam ring sweep:
/// - `direction_out = false`: inward beam (when clicking Download)
/// - `direction_out = true`: outward beam over 1400 ms + 600 ms hold, then calls `on_complete`
pub fn start_beam(
    direction_out: bool,
    label: impl Into<String>,
    on_complete: impl FnOnce() + 'static,
) {
    let label = label.into();
    if std::env::var_os("XERAHS_HEADLESS").is_some() {
        beam_signal().update(|s| {
            s.active = false;
            s.holding = false;
            s.progress = 1.0;
            s.label = label;
        });
        on_complete();
        return;
    }

    let run_id = ACTIVE_RUN_ID.with(|cell| {
        let mut id = cell.borrow_mut();
        *id = id.wrapping_add(1);
        *id
    });

    beam_signal().update(|s| {
        s.active = true;
        s.direction_out = direction_out;
        s.progress = 0.0;
        s.elapsed_s = 0.0;
        s.holding = false;
        s.label = label;
        if s.viewport.0 < 10.0 {
            s.viewport = (1280.0, 800.0);
        }
    });

    let started = Instant::now();
    let finish_cb = RefCell::new(Some(Box::new(on_complete) as Box<dyn FnOnce()>));

    fn schedule_frame(
        run_id: u64,
        started: Instant,
        direction_out: bool,
        finish_cb: std::rc::Rc<RefCell<Option<Box<dyn FnOnce()>>>>,
    ) {
        set_timeout(Duration::from_millis(16), move || {
            let still_current = ACTIVE_RUN_ID.with(|cell| *cell.borrow() == run_id);
            if !still_current {
                return;
            }
            let elapsed_ms = started.elapsed().as_secs_f32() * 1000.0;
            let progress = (elapsed_ms / BEAM_MS).clamp(0.0, 1.0);
            let elapsed_s = elapsed_ms / 1000.0;

            if progress < 1.0 {
                beam_signal().update(|s| {
                    s.progress = progress;
                    s.elapsed_s = elapsed_s;
                });
                schedule_frame(run_id, started, direction_out, finish_cb);
            } else if direction_out {
                beam_signal().update(|s| {
                    s.progress = 1.0;
                    s.elapsed_s = elapsed_s;
                    s.holding = true;
                });
                let cb_rc = finish_cb.clone();
                set_timeout(Duration::from_millis(RESTART_HOLD_MS), move || {
                    let still = ACTIVE_RUN_ID.with(|cell| *cell.borrow() == run_id);
                    if !still {
                        return;
                    }
                    beam_signal().update(|s| {
                        s.active = false;
                        s.holding = false;
                    });
                    if let Some(cb) = cb_rc.borrow_mut().take() {
                        cb();
                    }
                });
            } else {
                beam_signal().update(|s| {
                    s.active = false;
                    s.holding = false;
                });
                if let Some(cb) = finish_cb.borrow_mut().take() {
                    cb();
                }
            }
        });
    }

    schedule_frame(run_id, started, direction_out, std::rc::Rc::new(finish_cb));
}

fn ease_in_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Cosine iridescent palette ported from OpenBot's `washColor(t)` fragment shader.
fn wash_hsla(t: f32, alpha: f32) -> Hsla {
    let tau = std::f32::consts::TAU;
    let gain = 0.5 + 0.5 * (tau * 0.18).cos();
    let r = (0.74 + gain * 0.50 * (tau * (t + 0.92)).cos()).clamp(0.0, 1.0);
    let g = (0.72 + gain * 0.52 * (tau * (t + 0.25)).cos()).clamp(0.0, 1.0);
    let b = (0.76 + gain * 0.48 * (tau * (t + 0.58)).cos()).clamp(0.0, 1.0);
    rgb_to_hsla(r, g, b, alpha.clamp(0.0, 1.0))
}

fn rgb_to_hsla(r: f32, g: f32, b: f32, a: f32) -> Hsla {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) * 0.5;
    let d = max - min;
    let (h, s) = if d.abs() < 1e-5 {
        (0.0, 0.0)
    } else {
        let s = d / (1.0 - (2.0 * l - 1.0).abs()).max(1e-5);
        let mut h = if (max - r).abs() < 1e-5 {
            ((g - b) / d) % 6.0
        } else if (max - g).abs() < 1e-5 {
            (b - r) / d + 2.0
        } else {
            (r - g) / d + 4.0
        };
        h /= 6.0;
        if h < 0.0 {
            h += 1.0;
        }
        (h, s)
    };
    Hsla { h, s, l, a }
}

/// Builds a closed organic-wobbled polar ring path matching OpenBot's harmonic ring shader.
fn stroke_wobbled_ring(
    mut p: Painter,
    ox: f32,
    oy: f32,
    base_radius: f32,
    t: f32,
    color: Hsla,
    width: f32,
) -> Painter {
    if base_radius <= 1.0 || color.a <= 0.005 {
        return p;
    }
    const SEGMENTS: usize = 96;
    p = p.begin_path();
    for i in 0..=SEGMENTS {
        let angle = (i as f32 / SEGMENTS as f32) * std::f32::consts::TAU;
        let wobble = 1.0
            + 0.08 * (angle * 5.0 - t * 3.2).sin()
            + 0.04 * (angle * 11.0 + t * 4.1).sin()
            + 0.02 * (angle * 23.0 - t * 5.3).sin();
        let r = base_radius * wobble;
        let x = ox + r * angle.cos();
        let y = oy + r * angle.sin();
        if i == 0 {
            p = p.move_to(x, y);
        } else {
            p = p.line_to(x, y);
        }
    }
    p.stroke_color(color).line_width(width).stroke()
}

/// Full-window non-interactive Canvas overlay rendering the OpenBot radial beam sweep.
pub fn update_beam_overlay() -> impl IntoElement {
    when(is_active, || {
        view()
            .test_id("update-beam-overlay")
            .absolute()
            .inset_0()
            .pointer_events(PointerEvents::None)
            .on_layout(|bounds: &Bounds<Points>| {
                set_viewport(bounds.size.width.0, bounds.size.height.0);
            })
            .child(
                canvas(move || {
                    let st = beam_signal().get();
                    let (vw, vh) = st.viewport;
                    let ox = 108.0_f32;
                    let oy = (vh - 54.0).max(40.0);
                    let corner = (vw - ox).hypot(oy).max((vw - ox).hypot(vh - oy)).max(ox.hypot(oy));
                    let end_radius = corner * 1.18;

                    let forward = if st.direction_out {
                        st.progress
                    } else {
                        1.0 - st.progress
                    };
                    let reach = ease_in_out(forward);
                    let radius = (end_radius * reach).max(2.0);
                    let norm_r = radius / vh.max(1.0);
                    let alpha = 0.72
                        * smoothstep(0.02, 0.18, norm_r)
                        * (1.0 - smoothstep(0.78, 1.0, forward));

                    let mut p = Painter::new();

                    // Subtle frosted wash as Restart completes and holds
                    if st.direction_out {
                        let veil = if st.holding {
                            0.36
                        } else {
                            0.24 * smoothstep(0.25, 1.0, st.progress)
                        };
                        p = p
                            .fill_color(Hsla::black().opacity(veil))
                            .fill_rect(0.0, 0.0, vw, vh);
                    }

                    // Layered iridescent organic-wobbled ring bands (OpenBot washColor shader)
                    if !st.holding && alpha > 0.005 {
                        let t = st.elapsed_s;
                        let c_outer = wash_hsla(t * 0.22 + 0.05, alpha * 0.22);
                        let c_trail = wash_hsla(t * 0.22 + 0.34, alpha * 0.42);
                        let c_mid = wash_hsla(t * 0.22 + 0.62, alpha * 0.68);
                        let c_crest = Hsla::white().opacity(alpha * 0.85);

                        p = stroke_wobbled_ring(p, ox, oy, radius * 0.94, t, c_outer, 64.0);
                        p = stroke_wobbled_ring(p, ox, oy, radius * 0.975, t, c_trail, 30.0);
                        p = stroke_wobbled_ring(p, ox, oy, radius, t, c_mid, 12.0);
                        p = stroke_wobbled_ring(p, ox, oy, radius * 1.005, t, c_crest, 3.0);
                    }

                    // Centered restarting pill during the 600 ms hold
                    if st.direction_out && (st.holding || st.progress > 0.55) {
                        let pill_alpha = if st.holding {
                            0.94
                        } else {
                            smoothstep(0.55, 0.95, st.progress) * 0.94
                        };
                        let pw = 280.0;
                        let ph = 42.0;
                        let px0 = (vw - pw) * 0.5;
                        let py0 = (vh - ph) * 0.5;
                        let pill_bg = theme().card.light.opacity(pill_alpha);
                        let pill_border = theme().primary.light.opacity(pill_alpha * 0.75);
                        p = p
                            .fill_color(pill_bg)
                            .fill_rect(px0, py0, pw, ph)
                            .stroke_color(pill_border)
                            .line_width(1.5)
                            .stroke_rect(Bounds::new(
                                Point::new(px(px0), px(py0)),
                                Size::new(px(pw), px(ph)),
                            ))
                            .fill_color(theme().foreground.light.opacity(pill_alpha))
                            .text_align(CanvasTextAlign::Center)
                            .text_baseline(CanvasTextBaseline::Middle)
                            .fill_text(&st.label, vw * 0.5, vh * 0.5);
                    }

                    p
                })
                .w_full()
                .h_full()
                .pointer_events(PointerEvents::None),
            )
    })
}
