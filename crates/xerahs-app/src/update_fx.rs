//! Signature XerahS GPU WGSL `screen_effect()` — **Optical Aperture & Prism Shutter Pulse**.
//!
//! Designed specifically for XerahS's capture/lens identity:
//! - An expanding 8-blade optical aperture shockwave with real radial + tangential RGB prism dispersion
//! - A razor-fine luminous viewfinder grid & crosshair micro-reticle that illuminates only inside the
//!   passing wave crest as it scans across the live UI (`sample_content(uv)`)
//! - Electric-cyan → royal-violet → warm-gold spectral bloom + cinematic optical vignette during the
//!   600 ms A/B slot restart hold.

use std::cell::RefCell;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use nsh_base::theme;
use nsh_core::{
    element::screen_effect,
    prelude::*,
    shader::Shader,
};

const BEAM_MS: f32 = 1350.0;
const RESTART_HOLD_MS: u64 = 600;
const BEHIND: f32 = 0.28;
const BEAM_SPREAD: f32 = 0.48;
const BEAM_ALPHA: f32 = 0.92;

const XERAHS_APERTURE_WGSL: &str = r#"
struct Uniforms {
    u_radius: f32,
    u_progress: f32,
    u_alpha: f32,
    u_direction: f32,
    u_holding: f32,
    u_pad: f32,
    u_origin: vec2f,
}

const AHEAD: f32 = 0.10;
const BEHIND: f32 = 0.28;
const SPREAD: f32 = 0.48;

// Cinema-lens spectral prism palette (deep sapphire -> electric cyan -> violet -> warm gold)
fn prism_color(t: f32) -> vec3f {
    let a = vec3f(0.45, 0.56, 0.72);
    let b = vec3f(0.45, 0.42, 0.34);
    let c = vec3f(1.00, 1.00, 1.00);
    let d = vec3f(0.55, 0.20, 0.08);
    return clamp(a + b * cos(6.2831853 * (c * t + d)), vec3f(0.0), vec3f(1.0));
}

