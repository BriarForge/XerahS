//! Upload destinations management page.

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::{nav::Route, store, ui};

pub fn destinations_page() -> impl IntoElement {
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
                    .child(ui::section_title("Import ShareX / ShareX-Lite Uploaders (Amazon S3 & img.fish)"))
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                text("Reads AmazonS3Settings and ImgFishSettings from ~/Documents/ShareX/UploadersConfig.json (stored privately at 0600).")
                                    .text_size(px(12.0))
                                    .text_color(move || theme().muted_foreground),
                            )
                            .child(ui::primary_btn_id(
                                "import-sharex-uploaders",
                                "Import S3 & img.fish",
                                None,
                                store::import_sharex_uploaders,
                            )),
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
            )
            .child(
                ui::card()
                    .child(ui::section_title("Configured Destinations"))
                    .child(view().gap_2().child(each(
                        store::destinations,
                        |d| d.id.clone(),
                        |d, _| {
                            let item = d.get_untracked();
                            let id = item.id.clone();
                            view()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .p_3()
                                .rounded(px(6.0))
                                .bg(move || theme().background)
                                .border_1()
                                .border_color(move || theme().border)
                                .child(
                                    view()
                                        .gap_1()
                                        .child(
                                            text(item.name.clone())
                                                .text_size(px(13.0))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(move || theme().foreground),
                                        )
                                        .child(
                                            text(move || {
                                                let cur = d.get();
                                                format!("{} · {}", cur.kind, cur.endpoint)
                                            })
                                            .text_size(px(12.0))
                                            .text_color(move || theme().muted_foreground),
                                        ),
                                )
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
                                    move || store::set_default_destination(&id),
                                ))
                        },
                    ))),
            ),
    )
}
