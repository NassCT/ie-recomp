//! `cargo run --example save_info -- <dossier>` : les sauvegardes que le launcher trouve dans un dossier.
fn main() {
    let dir = std::env::args().nth(1).expect("donne un dossier");
    for s in ie2_launcher_lib::list_saves_in(std::path::Path::new(&dir)) {
        println!("{}", serde_json::to_string(&s).unwrap());
    }
}
