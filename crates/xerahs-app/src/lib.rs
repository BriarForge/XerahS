//! XerahS Native Shell (NSH) application root.

mod nav;
mod pages;
mod shell;
mod store;
mod ui;

use nsh_base::theme;
use nsh_core::{element::desktop::window as app_window, prelude::*};

/// The app's UI set (`nsh.json` `"rust"`).
#[native_module("xerahs/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
}

/// XerahS root component.
#[component]
pub fn App() -> impl IntoElement {
    let content = || {
        view()
            .flex_1()
            .bg(move || theme().background)
            .child(shell::shell())
    };
    app_window().id("main").content(content)
}