fn shade(uv: vec2f) -> vec4f {
    let res = max(nsh.size, vec2f(1.0, 1.0));
    let frag = uv * res;
    let p = (frag - uniforms.u_origin) / res.y;
    let dist = length(p);
    let t = nsh.time;
    let angle = atan2(p.y, p.x);

    // 8-blade camera aperture subtle geometric contour + gentle organic breath
    let aperture_shape = 1.0
        + 0.035 * cos(angle * 8.0 - t * 2.4)
        + 0.014 * sin(angle * 16.0 + t * 3.8);
    let ring = uniforms.u_radius * aperture_shape;
    let s = dist - ring;
    let reach = select(BEHIND, AHEAD, s > 0.0) * SPREAD;

    // 1. Optical lens refraction + RGB spectral prism dispersion (radial + slight swirl)
    let u = s / max(reach * 0.42, 0.001);
    let crest = exp(-(u * u));
    let trough = exp(-pow((u + 2.2) / 1.35, 2.0));
    let env = sin(3.1415926 * clamp(uniforms.u_progress, 0.0, 1.0))
        * smoothstep(0.015, 0.11, uniforms.u_radius)
        * (1.0 - uniforms.u_holding);
    let wave = (crest * 28.0 - trough * 10.0) * env;
    let radial = select(vec2f(0.0, 0.0), p / max(dist, 0.0001), dist > 0.0001);
    let tangent = vec2f(-radial.y, radial.x);
    let disp_r = (radial * wave * uniforms.u_direction * 1.30 + tangent * crest * 4.5 * env) / res;
    let disp_g = (radial * wave * uniforms.u_direction * 1.00) / res;
    let disp_b = (radial * wave * uniforms.u_direction * 0.70 - tangent * crest * 4.5 * env) / res;

    let sr = sample_content(clamp(uv + disp_r, vec2f(0.0), vec2f(1.0)));
    let sg = sample_content(clamp(uv + disp_g, vec2f(0.0), vec2f(1.0)));
    let sb = sample_content(clamp(uv + disp_b, vec2f(0.0), vec2f(1.0)));
    let refracted = vec3f(sr.r, sg.g, sb.b);

    // 2. Razor-sharp optical shockwave + trailing luminous prism wash
    let band = exp(-(s * s) / max(reach * reach, 0.0001)) * uniforms.u_alpha;
    let razor = exp(-(s * s) / max((reach * 0.14) * (reach * 0.14), 0.00005)) * uniforms.u_alpha;
    let inner_echo = exp(-pow((s + reach * 0.55) / max(reach * 0.22, 0.001), 2.0))
        * uniforms.u_alpha
        * 0.48;

    let hue = uniforms.u_progress * 0.65 + s * 1.35 + 0.18 * sin(angle * 4.0 - t * 2.0);
    let prism = prism_color(hue);
    let echo_col = prism_color(hue + 0.38);

    // 3. Precision viewfinder micro-grid & crosshair shimmer illuminated ONLY inside the wave band
    let grid_spacing = 36.0;
    let gx = abs(fract(frag.x / grid_spacing + 0.5) - 0.5) * grid_spacing;
    let gy = abs(fract(frag.y / grid_spacing + 0.5) - 0.5) * grid_spacing;
    let grid_line = max(1.0 - smoothstep(0.0, 1.15, gx), 1.0 - smoothstep(0.0, 1.15, gy));
    let viewfinder = grid_line * band * 0.42 * (1.0 - uniforms.u_holding);

    // Compose refracted UI + prism bloom + razor highlight + viewfinder scan grid
    var color = mix(refracted, prism, band * 0.46)
        + prism * (band * 0.40)
        + echo_col * (inner_echo * 0.55)
        + vec3f(0.82, 0.95, 1.00) * (razor * 0.72)
        + vec3f(0.55, 0.88, 1.00) * viewfinder;

    // 4. Cinematic optical vignette & soft center-aperture glow during Restart hold
    let center_d = length((uv - vec2f(0.5, 0.5)) * vec2f(res.x / res.y, 1.0));
    let vignette = smoothstep(0.28, 0.98, center_d);
    let hold_strength = uniforms.u_holding * 1.0
        + (1.0 - uniforms.u_holding) * smoothstep(0.58, 1.0, uniforms.u_progress) * max(0.0, -uniforms.u_direction);
    let dim = (0.16 + 0.36 * vignette) * hold_strength;
    color = color * (1.0 - dim);

    // Subtle pulsing sapphire-cyan halo around the centered Restart pill during hold
    let halo = exp(-pow((center_d - 0.18) / 0.09, 2.0)) * uniforms.u_holding * (0.18 + 0.08 * sin(t * 6.0));
    color = color + vec3f(0.25, 0.72, 1.00) * halo;

    return vec4f(clamp(color, vec3f(0.0), vec3f(1.0)), 1.0);
}
"#;

fn compiled_beam_shader() -> Option<Shader> {
    static SHADER: OnceLock<Option<Shader>> = OnceLock::new();
    SHADER
        .get_or_init(|| match Shader::compile(XERAHS_APERTURE_WGSL) {
            Ok(s) => Some(s),
            Err(err) => {
                log::warn!("failed to compile XerahS aperture WGSL shader: {err}");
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

/// Starts the XerahS Optical Aperture & Prism Shutter GPU effect:
/// - `direction_out = false`: inward capture pulse (when clicking Download)
/// - `direction_out = true`: outward 1350 ms prism shutter sweep + 600 ms hold, then calls `on_complete`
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
    let end_radius = (corner / vh + 2.0 * BEHIND * BEAM_SPREAD) / 0.88;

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
        BEAM_ALPHA * smoothstep(0.015, 0.14, radius) * (1.0 - smoothstep(0.78, 1.0, forward))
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
                                .border_color(move || theme().primary.opacity(0.8))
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
    fn xerahs_aperture_wgsl_compiles_cleanly() {
        let compiled = Shader::compile(XERAHS_APERTURE_WGSL);
        assert!(compiled.is_ok(), "WGSL compile error: {:?}", compiled.err());
    }
}
