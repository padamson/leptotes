//! Component tests for Leptos, in two lanes. The target picks the lane.
//!
//! `leptotes` (Greek λεπτότης, "fineness, delicacy") renders a Leptos view to an
//! HTML string under a fresh reactive owner, so that fast, native unit tests can
//! assert on a component with no browser. Where a test needs a live DOM, a wasm32
//! build mounts the component in a real browser under `wasm-bindgen-test` and
//! acts on it. Both are the cheap inner-loop complement to
//! [`playwright-rs`](https://docs.rs/playwright-rs) end-to-end tests.
//!
//! # The native lane
//!
//! A build for any target but wasm32 has `render` and `dom`. `render` gives
//! the view's SSR HTML:
//!
//! ```
//! use leptos::prelude::*;
//!
//! let html = leptotes::render(|| view! { <p>"hello"</p> });
//! assert_eq!(html, "<p>hello</p>");
//! ```
//!
//! `dom` renders the same way and parses the HTML, so a test can query it
//! by CSS selector:
//!
//! ```
//! use leptos::prelude::*;
//!
//! let dom = leptotes::dom(|| view! {
//!     <select>
//!         <option value="dev">"dev"</option>
//!         <option value="0.14.0" selected>"v0.14.0"</option>
//!     </select>
//! });
//! assert_eq!(dom.attrs("option", "value"), [Some("dev"), Some("0.14.0")], "{dom}");
//! assert_eq!(dom.find("option[selected]").text(), "v0.14.0", "{dom}");
//! ```
//!
//! Both see the first render only.
//!
//! # The browser lane
//!
//! A wasm32 build has the `browser` module in their place. `browser::mount`
//! puts a component in the page and gives a `Page`, which has `dom`'s
//! queries. An element found there has the actions `click`, `type_text`,
//! `choose`, `check`, `blur`, `press`, and `dispatch`. Each fires its
//! events and awaits Leptos's reaction, so the test's next line reads the
//! page as it then is.
//!
//! The module's own page has an example. It is in the wasm32 build of these
//! docs (on docs.rs, `wasm32-unknown-unknown` in the platform menu). The
//! README lists what a crate needs to run the lane.

#[cfg(target_arch = "wasm32")]
pub mod browser;
mod common;
#[cfg(not(target_arch = "wasm32"))]
mod dom;

#[cfg(not(target_arch = "wasm32"))]
pub use dom::{Dom, Element, dom, render};
