//! Capture hub: triggers region/screen/window capture and configures post-capture pipeline.

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::{nav::{self, Route}, store, ui};

pub fn capture_page() -> impl IntoElement {
    scroll().flex_1().child(
        view()
            .p_6()
            .gap_5()
            .child(ui::page_header(
                Route::Capture.label(),
                Route::Capture.subtitle(),
            ))
            .child(
                ui::card()
                    .child(ui::section_title("Capture Actions"))
                    .child(
                        view()
                            .flex_row()
                            .gap_3()
                            .child(ui::primary_btn("Capture Region", || {
                                store::trigger_capture("Region");
                            }))
                            .child(ui::secondary_btn("Full Screen", || {
                                store::trigger_capture("Full Screen");
                            }))
                            .child(ui::secondary_btn("Active Window", || {
                                store::trigger_capture("Active Window");
                            }))
                            .child(ui::secondary_btn("Open Editor", || {
                                nav::go(Route::Editor);
                            })),
                    )
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                text("Next filename:")
                                    .text_xs()
                                    .text_color(move || theme().muted_foreground),
                            )
                            .child(ui::badge(store::filename_preview)),
                    ),
            )
            .child(
                ui::card()
                    .child(ui::section_title("After-Capture Pipeline"))
                    .child(ui::toggle_row(
                        "Save image to file",
                        "Write captured media using the configured portable filename pattern",
                        || store::settings().save_image_after_capture,
                        |v| store::toggle_after_capture("save_image", v),
                    ))
                    .child(ui::divider())
                    .child(ui::toggle_row(
                        "Copy image to clipboard",
                        "Place captured image on the system clipboard",
                        || store::settings().copy_image_after_capture,
                        |v| store::toggle_after_capture("copy_image", v),
                    ))
                    .child(ui::divider())
                    .child(ui::toggle_row(
                        "Open in Image Editor",
                        "Annotate and apply effects before saving or uploading",
                        || store::settings().open_editor_after_capture,
                        |v| store::toggle_after_capture("open_editor", v),
                    ))
                    .child(ui::divider())
                    .child(ui::toggle_row(
                        "Upload image to host",
                        "Upload saved or managed temporary file to the default destination",
                        || store::settings().upload_after_capture,
                        |v| store::toggle_after_capture("upload", v),
                    ))
                    .child(ui::divider())
                    .child(ui::toggle_row(
                        "Copy URL to clipboard",
                        "Copy remote URL after a successful upload (PCA-024)",
                        || store::settings().copy_url_after_upload,
                        |v| store::toggle_after_capture("copy_url", v),
                    )),
            ),
    )
}
