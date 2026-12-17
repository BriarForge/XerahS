//! OpenBot-grade GPU WGSL `screen_effect()` radial beam & liquid-glass chromatic ripple
//! ported from OpenBot's `theme-sweep.ts` (`FRAGMENT_SHADER` + `createRingRipple`) for
//! Update Download ("in") and Update Restart ("out" + 600 ms hold).

use std::cell::RefCell;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use nsh_base::theme;
use nsh_core::{
    element::screen_effect,
    prelude::*,
    shader::Shader,
};

/// Beam sweep duration matching OpenBot's `BEAM_MS = 1400`.
const BEAM_MS: f32 = 1400.0;
/// Hold after outward Restart beam matching OpenBot's `RESTART_HOLD_MS = 600`.
const RESTART_HOLD_MS: u64 = 600;
const BEHIND: f32 = 0.32;
const BEAM_SPREAD: f32 = 0.55;
const BEAM_ALPHA: f32 = 0.78;

/// Direct WGSL port of OpenBot's `theme-sweep.ts` fragment shader + `createRingRipple`
/// radial displacement with RGB chromatic aberration split, sampling the live window via
/// NSH's GPU `sample_content(uv)`.
const OPENBOT_BEAM_WGSL: &str = r#"
struct Uniforms {
    u_radius: f32,
    u_progress: f32,
    u_alpha: f32,
    u_direction: f32,
    u_holding: f32,
    u_pad: f32,
    u_origin: vec2f,
}

const AHEAD: f32 = 0.14;
const BEHIND: f32 = 0.32;
const SPREAD: f32 = 0.55;
const RING_PUSH: f32 = 24.0;
const RING_PULL: f32 = 9.0;

fn wash_color(t: f32) -> vec3f {
    let gain = 0.5 + 0.5 * cos(6.2831853 * 0.18);
    return vec3f(0.74, 0.72, 0.76)
        + gain * vec3f(0.50, 0.52, 0.48)
            * cos(6.2831853 * (vec3f(t) + vec3f(0.92, 0.25, 0.58)));
}

fn shade(uv: vec2f) -> vec4f {
    let res = max(nsh.size, vec2f(1.0, 1.0));
    let frag = uv * res;
    let p = (frag - uniforms.u_origin) / res.y;
    let dist = length(p);
    let t = nsh.time;

    let angle = atan2(p.y, p.x);
    let ring = uniforms.u_radius * (
        1.0
        + 0.08 * sin(angle * 5.0 - t * 3.2)
        + 0.04 * sin(angle * 11.0 + t * 4.1)
        + 0.02 * sin(angle * 23.0 - t * 5.3)
    );
    let s = dist - ring;
    let reach = select(BEHIND, AHEAD, s > 0.0) * SPREAD;

    // 1. Liquid-glass radial ripple + RGB chromatic channel split (OpenBot createRingRipple)
    let u = s / max(reach * 0.48, 0.001);
    let crest = exp(-(u * u));
    let trough = exp(-pow((u + 2.6) / 1.4, 2.0));
    let env = sin(3.1415926 * clamp(uniforms.u_progress, 0.0, 1.0))
        * smoothstep(0.02, 0.12, uniforms.u_radius);
    let wave = (crest * RING_PUSH - trough * RING_PULL) * env * (1.0 - uniforms.u_holding);
    let dir = select(vec2f(0.0, 0.0), p / max(dist, 0.0001), dist > 0.0001);
    let disp_uv = (dir * wave * uniforms.u_direction) / res;

    let r_col = sample_content(clamp(uv + disp_uv * 1.24, vec2f(0.0), vec2f(1.0)));
    let g_col = sample_content(clamp(uv + disp_uv * 1.00, vec2f(0.0), vec2f(1.0)));
    let b_col = sample_content(clamp(uv + disp_uv * 0.76, vec2f(0.0), vec2f(1.0)));
    let base = vec3f(r_col.r, g_col.g, b_col.b);

    // 2. OpenBot's exact per-pixel Gaussian iridescent washColor wave
    let around = 0.30 * smoothstep(0.05, 0.40, uniforms.u_radius) * sin(angle * 3.0 + t * 1.5);
    let band = exp(-(s * s) / max(reach * reach, 0.0001)) * uniforms.u_alpha;
    let crest_glow = exp(-(s * s) / max((reach * 0.28) * (reach * 0.28), 0.0001))
        * uniforms.u_alpha
        * 0.55;
    let warp = uv + 0.08 * vec2f(sin(uv.y * 5.0 + t * 1.7), sin(uv.x * 6.0 - t * 2.1));
    let hue = uniforms.u_progress * 0.75 + s * 0.90 + around
        + 0.10 * sin(warp.x * 7.0 + warp.y * 4.0 + t * 2.0);
    let wash = clamp(wash_color(hue), vec3f(0.0), vec3f(1.0));

    // Luminous iridescent wash + bright specular ridge over refracted UI
    var color = mix(base, wash, band * 0.78) + wash * (band * 0.34) + vec3f(crest_glow);

    // Subtle frosted darkening during the 600 ms Restart hold
    let hold_fade = uniforms.u_holding * 0.28
        + (1.0 - uniforms.u_holding) * smoothstep(0.65, 1.0, uniforms.u_progress) * 0.18 * max(0.0, uniforms.u_direction);
    color = color * (1.0 - hold_fade);

    return vec4f(clamp(color, vec3f(0.0), vec3f(1.0)), 1.0);
}
"#;

