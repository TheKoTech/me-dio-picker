# Integration and e2e tests

The preferred test level for this GUI app. They protect real user flows and survive refactors.

## Granularity

The unit-test rule "one test, one unit of behaviour" does not apply. Unit tests are scoped to a single type, which is why they are granular. Integration and e2e tests are slow, mostly because of app or fixture startup, so one test may cover a range of behaviour units in sequence, in several labelled sections. Running them in one launch is much faster than relaunching the app for each.

```rust
#[test]
fn search_and_edit_flow() {
    let mut harness = Harness::new_eframe(|cc| mdp::App::new(cc));

    // Section: search finds items by alias
    // Section: ranking puts recently used items first
    // Section: editing an item and closing the editor keeps the search text
    // Section: the edited alias is searchable immediately
}
```

- Group sections that share setup and run in a natural user order. Split into another test when the setup differs or the flow diverges.
- Label each section with a comment stating its behaviour rule, and make assertion messages say which section failed.
- Keep sections independent of incidental state from earlier sections where practical; dependence is fine when it is the flow being tested (edit, then search for the edit).
- The name describes the flow, not every rule in it.

## What they cover first

- Never losing user input (see `docs/spec/README.md`).
- Search, ranking and filtering over a realistic library.
- Import and the output actions (copy file, copy URL, drag out), as far as the platform allows them to be automated.

The harness is `egui_kittest` running headless; see `crates/app/tests/startup.rs` for the pattern. Shared helpers live in `crates/app/tests/common/mod.rs`: `start` (temp library, fake clipboard), `wait_for` (background scan) and `settle`. Use `settle` instead of `Harness::run` once a library has items: background preview decoding keeps requesting repaints, and `run` fails flakily when frames run out. It needs no window or screenshots. A real-window benchmark exists in `spikes/egui-pixel/bench.sh`.
