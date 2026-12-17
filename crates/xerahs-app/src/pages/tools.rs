//! Image & developer utilities page (`EDITOR-UTILITIES-001`).

use nsh_base::theme;
use nsh_core::prelude::*;
use xerahs_core::editor::step_format;

use crate::{nav::Route, store, ui};

pub fn tools_page() -> impl IntoElement {
    scroll().flex_1().child(
        view()
            .p_5()
            .gap_4()
            .child(ui::page_header(
                Route::Tools.label(),
                Route::Tools.subtitle(),
            ))
            .child(
                ui::card()
                    .child(ui::section_title("SHA-256 & SHA-512 Hash Calculator"))
                    .child(ui::text_field(
                        "tools-hash-input",
                        "Enter text to hash...",
                        store::tool_hash_input,
                        |v| store::set_tool_hash_input(v.to_owned()),
                    ))
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                text(move || format!("SHA-256: {}", store::tool_sha256_hex()))
                                    .test_id("tools-sha256-output")
                                    .text_size(px(12.0))
                                    .text_color(move || theme().muted_foreground),
                            )
                            .child(ui::secondary_btn_id(
                                "tools-copy-sha256",
                                "Copy SHA-256",
                                None,
                                || {
                                    store::copy_text_with_status(
                                        "SHA-256",
                                        store::tool_sha256_hex().to_string(),
                                    )
                                },
                            )),
                    )
                    .child(
                        text(move || format!("SHA-512: {}", store::tool_sha512_hex()))
                            .test_id("tools-sha512-output")
                            .text_size(px(11.0))
                            .text_color(move || theme().muted_foreground),
                    )
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                text(move || format!("Base64: {}", store::tool_base64_encoded()))
                                    .test_id("tools-base64-output")
                                    .text_size(px(12.0))
                                    .text_color(move || theme().muted_foreground),
                            )
                            .child(ui::secondary_btn_id(
                                "tools-copy-base64",
                                "Copy Base64",
                                None,
                                || {
                                    store::copy_text_with_status(
                                        "Base64",
                                        store::tool_base64_encoded().to_string(),
                                    )
                                },
                            )),
                    )
                    .child(
                        text(move || format!("URL-Encoded: {}", store::tool_url_encoded()))
                            .test_id("tools-url-output")
                            .text_size(px(12.0))
                            .text_color(move || theme().muted_foreground),
                    ),
            )
            .child(
                ui::card()
                    .child(ui::section_title("Color Converter (Hex · RGB · HSL)"))
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(view().w(px(160.0)).child(ui::text_field(
                                "tools-color-input",
                                "#3b82f6",
                                store::tool_color_hex,
                                |v| store::set_tool_color_hex(v.to_owned()),
                            )))
                            .child(
                                text(store::tool_color_summary)
                                    .test_id("tools-color-output")
                                    .text_size(px(13.0))
                                    .text_color(move || theme().foreground),
                            ),
                    ),
            )
            .child(
                ui::card()
                    .child(ui::section_title("Step Sequence Formatter (EA-009)"))
                    .child(
                        text(format!(
                            "Letters: 1={}, 26={}, 27={} · Roman: 4={}, 2026={}",
                            step_format(1, "uppercaseLetter"),
                            step_format(26, "uppercaseLetter"),
                            step_format(27, "uppercaseLetter"),
                            step_format(4, "uppercaseRoman"),
                            step_format(2026, "uppercaseRoman"),
                        ))
                        .test_id("tools-step-preview")
                        .text_size(px(13.0))
                        .text_color(move || theme().foreground),
                    ),
            ),
    )
}
