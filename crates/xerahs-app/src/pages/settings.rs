//! Settings page: tabbed grouped forms (`desktop-native-ui` §3) with live `PatternValidation`.

use nsh_base::theme;
use nsh_core::prelude::*;
use xerahs_core::state::{CaptureSettingKey, PatternValidation, SettingsTab};

use crate::{nav::Route, store, ui};

pub fn settings_page() -> impl IntoElement {
    scroll().flex_1().child(
        view()
            .p_5()
            .gap_4()
            .child(ui::page_header(
                Route::Settings.label(),
                Route::Settings.subtitle(),
            ))
            .child(
                view()
                    .flex_row()
                    .gap_2()
                    .children(SettingsTab::ALL.iter().copied().map(|tab| {
                        ui::tab_btn_a11y(
                            tab.id(),
                            tab.label(),
                            format!("Settings: {}", tab.label()),
                            move || store::settings_tab() == tab,
                            move || store::set_settings_tab(tab),
                        )
                    })),
            )
            .child(when(
                || store::settings_tab() == SettingsTab::General,
                || {
                    view()
                        .gap_4()
                        .child(
                            ui::card()
                                .child(ui::section_title("Filename Generation (FILENAME-GENERATION-001)"))
                                .child(ui::text_field(
                                    "settings-filename-pattern",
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
                                                .text_size(px(12.0))
                                                .text_color(move || theme().muted_foreground),
                                        )
                                        .child(
                                            text(store::filename_preview)
                                                .test_id("settings-pattern-preview")
                                                .text_size(px(12.0))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(move || match store::pattern_validation() {
                                                    PatternValidation::Valid { .. } => theme().foreground,
                                                    PatternValidation::Invalid { .. } => theme().destructive,
                                                }),
                                        ),
                                )
                                .child(ui::divider())
                                .child(ui::section_title("Save Folder & Appearance (SETTINGS-CATALOG-001)"))
                                .child(ui::text_field(
                                    "settings-save-folder",
                                    "~/Pictures/XerahS",
                                    || store::settings().save_folder,
                                    |v| store::set_save_folder(v.to_owned()),
                                ))
                                .child(
                                    view()
                                        .flex_row()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            text("Theme:")
                                                .text_size(px(12.0))
                                                .text_color(move || theme().muted_foreground),
                                        )
                                        .child(ui::secondary_btn_id(
                                            "theme-system",
                                            "System",
                                            None,
                                            || set_color_scheme(Appearance::System),
                                        ))
                                        .child(ui::secondary_btn_id(
                                            "theme-light",
                                            "Light",
                                            None,
                                            || set_color_scheme(Appearance::Light),
                                        ))
                                        .child(ui::secondary_btn_id(
                                            "theme-dark",
                                            "Dark",
                                            None,
                                            || set_color_scheme(Appearance::Dark),
                                        )),
                                ),
                        )
                        .child(
                            ui::card()
                                .child(ui::section_title("Migration & Rollback (COMPATIBILITY-CATALOG-001)"))
                                .child(
                                    text("Explicitly import legacy Avalonia XerahS settings with an automatic backup snapshot for rollback.")
                                        .text_size(px(12.0))
                                        .text_color(move || theme().muted_foreground),
                                )
                                .child(
                                    view()
                                        .flex_row()
                                        .items_center()
                                        .gap_2()
                                        .child(ui::primary_btn_id(
                                            "settings-migrate-legacy",
                                            "Migrate Legacy Settings",
                                            None,
                                            store::migrate_legacy_avalonia_settings,
                                        ))
                                        .child(ui::secondary_btn_id(
                                            "settings-rollback-legacy",
                                            "Rollback Migration",
                                            None,
                                            store::rollback_migrated_settings,
                                        )),
                                ),
                        )
                },
            ))
            .child(when(
                || store::settings_tab() == SettingsTab::Capture,
                || {
                    ui::card()
                        .child(ui::section_title("Region Capture (REGION-CAPTURE-001)"))
                        .child(ui::toggle_row(
                            "settings-quick-confirm",
                            "Quick confirm on release",
                            "Immediately confirm positive selections on pointer release (RC-007)",
                            || store::settings().quick_confirm_region,
                            |v| store::set_capture_setting(CaptureSettingKey::QuickConfirm, v),
                        ))
                        .child(ui::divider())
                        .child(ui::toggle_row(
                            "settings-window-snapping",
                            "Window & control snapping",
                            "Snap clicks to detected window bounds (RC-011, RC-026)",
                            || store::settings().window_snapping,
                            |v| store::set_capture_setting(CaptureSettingKey::WindowSnapping, v),
                        ))
                },
            ))
            .child(when(
                || store::settings_tab() == SettingsTab::Editor,
                || {
                    ui::card()
                        .child(ui::section_title("Editor Defaults (EDITOR-SETTINGS-001)"))
                        .child(
                            text("Stroke width: 4px · Border: #FFFF0000 · Sidecar: <raster>.xann (ES-030)")
                                .text_size(px(13.0))
                                .text_color(move || theme().muted_foreground),
                        )
                },
            )),
    )
}
