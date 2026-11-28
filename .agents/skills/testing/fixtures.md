# Fixtures (test data builders)

A fixture builds a valid, empty-ish instance of a type and lets each test override only the fields it cares about. When the type changes, only the fixture changes, so every test that uses it keeps compiling and passing.

Values must be minimal and generic, never something a test asserts against implicitly.

```rust
impl Item {
    /// Test fixture: a minimal valid item.
    #[cfg(test)]
    pub fn fixture() -> Self {
        Self { id: ItemId(0), path: "t.gif".into(), tags: vec![], aliases: vec![], url: None, ..Default::default() }
    }
}

let item = Item { aliases: vec!["cat".into()], ..Item::fixture() };
```

- Prefer `Default` when the type's default is a valid value; add a `fixture()` only when `Default` isn't valid or isn't wanted in production.
- Override with struct update syntax (`..Item::fixture()`), the Rust equivalent of `Partial<T>` spreads.
- Nested types get their own fixtures; compose them rather than inlining nested literals.
- Keep fixtures next to the type (`#[cfg(test)]`) or in a shared test-support module once integration tests need them. Never duplicate one fixture per test file.
- File-based fixtures (sample GIFs, a library on disk) live in one shared folder, created in a temp dir per test. Decide the folder when the first one is needed and note it here.
