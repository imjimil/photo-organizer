mod commands;
mod engine;

use std::sync::Arc;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let engine = engine::Engine::open(app.path().app_data_dir()?, app.path().app_cache_dir()?)?;
            // The webview may only load thumbnails and the user's own source folders.
            let scope = app.asset_protocol_scope();
            scope.allow_directory(&engine.thumbs, true)?;
            for s in engine.store.list_sources()? {
                scope.allow_directory(&s.path, true)?;
            }
            let engine = Arc::new(engine);
            engine.start_idle_ticker();
            engine.rewatch(app.handle().clone());
            app.manage(engine);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::page,
            commands::set_favorite,
            commands::albums,
            commands::create_album,
            commands::rename_album,
            commands::delete_album,
            commands::add_to_album,
            commands::remove_from_album,
            commands::search,
            commands::image_detail,
            commands::similar,
            commands::sources,
            commands::add_source,
            commands::remove_source,
            commands::overview,
            commands::start_index,
            commands::cancel_index,
            commands::reveal,
            commands::copy_file,
            commands::model_status,
            commands::duplicates,
            commands::trash_duplicates,
            commands::download_models,
            commands::cancel_download,
        ])
        .run(tauri::generate_context!())
        .expect("failed to run Opal");
}
