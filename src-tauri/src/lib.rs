//! Côté Rust du launcher. Pour l'instant : la fenêtre et un état minimal.
//! Prochaine étape (feuille de route 2.3.e-4) : lire la cartouche, les sauvegardes,
//! les succès, les mods et les captures, et lancer le jeu.

#[tauri::command]
fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![version])
        .run(tauri::generate_context!())
        .expect("impossible de démarrer le launcher");
}
