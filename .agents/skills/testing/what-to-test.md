# What to test

Not everything needs a test. Value comes from protected behaviour rules; coverage percentage is irrelevant.

## Choosing the level

- **Integration / e2e (preferred):** user-visible flows and features with many branches: search and ranking over a real library, import, the edit flow, output actions (copy/drag/paste), input preservation across navigation. One run protects many rules.
- **Unit:** pure, decision-heavy logic that is cheap to call directly: query parsing, ranking, URL resolution, dedupe. Only when it has real branches or calculations.
- **None:** UI glue, layout, forwarding calls, getters, framework or library behaviour.

## Approach

Treat the tested system as a black box and test through its public interface. Testing private functions or internal state makes tests fragile and covers less. Cover a rule through the widest public entry point that contains it. For UI, drive it with user-like input (keys, clicks), not by calling handlers.

## Choosing code

Cover code that decides: branches, calculations and rules with more than one outcome. Each distinct outcome needs a case.

- Data loss (library, tags, user input) and irreversible effects cost the most.
- Bugs in heavily used code (search, storage) cost a lot.
- Complex computations, branches and chains of operations break most easily.
- Rare paths, silent failures and wrong values escape manual checks.
- Weigh the cost. A pure function is cheap to cover; heavy setup lowers net value.

When you fix a bug, cover it with a test: it means the rule had no protection.

Skip trivial code: code that returns a value or forwards a call, with no branch and no rule.

```rust
// no rule to protect
fn display_name(&self) -> String { format!("{} {}", self.first, self.last) }
// delegation
fn discount(&self, order: &Order) -> Money { self.pricing.discount(order) }
```

Skip external dependencies; crate and std authors test their own code. Skip what the compiler guarantees (types, exhaustive matches, `Option`/`Result` handling).

## Choosing cases

- Cover empty, absent and failed input when the code branches on it: empty query, missing file, network error, corrupt index.
- Cover the boundaries of a rule, not the middle of a range. Test values where behaviour changes.
- Cover a sequence when the rule is about the sequence: idempotency, ordering, debounce, retry. One call proves nothing there.
- Unit tests: one unit of behaviour per test. Duplicate tests of one rule bring nothing, so merge or delete them. Integration tests follow different rules (see `integration.md`).
