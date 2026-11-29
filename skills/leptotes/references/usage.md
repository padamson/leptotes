# leptotes usage

- `dom<F, V>(view_fn: F) -> Dom` where `F: FnOnce() -> V, V:
  RenderHtml`: the view's SSR HTML, built inside a fresh `Owner`, parsed
  for querying. Build the view inside the closure; one built before the
  call creates its signals and context outside the owner.
- `Dom::root() -> Element`: the one top-level element, a component's
  root. Panics, printing the markup, if there is none or more than one;
  top-level text beside it is not counted.
- `Dom` and `Element` share six queries by CSS selector, in document
  order; an `Element`'s see only its descendants:
  - `count(sel) -> usize`
  - `find(sel) -> Element`: panics unless exactly one element matches,
    naming the selector and the number found and printing the markup as
    parsed.
  - `find_all(sel) -> Vec<Element>`
  - `texts(sel) -> Vec<String>`: each match's `text()`.
  - `text_contents(sel) -> Vec<String>`: each match's `text_content()`.
  - `attrs(sel, name) -> Vec<Option<&str>>`: each match's value of
    `name`, `None` where a match lacks it, so the list lines up with
    `find_all(sel)`. Put the attribute in the selector (`a[href]`) to
    read only the matches that have it.
- `Element::text_content() -> String`: its `textContent`, whitespace
  kept (adjacent elements join with nothing between), the `<!>` markers
  left out. For a `<pre>` or a `<style>`. It is what a browser's parser
  yields: a newline directly after `<pre>` or `<textarea>` is dropped, CR
  and CRLF become LF, and entities are decoded except in an HTML `<style>`
  or `<script>` (one inside an `<svg>` is decoded).
- `Element::text() -> String`: `text_content()` with whitespace trimmed
  and collapsed. A non-breaking space stays.
- `:scope > *` selects the top-level elements of a `Dom`, or the children
  of an `Element`. A whole document's top level is what its `<head>` and
  `<body>` held.
- `Element::attr(name) -> Option<&str>`.
- `Element::style(property) -> Option<&str>`: one property's declared
  value from the `style` attribute. The last declaration wins, unless an
  earlier one is `!important`; `!important` is left out; the name matches
  in any case (a custom property's `--name` only in its own); and
  Leptos's trailing `;` is not part of it. A declaration a browser drops
  (no value, or a `!` before its end) is skipped. A shorthand neither
  answers for its longhands nor resets them.
- An `Element`'s queries do not see the element itself. It prints as its
  own markup, serialized again, so a `<!>` marker prints as `<!---->`.
- Every query panics on a selector scraper does not implement, naming
  it. That includes state pseudo-classes (`:checked`, `:disabled`,
  `:hover`) and pseudo-elements; select on the attribute (`[checked]`).
- The fragment is parsed as a `<template>`'s contents: a bare `<tr>` or
  `<td>` keeps its tags, and a `<table>` gets a `<tbody>`, so select
  `table tr`, not `table > tr`.
- A fragment whose first element only SVG has (`<g>`, `<line>`,
  `<marker>`) is parsed as an `<svg>`'s contents, keeping `<image>` and
  camelCase attributes. One that starts with `<a>`, `<script>`, `<style>`,
  or `<title>` is parsed as HTML; wrap it in an `<svg>`.
- A whole document loses its `<html>`, `<head>`, and `<body>` tags.
- Queries and the text methods skip what is inside a `<template>` element.
- `render<F, V>(view_fn: F) -> String`: the SSR HTML string itself,
  `<!>` hydration markers included, for an exact comparison where none
  appears. `Dom::parse(html: &str) -> Dom` parses such a string; a `Dom`
  prints as the HTML it was parsed from.
