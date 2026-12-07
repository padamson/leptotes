# Changelog

All notable changes to this project are documented here.
The format is based on [Keep a Changelog](https://keepachangelog.com/).

## [Unreleased]

### Added
- `render`: build a Leptos view inside a fresh reactive owner and return its SSR HTML string, hydration markers included
- `dom`, `Dom`, and `Element`: render a view and query its HTML by CSS selector (`count`, `find`, `find_all`, `texts`, `text_contents`, `attrs`), reading an element's text with the hydration markers left out; `attrs` gives `None` for a match without the attribute, so its list lines up with the matches
- `Dom::root`: a component's one root element
- `Element::text_content`: an element's text with its whitespace kept, for a `<pre>` or a `<style>`
- `Element::style`: one property's declared value from the `style` attribute, an earlier `!important` declaration over a later plain one
- `browser` (wasm32 builds only): mount a component in a real browser under `wasm-bindgen-test` and act on it; `mount` gives a `Page`, with the native lane's queries (`root`, `count`, `find`, `find_all`, `texts`, `text_contents`, `attrs`), and an `Element` has all of them but `root`, with `text`, `text_content`, `attr`, `style`, `value` (an input's current value), and the actions `click`, `type_text`, `choose`, `check`, `blur`, and `press`, each firing the events its doc names and then awaiting Leptos's reaction. `attr`, `attrs`, and `style` give owned `String`s, and `style` reads the browser's style object, so a longhand answers from a shorthand and a value reads as the browser serializes it. An `Element` is a live handle that is `Clone` and not `Copy`, and it panics once its element is no longer in the page. A test that panics leaves no container behind for the next: the next `mount` removes it. An action panics on a control a user could not act on: one that is disabled, a read-only field for `type_text`, or a disabled option for `choose`
- The `leptotes` agent skill, for writing and reviewing component tests in either lane: `npx skills add padamson/leptotes`

[Unreleased]: https://github.com/padamson/leptotes/commits/main
