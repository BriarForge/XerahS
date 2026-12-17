//! XerahS Native Shell (NSH) application root.

mod nav;
mod pages;
mod shell;
mod store;
mod ui;

use nsh_base::theme;
use nsh_core::{
    element::{
        desktop::{
            MenuItem, register_global_shortcut, set_tray, tray, unregister_all_global_shortcuts,
            window as app_window,
        },
        on_key,
    },
    prelude::*,
};
use std::{cell::RefCell, collections::BTreeSet, rc::Rc};
use xerahs_core::state::AppCommand;

/// The app's UI set (`nsh.json` `"rust"`).
#[native_module("xerahs/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
}

/// XerahS root component.
#[component]
pub fn App() -> impl IntoElement {
    // Desktop system tray icon & quick-capture menu (INTERFACE-CATALOG-001).
    set_tray(
        tray()
            .tooltip("XerahS — Screen Capture & Annotation")
            .menu([
                MenuItem::new("Capture Region")
                    .on_select(|| store::dispatch(AppCommand::CaptureRegion)),
                MenuItem::new("Capture Full Screen")
                    .on_select(|| store::dispatch(AppCommand::CaptureScreen)),
                MenuItem::new("Capture Active Window")
                    .on_select(|| store::dispatch(AppCommand::CaptureWindow)),
                MenuItem::separator(),
                MenuItem::new("Image Editor").on_select(|| nav::go(nav::Route::Editor)),
                MenuItem::new("History").on_select(|| nav::go(nav::Route::History)),
                MenuItem::new("Workflows & Hotkeys").on_select(|| nav::go(nav::Route::Workflows)),
                MenuItem::new("Settings").on_select(|| nav::go(nav::Route::Settings)),
            ]),
    );

    // In-window keyboard shortcuts (`desktop-native-ui` command map).
    on_key("mod+1", |_| nav::go(nav::Route::Capture));
    on_key("mod+2", |_| nav::go(nav::Route::Editor));
    on_key("mod+3", |_| nav::go(nav::Route::History));
    on_key("mod+4", |_| nav::go(nav::Route::Workflows));
    on_key("mod+5", |_| nav::go(nav::Route::Destinations));
    on_key("mod+6", |_| nav::go(nav::Route::Tools));
    on_key("mod+,", |_| nav::go(nav::Route::Settings));
    on_key("mod+z", |_| store::dispatch(AppCommand::EditorUndo));
    on_key("mod+shift+z", |_| store::dispatch(AppCommand::EditorRedo));
    on_key("mod+s", |_| store::dispatch(AppCommand::EditorSave));

    // Synchronize enabled workflow hotkeys with OS-wide global shortcuts
    // (Wayland xdg-desktop-portal + Hyprland IPC, macOS Carbon/AppKit, Windows RegisterHotKey).
    // While the user is recording a new hotkey, pause global registrations so pressing an
    // existing chord does not fire a capture mid-recording.
    let last_bindings: Rc<RefCell<Option<(bool, Vec<(String, String, bool)>)>>> =
        Rc::new(RefCell::new(None));
    effect(move || {
        let recording = store::is_recording_hotkeys();
        let workflows = store::workflows();
        let signature: (bool, Vec<(String, String, bool)>) = (
            recording,
            workflows
                .iter()
                .map(|wf| (wf.id.clone(), wf.hotkey.trim().to_owned(), wf.enabled))
                .collect(),
        );
        if last_bindings.borrow().as_ref() == Some(&signature) {
            return;
        }
        *last_bindings.borrow_mut() = Some(signature);

        unregister_all_global_shortcuts();
        if recording {
            return;
        }

        let mut seen_shortcuts = BTreeSet::new();
        for wf in workflows {
            let id = wf.id.clone();
            if !wf.enabled || wf.hotkey.trim().is_empty() {
                store::set_hotkey_registration(&id, store::HotkeyRegistrationState::Disabled);
                continue;
            }
            let canonical = match store::validate_hotkey(&wf.hotkey) {
                Ok(label) => label,
                Err(err) => {
                    store::set_hotkey_registration(
                        &id,
                        store::HotkeyRegistrationState::Invalid(err),
                    );
                    continue;
                }
            };
            if !seen_shortcuts.insert(canonical.to_ascii_lowercase()) {
                store::set_hotkey_registration(
                    &id,
                    store::HotkeyRegistrationState::Conflict("Duplicate shortcut".to_owned()),
                );
                continue;
            }

            store::set_hotkey_registration(&id, store::HotkeyRegistrationState::Pending);
            let run_id = id.clone();
            let answer = register_global_shortcut(wf.hotkey.trim(), move || {
                store::run_workflow(&run_id);
            });
            let status_id = id.clone();
            spawn(async move {
                let taken = answer.await;
                store::set_hotkey_registration(
                    &status_id,
                    if taken {
                        store::HotkeyRegistrationState::Registered
                    } else {
                        store::HotkeyRegistrationState::Conflict(
                            "Unavailable or held by another app".to_owned(),
                        )
                    },
                );
            });
        }
    });

    let content = || {
        view()
            .flex_1()
            .bg(move || theme().background)
            .child(shell::shell())
    };
    app_window().id("main").content(content)
}
