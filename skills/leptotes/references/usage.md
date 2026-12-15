# leptotes usage

## The native lane (any target but wasm32)

- `dom<F, V>(view_fn: F) -> Dom` where `F: FnOnce() -> V, V:
  RenderHtml`: the view's SSR HTML, built inside a fresh `Owner`, parsed
  for querying. Build the view inside the closure; one built before the
  call creates its signals and context outside the owner.
- `Dom::root() -> Element`: the one top-level element, a component's
  root. Panics, printing the markup, if there is none or more than one;
  top-level text beside it is not counted.
- `Dom::classes_without_a_rule(css: &str) -> Vec<&str>`: every class name
  carried by an element in the `Dom` that appears in no selector of `css`,
  sorted and deduplicated. Parses the stylesheet's rules (including
  compound selectors, pseudo-classes, functional pseudo-classes, nested
  rules, and rules inside at-rules such as `@layer` and `@media`) and
  ignores comments, strings, declaration values, attribute selectors, and
  elements inside `<template>`.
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

## The browser lane (`leptotes::browser`, wasm32 only)

- `async fn mount<F, V>(view_fn: F) -> Page` where `F: FnOnce() -> V + 'static,
  V: IntoView + 'static`: mounts the view into a fresh container in the
  page's `<body>` and waits for the first render's microtasks to settle.
  Dropping the `Page` unmounts it and removes the container. A `Page`
  prints as its live markup.
- `Page` has `root`, `count`, `find`, `find_all`, `texts`,
  `text_contents`, and `attrs`, and an `Element` has all but `root`, as
  in the native lane, with two differences: `attrs` returns
  `Vec<Option<String>>`, and the browser's `querySelectorAll` answers the
  selector, so any selector the browser supports works. A `Page`'s
  queries see only what it mounted.
- `Element` is a handle on a live node: `Clone`, not `Copy`. Everything
  but printing it panics once the node is no longer in the page.
- `Element::text() -> String` and `text_content() -> String`: as in the
  native lane, read from the live node.
- `Element::attr(name) -> Option<String>`. An input's `value` attribute
  does not follow what is typed; read that with `value()`.
- `Element::value() -> String`: the current value of an `<input>`,
  `<textarea>`, or `<select>`. A checkbox or radio button gives its
  `value` (`on` by default), not whether it is checked. Panics on any
  other element.
- `Element::style(property) -> Option<String>`: the property as the
  element's inline style object holds it, without `!important`. A
  longhand answers from a shorthand, a value reads as the browser
  serializes it, and a value the browser rejects is not set.
- The actions are `async`, and each awaits Leptos's reaction after
  firing:
  - `click()`: `HTMLElement.click()`. Panics on an element that is not
    an HTML element (an SVG one, say).
  - `type_text(text)`: replaces the value of an `<input>` or
    `<textarea>`, then fires `input` and `change`. No `change` if the
    field holds what it held. The browser takes the value as a user's:
    a range clamps it, a number box reads what is not a number as empty,
    and the text stops at `maxlength`. Panics on a field a user does not
    type into (a checkbox, a file input) and on a read-only one.
  - `choose(value)`: leaves the `<select>`'s option with that value the
    only one chosen, in a `multiple` select too, then fires `input` and
    `change`. Nothing fires if it already was. Panics if no enabled
    option has the value, leaving the `<select>` as it was.
  - `check()`: clicks a checkbox or radio button that is not checked
    (`click`, `input`, `change`). One already checked is left alone and
    fires nothing. Panics if a click handler keeps it unchecked.
  - `blur()`: fires `blur`, then `focusout`, which bubbles. It moves no
    focus.
  - `press(key)`: fires `keydown`, then `keyup`, for a
    `KeyboardEvent.key` such as `Enter` or `a`, with no default action.
    `code` is empty and `keyCode` is 0.
  - `dispatch(name)`: fires a bubbling `Event` named `name`, with no
    default action (for controls whose native click opens a picker, such
    as `<input type="color">`, or custom events).
- Every action panics on a disabled element, printing it.
- After a test panics, the next `mount` removes the containers it finds
  in the document. The panicking test's component is not unmounted, so
  an effect, a timer, or a window listener it set keeps running.
