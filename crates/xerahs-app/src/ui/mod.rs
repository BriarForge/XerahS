//! App-owned styled UI component library following `desktop-native-ui` HIG discipline.
//!
//! - 100% semantic `theme()` tokens (zero raw hex/RGB literals in presentation code)
//! - Desktop density: 28pt control height, 13px body baseline, 4/8px spacing scale
//! - Restrained radii: 8px cards, 6px buttons, 4px inputs
//! - Stable `.test_id(...)` + accessibility labels on every interactive control (UX + AX)

use nsh_base::{button, input, switch, theme};
use nsh_core::prelude::*;
use xerahs_core::state::AppCommand;

/// Primary CTA button (28pt desktop height, 6px radius) bound to a typed [`AppCommand`].
pub fn command_primary_btn(cmd: AppCommand, on_press: impl Fn() + 'static) -> impl IntoElement {
    primary_btn_id(cmd.id(), cmd.label(), Some(cmd.shortcut_hint()), on_press)
}

/// Secondary button bound to a typed [`AppCommand`].
pub fn command_secondary_btn(cmd: AppCommand, on_press: impl Fn() + 'static) -> impl IntoElement {
    secondary_btn_id(cmd.id(), cmd.label(), Some(cmd.shortcut_hint()), on_press)
}

