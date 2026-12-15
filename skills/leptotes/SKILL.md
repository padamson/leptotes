---
name: leptotes
description: Use when writing or reviewing component tests for Leptos with the leptotes crate, in either of its lanes. The native lane (`leptotes::dom`, `leptotes::render`) tests a component's first render under plain `cargo test` or nextest, with no browser. The browser lane (`leptotes::browser`, wasm32, under wasm-bindgen-test) tests what one component does with a click, typed text, a chosen option, a checked box, a blur, or a key press. Also use when writing a new component's first-render tests before the component and its CSS, when setting a crate up to run the browser lane, or when deciding whether a check belongs in a native leptotes test, a leptotes browser test, or a playwright-rs browser test.
license: MIT OR Apache-2.0
metadata:
  version: "0.8.0"
---

# leptotes

<!-- Bump `metadata.version` on every content change. -->

## When to use

A Leptos component needs a test, and the claim is about the component
alone, not the app around it. leptotes has two lanes, and the build
target picks one:

| The claim is about | Lane | Runs under |
|---|---|---|
| what the component renders first: its parts, order, text, attributes, classes | native: `leptotes::dom`, `leptotes::render` | `cargo test` or `cargo nextest run`, in milliseconds, with no browser |
| what the component does with an event: a click, typed text, a chosen option, a checked box, a blur, a key press | browser: `leptotes::browser` | `wasm-bindgen-test` in a real browser, on a wasm32 build |
| layout, visibility, focus order, what Enter does to text being typed, anything that needs the whole app | neither | a playwright-rs browser test |

Put a claim in the first row that holds it.

## The native lane

`leptotes::render(|| view! { ... })` builds the view inside a fresh
reactive `Owner` and returns its SSR HTML string; the test asserts on that
string. Signals and context created inside the closure work as they do in
production. The output keeps Leptos's `<!>` hydration markers, so compare
exactly only where none appears.

`leptotes::dom(|| view! { ... })` renders the same way and parses the
HTML, so the test queries it by CSS selector: `dom.count(sel)`,
`dom.find(sel)` (exactly one match, or a panic that prints the HTML),
`dom.find_all(sel)`, `dom.texts(sel)`, `dom.text_contents(sel)`,
`dom.attrs(sel, name)` (which keeps a `None` in place of each match that
lacks the attribute, so its list lines up with `find_all`), and
`dom.classes_without_a_rule(css)`, which returns every class in the markup
that appears in no selector of `css`. An element's
`text()` is its `textContent` with the markers left out and its
whitespace collapsed, so it compares exactly (adjacent elements join with
nothing between: `<h1>A</h1><p>B</p>` reads `AB`); `text_content()` keeps
the whitespace, for code in a `<pre>` or a `<style>`'s stylesheet.
`style("padding-left")` reads one property from the `style` attribute,
without the `;` Leptos writes after it. `dom.root()` is the component's
root element, and panics if it renders none or more than one (not for a
component that renders a whole document, whose `<html>`, `<head>`, and
`<body>` tags are dropped). Prefer these queries to substring counts on
the HTML string: `html.matches("active").count()` also matches an arg
named `active`, and `dom.count("button.active")` does not. Pass `"{dom}"`
as the assertion's message so a failure shows the markup.

The native lane sees the first render only. What the component does
after an event is the browser lane's.

- [`references/usage.md`](references/usage.md): the API surface of both
  lanes.

## The browser lane

A wasm32 build has `leptotes::browser` in place of `dom` and `render`.
`mount(|| view! { ... }).await` puts the component in the page, waits for
the first render's microtasks to settle, and returns a `Page`. A `Page`
has the native lane's queries under the same names (`find`, `find_all`,
`count`, `texts`, `text_contents`, `attrs`, `root`), and an `Element`
found there adds `value()` and seven actions: `click`, `type_text`,
`choose`, `check`, `blur`, `press`, and `dispatch`. Each action fires its
events at the element and awaits Leptos's reaction, so the next line of
the test reads the page as it then is.

```rust
#![cfg(target_arch = "wasm32")]
use leptos::prelude::*;
use leptotes::browser::mount;
use wasm_bindgen_test::{wasm_bindgen_test, wasm_bindgen_test_configure};

wasm_bindgen_test_configure!(run_in_browser);

#[wasm_bindgen_test]
async fn a_typed_name_reaches_the_signal() {
    let name = RwSignal::new(String::new());
    let page = mount(move || {
        view! { <input on:input:target=move |ev| name.set(ev.target().value()) /> }
    })
    .await;

    page.find("input").type_text("Ada").await;

    assert_eq!(name.get_untracked(), "Ada", "{page}");
}
```

What to hold to when writing one:

- **Assert on the state the action reached.** A signal made before
  `mount` and moved into the view is still the test's to read. That is
  what this lane has over playwright-rs, which can only read the state
  back through another element's text.
- **`.await` every action.** One that is not awaited fires nothing.
- **Bind the page: `let page = mount(..).await`.** Dropping a `Page` unmounts
  the component and removes its container. Every test of a file runs in
  one document, one after another, and an `id`, a `<label for>`, and a
  radio group's `name` are document-wide, so the drop at the end of each
  test is what keeps them apart.
- **Call `find` again after a re-render.** An `Element` is a handle on a
  live node. Once a re-render replaces the node, a read or an action on
  the old handle panics, printing the element.
