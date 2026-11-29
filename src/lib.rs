//! Minimal component testing for Leptos.
//!
//! `leptotes` (Greek λεπτότης, "fineness, delicacy") renders a Leptos view to an
//! HTML string under a fresh reactive owner, so that fast, native unit tests can
//! assert on a component with no browser. Where a test needs a live DOM, a wasm32
//! build's `browser` module mounts the component in a real browser under
//! `wasm-bindgen-test` and acts on it. Both are the cheap inner-loop complement
//! to [`playwright-rs`](https://docs.rs/playwright-rs) end-to-end tests.
//!
//! The rest of this page is the native lane.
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

#[cfg(target_arch = "wasm32")]
pub mod browser;
mod common;
#[cfg(not(target_arch = "wasm32"))]
mod dom;

#[cfg(not(target_arch = "wasm32"))]
pub use dom::{Dom, Element, dom, render};
