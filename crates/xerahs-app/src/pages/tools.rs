//! Image & developer utilities page (`EDITOR-UTILITIES-001`).

use nsh_base::theme;
use nsh_core::prelude::*;
use xerahs_core::editor::step_format;

use crate::{nav::Route, store, ui};

pub fn tools_page() -> impl IntoElement {
    scroll().flex_1().child(
        view()
            .p_6()
            .gap_5()
            .child(ui::page_header(
                Route::Tools.label(),
                Route::Tools.subtitle(),
            ))
            .child(
                ui::card()
                    .child(ui::section_title("SHA-256 Hash Calculator"))
                    .child(ui::text_field(
                        "Enter text to hash...",
                        store::tool_hash_input,
                        |v| store::set_tool_hash_input(v.to_owned()),
                    ))
                    .child(
                        text(move || format!("SHA-256: {}", store::tool_sha256_hex()))
                            .text_xs()
                            .text_color(move || theme().muted_foreground),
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
                        .text_sm()
                        .text_color(move || theme().foreground),
                    ),
            ),
    )
}
