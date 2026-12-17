//! Feature pages for XerahS (each page depends only on `store` and `ui`).

mod about;
mod capture;
mod destinations;
mod editor;
mod history;
mod region_overlay;
mod settings;
mod tools;
mod workflows;

pub use about::about_page;
pub(crate) use about::logo_src;
pub use capture::capture_page;
pub use destinations::destinations_page;
pub use editor::editor_page;
pub use history::history_page;
pub use region_overlay::{close_region_overlay_windows, open_region_overlay_windows};
pub use settings::settings_page;
pub use tools::tools_page;
pub use workflows::workflows_page;
