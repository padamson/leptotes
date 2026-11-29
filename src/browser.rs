//! Mount a component in the browser and act on it.

use std::any::Any;
use std::fmt;

use leptos::mount::mount_to;
use leptos::prelude::*;
use web_sys::wasm_bindgen::JsCast;

use crate::common::{collapse_whitespace, not_exactly_one};

/// Mount the view `view_fn` builds into a fresh container in the page's
/// `<body>`, where a test can act on it.
///
/// # Panics
///
/// If the page has no `<body>` to mount into.
#[must_use = "dropping the Page unmounts the component"]
pub fn mount<F, V>(view_fn: F) -> Page
where
    F: FnOnce() -> V + 'static,
    V: IntoView + 'static,
{
    let document = web_sys::window()
        .and_then(|window| window.document())
        .expect("leptotes: no document to mount into");
    let container: web_sys::HtmlElement = document
        .create_element("div")
        .expect("leptotes: cannot create a container")
        .unchecked_into();
    document
        .body()
        .expect("leptotes: no <body> to mount into")
        .append_child(&container)
        .expect("leptotes: cannot append the container");
    let unmount = mount_to(container.clone(), view_fn);
    Page {
        container,
        _unmount: Box::new(unmount),
    }
}

/// A mounted component. It prints as the container's live markup, so
/// `"{page}"` makes a failure message show what the page shows. Dropping it
/// unmounts the component and removes its container.
pub struct Page {
    container: web_sys::HtmlElement,
    _unmount: Box<dyn Any>,
}

impl Page {
    /// The one element that matches `selector`.
    ///
    /// # Panics
    ///
    /// Unless exactly one element matches, naming the selector and the
    /// number found and printing the page's markup; or if the browser
    /// rejects `selector`.
    #[must_use]
    #[track_caller]
    pub fn find(&self, selector: &str) -> Element {
        let found = match self.container.query_selector_all(selector) {
            Ok(found) => found,
            Err(error) => {
                panic!("leptotes: the browser rejects the selector `{selector}`: {error:?}")
            }
        };
        match (found.length(), found.item(0)) {
            (1, Some(only)) => Element(only.unchecked_into()),
            (count, _) => not_exactly_one(
                format_args!("element matching `{selector}`"),
                count as usize,
                &self.to_string(),
            ),
        }
    }
}

impl Drop for Page {
    fn drop(&mut self) {
        self.container.remove();
    }
}

impl fmt::Display for Page {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.container.inner_html())
    }
}

/// One element of a [`Page`].
pub struct Element(web_sys::Element);

impl Element {
    /// The element's text content with HTML whitespace trimmed and collapsed
    /// to single spaces, as the native lane's `Element::text` reads it.
    #[must_use]
    pub fn text(&self) -> String {
        collapse_whitespace(&self.0.text_content().unwrap_or_default())
    }

    /// Click the element, as `HTMLElement.click()` does, then let Leptos
    /// react.
    ///
    /// # Panics
    ///
    /// If the element is not an HTML element (an SVG one, say), printing it.
    pub async fn click(&self) {
        let Some(element) = self.0.dyn_ref::<web_sys::HtmlElement>() else {
            panic!(
                "leptotes: cannot click a non-HTML element: {}",
                self.0.outer_html()
            )
        };
        element.click();
        leptos::task::tick().await;
    }
}
