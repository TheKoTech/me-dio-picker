# Naming

Good names state a behaviour rule a non-programmer understands. Behaviour does not change after a refactor, so neither should the name.

`calculates_price_and_adds_fee_fields` → `applies_standard_shipping_rate_for_medium_packages`

Code identifiers, literals and magic values break on refactor: function and field names, `None`, `true`/`false`, concrete numbers.

`stop_timer_returns_none_if_not_started` → `stopping_a_timer_that_has_not_started_is_ignored`
`token_expires_after_1_hour` → `reset_token_expires_after_a_delay`

Skip templates like `should_…` or `method__scenario__result`; they make names longer and less informative.

Keep names concise but complete: `renames_item_with_a_valid_alias` (simple rule, short name), `deleting_an_item_keeps_its_tags_available_for_other_items` (complex rule, longer name).

Don't use non-standard abbreviations: `maps_addr` → `maps_address`.

## Rust specifics

- Test functions are `snake_case` sentences: `#[test] fn search_matches_aliases_case_insensitively()`.
- Group by behaviour with nested modules inside `#[cfg(test)] mod tests`, e.g. `mod ranking { … }`. Module names group; they are not prefixes on every test name.
- Integration test files in `tests/` are named after the flow: `tests/search_flow.rs`, `tests/import.rs`.
- Parameterized cases (a loop over a table, or `rstest` if it's adopted): put the parameters in the failure message so a failing case is identifiable, e.g. `assert_eq!(got, want, "query {query:?}")`.
- Unit test names state one unit of behaviour. A name joining two rules with "and" should usually split. This does not apply to integration tests (see `integration.md`).
