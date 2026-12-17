//! Capture hub: typed commands and post-capture pipeline toggles.

use nsh_base::theme;
use nsh_core::prelude::*;
use xerahs_core::state::{AppCommand, CaptureSettingKey};

use crate::{nav::Route, store, ui};

pub fn capture_page() -> impl IntoElement {
    scroll().flex_1().child(
        view()
            .p_5()
            .gap_4()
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
                            .gap_2()
                            .child(ui::command_primary_btn(AppCommand::CaptureRegion, || {
                                store::dispatch(AppCommand::CaptureRegion);
                            }))
                            .child(ui::command_secondary_btn(AppCommand::CaptureScreen, || {
                                store::dispatch(AppCommand::CaptureScreen);
                            }))
                            .child(ui::command_secondary_btn(AppCommand::CaptureWindow, || {
                                store::dispatch(AppCommand::CaptureWindow);
                            }))
                            .child(ui::secondary_btn_reactive(
                                "cmd-record-screen",
                                "Toggle Screen Recording",
                                || {
                                    if store::is_recording_screen() {
                                        "Stop Recording".into()
                                    } else {
                                        "Record (MP4)".into()
                                    }
                                },
                                store::toggle_screen_recording,
                            ))
                            .child(ui::command_secondary_btn(AppCommand::OpenEditor, || {
                                store::dispatch(AppCommand::OpenEditor);
                            })),
                    )
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                text("Next filename:")
                                    .text_size(px(12.0))
                                    .text_color(move || theme().muted_foreground),
                            )
                            .child(ui::badge(store::filename_preview)),
                    ),
            )
            .child(
                ui::card()
                    .child(ui::section_title("After-Capture Pipeline"))
                    .child(ui::toggle_row(
                        "toggle-save-image",
                        "Save image to file",
                        "Write captured media using the configured portable filename pattern",
                        || store::settings().save_image_after_capture,
                        |v| store::set_capture_setting(CaptureSettingKey::SaveImage, v),
                    ))
                    .child(ui::divider())
                    .child(ui::toggle_row(
                        "toggle-copy-image",
                        "Copy image to clipboard",
                        "Place captured image on the system clipboard",
                        || store::settings().copy_image_after_capture,
                        |v| store::set_capture_setting(CaptureSettingKey::CopyImage, v),
                    ))
                    .child(ui::divider())
                    .child(ui::toggle_row(
                        "toggle-open-editor",
                        "Open in Image Editor",
                        "Annotate and apply effects before saving or uploading",
                        || store::settings().open_editor_after_capture,
                        |v| store::set_capture_setting(CaptureSettingKey::OpenEditor, v),
                    ))
                    .child(ui::divider())
                    .child(ui::toggle_row(
                        "toggle-upload",
                        "Upload image to host",
                        "Upload saved or managed temporary file to the default destination",
                        || store::settings().upload_after_capture,
                        |v| store::set_capture_setting(CaptureSettingKey::Upload, v),
                    ))
                    .child(ui::divider())
                    .child(ui::toggle_row(
                        "toggle-copy-url",
                        "Copy URL to clipboard",
                        "Copy remote URL after a successful upload (PCA-024)",
                        || store::settings().copy_url_after_upload,
                        |v| store::set_capture_setting(CaptureSettingKey::CopyUrl, v),
                    )),
            ),
    )
}
