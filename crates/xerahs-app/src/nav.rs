//! Application navigation routes (`global::<RouteState>()` — per-surface, test-isolated).

use nsh_core::prelude::*;

/// Top-level XerahS screens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    Capture,
    Editor,
    History,
    Workflows,
    Destinations,
    Tools,
    Settings,
}

impl Route {
    pub const ALL: &'static [Route] = &[
        Route::Capture,
        Route::Editor,
        Route::History,
        Route::Workflows,
        Route::Destinations,
        Route::Tools,
        Route::Settings,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Route::Capture => "Capture",
            Route::Editor => "Image Editor",
            Route::History => "History",
            Route::Workflows => "Workflows",
            Route::Destinations => "Destinations",
            Route::Tools => "Tools",
            Route::Settings => "Settings",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Route::Capture => "Region, window, and screen capture with post-capture pipeline",
            Route::Editor => "Annotate, crop, apply effects, and export with .xann sidecars",
            Route::History => "Recent captures, saved files, and uploaded URLs",
            Route::Workflows => "Global hotkeys and automated capture pipelines",
            Route::Destinations => "Local folders and configured upload destinations",
            Route::Tools => "Color picker, QR, hash, and image utilities",
            Route::Settings => "Filename patterns, editor preferences, and migration",
        }
    }
}

#[derive(Clone, Copy)]
struct RouteState {
    current: Route,
}

impl Default for RouteState {
    fn default() -> Self {
        Self {
            current: Route::Capture,
        }
    }
}

fn route_signal() -> Signal<RouteState> {
    global::<RouteState>()
}

/// The active route (tracked where read).
pub fn current() -> Route {
    route_signal().with(|s| s.current)
}

/// Switches to `route`.
pub fn go(route: Route) {
    route_signal().update(|s| s.current = route);
}