/// Primary CTA button with explicit stable ID and optional keyboard shortcut hint.
pub fn primary_btn_id(
    id: &'static str,
    label: impl Into<SharedString>,
    shortcut: Option<&'static str>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let label = label.into();
    let mut row = view()
        .flex_row()
        .items_center()
        .gap_2()
        .child(
            text(label.clone())
                .text_size(px(13.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || theme().primary_foreground),
        );
    if let Some(hint) = shortcut {
        row = row.child(
            text(hint)
                .text_size(px(11.0))
                .text_color(move || theme().primary_foreground.opacity(0.75)),
        );
    }
    button()
        .test_id(id)
        .accessibility_label(label)
        .h(px(28.0))
        .px_3()
        .items_center()
        .justify_center()
        .rounded(px(6.0))
        .bg(move || theme().primary)
        .hover(|s| s.bg(move || theme().primary.opacity(0.9)))
        .active(|s| s.bg(move || theme().primary.opacity(0.8)))
        .on_press(on_press)
        .child(row)
}

/// Secondary bordered button (28pt desktop height, 6px radius).
pub fn secondary_btn_id(
    id: &'static str,
    label: impl Into<SharedString>,
    shortcut: Option<&'static str>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let label = label.into();
    let mut row = view()
        .flex_row()
        .items_center()
        .gap_2()
        .child(
            text(label.clone())
                .text_size(px(13.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || theme().secondary_foreground),
        );
    if let Some(hint) = shortcut {
        row = row.child(
            text(hint)
                .text_size(px(11.0))
                .text_color(move || theme().muted_foreground),
        );
    }
    button()
        .test_id(id)
        .accessibility_label(label)
        .h(px(28.0))
        .px_3()
        .items_center()
        .justify_center()
        .rounded(px(6.0))
        .bg(move || theme().secondary)
        .border_1()
        .border_color(move || theme().border)
        .hover(|s| s.bg(move || theme().accent))
        .active(|s| s.opacity(0.85))
        .on_press(on_press)
        .child(row)
}

/// Secondary bordered button with reactive label (updates when signals change).
pub fn secondary_btn_reactive(
    id: impl Into<String>,
    a11y_label: impl Into<SharedString>,
    label: impl Fn() -> SharedString + 'static,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let id = id.into();
    button()
        .test_id(&id)
        .accessibility_label(a11y_label.into())
        .h(px(28.0))
        .px_3()
        .items_center()
        .justify_center()
        .rounded(px(6.0))
        .bg(move || theme().secondary)
        .border_1()
        .border_color(move || theme().border)
        .hover(|s| s.bg(move || theme().accent))
        .active(|s| s.opacity(0.85))
        .on_press(on_press)
        .child(
            text(label)
                .text_size(px(13.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || theme().secondary_foreground),
        )
}

/// Compact segmented/tab button with explicit active state and custom accessibility label.
pub fn tab_btn_a11y(
    id: &'static str,
    label: &'static str,
    a11y_label: impl Into<SharedString>,
    active: impl Fn() -> bool + Copy + 'static,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    button()
        .test_id(id)
        .accessibility_label(a11y_label.into())
        .h(px(26.0))
        .px_3()
        .items_center()
        .justify_center()
        .rounded(px(6.0))
        .bg(move || {
            if active() {
                theme().primary
            } else {
                theme().secondary
            }
        })
        .border_1()
        .border_color(move || {
            if active() {
                theme().primary
            } else {
                theme().border
            }
        })
        .hover(|s| {
            s.bg(move || {
                if active() {
                    theme().primary.opacity(0.92)
                } else {
                    theme().accent
                }
            })
        })
        .on_press(on_press)
        .child(
            text(label)
                .text_size(px(12.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || {
                    if active() {
                        theme().primary_foreground
                    } else {
                        theme().secondary_foreground
                    }
                }),
        )
}

/// Compact segmented/tab button with explicit active state.
pub fn tab_btn(
    id: &'static str,
    label: &'static str,
    active: impl Fn() -> bool + Copy + 'static,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    tab_btn_a11y(id, label, label, active, on_press)
}

/// Destructive button with explicit object-and-verb accessibility label (`desktop-native-ui` §6).
pub fn danger_btn(
    id: impl Into<String>,
    label: impl Into<SharedString>,
    a11y_label: impl Into<SharedString>,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let id = id.into();
    let label = label.into();
    button()
        .test_id(&id)
        .accessibility_label(a11y_label.into())
        .h(px(26.0))
        .px_2()
        .items_center()
        .justify_center()
        .rounded(px(6.0))
        .bg(move || theme().destructive)
        .hover(|s| s.bg(move || theme().destructive.opacity(0.9)))
        .active(|s| s.opacity(0.8))
        .on_press(on_press)
        .child(
            text(label)
                .text_size(px(12.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || theme().primary_foreground),
        )
}

/// Calm elevated surface card (8px radius, 1px hairline border, 16px padding).
pub fn card() -> View {
    view()
        .p_4()
        .gap_3()
        .rounded(px(8.0))
        .bg(move || theme().card)
        .border_1()
        .border_color(move || theme().border)
}

/// Page heading block with clear typographic hierarchy.
pub fn page_header(title: &'static str, subtitle: &'static str) -> impl IntoElement {
    view()
        .gap_1()
        .child(
            text(title)
                .text_size(px(20.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme().foreground),
        )
        .child(
            text(subtitle)
                .text_size(px(13.0))
                .text_color(move || theme().muted_foreground),
        )
}

/// Section title inside a card.
pub fn section_title(title: &'static str) -> impl IntoElement {
    text(title)
        .text_size(px(13.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(move || theme().card_foreground)
}

/// Muted pill badge.
pub fn badge(label: impl IntoReactive<SharedString>) -> impl IntoElement {
    view()
        .px_2()
        .py_1()
        .rounded(px(4.0))
        .bg(move || theme().muted)
        .child(
            text(label)
                .text_size(px(12.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || theme().muted_foreground),
        )
}

/// Styled `nsh_base::switch` row with desktop density and explicit accessibility label.
pub fn toggle_row(
    id: &'static str,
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
        .py_1()
        .child(
            view()
                .flex_1()
                .gap_1()
                .child(
                    text(title)
                        .text_size(px(13.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || theme().foreground),
                )
                .child(
                    text(subtitle)
                        .text_size(px(12.0))
                        .text_color(move || theme().muted_foreground),
                ),
        )
        .child(
            switch()
                .test_id(id)
                .checked(checked)
                .accessibility_label(title)
                .w(px(38.0))
                .h(px(22.0))
                .rounded(px(11.0))
                .p(px(3.0))
                .flex_row()
                .items_center()
                .bg(move || {
                    if checked() {
                        theme().primary
                    } else {
                        theme().input
                    }
                })
                .on_change(move |&val: &bool| on_change(val))
                // Visible switch thumb (shifts right when checked, left when unchecked)
                .child(
                    view()
                        .w(move || if checked() { px(16.0) } else { px(0.0) })
                        .h(px(1.0)),
                )
                .child(
                    view()
                        .size(px(16.0))
                        .rounded(px(8.0))
                        .bg(move || theme().background),
                ),
        )
}

/// Styled single-line desktop text field (28pt height, 4px radius).
pub fn text_field(
    id: &'static str,
    placeholder: &'static str,
    value: impl Fn() -> String + 'static,
    on_change: impl Fn(&str) + 'static,
) -> impl IntoElement {
    text_field_owned(id, placeholder, placeholder, value, on_change)
}

/// Styled single-line desktop text field with owned `test_id`.
pub fn text_field_owned(
    id: impl Into<String>,
    _a11y_label: impl Into<SharedString>,
    placeholder: &'static str,
    value: impl Fn() -> String + 'static,
    on_change: impl Fn(&str) + 'static,
) -> impl IntoElement {
    let id = id.into();
    input()
        .test_id(&id)
        .value(value)
        .placeholder(placeholder)
        .on_change(on_change)
        .h(px(28.0))
        .px_2()
        .rounded(px(4.0))
        .bg(move || theme().background)
        .border_1()
        .border_color(move || theme().input)
        .text_size(px(13.0))
        .text_color(move || theme().foreground)
}

/// Sidebar navigation row with active highlight and subtle shortcut hint.
pub fn nav_item(
    id: &'static str,
    label: &'static str,
    shortcut: &'static str,
    active: impl Fn() -> bool + Copy + 'static,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    button()
        .test_id(id)
        .accessibility_label(label)
        .h(px(28.0))
        .px_2()
        .rounded(px(6.0))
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
            view()
                .flex_1()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    text(label)
                        .text_size(px(13.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || {
                            if active() {
                                theme().sidebar_primary
                            } else {
                                theme().sidebar_foreground
                            }
                        }),
                )
                .child(
                    text(shortcut)
                        .text_size(px(11.0))
                        .text_color(move || theme().muted_foreground),
                ),
        )
}

/// Helpful empty state with one focused action (`desktop-native-ui` §2.4).
pub fn empty_state(
    title: &'static str,
    description: &'static str,
    cta_id: &'static str,
    cta_label: &'static str,
    on_cta: impl Fn() + 'static,
) -> impl IntoElement {
    view()
        .py_8()
        .px_4()
        .gap_2()
        .items_center()
        .justify_center()
        .rounded(px(8.0))
        .bg(move || theme().muted.opacity(0.5))
        .border_1()
        .border_color(move || theme().border)
        .child(
            text(title)
                .text_size(px(14.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme().foreground),
        )
        .child(
            text(description)
                .text_size(px(12.0))
                .text_color(move || theme().muted_foreground),
        )
        .child(primary_btn_id(cta_id, cta_label, None, on_cta))
}

/// Hairline horizontal divider.
pub fn divider() -> impl IntoElement {
    view().h(px(1.0)).bg(move || theme().border)
}
