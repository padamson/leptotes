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
  - [ ] `find_all`, `count`, `texts`, `text_contents`, `attrs`, and on an
        `Element` `text_content`, `attr`, `style`, and the same queries
  - [ ] `Element::value`, an input's current value, which its `value`
        attribute does not follow after typing
  - [ ] the text and `style` logic shared with the native lane, so the
        two cannot drift
- **D8.2 — actions**
  - [ ] `type_text`, `choose`, `check`, `blur`, and `press`, each firing
        the events its doc names, then awaiting Leptos's reaction
  - [ ] a Safari entry in the CI matrix, on macos-latest, since activation
        and focus are where the engines differ (Safari does not focus a
        clicked button)
- **D8.3 — docs and hand-off**
  - [ ] the README, the crate doc, and the skill describe both lanes

## Notes / refs

- Decided 2026-11-29: one crate, with the target picking the lane, over a
  sibling crate; the lane runs in Chrome and Firefox in the pre-commit
  hook as well as CI (Safari from D8.2, in CI); and
  `src/browser.rs` is excluded from mutation testing, since cargo-mutants
  builds natively and no native test can reach it.
- Each action fires named events rather than replaying a browser's whole
  sequence (no pointer events, no focus changes between keys).
- The runner must be the wasm-bindgen version `Cargo.lock` records, or it
  refuses the test binary. It also takes the first driver it finds
  (geckodriver, safaridriver, then chromedriver), so the script names the
  one `--browser` asks for.
