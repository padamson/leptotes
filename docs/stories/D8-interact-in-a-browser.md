# D8 — Mount a component in a browser and act on it

*Pulled by: theoria's `Controls` tests, which need a typed value, a chosen
option, a checked box, a blur, and a key press to reach a story's signal.
About 24 of them sit in theoria's playwright-rs suite today, where each pays
for a whole gallery build to check one component.*

## Story

As a Leptos developer, I want to mount one component in a real browser,
act on it as a user would, and query what it shows with the names the
native lane uses, so that a test of what a component does with an event
runs in seconds and needs no app around it.

## Vertical slices

- **D8.0 — walking skeleton**
  - [x] a wasm32 build has `leptotes::browser`, on Leptos `csr`; a native
        build keeps `render` and `dom`, on `ssr`
  - [x] `mount(|| view! { … })` mounts into a fresh container, and dropping
        the `Page` removes it
  - [x] `Page::find` (exactly one match or a panic that prints the markup),
        `Element::text`, and `Element::click`, which awaits Leptos's
        reaction
  - [x] `scripts/browser-tests.sh` runs the lane with the wasm-bindgen
        runner `Cargo.lock` wants, in headless Chrome and Firefox, in the
        pre-commit hook and in CI, fetching the drivers itself
- **D8.1 — the native lane's queries**
  - [x] `find_all`, `count`, `texts`, `text_contents`, `attrs`, and on an
        `Element` `text_content`, `attr`, `style`, and the same queries
  - [x] `Element::value`, an input's current value, which its `value`
        attribute does not follow after typing
  - [x] `Element::style` reads the browser's style object
        (`style.getPropertyValue`), not the attribute's text, so a
        longhand answers from a shorthand; `cssparser` stays native-only
- **D8.2 — actions**
  - [x] `type_text`, `choose`, `check`, `blur`, and `press`, each firing
        the events its doc names, then awaiting Leptos's reaction
  - [x] a Safari entry in the CI matrix, on macos-latest, since activation
        and focus are where the engines differ (Safari does not focus a
        clicked button)
  - [x] a test that panics does not leave its container in the document
        for the tests after it, since an `id`, a `<label for>`, and a radio
        group's `name` are document-wide
- **D8.3 — docs and hand-off**
  - [x] the README, the crate doc, and the skill describe both lanes
  - [x] the README and the skill list what a consumer's crate needs to
        run the lane, checked against a scratch crate
  - [x] the `browser` module's doc example is compiled for wasm32 in the
        hook and in CI

## Notes / refs

- Decided 2026-11-29: one crate, with the target picking the lane, over a
  sibling crate; the lane runs in Chrome and Firefox in the pre-commit
  hook as well as CI (Safari from D8.2, in CI); and
  `src/browser.rs` is excluded from mutation testing, since cargo-mutants
  builds natively and no native test can reach it.
- Decided 2026-11-30: the browser lane's `style` asks the browser's
  style object (CSSOM) rather than parsing the `style` attribute as the
  native lane does. Leptos sets `style:` properties through that object,
  and the browser rewrites the attribute from it, merging longhands into a
  shorthand, so a parsed attribute could miss a property the element has.
  The lanes then differ on shorthands (native `padding` does not answer
  for `padding-left`) and on values the browser serializes (`#ff0000`
  reads `rgb(255, 0, 0)`); the docs say so. They share the text and panic
  logic in `src/common.rs`.
- Decided 2026-12-01: an `Element` panics once its node is no longer in
  the page, rather than answering from the detached node. A click there
  never reaches Leptos's listener on the document, and a read gives what
  the page no longer shows, so a test could pass on a node a re-render
  replaced.
- Decided 2026-12-04: a panic hook, installed at the first `mount` and
  chained in front of wasm-bindgen-test's, notes that a panic happened,
  and the next `mount` after one removes every container in the document
  and unsets the reactive owner the panic left current. The harness
  (0.3.80) catches a panic's trap and runs the next test in the same wasm
  instance, so the panicking test's `Page` never drops, and a registry of
  live pages could not tell it from a live one. The hook removes nothing
  itself because a panic in an event handler is only logged, and the test
  goes on reading its page. Any read or action after the panic shows the
  test went on and clears the note, so that test keeps its pages across a
  later `mount`. (A first version marked the containers in the hook, and
  the surviving test's next `mount` removed its own page.) The dead
  test's component is not unmounted: a trap can leave a reactive lock
  held, and std's wasm `RwLock` aborts on a second lock, which would end
  the next test with no message. An exception a browser API throws is not
  a panic, and leaves its container in place.
- Decided 2026-12-01: `type_text` fires `change` straight after `input`,
  where a browser waits for the field to be committed; `check` clicks the
  box, so the browser fires `click`, `input`, and `change` itself; and
  `press` fires `keydown` and `keyup` with no default action, so a test of
  what Enter does to text being typed stays end to end.
- Decided 2026-12-04: an action that changes nothing fires what a browser
  would. `choose` on the option already chosen fires nothing, as `check`
  on a checked box does, and `type_text` of the text the field holds fires
  `input` without `change`. `choose` leaves its option the only one
  chosen in a `multiple` select, as a plain click does, and `type_text`
  stops at `maxlength`. `press` sets `key` and leaves `code` and `keyCode`
  unset: theoria's handlers read `key`, and a table from key to code is a
  helper no consumer has asked for.
- Each action fires named events rather than replaying a browser's whole
  sequence (no pointer events, no focus changes between keys).
- The runner must be the wasm-bindgen version `Cargo.lock` records, or it
  refuses the test binary. It also takes the first driver it finds
  (geckodriver, safaridriver, then chromedriver), so the script names the
  one `--browser` asks for.
