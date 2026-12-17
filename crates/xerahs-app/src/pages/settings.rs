//! Settings page: live filename pattern editor (`FILENAME-GENERATION-001`) and capture options.

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::{nav::Route, store, ui};

pub fn settings_page() -> impl IntoElement {
    scroll().flex_1().child(
        view()
            .p_6()
            .gap_5()
            .child(ui::page_header(
                Route::Settings.label(),
                Route::Settings.subtitle(),
            ))
            .child(
                ui::card()
                    .child(ui::section_title("Filename Generation (FILENAME-GENERATION-001)"))
                    .child(ui::text_field(
                        "Pattern e.g. %y%mo%dT%h%mi_%ra{10}",
                        || store::settings().filename_pattern,
                        |v| store::set_filename_pattern(v.to_owned()),
                    ))
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                text("Live Preview:")
                                    .text_xs()
                                    .text_color(move || theme().muted_foreground),
                            )
                            .child(ui::badge(store::filename_preview)),
                    ),
            )
            .child(
                ui::card()
                    .child(ui::section_title("Region Capture (REGION-CAPTURE-001)"))
                    .child(ui::toggle_row(
                        "Quick confirm on release",
                        "Immediately confirm positive selections on pointer release (RC-007)",
                        || store::settings().quick_confirm_region,
                        |v| store::toggle_after_capture("quick_confirm", v),
                    ))
                    .child(ui::divider())
                    .child(ui::toggle_row(
                        "Window & control snapping",
                        "Snap clicks to detected window bounds (RC-011, RC-026)",
                        || store::settings().window_snapping,
                        |v| store::toggle_after_capture("snapping", v),
                    )),
            ),
    )
}
