// No console window next to the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod folders;
mod pictures;
mod programs;
mod scanner;
mod state;

use tauri::{Manager, RunEvent};

use state::App;

fn main() {
    let result = tauri::Builder::default()
        // Two copies would scan the same folders at the same time.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                window.unminimize().ok();
                window.show().ok();
                window.set_focus().ok();
            }
        }))
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let state = App::start(app.handle())?;
            app.manage(state);
            // Beside the window, which cannot open before this function is done. A disk
            // that sleeps or a network that is gone can hold this up for long.
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                let app = handle.state::<App>();
                if let Err(error) = app.renew_watches() {
                    eprintln!("The folders are not watched: {error}");
                }
                app.scan_all_at_start();
            });
            Ok(())
        })
        .register_asynchronous_uri_scheme_protocol("thumb", pictures::answer)
        .register_asynchronous_uri_scheme_protocol("model", pictures::answer_file)
        .invoke_handler(tauri::generate_handler![
            commands::libraries,
            commands::create_library,
            commands::rename_library,
            commands::remove_library,
            commands::add_folder,
            commands::remove_folder,
            commands::move_folder,
            commands::relocate_folder,
            commands::forget_missing,
            commands::scan_problems,
            commands::subfolders,
            commands::asset_ids,
            commands::assets,
            commands::asset_counts,
            commands::asset_total,
            commands::asset_details,
            commands::asset_paths,
            commands::choose_kind,
            commands::set_map,
            commands::combine_textures,
            commands::split_materials,
            commands::forget_map_choices,
            commands::spare_copies,
            commands::model_dress,
            commands::model_picture,
            commands::keep_model_picture,
            commands::marks,
            commands::set_favorite,
            commands::set_turned,
            commands::set_note,
            commands::tags,
            commands::add_tags,
            commands::remove_tag,
            commands::rename_tag,
            commands::delete_tag,
            commands::collections,
            commands::create_collection,
            commands::rename_collection,
            commands::set_collection_note,
            commands::move_collection,
            commands::remove_collection,
            commands::add_to_collection,
            commands::take_out_of_collection,
            commands::export_size,
            commands::export_assets,
            commands::stop_export,
            commands::show_path,
            commands::start_scan,
            commands::stop_scans,
            commands::scan_status,
            commands::show_in_folder,
            commands::open_file,
            commands::show_folder,
            commands::storage,
            commands::clear_pictures,
            commands::watching,
            commands::set_watching,
            commands::window_ready,
            programs::programs,
            programs::choose_program,
            programs::recent_projects,
            programs::connections,
            programs::connect_project,
            programs::disconnect_project,
            programs::open_project,
            programs::show_in_program,
            programs::imports,
            programs::imports_of_asset,
            programs::import_history,
            programs::check_import,
            programs::import_assets,
            programs::stop_import,
        ])
        .build(tauri::generate_context!());
    match result {
        Ok(app) => app.run(|app, event| {
            if let RunEvent::Exit = event {
                app.state::<App>().scanner.stop();
            }
        }),
        Err(error) => {
            eprintln!("A Real Asset Library could not start: {error}");
            std::process::exit(1);
        }
    }
}
