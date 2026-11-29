# D1 — Render a component and assert on its markup natively

*Pulled by: slp/theoria needing fast native component tests (no browser).*

## Story

As a Leptos developer, I want to render a component to HTML in a plain `#[test]`
and assert on the result, so that I get a millisecond TDD loop without a browser
or a wasm test runner.

## Vertical slices

- **D1.0 — render**
  - [x] `render(|| view! { … })` returns SSR HTML under a fresh reactive `Owner`
- **D1.1 — count**
  - [x] `count(&html, needle)` for simple structural checks (removed
        before 0.1.0 in D4.2, once `Dom::count` replaced it)

## Notes / refs

- Tests are plain `#[test]` fns discovered by nextest; leptotes adds no attribute
  or runner of its own.
- `count` was substring-based; **D4** added selector queries for HTML.
  leptotes sees SSR/initial render only; interaction is the browser tests' job.
