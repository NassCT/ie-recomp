// No console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // `--prepare` and `--play`, for the game catalogs (cli.rs): no window.
    if let Some(code) = ie2_launcher_lib::cli::main() {
        std::process::exit(code);
    }
    ie2_launcher_lib::run()
}