- **An action fires its named events and nothing more**: no pointer
  events and no move of focus, so a handler sees the same events in
  every browser. `type_text` replaces the field's value and fires `input`
  then `change` at once. `press` fires `keydown` and `keyup` with `key`
  set (`code` is empty and `keyCode` is 0) and no default action, so
  Enter types nothing and submits no form.
- **An action that changes nothing fires what a browser would.**
  `choose` on the option already chosen and `check` on a checked box fire
  nothing, and `type_text` of the text the field holds fires `input`
  without `change`.
- **An action panics where a user could not act**: on a disabled
  control, a read-only field (`type_text`), or a disabled option
  (`choose`). Do not test that a disabled button ignores a click by
  clicking it. Assert on `attr("disabled")`.

Three answers differ from the native lane's. `attr`, `attrs`, and `style`
return owned `String`s. `style` asks the browser's style object, so a
longhand answers from a shorthand (`padding: 1px 2px` gives
`padding-left` as `2px`) and a value reads as the browser serializes it
(`#ff0000` as `rgb(255, 0, 0)`). And the browser answers the selector, so
`:checked` and `:disabled` work here, and a selector that names something
above the component (`html`, `body`, `:root`) matches the real document.

## A new component, tests first

Anything the component decides without a view (an ordering, a label,
which parts to show) goes in a plain function with its own unit tests
first. Then, before the component or its CSS exists, write leptotes tests
for its first render:

1. **Its parts, in order.** Each part is present
   (`dom.find("h1.my-hero-title").text()` is the title), and they come in
   order (`dom.texts("section > *")` lists the section's children as
   rendered).
   Render an empty version too, and check that the optional parts are
   absent (`dom.count(".my-hero-tagline")` is 0).
2. **A site's classes after the component's own.** A `class="tall"` prop
   renders as `class="my-hero tall"`
   (`dom.root().attr("class")`),
   so a site's rules build on the component's.
3. **Every class the markup carries has a rule in the stylesheet.**
   Assert that `dom.classes_without_a_rule(css)` is empty
   (`assert_eq!(dom.classes_without_a_rule(css), Vec::<&str>::new(), "{dom}")`).
   It parses the stylesheet's selectors (compound rules, pseudo-classes,
   functional pseudo-classes, nested rules, and rules inside `@layer` or
   `@media`) and ignores comments, strings, and attribute selectors.

Then write the component and its CSS until those pass.

## Running the tests

### The native lane

Run them with the features the repo's hook and CI pass, not
`--all-features`. With Leptos's `csr` feature on, an `Effect` the
component creates tries to spawn on an executor `render` never starts,
and the test panics ("tried to spawn a Future with
`Executor::spawn_local()` before a global executor was initialized").
Under `ssr` the effect does not run.

### The browser lane

The crate needs the tests in an integration test file that starts with
`#![cfg(target_arch = "wasm32")]` (`tests/browser.rs` in what follows),
so native runs build it as an empty file, and this dev-dependency:

```toml
[target.'cfg(target_arch = "wasm32")'.dev-dependencies]
wasm-bindgen-test = "0.3"
```

leptotes turns on Leptos's `csr` in a wasm32 build. A workspace with no
root package needs `resolver = "2"` or later, or Cargo merges that `csr`
with the native build's `ssr`.

The run is `cargo test --target wasm32-unknown-unknown --test browser`,
with three things in place:

1. the wasm32 target (`rustup target add wasm32-unknown-unknown`);
2. `CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER` naming a
   `wasm-bindgen-test-runner` from the wasm-bindgen release whose
   version `Cargo.lock` records, since the runner refuses a test binary
   that another version built;
3. one of `CHROMEDRIVER`, `GECKODRIVER`, and `SAFARIDRIVER` naming a
   WebDriver, with the other two unset. The runner takes the first
   driver it finds (geckodriver, safaridriver, then chromedriver), and
   macOS has safaridriver on `PATH`.

Name the test target with `--test` or `--lib`. Without it Cargo builds the
native lane's tests for wasm32 too, where `leptotes::dom` does not exist.
For components that are not public (and cannot be imported from `tests/`),
put the browser tests in `--lib` instead: gate each browser test module
behind `#[cfg(all(test, target_arch = "wasm32"))]`, gate every native
(`leptotes::dom`) test module behind
`#[cfg(all(test, not(target_arch = "wasm32")))]`, and call
`wasm_bindgen_test_configure!(run_in_browser);` once in a
`#[cfg(all(test, target_arch = "wasm32"))]` module in the library root.

leptotes's own
[`scripts/browser-tests.sh`](https://github.com/padamson/leptotes/blob/main/scripts/browser-tests.sh)
does all three and can be copied into a crate's `scripts/`. It fetches
the runner and the drivers into `target/tools/` and runs the tests in
headless Chrome and Firefox (or in the one browser `--browser
chrome|firefox|safari` names), running every selected browser before
exiting non-zero if any failed. Its other arguments go to `cargo test`;
when none selects a test target (`--lib`, `--test`, ...), it passes
`--test browser`, so `-p my-components` runs `tests/browser.rs` and
`-p my-components --lib` runs library tests. nextest does not run wasm32
tests, so this is its own step in a hook and in CI.

In a sandboxed agent session the run fails, because chromedriver cannot
create its temporary directories there. The script has to be in the
session's sandbox exclusions (`sandbox.excludedCommands` in Claude
Code), and run as a Bash call's whole command, with no pipe after it.
