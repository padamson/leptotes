# leptotes

Component tests for [Leptos](https://leptos.dev): render a component to
its HTML in a plain `#[test]` and assert on the result, natively and with
no browser; or, where a test needs a live DOM, mount the component in a
headless browser and act on it.

**Status:** early. There are two lanes, and the target picks one. A
native build has `render` and `dom` with its queries. A wasm32 build has
`browser`, with the same queries and seven actions. Both grow only when a
component test needs something more. It is not on crates.io yet.

## What it does

`leptotes::render` builds a view inside a fresh reactive owner and returns
its server-side (SSR) HTML string, the way Leptos renders in production,
so signals and context created in the view work as they do there.
`leptotes::dom` renders the same way and parses the HTML (with
[scraper](https://crates.io/crates/scraper)), so a test can ask for
elements by CSS selector and read their text and attributes. The test
runner is whatever you already use (`cargo test` or `cargo nextest run`).

`render` and `dom` see the initial render only. A click, and what the
component does after it, is the browser lane's job (below). Layout,
visibility, and journeys across pages need a whole app in a real browser,
so they belong in an end-to-end test (for example with
[`playwright-rs`](https://docs.rs/playwright-rs)).
[`docs/PLAN.md`](docs/PLAN.md) draws that line in more detail and lists
what may come next.

## Installation

Until the first release, take it from git as a dev-dependency:

```toml
[dev-dependencies]
leptotes = { git = "https://github.com/padamson/leptotes" }
```

leptotes turns on Leptos's `ssr` feature in a native test build and
`csr` in a wasm32 one, so the component crate need not. A crate that
gates its own code on a feature of either name passes it to the test run.
The browser lane needs a little more, listed under "Running the browser
lane in your crate" below.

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
held). `dom.classes_without_a_rule(css)` returns every class name carried
by an element in the `Dom` that appears in no selector of `css`, sorted
and deduplicated (parsing compound rules, pseudo-classes, nested rules,
and rules inside `@layer` or `@media`, while ignoring comments, strings,
and attribute selectors). `:scope > *` selects the top-level elements, of a `Dom` or of an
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

### The browser lane

A wasm32 build of leptotes has `leptotes::browser`, which mounts a
component in a real page under
[`wasm-bindgen-test`](https://crates.io/crates/wasm-bindgen-test) and acts
on it. `mount` gives a `Page`, and a `Page` and an `Element` have the
native lane's queries (`find`, `find_all`, `count`, `texts`, `attrs`,
`text_contents`, and `root` on a `Page`), with the browser's own
`querySelectorAll` answering the selector. An `Element` adds `value()`, an
input's current value, and the actions below. A `Page` prints as its live
markup, so `"{page}"` shows what the page shows.

Each action fires the events its rustdoc names at the element and waits
for Leptos to react. It fires those events alone, with no pointer events
and no move of focus, so a test of what a handler does is the same in
every browser:

| Action | Fires |
|---|---|
| `click()` | `click`, through `HTMLElement.click()` |
| `type_text(text)` | `input` then `change`, after replacing the value of an `<input>` or `<textarea>`; no `change` if the value is what it was |
| `choose(value)` | `input` then `change`, after leaving the `<select>`'s option with that value the only one chosen; nothing if it already was |
| `check()` | a click on a checkbox or radio button that is not checked yet (`click`, `input`, `change`) |
| `blur()` | `blur` then `focusout` |
| `press(key)` | `keydown` then `keyup`, with no default action: no character typed, no form submitted. The events carry `key` alone: `code` is empty and `keyCode` is 0 |
| `dispatch(name)` | a bubbling `Event` named `name`, with no default action (for controls whose native click opens a picker, such as `<input type="color">`, or custom events) |

An action panics, printing the element, where a user could not act: on
a disabled control, a read-only field (`type_text`), or a disabled option
(`choose`). `type_text` stops at the field's `maxlength`, as typing does.

`wasm-bindgen-test` runs every test of a file in one document, one after
another, and an `id`, a `<label for>`, and a radio group's `name` are
document-wide. Dropping the `Page` unmounts the component and removes its
container, so bind it for the length of the test (`let page = mount(..).await`).
A test that panics leaves no container in the document for the next one:
the next `mount` removes it. Its component is not unmounted, so an effect,
a timer, or a window listener it set keeps running.

A signal made before `mount` and moved into the view is still the test's
to read, so a test can assert on the state an action reached
(`assert_eq!(name.get_untracked(), "Ada")`) and not only on what the page
shows.

An `Element` here is a handle on a live node. It reads what the node holds
when asked, and it is `Clone` where the native one is `Copy`. Once the
node is no longer in the page (a re-render replaced it, or its `Page` was
dropped), a read or a click on the handle panics, printing the element.
Call `find` again for a handle on the node the page shows now.

Two answers differ from the native lane's. `attr`, `attrs`, and `style`
return owned `String`s, since the DOM holds the values. And
`style` asks the browser's style object, where Leptos's `style:` directive
writes, while the native `style` parses the attribute. So in the browser a
longhand answers from a shorthand (`padding: 1px 2px` gives `padding-left`
as `2px`, where the native lane gives `None`), and a value comes back as
the browser serializes it (`#ff0000` as `rgb(255, 0, 0)`).

The browser matches a selector against the whole document, so one that
names something above the component (`html`, `body`, `:root`) can answer
differently in the two lanes.

```rust
#![cfg(target_arch = "wasm32")]
use leptos::prelude::*;
use wasm_bindgen_test::{wasm_bindgen_test, wasm_bindgen_test_configure};

wasm_bindgen_test_configure!(run_in_browser);

#[wasm_bindgen_test]
async fn a_click_updates_the_count() {
    let page = leptotes::browser::mount(|| {
        let count = RwSignal::new(0);
        view! { <button on:click=move |_| count.update(|n| *n += 1)>{count}</button> }
    })
    .await;
    page.find("button").click().await;
    assert_eq!(page.find("button").text(), "1", "{page}");
}
```

### Running the browser lane in your crate

Put the browser tests in one integration test file (`tests/browser.rs`
here) that starts as the example above does. Its first line compiles it
for wasm32 only, so a native `cargo test` or `cargo nextest run` builds
an empty file and runs nothing from it. Add `wasm-bindgen-test` for that
target:

```toml
[target.'cfg(target_arch = "wasm32")'.dev-dependencies]
wasm-bindgen-test = "0.3"
```

Cargo keeps the wasm32 build's `csr` apart from the native build's `ssr`
under resolver 2 or 3, which a workspace without a root package has to
ask for (`resolver = "3"`).

The run needs three things a native test run does not:

1. The wasm32 target: `rustup target add wasm32-unknown-unknown`.
2. `wasm-bindgen-test-runner`, from the wasm-bindgen release whose
   version `Cargo.lock` records (the runner refuses a test binary that
   another version built), named in
   `CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER`.
3. A WebDriver for the browser, named in `CHROMEDRIVER`, `GECKODRIVER`,
   or `SAFARIDRIVER`. chromedriver has to be the one for the installed
   Chrome's major version. Name one driver and unset the others: the
   runner takes the first it finds, looking for geckodriver, then
   safaridriver, then chromedriver, and macOS has safaridriver on `PATH`.

Then name the test target, since a wasm32 build of the crate's native-lane
tests fails (`leptotes::dom` is not there):

```bash
cargo test --target wasm32-unknown-unknown --test browser
```

For components that are not public (and cannot be imported from `tests/`),
put the browser tests in the library target instead:

- Gate each browser test module behind
  `#[cfg(all(test, target_arch = "wasm32"))]` (for example,
  `components/controls.browser.tests.rs` declared in `components/mod.rs`).
- Gate every native (`leptotes::dom`) test module behind
  `#[cfg(all(test, not(target_arch = "wasm32")))]`, since a wasm32 build
  has no `leptotes::dom`.
- Call `wasm_bindgen_test_configure!(run_in_browser);` once in a
  `#[cfg(all(test, target_arch = "wasm32"))]` module in the library root.
- Run with `--lib`:

```bash
cargo test --target wasm32-unknown-unknown --lib
```

[`scripts/browser-tests.sh`](scripts/browser-tests.sh) does all of that
for leptotes, and a copy works in another crate from a directory one
below its root. It fetches the runner and the drivers into
`target/tools/`, then runs the tests in headless Chrome and Firefox (or in
the one browser `--browser chrome|firefox|safari` names), running every
selected browser before exiting non-zero if any failed. Its other arguments
go to `cargo test`; when none selects a test target (`--lib`, `--test`,
...), it passes `--test browser`, so `scripts/browser-tests.sh -p
my-components` runs `tests/browser.rs` in that workspace member and
`scripts/browser-tests.sh -p my-components --lib` runs its library tests.
Chrome and Firefox have to be installed.

Safari runs only where it may be driven: `sudo safaridriver --enable`,
and on Safari 27 also Settings › Developer › "Allow remote automation".

leptotes runs its own browser tests this way in Chrome and Firefox on
every commit, and in all three browsers in CI. The `browser` job in
[`.github/workflows/test.yml`](.github/workflows/test.yml) is the CI
side: GitHub's Ubuntu image has Chrome, a matching chromedriver, and
Firefox, and its macOS image has Safari.

## Agent skill

`skills/leptotes/` is an agent skill for writing and reviewing component
tests with leptotes, in either lane, and for deciding whether a check
belongs in a leptotes test or an end-to-end one. Install it into a
project with

```bash
npx skills add padamson/leptotes
```

## Development

See [CLAUDE.md](CLAUDE.md) for development commands.

### Prerequisites

- [Rust toolchain](https://rustup.rs/) (MSRV: 1.88)
- [prek](https://github.com/j178/prek) for pre-commit hooks: `cargo install prek && prek install --overwrite`

### Build and test

```bash
cargo build
cargo nextest run
scripts/browser-tests.sh   # the browser lane, in headless Chrome and Firefox
```

The browser lane needs Chrome and Firefox installed. The script fetches
the drivers and the wasm-bindgen test runner itself, into `target/tools/`.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or
  <http://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or
  <http://opensource.org/licenses/MIT>)

at your option.
