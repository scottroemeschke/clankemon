//! Without this, cargo doesn't notice a new recipe.

fn main() {
    println!("cargo::rerun-if-changed=recipes");
}
