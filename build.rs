use std::{env, fs, path::Path};
fn main() {
    println!("cargo:rerun-if-changed=assets.txt");
    let mut body = String::from("&[");
    for file in fs::read_to_string("assets.txt").unwrap().lines() {
        assert!(
            Path::new(file)
                .components()
                .all(|x| matches!(x, std::path::Component::Normal(_)))
        );
        body.push_str(&format!(
            "({file:?},include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"),\"/\",{file:?}))),\n"
        ));
    }
    fs::write(
        Path::new(&env::var("OUT_DIR").unwrap()).join("assets.rs"),
        body + "]",
    )
    .unwrap();
}
