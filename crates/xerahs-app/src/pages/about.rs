//! Polished two-column About page for XerahS, modelled on ShareX-Lite's About section
//! with build-time runtime and dependency versions (Native Shell, Rust compiler, core crates).

use std::path::PathBuf;
use std::sync::OnceLock;

use nsh_base::{button, theme};
use nsh_core::{
    element::{ImageSrc, open_url, set_clipboard_text},
    prelude::*,
};

use crate::{store, ui};

const LOGO_PNG: &[u8] = include_bytes!("../../../../assets/icon.png");

const NSH_VERSION: &str = env!("XERAHS_NSH_VERSION");
const NSH_REV: &str = env!("XERAHS_NSH_REV");
const RUSTC_VERSION: &str = env!("XERAHS_RUSTC_VERSION");
const DEP_IMAGE: &str = env!("XERAHS_DEP_IMAGE");
const DEP_SERDE: &str = env!("XERAHS_DEP_SERDE");
const DEP_SHA2: &str = env!("XERAHS_DEP_SHA2");
const DEP_CHRONO: &str = env!("XERAHS_DEP_CHRONO");

struct AboutLink {
    label: &'static str,
    url: &'static str,
}

const TEAM_LINKS: &[AboutLink] = &[
    AboutLink {
        label: "McoreD",
        url: "https://github.com/McoreD",
    },
    AboutLink {
        label: "BriarForge",
        url: "https://github.com/BriarForge",
    },
    AboutLink {
        label: "Jaex (ShareX)",
        url: "https://github.com/Jaex",
    },
];

const PROJECT_LINKS: &[AboutLink] = &[
    AboutLink {
        label: "XerahS",
        url: "https://github.com/BriarForge/XerahS",
    },
    AboutLink {
        label: "Releases",
        url: "https://github.com/BriarForge/XerahS/releases",
    },
    AboutLink {
        label: "Changelog",
        url: "https://github.com/BriarForge/XerahS/blob/main/CHANGELOG.md",
    },
    AboutLink {
        label: "Native Shell Fork",
        url: "https://github.com/ShareX/nsh",
    },
    AboutLink {
        label: "Upstream ShareX",
        url: "https://github.com/ShareX/ShareX",
    },
    AboutLink {
        label: "Website",
        url: "https://getsharex.com",
    },
    AboutLink {
        label: "Discord",
        url: "https://discord.gg/ShareX",
    },
];

fn ui_backend_label() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "Win32 + Direct2D / DirectWrite"
    }
    #[cfg(target_os = "macos")]
    {
        "AppKit + Core Animation / CoreText"
    }
    #[cfg(target_os = "linux")]
    {
        "GTK 4 + Pango (Wayland layer-shell)"
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        "Native Shell"
    }
}

fn platform_label() -> String {
    let os = match std::env::consts::OS {
        "windows" => "Windows",
        "macos" => "macOS",
        "linux" => "Linux",
        other => other,
    };
    format!("{os} ({})", std::env::consts::ARCH)
}

fn config_folder_path() -> PathBuf {
    #[cfg(target_os = "windows")]
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .or_else(|| std::env::var_os("APPDATA"))
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("USERPROFILE")
                .or_else(|| std::env::var_os("HOME"))
                .map(|h| PathBuf::from(h).join(".config"))
        })
        .unwrap_or_else(|| PathBuf::from("~/.config"));
    #[cfg(not(target_os = "windows"))]
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("~/.config"));
    base.join("xerahs")
}

fn expand_tilde(path: &str) -> PathBuf {
    if let Some(rest) = path.strip_prefix("~/") {
        if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
            return PathBuf::from(home).join(rest);
        }
    }
    PathBuf::from(path)
}

pub(crate) fn logo_src() -> Option<ImageSrc> {
    static DECODED: OnceLock<Option<(u32, u32, Vec<u8>)>> = OnceLock::new();
    let data = DECODED.get_or_init(|| {
        image::load_from_memory(LOGO_PNG).ok().map(|img| {
            let rgba = img.into_rgba8();
            let (w, h) = rgba.dimensions();
            (w, h, rgba.into_raw())
        })
    });
    data.as_ref()
        .map(|(w, h, bytes)| ImageSrc::rgba(*w, *h, bytes.clone()))
}

fn system_info_text(config_dir: &str, captures_dir: &str) -> String {
    format!(
        "\
XerahS v{app_ver} (Product Contract 0.4.6 · BXIP002)
Platform: {platform}
UI Backend: {backend}
Native Shell (NSH): v{NSH_VERSION} ({NSH_REV})
Rust Compiler: {RUSTC_VERSION}
Dependencies: image {DEP_IMAGE}, serde {DEP_SERDE}, sha2 {DEP_SHA2}, chrono {DEP_CHRONO}
Config Folder: {config_dir}
Captures Folder: {captures_dir}",
        app_ver = env!("CARGO_PKG_VERSION"),
        platform = platform_label(),
        backend = ui_backend_label(),
    )
}

