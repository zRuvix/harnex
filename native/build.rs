//! Puts every drawing in `assets/icons` and `assets/logos` into the program, by its name.

use std::{env, fs, path::Path};

fn main() {
    let mut names = vec![];
    let here = env::var("CARGO_MANIFEST_DIR").unwrap();
    for folder in ["icons", "logos"] {
        println!("cargo:rerun-if-changed=assets/{folder}");
        for file in fs::read_dir(Path::new(&here).join("assets").join(folder)).unwrap() {
            let path = file.unwrap().path();
            if path.extension().is_some_and(|kind| kind == "svg") {
                names.push((path.file_stem().unwrap().to_string_lossy().into_owned(), path.to_string_lossy().into_owned()));
            }
        }
    }
    // A program's own logo comes before an icon with the same name.
    names.sort();
    names.dedup_by(|a, b| a.0 == b.0);
    let rows: String = names.iter().map(|(name, path)| format!("    ({name:?}, rune::Icon::svg({name:?}, include_str!({path:?}))),\n")).collect();
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("icons.rs"), format!("static ICONS: [(&str, rune::Icon); {}] = [\n{rows}];\n", names.len())).unwrap();
}