fn compiled_beam_shader() -> Option<Shader> {
    static SHADER: OnceLock<Option<Shader>> = OnceLock::new();
    SHADER
        .get_or_init(|| match Shader::compile(OPENBOT_BEAM_WGSL) {
            Ok(s) => Some(s),
            Err(err) => {
                log::warn!("failed to compile OpenBot beam WGSL shader: {err}");
                None
            }
        })
        .clone()
}

#[derive(Clone, Default)]
struct UpdateBeamState {
    active: bool,
    direction_out: bool,
    progress: f32,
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

/// Starts the OpenBot GPU radial beam + liquid-glass chromatic ripple:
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
        s.holding = false;
        s.label = label;
        if s.viewport.0 < 10.0 {
            s.viewport = (1280.0, 800.0);
        }
    });

    let started = Instant::now();
    let finish_cb = std::rc::Rc::new(RefCell::new(Some(Box::new(on_complete) as Box<dyn FnOnce()>)));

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

            if progress < 1.0 {
                beam_signal().update(|s| {
                    s.progress = progress;
                });
                schedule_frame(run_id, started, direction_out, finish_cb);
            } else if direction_out {
                beam_signal().update(|s| {
                    s.progress = 1.0;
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

    schedule_frame(run_id, started, direction_out, finish_cb);
}

fn ease_in_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn compute_uniforms(st: &UpdateBeamState) -> (f32, f32, f32, f32, f32, [f32; 2]) {
    let (vw, vh) = (st.viewport.0.max(1.0), st.viewport.1.max(1.0));
    let ox = 108.0_f32;
    let oy = (vh - 54.0).max(40.0);
    let corner = ox
        .hypot(oy)
        .max((vw - ox).hypot(oy))
        .max(ox.hypot(vh - oy))
        .max((vw - ox).hypot(vh - oy));
    let end_radius = (corner / vh + 2.0 * BEHIND * BEAM_SPREAD) / 0.86;

    let forward = if st.direction_out {
        st.progress
    } else {
        1.0 - st.progress
    };
    let reach = ease_in_out(forward);
    let radius = (end_radius * reach).max(0.001);
    let alpha = if st.holding {
        0.0
    } else {
        BEAM_ALPHA * smoothstep(0.02, 0.18, radius) * (1.0 - smoothstep(0.76, 1.0, forward))
    };
    let dir = if st.direction_out { -1.0 } else { 1.0 };
    let holding = if st.holding { 1.0 } else { 0.0 };
    (radius, st.progress, alpha, dir, holding, [ox, oy])
}

/// Full-window GPU `screen_effect()` + centered Restart hold pill.
pub fn update_beam_overlay() -> impl IntoElement {
    when(is_active, || {
        let shader_el: AnyElement = if let Some(shader) = compiled_beam_shader() {
            screen_effect()
                .source(shader)
                .uniform("u_radius", || compute_uniforms(&beam_signal().get()).0)
                .uniform("u_progress", || compute_uniforms(&beam_signal().get()).1)
                .uniform("u_alpha", || compute_uniforms(&beam_signal().get()).2)
                .uniform("u_direction", || compute_uniforms(&beam_signal().get()).3)
                .uniform("u_holding", || compute_uniforms(&beam_signal().get()).4)
                .uniform("u_pad", 0.0_f32)
                .uniform("u_origin", || compute_uniforms(&beam_signal().get()).5)
                .into_element()
        } else {
            view().into_element()
        };

        view()
            .test_id("update-beam-overlay")
            .absolute()
            .inset_0()
            .pointer_events(PointerEvents::None)
            .on_layout(|bounds: &Bounds<Points>| {
                set_viewport(bounds.size.width.0, bounds.size.height.0);
            })
            .child(shader_el)
            .child(when(
                || {
                    let st = beam_signal().get();
                    st.direction_out && (st.holding || st.progress > 0.65)
                },
                || {
                    view()
                        .absolute()
                        .inset_0()
                        .items_center()
                        .justify_center()
                        .pointer_events(PointerEvents::None)
                        .child(
                            view()
                                .px_5()
                                .py_3()
                                .rounded(px(10.0))
                                .bg(move || theme().card.opacity(0.92))
                                .border_1()
                                .border_color(move || theme().primary.opacity(0.75))
                                .child(
                                    text(move || SharedString::from(beam_signal().get().label))
                                        .text_size(px(13.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(move || theme().foreground),
                                ),
                        )
                },
            ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn openbot_beam_wgsl_compiles_cleanly() {
        let compiled = Shader::compile(OPENBOT_BEAM_WGSL);
        assert!(compiled.is_ok(), "WGSL compile error: {:?}", compiled.err());
    }
}
