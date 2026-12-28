//! macOS menu bar. Custom items emit a `menu` event with their id; the frontend owns what they do
//! (ids match `MenuId` in `frontend/src/lib/shortcuts.ts`). Accelerators mirror the app's own key handlers,
//! which see key presses first, so a shortcut never fires twice.
use tauri::menu::{AboutMetadata, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Manager, Runtime, Wry};

/// Undo and Redo in the Edit menu: their text follows what they would act on (`commands::set_edit_labels`).
pub struct EditItems {
    pub undo: MenuItem<Wry>,
    pub redo: MenuItem<Wry>,
}

fn item<R: Runtime>(app: &AppHandle<R>, id: &str, label: &str, accel: Option<&str>) -> tauri::Result<MenuItem<R>> {
    MenuItem::with_id(app, id, label, true, accel)
}

pub fn build(app: &AppHandle<Wry>) -> tauri::Result<Menu<Wry>> {
    let sep = || PredefinedMenuItem::separator(app);
    let about = AboutMetadata { name: Some("Opal".into()), ..Default::default() };
    let opal = Submenu::with_items(
        app,
        "Opal",
        true,
        &[
            &PredefinedMenuItem::about(app, Some("About Opal"), Some(about))?,
            &sep()?,
            &item(app, "settings", "Settings…", Some("CmdOrCtrl+,"))?,
            &sep()?,
            &PredefinedMenuItem::services(app, None)?,
            &sep()?,
            &PredefinedMenuItem::hide(app, None)?,
            &PredefinedMenuItem::hide_others(app, None)?,
            &PredefinedMenuItem::show_all(app, None)?,
            &sep()?,
            &PredefinedMenuItem::quit(app, None)?,
        ],
    )?;
    let file = Submenu::with_items(
        app,
        "File",
        true,
        &[
            &item(app, "add-folder", "Add Folder…", Some("CmdOrCtrl+O"))?,
            &item(app, "import", "Import…", Some("CmdOrCtrl+Shift+I"))?,
            &item(app, "import-photos", "Import from Photos Library…", None)?,
            &item(app, "google-photos", "Move from Google Photos…", None)?,
            &item(app, "export", "Export…", Some("CmdOrCtrl+Shift+E"))?,
            &item(app, "print", "Print…", Some("CmdOrCtrl+P"))?,
            &item(app, "rescan", "Rescan Folders", Some("CmdOrCtrl+R"))?,
            &sep()?,
            &PredefinedMenuItem::close_window(app, None)?,
        ],
    )?;
    // Opal's own Undo (ratings, albums, edits); in a text field it undoes typing (see App's `undo` menu handler).
    // Always enabled: these replace the system items, so a disabled one would also stop ⌘Z in text fields.
    let (undo, redo) = (MenuItem::with_id(app, "undo", "Undo", true, Some("CmdOrCtrl+Z"))?, MenuItem::with_id(app, "redo", "Redo", true, Some("CmdOrCtrl+Shift+Z"))?);
    app.manage(EditItems { undo: undo.clone(), redo: redo.clone() });
    let edit = Submenu::with_items(
        app,
        "Edit",
        true,
        &[
            &undo,
            &redo,
            &sep()?,
            &PredefinedMenuItem::cut(app, None)?,
            &PredefinedMenuItem::copy(app, None)?,
            &PredefinedMenuItem::paste(app, None)?,
            &PredefinedMenuItem::select_all(app, None)?,
            &sep()?,
            &item(app, "find", "Find", Some("CmdOrCtrl+F"))?,
        ],
    )?;
    let view = Submenu::with_items(
        app,
        "View",
        true,
        &[
            &item(app, "palette", "Command Palette…", Some("CmdOrCtrl+K"))?,
            &item(app, "sidebar", "Toggle Sidebar", Some("Cmd+Ctrl+S"))?,
            &sep()?,
            &item(app, "view-all", "Library", Some("CmdOrCtrl+1"))?,
            &item(app, "view-favorites", "Favorites", Some("CmdOrCtrl+2"))?,
            &item(app, "view-recent", "Recently Added", Some("CmdOrCtrl+3"))?,
            &item(app, "view-duplicates", "Duplicates", Some("CmdOrCtrl+4"))?,
            &item(app, "view-places", "Places", Some("CmdOrCtrl+5"))?,
            &item(app, "view-memories", "Memories", Some("CmdOrCtrl+6"))?,
            &item(app, "view-people", "People", Some("CmdOrCtrl+7"))?,
            &item(app, "view-themes", "Themes", Some("CmdOrCtrl+8"))?,
            &item(app, "view-collections", "Collections", Some("CmdOrCtrl+9"))?,
            &sep()?,
            &item(app, "zoom-in", "Larger Thumbnails", Some("CmdOrCtrl+="))?,
            &item(app, "zoom-out", "Smaller Thumbnails", Some("CmdOrCtrl+-"))?,
            &item(app, "info", "Show Details", Some("CmdOrCtrl+I"))?,
            &sep()?,
            &item(app, "rotate-left", "Rotate Left", Some("CmdOrCtrl+["))?,
            &item(app, "rotate-right", "Rotate Right", Some("CmdOrCtrl+]"))?,
            &item(app, "adjust-date", "Adjust Date and Time…", None)?,
            &item(app, "adjust-place", "Adjust Location…", None)?,
            &item(app, "hide", "Hide or Unhide", Some("CmdOrCtrl+L"))?,
            &sep()?,
            &PredefinedMenuItem::fullscreen(app, None)?,
        ],
    )?;
    let window = Submenu::with_items(app, "Window", true, &[&PredefinedMenuItem::minimize(app, None)?, &PredefinedMenuItem::maximize(app, Some("Zoom"))?])?;
    let help = Submenu::with_items(app, "Help", true, &[&item(app, "welcome", "Welcome to Opal", None)?, &item(app, "shortcuts", "Keyboard Shortcuts", Some("CmdOrCtrl+/"))?])?;
    Menu::with_items(app, &[&opal, &file, &edit, &view, &window, &help])
}
