//! App shell: calm desktop sidebar + active page surface + status bar.

use nsh_base::theme;
use nsh_core::prelude::*;
use xerahs_core::state::AppCommand;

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
        .w(px(216.0))
        .p_3()
        .gap_2()
        .bg(move || theme().sidebar)
        .border_r_1()
        .border_color(move || theme().sidebar_border)
        .child(
            view()
                .px_2()
                .py_1()
                .gap_1()
                .child(
                    text("XerahS")
                        .text_size(px(15.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().sidebar_foreground),
                )
                .child(
                    text("Native Shell · Contract 0.4.6")
                        .text_size(px(11.0))
                        .text_color(move || theme().muted_foreground),
                ),
        )
        .child(
            nsh_base::button()
                .test_id("sidebar-quick-capture")
                .accessibility_label("Quick Capture")
                .h(px(28.0))
                .px_3()
                .items_center()
                .justify_center()
                .rounded(px(6.0))
                .bg(move || theme().primary)
                .hover(|s| s.bg(move || theme().primary.opacity(0.9)))
                .active(|s| s.bg(move || theme().primary.opacity(0.8)))
                .on_press(|| store::dispatch(AppCommand::CaptureRegion))
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            text("Quick Capture")
                                .text_size(px(13.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(move || theme().primary_foreground),
                        )
                        .child(
                            text(store::region_capture_hotkey)
                                .test_id("sidebar-quick-capture-hotkey")
                                .text_size(px(11.0))
                                .text_color(move || theme().primary_foreground.opacity(0.75)),
                        ),
                ),
        )
        .child(ui::divider())
        .child(
            view()
                .flex_1()
                .gap_1()
                .children(Route::ALL.iter().copied().map(|route| {
                    ui::nav_item(
                        route.id(),
                        route.label(),
                        route.shortcut(),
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
        .child(when(move || nav::current() == Route::About, pages::about_page))
}

fn status_bar() -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .h(px(28.0))
        .px_4()
        .bg(move || theme().card)
        .border_t_1()
        .border_color(move || theme().border)
        .child(
            text(store::last_status)
                .test_id("status-text")
                .text_size(px(12.0))
                .text_color(move || theme().muted_foreground),
        )
        .child(
            text("com.xerahs.app")
                .text_size(px(11.0))
                .text_color(move || theme().muted_foreground),
        )
}
