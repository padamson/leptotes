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
- `browser` (wasm32 builds only): mount a component in a real browser under `wasm-bindgen-test` and act on it; `mount` gives a `Page`, whose `find` gives an `Element` with `text` and `click`

[Unreleased]: https://github.com/padamson/leptotes/commits/main
