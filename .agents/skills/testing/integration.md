# Integration and e2e tests

The preferred test level for this GUI app. They protect real user flows and survive refactors.

## Granularity

The unit-test rule "one test, one unit of behaviour" does not apply. Unit tests are scoped to a single type, which is why they are granular. Integration and e2e tests are slow, mostly because of app or fixture startup, so one test may cover a range of behaviour units in sequence, in several labelled sections. Running them in one launch is much faster than relaunching the app for each.

```rust
#[test]
fn search_and_edit_flow() {
    let app = TestApp::launch_with_library(/* … */);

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

TODO once the stack exists: the harness (`TestApp` or equivalent), headless vs real-window runs, screenshots via `grim` on the workstation, and expected run time.
