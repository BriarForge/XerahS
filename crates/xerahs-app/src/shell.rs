//! App shell: desktop sidebar navigation + active page surface + status bar.

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::{
    nav::{self, Route},
    pages, store, ui,
};

/// Main XerahS application shell.
pub fn shell() -> impl IntoElement {
    view()
        .flex_1()
        .flex_row()
        .bg(move || theme().background)
        .child(sidebar())
        .child(
            view()
                .flex_1()
                .bg(move || theme().background)
                .child(active_page())
                .child(status_bar()),
        )
}

fn sidebar() -> impl IntoElement {
    view()
        .w(px(228.0))
        .p_3()
        .gap_2()
        .bg(move || theme().sidebar)
        .border_r_1()
        .border_color(move || theme().sidebar_border)
        .child(
            view()
                .px_2()
                .py_2()
                .gap_1()
                .child(
                    text("XerahS")
                        .text_lg()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().sidebar_foreground),
                )
                .child(
                    text("Native Shell · Contract 0.4.6")
                        .text_xs()
                        .text_color(move || theme().muted_foreground),
                ),
        )
        .child(ui::primary_btn("Quick Capture", || {
            store::trigger_capture("Region");
        }))
        .child(ui::divider())
        .child(
            view()
                .flex_1()
                .gap_1()
                .children(Route::ALL.iter().copied().map(|route| {
                    ui::nav_item(
                        route.label(),
                        move || nav::current() == route,
                        move || nav::go(route),
                    )
                })),
        )
}

fn active_page() -> impl IntoElement {
    view()
        .flex_1()
        .child(when(move || nav::current() == Route::Capture, pages::capture_page))
        .child(when(move || nav::current() == Route::Editor, pages::editor_page))
        .child(when(move || nav::current() == Route::History, pages::history_page))
        .child(when(move || nav::current() == Route::Workflows, pages::workflows_page))
        .child(when(
            move || nav::current() == Route::Destinations,
            pages::destinations_page,
        ))
        .child(when(move || nav::current() == Route::Tools, pages::tools_page))
        .child(when(move || nav::current() == Route::Settings, pages::settings_page))
}

fn status_bar() -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .px_4()
        .py_2()
        .bg(move || theme().card)
        .border_t_1()
        .border_color(move || theme().border)
        .child(
            text(store::last_status)
                .text_xs()
                .text_color(move || theme().muted_foreground),
        )
        .child(
            text("com.xerahs.app")
                .text_xs()
                .text_color(move || theme().muted_foreground),
        )
}
