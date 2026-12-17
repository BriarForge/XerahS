//! App-owned styled UI component library wrapping `nsh_base`.
//! Consumes ONLY semantic `theme()` tokens — zero raw hex or palette colors.

use nsh_base::{button, input, switch, theme};
use nsh_core::prelude::*;

/// Primary CTA button.
pub fn primary_btn(
    label: impl Into<SharedString>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let label = label.into();
    button()
        .px_4()
        .py_2()
        .rounded(move || theme().radius)
        .bg(move || theme().primary)
        .hover(|s| s.bg(move || theme().primary.opacity(0.9)))
        .active(|s| s.bg(move || theme().primary.opacity(0.8)))
        .on_press(on_press)
        .child(
            text(label)
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || theme().primary_foreground),
        )
}

/// Secondary bordered button.
pub fn secondary_btn(
    label: impl Into<SharedString>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let label = label.into();
    button()
        .px_3()
        .py_2()
        .rounded(move || theme().radius)
        .bg(move || theme().secondary)
        .border_1()
        .border_color(move || theme().border)
        .hover(|s| s.bg(move || theme().accent))
        .active(|s| s.opacity(0.85))
        .on_press(on_press)
        .child(
            text(label)
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || theme().secondary_foreground),
        )
}

/// Destructive action button.
pub fn danger_btn(
    label: impl Into<SharedString>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let label = label.into();
    button()
        .px_3()
        .py_1()
        .rounded(move || theme().radius)
        .bg(move || theme().destructive)
        .hover(|s| s.bg(move || theme().destructive.opacity(0.9)))
        .active(|s| s.opacity(0.8))
        .on_press(on_press)
        .child(
            text(label)
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || theme().primary_foreground),
        )
}

/// Surface card container.
pub fn card() -> View {
    view()
        .p_4()
        .gap_3()
        .rounded(move || theme().radius)
        .bg(move || theme().card)
        .border_1()
        .border_color(move || theme().border)
}

/// Page heading block.
pub fn page_header(title: &'static str, subtitle: &'static str) -> impl IntoElement {
    view()
        .gap_1()
        .child(
            text(title)
                .text_2xl()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme().foreground),
        )
        .child(
            text(subtitle)
                .text_sm()
                .text_color(move || theme().muted_foreground),
        )
}

/// Section title inside a card.
pub fn section_title(title: &'static str) -> impl IntoElement {
    text(title)
        .text_base()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(move || theme().card_foreground)
}

/// Muted pill badge.
pub fn badge(label: impl IntoReactive<SharedString>) -> impl IntoElement {
    view()
        .px_2()
        .py_1()
        .rounded(move || theme().radius)
        .bg(move || theme().muted)
        .child(
            text(label)
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || theme().muted_foreground),
        )
}

/// Styled `nsh_base::switch` row with label and description.
pub fn toggle_row(
    title: &'static str,
    subtitle: &'static str,
    checked: impl Fn() -> bool + Copy + 'static,
    on_change: impl Fn(bool) + 'static,
) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_4()
        .py_2()
        .child(
            view()
                .flex_1()
                .gap_1()
                .child(
                    text(title)
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || theme().foreground),
                )
                .child(
                    text(subtitle)
                        .text_xs()
                        .text_color(move || theme().muted_foreground),
                ),
        )
        .child(
            switch()
                .checked(checked)
                .accessibility_label(title)
                .w(px(40.0))
                .h(px(22.0))
                .rounded(px(11.0))
                .p(px(2.0))
                .bg(move || {
                    if checked() {
                        theme().primary
                    } else {
                        theme().input
                    }
                })
                .on_change(move |&val: &bool| on_change(val)),
        )
}

/// Styled single-line text input wrapping `nsh_base::input`.
pub fn text_field(
    placeholder: &'static str,
    value: impl Fn() -> String + 'static,
    on_change: impl Fn(&str) + 'static,
) -> impl IntoElement {
    input()
        .value(value)
        .placeholder(placeholder)
        .on_change(on_change)
        .h(px(36.0))
        .px_3()
        .rounded(move || theme().radius)
        .bg(move || theme().background)
        .border_1()
        .border_color(move || theme().input)
        .text_sm()
        .text_color(move || theme().foreground)
}

/// Sidebar navigation row.
pub fn nav_item(
    label: &'static str,
    active: impl Fn() -> bool + Copy + 'static,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    button()
        .px_3()
        .py_2()
        .rounded(move || theme().radius)
        .bg(move || {
            if active() {
                theme().sidebar_accent
            } else {
                theme().sidebar
            }
        })
        .hover(|s| s.bg(move || theme().sidebar_accent))
        .on_press(on_press)
        .child(
            text(label)
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || {
                    if active() {
                        theme().sidebar_primary
                    } else {
                        theme().sidebar_foreground
                    }
                }),
        )
}

/// Subtle horizontal divider.
pub fn divider() -> impl IntoElement {
    view().h(px(1.0)).bg(move || theme().border)
}
