//! Upload destinations management page: built-in multi-instance providers & file routing rules.

use nsh_base::theme;
use nsh_core::prelude::*;
use xerahs_core::uploads::FileCategory;

use crate::{nav::Route, store, ui};

pub fn destinations_page() -> impl IntoElement {
    let mut category_rows = view().gap_2();
    for cat in FileCategory::ALL {
        category_rows = category_rows.child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .px_3()
                .py_2()
                .rounded(px(6.0))
                .bg(move || theme().background)
                .border_1()
                .border_color(move || theme().border)
                .child(
                    view()
                        .gap_1()
                        .child(
                            text(cat.label())
                                .text_size(px(13.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(move || theme().foreground),
                        )
                        .child(
                            text(cat.sample_extensions())
                                .text_size(px(11.0))
                                .text_color(move || theme().muted_foreground),
                        ),
                )
                .child(ui::secondary_btn_reactive(
                    format!("route-cat-{}", cat.slug()),
                    format!("Cycle destination for {}", cat.label()),
                    move || store::category_route_label(cat),
                    move || store::cycle_category_route(cat),
                )),
        );
    }

    scroll().flex_1().child(
        view()
            .p_5()
            .gap_4()
            .child(ui::page_header(
                Route::Destinations.label(),
                Route::Destinations.subtitle(),
            ))
            .child(
                ui::card()
                    .child(ui::section_title("Built-In Uploaders (Zero Plugin DLLs)"))
                    .child(
                        text("Create multiple independent instances of any built-in provider — e.g. one Amazon S3 instance for Images and another for Text — or import your ShareX UploadersConfig.json (stored privately at 0600).")
                            .text_size(px(12.0))
                            .text_color(move || theme().muted_foreground),
                    )
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(ui::primary_btn_id(
                                "import-sharex-uploaders",
                                "Import S3 & img.fish",
                                None,
                                store::import_sharex_uploaders,
                            ))
                            .child(ui::secondary_btn_id(
                                "add-s3-instance",
                                "+ New Amazon S3",
                                None,
                                store::add_s3_instance,
                            ))
                            .child(ui::secondary_btn_id(
                                "add-imgfish-instance",
                                "+ New img.fish",
                                None,
                                store::add_imgfish_instance,
                            )),
                    ),
            )
            .child(
                ui::card()
                    .child(ui::section_title("Configured Destinations"))
                    .child(view().gap_2().child(each(
                        store::destinations,
                        |d| d.id.clone(),
                        |d, _| {
                            let item = d.get_untracked();
                            let id_def = item.id.clone();
                            let id_dup = item.id.clone();
                            let id_tog = item.id.clone();
                            let id_rem = item.id.clone();
                            let id_name_get = item.id.clone();
                            let id_name_set = item.id.clone();
                            let id_pref_get = item.id.clone();
                            let id_pref_set = item.id.clone();
                            let is_s3 = item.kind == "s3";

                            let mut row = view()
                                .gap_2()
                                .p_3()
                                .rounded(px(6.0))
                                .bg(move || theme().background)
                                .border_1()
                                .border_color(move || theme().border)
                                .child(
                                    view()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .child(view().flex_1().child(ui::text_field_owned(
                                            format!("dest-name-{}", item.id),
                                            "Instance name",
                                            "Instance name",
                                            move || store::destination_name(&id_name_get),
                                            move |v| {
                                                store::rename_destination(
                                                    &id_name_set,
                                                    v.to_owned(),
                                                )
                                            },
                                        )))
                                        .child(
                                            view()
                                                .flex_row()
                                                .items_center()
                                                .gap_1()
                                                .child(ui::secondary_btn_reactive(
                                                    format!("duplicate-dest-{}", item.id),
                                                    format!("Duplicate {}", item.name),
                                                    || "Duplicate".into(),
                                                    move || store::duplicate_destination(&id_dup),
                                                ))
                                                .child(ui::secondary_btn_reactive(
                                                    format!("toggle-dest-{}", item.id),
                                                    format!("Toggle {} enabled", item.name),
                                                    move || {
                                                        if d.get().enabled {
                                                            "Enabled".into()
                                                        } else {
                                                            "Disabled".into()
                                                        }
                                                    },
                                                    move || {
                                                        store::toggle_destination_enabled(&id_tog)
                                                    },
                                                ))
                                                .child(ui::secondary_btn_reactive(
                                                    format!("set-default-{}", item.id),
                                                    format!("Set {} as default", item.name),
                                                    move || {
                                                        if d.get().is_default {
                                                            "Default".into()
                                                        } else {
                                                            "Set Default".into()
                                                        }
                                                    },
                                                    move || {
                                                        store::set_default_destination(&id_def)
                                                    },
                                                ))
                                                .child(ui::secondary_btn_reactive(
                                                    format!("remove-dest-{}", item.id),
                                                    format!("Remove {}", item.name),
                                                    || "Remove".into(),
                                                    move || store::remove_destination(&id_rem),
                                                )),
                                        ),
                                )
                                .child(
                                    text(move || {
                                        let cur = d.get();
                                        format!("{} · {}", cur.kind, cur.endpoint)
                                    })
                                    .text_size(px(12.0))
                                    .text_color(move || theme().muted_foreground),
                                );

                            if is_s3 {
                                row = row.child(
                                    view()
                                        .flex_row()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            text("S3 Prefix:")
                                                .text_size(px(12.0))
                                                .text_color(move || theme().muted_foreground),
                                        )
                                        .child(view().flex_1().child(ui::text_field_owned(
                                            format!("dest-prefix-{}", item.id),
                                            "S3 object prefix",
                                            "ShareX/images/%y-%mo",
                                            move || store::destination_s3_prefix(&id_pref_get),
                                            move |v| {
                                                store::set_destination_s3_prefix(
                                                    &id_pref_set,
                                                    v.to_owned(),
                                                )
                                            },
                                        ))),
                                );
                            }

                            row
                        },
                    ))),
            )
            .child(
                ui::card()
                    .child(ui::section_title("File Routing Rules"))
                    .child(
                        text("Precedence: Direct extension override (longest match, e.g. tar.gz before gz) → File category → Default destination. Fails closed if a routed instance is disabled.")
                            .text_size(px(12.0))
                            .text_color(move || theme().muted_foreground),
                    )
                    .child(category_rows)
                    .child(ui::section_title("Extension Overrides"))
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(view().w(px(180.0)).child(ui::text_field(
                                "route-ext-input",
                                "md, gif, tar.gz",
                                store::route_ext_draft,
                                |v| store::set_route_ext_draft(v.to_owned()),
                            )))
                            .child(ui::secondary_btn_reactive(
                                "route-ext-target",
                                "Cycle extension override destination",
                                store::route_ext_target_label,
                                store::cycle_route_ext_target,
                            ))
                            .child(ui::primary_btn_id(
                                "route-ext-add",
                                "Add Rule",
                                None,
                                store::add_extension_override_draft,
                            )),
                    )
                    .child(view().gap_2().child(each(
                        store::extension_overrides,
                        |r| r.extension.clone(),
                        |r, _| {
                            let item = r.get_untracked();
                            let ext_rem = item.extension.clone();
                            view()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .px_3()
                                .py_2()
                                .rounded(px(6.0))
                                .bg(move || theme().background)
                                .border_1()
                                .border_color(move || theme().border)
                                .child(
                                    text(move || {
                                        let cur = r.get();
                                        let target = store::destination_name(&cur.destination_id);
                                        format!(".{} → {target}", cur.extension)
                                    })
                                    .text_size(px(12.0))
                                    .text_color(move || theme().foreground),
                                )
                                .child(ui::secondary_btn_reactive(
                                    format!("route-ext-remove-{}", item.extension),
                                    format!("Remove .{} override", item.extension),
                                    || "Remove".into(),
                                    move || store::remove_extension_override(&ext_rem),
                                ))
                        },
                    )))
                    .child(ui::section_title("Live Route Tester"))
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(view().w(px(220.0)).child(ui::text_field(
                                "route-preview-input",
                                "notes.md or shot.png",
                                store::route_preview_input,
                                |v| store::set_route_preview_input(v.to_owned()),
                            )))
                            .child(
                                text(store::route_preview_summary)
                                    .test_id("route-preview-result")
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(move || theme().accent),
                            ),
                    ),
            )
            .child(
                ui::card()
                    .child(ui::section_title("Import ShareX Custom Uploader (.sxcu)"))
                    .child(
                        text("Paste a ShareX .sxcu JSON definition (HTTP/HTTPS endpoints only).")
                            .text_size(px(12.0))
                            .text_color(move || theme().muted_foreground),
                    )
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(view().flex_1().child(ui::text_field(
                                "sxcu-import-input",
                                r#"{"Name":"ImgFish","RequestURL":"https://img.fish/api/upload","URL":"$json:data.url$"}"#,
                                store::sxcu_draft,
                                |v| store::set_sxcu_draft(v.to_owned()),
                            )))
                            .child(ui::primary_btn_id(
                                "sxcu-import-btn",
                                "Import .sxcu",
                                None,
                                store::import_sxcu_draft,
                            )),
                    ),
            ),
    )
}
