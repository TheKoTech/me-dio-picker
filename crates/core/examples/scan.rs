//! Times a library scan: `cargo run --release -p mdp-core --example scan -- DIR`.
//! Spec target: 10-20k items (docs/spec/library.md#scanning).

fn main() {
    let dir = std::env::args().nth(1).expect("usage: scan DIR");
    let start = std::time::Instant::now();
    let items = mdp_core::library::scan(std::path::Path::new(&dir));
    println!("{} items in {:?}", items.len(), start.elapsed());
}
