mod backups;
#[cfg(target_os = "macos")]
mod bookmarks;
mod symbols;
mod commands;
mod engine;
mod share;
#[cfg(target_os = "macos")]
mod photokit;
mod logging;
mod phone;
#[cfg(target_os = "macos")]
mod phone_mac;
mod look;
#[cfg(feature = "updater")]
mod updates;
#[cfg(target_os = "macos")]
mod menu;

use std::sync::Arc;

use tauri::{Emitter, Manager};

/// Keeps the log writer flushing for the app's lifetime.
struct LogGuard(#[allow(dead_code)] std::sync::Mutex<Option<tracing_appender::non_blocking::WorkerGuard>>);

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // A second launch focuses the running window instead of opening another library.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(
            // Not decorations: the config decides those (Windows draws its own title bar), and a state saved by an
            // older build would bring the native title bar back above ours.
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(tauri_plugin_window_state::StateFlags::all() - tauri_plugin_window_state::StateFlags::DECORATIONS)
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        // Windows draws its own title bar controls; this keeps Snap Layouts on our maximize button.
        .plugin(tauri_plugin_snap_layout::init().button_id("win-max").build())
        .on_menu_event(|app, event| {
            let _ = app.emit("menu", event.id().0.clone());
        })
        .setup(|app| {
            if let Some(guard) = app.path().app_log_dir().ok().and_then(|d| logging::init(&d)) {
                app.manage(LogGuard(std::sync::Mutex::new(Some(guard))));
            }
            let data_dir = app.path().app_data_dir()?;
            // Before the engine: it reads the library's folders (and custom models) as it opens.
            #[cfg(target_os = "macos")]
            bookmarks::reopen(&data_dir);
            let (engine, notice) = backups::open(data_dir.clone(), app.path().app_cache_dir()?)?;
            app.manage(backups::StartupNotice(std::sync::Mutex::new(notice)));
            // The webview may only load thumbnails and the user's own source folders.
            let scope = app.asset_protocol_scope();
            scope.allow_directory(&engine.thumbs, true)?;
            scope.allow_directory(&engine.display, true)?;
            let _ = std::fs::create_dir_all(&engine.faces);
            scope.allow_directory(&engine.faces, true)?;
            for s in engine.store.list_sources()? {
                scope.allow_directory(&s.path, true)?;
            }
            #[cfg(target_os = "macos")]
            app.set_menu(menu::build(app.handle())?)?;
            let engine = Arc::new(engine);
            engine.start_idle_ticker();
            engine.start_sidecar_writer();
            backups::start_daily(&engine, data_dir);
            let cache = app.path().app_cache_dir()?;
            std::thread::spawn(move || share::sweep(&cache, share::now()));
            engine.rewatch(app.handle().clone());
            #[cfg(feature = "updater")]
            {
                app.handle().plugin(tauri_plugin_updater::Builder::new().build())?;
                updates::start(app.handle());
            }
            app.manage(engine);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            #[cfg(feature = "updater")]
            updates::update_ready,
            #[cfg(feature = "updater")]
            updates::install_update,
            commands::log_client,
            commands::crash_notice,
            commands::forget_crash,
            commands::page,
            commands::set_favorite,
            commands::albums,
            commands::create_album,
            commands::takeout_albums,
            commands::import_photos_library,
            commands::import_target,
            commands::set_import_target,
            commands::survey_import,
            commands::imports,
            commands::rename_import,
            commands::remove_import,
            commands::make_takeout_albums,
            commands::rename_album,
            commands::delete_album,
            commands::add_to_album,
            commands::remove_from_album,
            commands::search,
            commands::image_detail,
            commands::display_image,
            commands::similar,
            commands::sources,
            commands::suggested_folders,
            commands::add_source,
            commands::remove_source,
            commands::overview,
            commands::start_index,
            commands::cancel_index,
            commands::reveal,
            commands::open_default,
            commands::open_takeout,
            commands::months,
            commands::chapters,
            commands::position,
            commands::text_lines,
            commands::set_model_pack,
            commands::remove_model_pack,
            commands::use_custom_models,
            commands::set_rating,
            commands::write_all_sidecars,
            commands::sidecar_status,
            commands::set_note,
            commands::backups,
            commands::back_up_now,
            commands::restore_backup,
            commands::reveal_backups,
            commands::startup_notice,
            commands::burst_members,
            commands::set_flag,
            commands::smart_albums,
            commands::add_tags,
            commands::remove_tag,
            commands::all_tags,
            commands::import_folder,
            commands::phones,
            commands::import_phone,
            commands::cancel_import,
            commands::rotate,
            commands::shift_dates,
            commands::set_hidden,
            commands::set_places,
            commands::find_places,
            commands::set_crop,
            commands::set_adjust,
            commands::auto_adjust,
            commands::media_types,
            commands::places,
            commands::memories,
            commands::themes,
            commands::theme_photos,
            commands::hide_theme,
            commands::unhide_themes,
            commands::remove_from_theme,
            commands::cards,
            commands::people,
            commands::person_photos,
            commands::name_person,
            commands::hide_person,
            commands::remove_from_person,
            commands::restore_person,
            commands::restore_to_theme,
            commands::unhide_theme,
            commands::set_edit_labels,
            commands::export_estimate,
            commands::export_photos,
            commands::cancel_export,
            commands::share,
            commands::create_smart_album,
            commands::rename_smart_album,
            commands::delete_smart_album,
            commands::model_status,
            commands::duplicates,
            commands::trash_duplicates,
            commands::failures,
            commands::retry_failed,
            commands::diagnostics,
            commands::settings,
            commands::set_setting,
            commands::system_info,
            look::window_look,
            symbols::symbols,
            commands::download_models,
            commands::cancel_download,
        ])
        .run(tauri::generate_context!())
        .expect("failed to run Opal");
}
