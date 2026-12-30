use std::{env, fs, path::Path};

fn embed(root: &Path, path: &Path, out: &mut String) {
    let mut entries: Vec<_> = fs::read_dir(path)
        .unwrap()
        .map(|v| v.unwrap().path())
        .collect();
    entries.sort();
    for item in entries {
        let ty = item.symlink_metadata().unwrap().file_type();
        if ty.is_symlink() {
            continue;
        }
        if ty.is_dir() {
            embed(root, &item, out);
        } else {
            let name = item
                .strip_prefix(root)
                .unwrap()
                .to_str()
                .unwrap()
                .replace('\\', "/");
            if name == "blodbok.toml" || name.starts_with("docs/") {
                out.push_str(&format!("({name:?}, include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/example/\", {name:?}))),\n"));
            }
        }
    }
}
fn main() {
    println!("cargo:rerun-if-changed=example/docs");
    println!("cargo:rerun-if-changed=example/blodbok.toml");
    let mut text = String::from("&[\n");
    let root = Path::new("example");
    embed(root, root, &mut text);
    text.push(']');
    fs::write(
        Path::new(&env::var_os("OUT_DIR").unwrap()).join("demo.rs"),
        text,
    )
    .unwrap();
}