fn link_row(label: &'static str, url: &'static str) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap_3()
        .py(px(2.0))
        .child(
            text(label)
                .w(px(145.0))
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || theme().muted_foreground),
        )
        .child(
            button()
                .on_press(move || {
                    let _ = open_url(url);
                })
                .flex_1()
                .min_w_0()
                .py(px(1.0))
                .hover(|s| s.opacity(0.8))
                .child(
                    text(url)
                        .text_xs()
                        .underline()
                        .text_color(move || theme().primary)
                        .truncate(),
                ),
        )
}

fn dep_row(
    label: &'static str,
    value: impl Into<SharedString>,
    url: Option<&'static str>,
) -> impl IntoElement {
    let value: SharedString = value.into();
    let val_el: AnyElement = if let Some(href) = url {
        button()
            .on_press(move || {
                let _ = open_url(href);
            })
            .flex_1()
            .min_w_0()
            .py(px(1.0))
            .hover(|s| s.opacity(0.8))
            .child(
                text(value)
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .underline()
                    .text_color(move || theme().primary)
                    .truncate(),
            )
            .into_element()
    } else {
        text(value)
            .flex_1()
            .min_w_0()
            .text_xs()
            .text_color(move || theme().foreground)
            .truncate()
            .into_element()
    };

    view()
        .flex_row()
        .items_center()
        .gap_3()
        .py(px(2.0))
        .child(
            text(label)
                .w(px(145.0))
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || theme().muted_foreground),
        )
        .child(val_el)
}

