//! `cargo run --example save_info -- <folder>`: the saves the launcher finds in a folder.
fn main() {
    let dir = std::env::args().nth(1).expect("give a folder");
    for s in ie2_launcher_lib::list_saves_in(std::path::Path::new(&dir)) {
        println!("{}", serde_json::to_string(&s).unwrap());
    }
}
