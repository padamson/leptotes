# D4 — Query the SSR output by CSS selector

*Pulled by: pyle's version bar, hero, and landing-page tests, and theoria's
controls and story-nav tests, which each parse the HTML by hand (option
values in order, the text of a link, a subtree by class) or count substrings
that also match unrelated text (`count(&html, "active")`).*

## Story

As a Leptos developer, I want to ask for elements by CSS selector and read
their text and attributes, so that a component test states what it checks
and fails with the markup in front of me.

## Vertical slices

- **D4.0 — `Dom` and its queries**
  - [x] `dom(|| view! { … })` renders as `render` does and parses the HTML
  - [x] `count`, `find` (exactly one match or a panic that prints the HTML),
        and `find_all`, in document order
  - [x] `texts` and `attrs` for lists of values
  - [x] `Element::text` without hydration markers, entities decoded,
        whitespace collapsed; `Element::attr`
  - [x] an `Element`'s queries see only its descendants
- **D4.1 — the root element and text with its whitespace** (pulled by pyle's
  landing-page frame and its theme playground)
  - [x] `:scope > *` selects the top-level elements, so
        `dom.find(":scope > *")` is a component's one root
  - [x] `Element::text_content` keeps whitespace, and `text` collapses it
  - [x] both leave out the `<!>` markers, also in a `<style>`, `<script>`,
        or `<textarea>`, where the parser reads a marker as text
- **D4.2 — what theoria and pyle hit on adopting `Dom`** (pulled by
  theoria's controls and story-nav tests and pyle's version bar, hero,
  landing page, and stylesheet tests)
  - [x] `attrs` keeps a `None` in place of a match without the attribute,
        so a positional claim (`[None, Some("page")]`) is one query
  - [x] `text_contents` beside `texts`
  - [x] `Dom::root()`, which panics on an empty render as on two roots
  - [x] `Element::style(property)`, the declared value with an earlier
        `!important` over a later plain one, so Leptos's trailing `;` is
        not part of the value
  - [x] the free `count(haystack, needle)` removed before 0.1.0: it read
        as the same tool as `Dom::count`, and `str::matches(..).count()`
        does the same for a stylesheet

## Notes / refs

- Parsed with scraper (html5ever and Servo's `selectors`), as a
  `<template>`'s contents rather than scraper's default `<body>`, so a bare
  `<tr>` or `<td>` keeps its tags; as an `<svg>`'s contents when the first
  element is one only SVG has, since slp renders SVG parts on their own;
  and with scripting off, so a `<noscript>`'s children are elements.
- The SVG context is a guess from the first tag's whole name, against a
  list of elements only SVG has. A fragment that starts with `<a>`,
  `<script>`, `<style>`, or `<title>`, or puts a bare SVG part after an
  HTML root, is parsed as HTML. If the guess fails a consumer again, an
  explicit `Dom::parse_svg` replaces it.
- Queries and the text methods skip a `<template>` element's contents, which
  scraper's traversals reach and a browser's do not.
- A whole document is not handled as one: its `<html>`, `<head>`, and
  `<body>` tags are dropped. A document parse is the fix when a test of an
  app shell needs them.
- The shape follows what bUnit, Testing Library, and Vitest share: a strict
  single-element query whose failure shows the markup, a scoped query, and
  normalized text. `texts` and `attrs` return one list per selector, as
  Floki's `attribute/3` does, but `attrs` keeps a slot for a match without
  the attribute, where Floki drops it.
- Next on this path: D3 (assertions with readable failures) is smaller now
  that `find` panics with the markup, and pyle's ask for it (an
  `assert_dom!` that supplies `"{dom}"` and diffs a large value) was
  declined for 0.1.0, since `pretty_assertions::assert_eq` already diffs.
  D7 (role queries) and a semantic markup comparison (bUnit's
  `MarkupMatches`) are candidates when a test needs them. D5 (re-render after a signal changes) needs a new handle that
  keeps the reactive owner alive, since `render` and `dom` drop it on
  return.
