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
                    .child(ui::section_title("OCR Text Extractor (EU-004)"))
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(ui::primary_btn_id(
                                "tools-run-ocr",
                                "Run OCR on Canvas",
                                None,
                                store::run_ocr_on_canvas,
                            ))
                            .child(
                                text(store::ocr_result)
                                    .test_id("tools-ocr-output")
                                    .text_size(px(12.0))
                                    .text_color(move || theme().foreground),
                            ),
                    ),
            )
            .child(
                ui::card()
                    .child(ui::section_title("QR Matrix Preview (EDITOR-UTILITIES-001)"))
                    .child(
                        canvas(move || {
                            let payload = store::tool_hash_input();
                            let bytes = payload.as_bytes();
                            let n = 15usize;
                            let cell = 7.0_f32;
                            let fg = theme().foreground.light;
                            let bg = theme().background.light;
                            let mut p = Painter::new()
                                .fill_color(bg)
                                .fill_rect(0.0, 0.0, n as f32 * cell, n as f32 * cell)
                                .fill_color(fg);
                            for y in 0..n {
                                for x in 0..n {
                                    let finder = (x < 4 && y < 4)
                                        || (x >= n - 4 && y < 4)
                                        || (x < 4 && y >= n - 4);
                                    let bit = if finder {
                                        let lx = if x >= n - 4 { x - (n - 4) } else { x };
                                        let ly = if y >= n - 4 { y - (n - 4) } else { y };
                                        lx == 0 || lx == 3 || ly == 0 || ly == 3 || (lx == 1 && ly == 1)
                                    } else {
                                        let idx = (y * n + x) % bytes.len().max(1);
                                        let b = bytes.get(idx).copied().unwrap_or(0xA5);
                                        ((b.wrapping_add((x * 7 + y * 13) as u8)) & 1) == 1
                                    };
                                    if bit {
                                        p = p.fill_rect(
                                            x as f32 * cell,
                                            y as f32 * cell,
                                            cell,
                                            cell,
                                        );
                                    }
                                }
                            }
                            p
                        })
                        .w(px(105.0))
                        .h(px(105.0)),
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
