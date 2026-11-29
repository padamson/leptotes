# leptotes

Native component tests for [Leptos](https://leptos.dev): render a
component to its HTML in a plain `#[test]` and assert on the result, with
no browser and no `wasm-bindgen-test` runner.

**Status:** early. The API is `render` and `dom` with its queries, and it
grows only when a component test needs something more. It is not on
crates.io yet.

## What it does

`leptotes::render` builds a view inside a fresh reactive owner and returns
its server-side (SSR) HTML string, the way Leptos renders in production,
so signals and context created in the view work as they do there.
`leptotes::dom` renders the same way and parses the HTML (with
[scraper](https://crates.io/crates/scraper)), so a test can ask for
elements by CSS selector and read their text and attributes. The test
runner is whatever you already use (`cargo test` or `cargo nextest run`).

It sees the initial render only. Clicks, layout, visibility, and anything
that happens after hydration need a real browser, so they belong in a
browser test (for example with
[`playwright-rs`](https://docs.rs/playwright-rs)).
[`docs/PLAN.md`](docs/PLAN.md) draws that line in more detail and lists
what may come next.

## Installation

Until the first release, take it from git as a dev-dependency:

```toml
[dev-dependencies]
leptotes = { git = "https://github.com/padamson/leptotes" }
```

The component crate needs Leptos's `ssr` feature in its test build.

leptotes works with Leptos 0.8. Its functions take Leptos's own types, so
the crate under test and leptotes must use the same Leptos minor version;
with two, a view fails to compile against `render`. Each Leptos minor
version gets its own leptotes minor version.

## Usage

```rust
use leptos::prelude::*;

#[test]
fn greeting_renders_the_name() {
    let html = leptotes::render(|| view! { <p>"hello"</p> });
    assert_eq!(html, "<p>hello</p>");
}

#[test]
fn list_renders_one_item_per_entry() {
    let dom = leptotes::dom(|| {
        view! { <ul>{["a", "b", "c"].into_iter().map(|i| view! { <li>{i}</li> }).collect_view()}</ul> }
    });
    assert_eq!(dom.texts("li"), ["a", "b", "c"], "{dom}");
}
```

The string is Leptos's SSR output as is, so it keeps the `<!>` hydration
markers Leptos writes beside reactive content (`<button>Clicked <!>3<!>
times</button>`). Compare it exactly only where none appears.

### Querying by selector

`leptotes::dom` returns a `Dom`. Its queries take a CSS selector and see
elements in document order:

| Query | Returns |
|---|---|
| `count(sel)` | how many elements match (0 when none do) |
| `find(sel)` | the one `Element` that matches; panics otherwise, printing the HTML as parsed |
| `find_all(sel)` | every `Element` that matches |
| `texts(sel)` | the text of each match |
| `text_contents(sel)` | the text content of each match, whitespace kept |
| `attrs(sel, name)` | the value of `name` on each match, `None` where a match lacks it |

An `Element` has `text()`, `text_content()`, `attr(name)`, and
`style(property)`, and the same six queries, which see only its
descendants. `text_content()` is the
element's `textContent`, whitespace kept, for a `<pre>`'s code or a
`<style>`'s stylesheet. It is the text a browser's parser yields, not the
source: a newline directly after `<pre>` or `<textarea>` is dropped, CR and
CRLF become LF, and entities are decoded, except in an HTML `<style>` or
`<script>` (one inside an `<svg>` is decoded). The `<!>` markers are gone.
`text()` is the same with whitespace trimmed and collapsed (a non-breaking
space stays), so it compares exactly. Both join adjacent elements with
nothing between (`<h1>A</h1><p>B</p>` reads `AB`), as `textContent` does.
`style("padding-left")` reads one property's declared value out of the
`style` attribute (an earlier `!important` one over a later plain one, as
a browser does), so a test does not depend on the `;` Leptos writes after
each declaration. It does not expand a shorthand: `padding` neither
answers for `padding-left` nor resets it.

`dom.root()` is the one element a component renders at its root, and
panics if it renders none or more than one; text beside it is not
counted (a whole document's top level is what its `<head>` and `<body>`
held). `:scope > *` selects the top-level elements, of a `Dom` or of an
`Element`. A `Dom` prints as the rendered HTML, so `"{dom}"` makes a
failure message show what was rendered.

```rust
use leptos::prelude::*;

#[test]
fn the_menu_marks_the_build_being_viewed() {
    let dom = leptotes::dom(|| view! {
        <select>
            <option value="dev">"dev"</option>
            <option value="0.14.0" selected>"v0.14.0"</option>
        </select>
    });
    assert_eq!(dom.attrs("option", "value"), [Some("dev"), Some("0.14.0")], "{dom}");
    assert_eq!(dom.find("option[selected]").text(), "v0.14.0", "{dom}");
}
```

What the parser does with the HTML:

- It is parsed the way a browser parses a `<template>`'s contents, so a
  component whose root is a `<tr>` or `<td>` keeps its tags.
- A fragment whose first element is one only SVG has (`<g>`, `<line>`,
  `<marker>`) is parsed as the contents of an `<svg>`, so `<image>` and
  attributes such as `refX` come through as written. A fragment that
  starts with `<a>`, `<script>`, `<style>`, or `<title>`, which HTML has
  too, is parsed as HTML; wrap it in an `<svg>` to query it as SVG.
- A `<table>` gets the `<tbody>` a browser adds, so `table > tr` matches
  nothing and `table tr` matches the row.
- A whole document loses its `<html>`, `<head>`, and `<body>` tags (and
  their attributes); what they held is still there to query.
- Queries and the text methods skip what is inside a `<template>`
  element, as a browser's do.

Selectors are the ones scraper implements. It has no state pseudo-classes
(`:checked`, `:disabled`, `:hover`) and no pseudo-elements, and a query
with one panics; select on the attribute instead (`[checked]`,
`[disabled]`).

## Development

See [CLAUDE.md](CLAUDE.md) for development commands.

### Prerequisites

- [Rust toolchain](https://rustup.rs/) (MSRV: 1.88)
- [prek](https://github.com/j178/prek) for pre-commit hooks: `cargo install prek && prek install --overwrite`

### Build and test

```bash
cargo build
cargo nextest run
```

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or
  <http://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or
  <http://opensource.org/licenses/MIT>)

at your option.
