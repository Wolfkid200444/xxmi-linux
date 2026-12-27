mod cli_wrap;
mod commands;
mod config;
mod d3dx_ini;
mod game_config;
mod importers;
mod injector;
mod launchers;
mod mods;
mod packages;

fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if !args.is_empty() {
        let code = cli_wrap::run(args).unwrap_or_else(|err| {
            eprintln!("xxmi-linux: {err:#}");
            1
        });
        std::process::exit(code)
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            commands::watch_logs(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_app_state,
            commands::save_app_preferences,
            commands::get_steam_launch_status,
            commands::apply_steam_launch_options,
            commands::remove_steam_launch_options,
            commands::check_app_update,
            commands::set_last_view,
            commands::set_data_dir,
            commands::scan_launchers,
            commands::bind_install,
            commands::unbind_install,
            commands::save_importer_settings,
            commands::install_or_update_package,
            commands::check_updates,
            commands::list_mods,
            commands::toggle_mod,
            commands::open_folder,
            commands::launch_importer,
            commands::get_running_importers,
            commands::stop_importer,
            commands::get_wrap_command,
            commands::get_logs,
            commands::clear_logs,
            commands::open_importer_item,
            commands::launch_preview
        ])
        .run(tauri::generate_context!())
        .expect("Failed to start XXMI Linux");
}
