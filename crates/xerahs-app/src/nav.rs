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
    About,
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
        Route::About,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Route::Capture => "nav-capture",
            Route::Editor => "nav-editor",
            Route::History => "nav-history",
            Route::Workflows => "nav-workflows",
            Route::Destinations => "nav-destinations",
            Route::Tools => "nav-tools",
            Route::Settings => "nav-settings",
            Route::About => "nav-about",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Route::Capture => "Capture",
            Route::Editor => "Image Editor",
            Route::History => "History",
            Route::Workflows => "Workflows",
            Route::Destinations => "Destinations",
            Route::Tools => "Tools",
            Route::Settings => "Settings",
            Route::About => "About",
        }
    }

    pub fn shortcut(self) -> &'static str {
        #[cfg(target_os = "macos")]
        {
            match self {
                Route::Capture => "⌘1",
                Route::Editor => "⌘2",
                Route::History => "⌘3",
                Route::Workflows => "⌘4",
                Route::Destinations => "⌘5",
                Route::Tools => "⌘6",
                Route::Settings => "⌘,",
                Route::About => "⌘I",
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            match self {
                Route::Capture => "Ctrl+1",
                Route::Editor => "Ctrl+2",
                Route::History => "Ctrl+3",
                Route::Workflows => "Ctrl+4",
                Route::Destinations => "Ctrl+5",
                Route::Tools => "Ctrl+6",
                Route::Settings => "Ctrl+,",
                Route::About => "Ctrl+I",
            }
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Route::Capture => "Region, window, and screen capture with post-capture pipeline",
            Route::Editor => "Annotate, apply effects, and export with .xann sidecars",
            Route::History => "Recent captures, saved files, and uploaded URLs",
            Route::Workflows => "Global hotkeys and automated capture pipelines",
            Route::Destinations => "Local folders and configured upload destinations",
            Route::Tools => "SHA-256 hash calculator and step sequence utilities",
            Route::Settings => "Filename patterns, capture behavior, and editor preferences",
            Route::About => "Version, runtime, dependencies, links, and storage",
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
