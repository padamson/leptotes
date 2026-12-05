# leptotes — plan

Testing-Library-style component testing for Leptos: render a component to HTML
under a reactive owner and assert on it, **natively** (no browser); and, where a
test needs a live DOM, mount the component in a headless browser under
`wasm-bindgen-test` and act on it. The fast inner-loop complement to the
playwright-rs e2e gate.

## Demand-driven (the governing rule)

leptotes helpers are **pulled by need, not built speculatively**: a new capability
lands only when an **slp or theoria** component test needs it. This backlog is a
holding pen.

## Decisions (locked)

- **Renders via Leptos `ssr`** (`Owner` + `RenderHtml::to_html()`). Native, fast.
- **Not a test runner** — `cargo nextest` / `cargo test` is the runner (the
  Vitest/Jest analog). leptotes is the Testing-Library analog: render + assert.
- **Two lanes in one crate, picked by the target.** A native build has `render`
  and `dom` (Leptos `ssr`); a wasm32 build has `browser` (Leptos `csr`), which
  mounts one component with `leptos::mount::mount_to` and acts on it (`click`,
  `type_text`, …). There is no jsdom for Rust/wasm, so the browser lane runs
  in real browsers: Chrome, Firefox, and Safari. One crate rather than a sibling `leptotes-browser`, so
  consumers keep one version and one dependency line. Decided 2026-11-29.
- **Complements, doesn't replace, playwright.** Layout, visibility, and
  journeys across pages stay with playwright-rs.
- **Framework-only:** no dependency on any consumer.
- **One Leptos minor per leptotes minor.** `RenderHtml` is in `render`'s
  signature, so Leptos is a public dependency. A range across two minors
  (`>=0.8, <0.10`) lets Cargo resolve one Leptos for leptotes and another
  for the consumer, and the view then fails to compile; the Cargo book
  warns against it ("SemVer compatibility" in the resolver chapter).
  leptotes 0.1 takes Leptos 0.8, and the first leptotes minor after Leptos
  0.9 ships takes 0.9. Decided 2026-11-27, with 0.9 at `0.9.0-rc1`.

## Backlog

The story catalog and one sliced doc per story are the **single source of
truth** in [`docs/stories/`](stories/README.md) — this overview does not repeat
them. Stories are pulled on demand (see the rule above); the index marks status
and the "pull when…" trigger for each.

## Testing-Library parity roadmap

Where leptotes should head to approach the JS testing stack's value, prioritized
for a **solo dev unit-testing a few Leptos components**. From a 2026 deep-research
pass over Testing Library + jest-dom docs; priorities/feasibility are engineering
judgment for the Rust/Leptos/WASM context.

**The load-bearing boundary.** leptotes's native lane tests the **SSR HTML
string** (parse + query); it has no live DOM, no layout/CSS computation, and no
event loop. Its browser lane has a live DOM and events, on one mounted
component. So JS-testing capabilities split three ways:

- **Native (leptotes's lane — parse the SSR HTML and assert):** element queries by
  CSS selector and by **ARIA role** (implicit roles like `button`/`link`/`heading`
  are computable from the parsed tree); `get`/`query` semantics (throw-on-miss vs
  return-`Option`); and the *static* jest-dom matchers — `in_document`/exists,
  `has_attribute`, `has_class`, `has_text`, `contains_element`, element counts.
- **Browser lane (leptotes's `browser`, wasm32 only):** **user-event**
  interaction on one mounted component and the reactivity that follows it,
  queried with the native lane's names. (Backlog **D8**, done.)
- **Browser-only (NOT leptotes — belongs in the playwright-rs e2e):** `toBeVisible`
  / `toHaveStyle` (need layout + computed CSS); `findBy` async retries
  (presume a DOM that changes on its own); and journeys across pages.
- **Runner layer:** `cargo nextest` already is the runner (the Vitest/Jest
  analog); leptotes does not and should not provide one.

### Tier 1 — replace brittle substring matching (native)
- **CSS-selector query API** — a parsed `Dom` with `count`/`find`/`find_all`/
  `texts`/`attrs` by selector, instead of `count(&html, "<line")`. The foundation
  everything else builds on. (Backlog **D4**, done.)
- **jest-dom-style assertions** — ergonomic helpers with readable failures:
  `assert_in_document`, `has_attribute`, `has_class`, `has_text`, `count`. Cheap
  once the `Dom` exists. (Backlog **D3**.)

### Tier 2 — accessibility-aligned queries (native, more effort)
- **Role-based queries** (`by_role(role, name)`) — Testing Library's *top* query
  ("test like a user"); feasible natively from a minimal implicit-role map
  (`button`, `link`, `heading`, `textbox`, `checkbox`, …). Full ARIA
  accessible-name computation is complex — start with common roles. Highest
  *quality* signal (tests resemble real use + nudge accessible markup).

### Tier 3 — nice-to-have (native)
- **Snapshot testing** — golden HTML files with an update flag. (Backlog **D6**.)

### Explicitly out of scope (the e2e layer's job)
Visibility/layout assertions, `findBy` async, and journeys across pages —
covered by `slp-e2e` / `theoria-e2e` (playwright-rs), not leptotes. leptotes
stays the fast layer: render and assert structure natively, or mount one
component in a browser and act on it.

Sources: testing-library.com/docs (queries/about, byrole), github.com/testing-library/jest-dom.