pub fn about_page() -> impl IntoElement {
    let config_path = config_folder_path();
    let config_str = config_path.display().to_string();
    let config_open = config_path.clone();

    let captures_raw = store::settings().save_folder;
    let captures_path = expand_tilde(&captures_raw);
    let captures_str = captures_path.display().to_string();
    let captures_open = captures_path.clone();

    let sys_info = system_info_text(&config_str, &captures_str);
    let copied = signal(false);

    view()
        .flex_1()
        .flex_row()
        .bg(move || theme().background)
        // Left brand panel (matching ShareX-Lite's two-column About layout)
        .child(
            view()
                .w(px(240.0))
                .p_5()
                .gap_3()
                .border_r_1()
                .border_color(move || theme().border)
                .bg(move || theme().card)
                .items_center()
                .justify_between()
                .child(
                    view()
                        .items_center()
                        .gap_2p5()
                        .pt_3()
                        .when_some(logo_src(), |v, src| {
                            v.child(
                                image(src)
                                    .w(px(108.0))
                                    .h(px(108.0))
                                    .object_fit(ResizeMode::Contain),
                            )
                        })
                        .child(
                            text("XerahS")
                                .text_xl()
                                .font_weight(FontWeight::BOLD)
                                .text_color(move || theme().foreground),
                        )
                        .child(
                            view()
                                .px_2p5()
                                .py_0p5()
                                .rounded(px(99.0))
                                .border_1()
                                .border_color(move || theme().border)
                                .bg(move || theme().muted)
                                .child(
                                    text(format!("v{}", env!("CARGO_PKG_VERSION")))
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(move || theme().primary),
                                ),
                        )
                        .child(
                            text(platform_label())
                                .text_xs()
                                .text_color(move || theme().muted_foreground),
                        )
                        .child(
                            text("Fast, native screen capture, recording, annotation, and upload.")
                                .text_xs()
                                .text_center()
                                .text_color(move || theme().muted_foreground),
                        ),
                )
                .child(
                    view()
                        .w_full()
                        .items_center()
                        .gap_2()
                        .child(
                            button()
                                .test_id("about-copy-sysinfo")
                                .accessibility_label("Copy System Info")
                                .on_press(move || {
                                    let _ = set_clipboard_text(sys_info.clone());
                                    copied.set(true);
                                    set_timeout(std::time::Duration::from_secs(2), move || {
                                        copied.set(false);
                                    });
                                })
                                .h(px(28.0))
                                .px(px(12.0))
                                .rounded(px(6.0))
                                .border_1()
                                .border_color(move || theme().border)
                                .bg(move || theme().secondary)
                                .hover(|s| s.opacity(0.9))
                                .active(|s| s.opacity(0.75))
                                .flex_row()
                                .items_center()
                                .justify_center()
                                .child(
                                    text(move || {
                                        if copied.get() {
                                            "Copied!"
                                        } else {
                                            "Copy System Info"
                                        }
                                    })
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(move || theme().secondary_foreground),
                                ),
                        )
                        .child(
                            text("GPL-3.0-or-later")
                                .text_xs()
                                .text_color(move || theme().muted_foreground),
                        )
                        .child(
                            text("© BriarForge & ShareX Contributors")
                                .text_xs()
                                .text_color(move || theme().muted_foreground),
                        ),
                ),
        )
        // Right scrollable details, dependencies, team, links & storage
        .child(
            scroll().flex_1().min_w_0().child(
                view()
                    .p_5()
                    .gap_4()
                    .child(
                        ui::card()
                            .child(ui::section_title("Updates (A/B Slots)"))
                            .child(
                                view()
                                    .flex_row()
                                    .items_center()
                                    .gap_3()
                                    .child(
                                        text("Active Slot")
                                            .w(px(145.0))
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(move || theme().muted_foreground),
                                    )
                                    .child(
                                        text(store::active_slot_summary)
                                            .test_id("about-active-slot")
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(move || theme().foreground),
                                    ),
                            )
                            .child(
                                view()
                                    .flex_row()
                                    .items_center()
                                    .gap_3()
                                    .child(
                                        text("Status")
                                            .w(px(145.0))
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(move || theme().muted_foreground),
                                    )
                                    .child(
                                        text(store::update_status_summary)
                                            .test_id("about-update-status")
                                            .text_xs()
                                            .text_color(move || theme().muted_foreground),
                                    ),
                            )
                            .child(
                                view()
                                    .flex_row()
                                    .flex_wrap()
                                    .items_center()
                                    .gap_2()
                                    .pt_1()
                                    .child(ui::primary_btn_id(
                                        "about-check-updates",
                                        "Check for Updates",
                                        None,
                                        store::check_for_updates,
                                    ))
                                    .child(ui::secondary_btn_id(
                                        "about-preview-restart-fx",
                                        "Stage & Preview Restart Effect",
                                        None,
                                        store::stage_preview_update,
                                    )),
                            ),
                    )
                    .child(
                        ui::card()
                            .child(ui::section_title("Dependencies & Runtime"))
                            .child(dep_row(
                                "Native Shell (NSH)",
                                format!("v{NSH_VERSION} ({NSH_REV})"),
                                Some("https://github.com/ShareX/nsh"),
                            ))
                            .child(dep_row("UI Backend", ui_backend_label(), None))
                            .child(dep_row("Rust Compiler", RUSTC_VERSION, None))
                            .child(dep_row(
                                "Product Contract",
                                "v0.4.6 · BXIP002 (Built-In Uploaders, Zero DLLs)",
                                None,
                            ))
                            .child(dep_row(
                                "Core Crates",
                                format!(
                                    "image {DEP_IMAGE} · serde {DEP_SERDE} · sha2 {DEP_SHA2} · chrono {DEP_CHRONO}"
                                ),
                                None,
                            )),
                    )
                    .child(
                        ui::card()
                            .child(ui::section_title("Team"))
                            .children(TEAM_LINKS.iter().map(|l| link_row(l.label, l.url))),
                    )
                    .child(
                        ui::card()
                            .child(ui::section_title("Links"))
                            .children(PROJECT_LINKS.iter().map(|l| link_row(l.label, l.url))),
                    )
                    .child(
                        ui::card()
                            .child(ui::section_title("Storage"))
                            .child(
                                view()
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        text("Config folder")
                                            .w(px(145.0))
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(move || theme().muted_foreground),
                                    )
                                    .child(
                                        text(config_str)
                                            .flex_1()
                                            .min_w_0()
                                            .text_xs()
                                            .text_color(move || theme().foreground)
                                            .truncate(),
                                    )
                                    .child(ui::secondary_btn_id(
                                        "about-open-config",
                                        "Open",
                                        None,
                                        move || {
                                            let _ = open_path(&config_open);
                                        },
                                    )),
                            )
                            .child(
                                view()
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        text("Captures folder")
                                            .w(px(145.0))
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(move || theme().muted_foreground),
                                    )
                                    .child(
                                        text(captures_str)
                                            .flex_1()
                                            .min_w_0()
                                            .text_xs()
                                            .text_color(move || theme().foreground)
                                            .truncate(),
                                    )
                                    .child(ui::secondary_btn_id(
                                        "about-open-captures",
                                        "Open",
                                        None,
                                        move || {
                                            let _ = open_path(&captures_open);
                                        },
                                    )),
                            ),
                    ),
            ),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_time_dependency_versions_are_populated() {
        assert!(
            !NSH_VERSION.is_empty() && NSH_VERSION != "unknown",
            "NSH_VERSION={NSH_VERSION}"
        );
        assert!(
            !NSH_REV.is_empty() && NSH_REV != "unknown",
            "NSH_REV={NSH_REV}"
        );
        assert!(!DEP_IMAGE.is_empty() && DEP_IMAGE != "unknown");
        assert!(!DEP_SERDE.is_empty() && DEP_SERDE != "unknown");
        assert!(!DEP_SHA2.is_empty() && DEP_SHA2 != "unknown");
        assert!(!DEP_CHRONO.is_empty() && DEP_CHRONO != "unknown");
    }

    #[test]
    fn logo_decodes_from_embedded_png() {
        assert!(logo_src().is_some());
    }
}
