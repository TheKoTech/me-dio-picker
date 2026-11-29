//! Times a library scan and a typo search over it:
//! `cargo run --release -p mdp-core --example scan -- DIR [QUERY]`.
//! Spec target: 10-20k items (docs/spec/library.md#scanning).

fn main() {
    let dir = std::env::args().nth(1).expect("usage: scan DIR");
    let start = std::time::Instant::now();
    let items = mdp_core::library::scan(std::path::Path::new(&dir));
    println!("{} items in {:?}", items.len(), start.elapsed());

    let query = std::env::args().nth(2).unwrap_or("cta dnace gif".into());
    let names: Vec<String> = items
        .iter()
        .map(|item| item.path.file_name().unwrap().to_string_lossy().into())
        .collect();
    let start = std::time::Instant::now();
    let targets = names.iter().map(|name| mdp_core::search::Target {
        name,
        tags: &[],
        url: None,
    });
    let hits = mdp_core::search::rank(&query, targets);
    println!("{query:?}: {} hits in {:?}", hits.len(), start.elapsed());
}
