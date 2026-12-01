//! Mount a component in the browser and act on it.
//!
//! The queries take a CSS selector, as the native lane's do, and the
//! browser's own `querySelectorAll` answers them, so a selector the browser
//! supports works here whether or not the native lane supports it. The
//! browser matches a selector against the whole document, so one that names
//! something above the component (`html`, `body`, `:root`) can answer
//! differently here than in the native lane, whose document is the
//! component alone under an `html` root.

use std::any::Any;
use std::fmt;

use leptos::mount::mount_to;
use leptos::prelude::*;
use web_sys::wasm_bindgen::JsCast;

use crate::common::{TOP_LEVEL, collapse_whitespace, the_match, the_root};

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
    // A tag no component's selector names, so that `div p` does not match
    // a top-level `<p>` through the container.
    let container: web_sys::HtmlElement = document
        .create_element("leptotes-page")
        .expect("leptotes: cannot create a container")
        .unchecked_into();
    document
        .body()
        .expect("leptotes: no <body> to mount into")
        .append_child(&container)
        .expect("leptotes: cannot append the container");
    let unmount = mount_to(container.clone(), view_fn);
    Page {
        container: Element(container.into()),
        _unmount: Box::new(unmount),
    }
}

/// A mounted component. Its queries see only what it mounted. It prints as
/// the container's live markup, so `"{page}"` makes a failure message show
/// what the page shows. Dropping it unmounts the component and removes its
/// container.
///
/// A test that panics does not drop its `Page`, and the tests after it run
/// in the same document. Their queries do not see what it left, but an
/// `id`, a `<label for>`, and a radio group's `name` are document-wide.
pub struct Page {
    container: Element,
    _unmount: Box<dyn Any>,
}

impl Page {
    /// The one top-level element: a component's root.
    ///
    /// # Panics
    ///
    /// Unless exactly one element is at the top level, printing the page's
    /// markup.
    #[must_use]
    #[track_caller]
    pub fn root(&self) -> Element {
        the_root(self.container.find_all(TOP_LEVEL), || self.to_string())
    }

    /// How many elements match `selector`.
    ///
    /// # Panics
    ///
    /// If the browser rejects `selector`.
    #[must_use]
    #[track_caller]
    pub fn count(&self, selector: &str) -> usize {
        self.container.count(selector)
    }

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
        the_match(self.container.find_all(selector), selector, || {
            self.to_string()
        })
    }

    /// Every element that matches `selector`, none included.
    ///
    /// # Panics
    ///
    /// If the browser rejects `selector`.
    #[must_use]
    #[track_caller]
    pub fn find_all(&self, selector: &str) -> Vec<Element> {
        self.container.find_all(selector)
    }

    /// The [text](Element::text) of each element that matches `selector`.
    ///
    /// # Panics
    ///
    /// If the browser rejects `selector`.
    #[must_use]
    #[track_caller]
    pub fn texts(&self, selector: &str) -> Vec<String> {
        self.container.texts(selector)
    }

    /// The value of attribute `name` on each element that matches
    /// `selector`, `None` for a match without it.
    ///
    /// # Panics
    ///
    /// If the browser rejects `selector`.
    #[must_use]
    #[track_caller]
    pub fn attrs(&self, selector: &str, name: &str) -> Vec<Option<String>> {
        self.container.attrs(selector, name)
    }

    /// The [text content](Element::text_content) of each element that
    /// matches `selector`.
    ///
    /// # Panics
    ///
    /// If the browser rejects `selector`.
    #[must_use]
    #[track_caller]
    pub fn text_contents(&self, selector: &str) -> Vec<String> {
        self.container.text_contents(selector)
    }
}

impl Drop for Page {
    fn drop(&mut self) {
        self.container.0.remove();
    }
}

impl fmt::Display for Page {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.container.0.inner_html())
    }
}

/// One element of a [`Page`], live: it reads what the element holds when
/// asked. Its queries see only its descendants, not the element itself. It
/// prints as its own current markup. A clone is a second handle on the same
/// element.
///
/// Once the element is no longer in the page (a re-render replaced it, or
/// its `Page` was dropped), everything but printing it panics. Call `find`
/// again for a handle on the element the page shows now.
#[derive(Clone)]
pub struct Element(web_sys::Element);

impl Element {
    #[track_caller]
    fn live(&self) -> &web_sys::Element {
        assert!(
            self.0.is_connected(),
            "leptotes: the element is no longer in the page: {self}"
        );
        &self.0
    }

    /// The element's [`text_content`](Self::text_content) with HTML
    /// whitespace trimmed and collapsed to single spaces, as the native
    /// lane's `Element::text` reads it.
    ///
    /// # Panics
    ///
    /// If the element is no longer in the page.
    #[must_use]
    #[track_caller]
    pub fn text(&self) -> String {
        collapse_whitespace(&self.text_content())
    }

    /// The element's text as the DOM's `textContent` reads it, with its
    /// whitespace kept.
    ///
    /// # Panics
    ///
    /// If the element is no longer in the page.
    #[must_use]
    #[track_caller]
    pub fn text_content(&self) -> String {
        self.live().text_content().unwrap_or_default()
    }

    /// The value of attribute `name`, or `None` if the element lacks it.
    /// An input's attribute does not follow what is typed into it; read
    /// that with [`value`](Self::value).
    ///
    /// # Panics
    ///
    /// If the element is no longer in the page.
    #[must_use]
    #[track_caller]
    pub fn attr(&self, name: &str) -> Option<String> {
        self.live().get_attribute(name)
    }

    /// The value of CSS property `property` as the element's inline style
    /// holds it, without `!important`, or `None` if it is not set there.
    ///
    /// It asks the browser's style object, which is where Leptos's
    /// `style:` directive writes, and the native lane's `style` parses the
    /// attribute instead. So here a longhand answers from a shorthand
    /// (`padding` for `padding-left`), a value comes back as the browser
    /// serializes it (`#ff0000` as `rgb(255, 0, 0)`), and a value the
    /// browser rejects is not set. A custom property declared with no value
    /// (`--x:;`) gives `Some("")`, as it does natively. An element outside
    /// HTML, SVG, and `MathML` has no style object, so it gives `None`.
    ///
    /// # Panics
    ///
    /// If the element is no longer in the page.
    #[must_use]
    #[track_caller]
    pub fn style(&self, property: &str) -> Option<String> {
        let element = self.live();
        let style = if let Some(element) = element.dyn_ref::<web_sys::HtmlElement>() {
            element.style()
        } else if let Some(element) = element.dyn_ref::<web_sys::SvgElement>() {
            element.style()
        } else {
            element.dyn_ref::<web_sys::MathMlElement>()?.style()
        };
        let value = style.get_property_value(property).ok()?;
        // The browser answers `""` both for a property that is not set and
        // for one set to nothing, and lists only the second.
        let set =
            !value.is_empty() || (0..style.length()).any(|index| style.item(index) == property);
        set.then_some(value)
    }

    /// The current value of an `<input>`, `<textarea>`, or `<select>`: what
    /// was typed or chosen, which the `value` attribute does not follow. A
    /// checkbox or radio button gives its `value` (`on` by default), not
    /// whether it is checked.
    ///
    /// # Panics
    ///
    /// If the element is none of the three, printing it; or if it is no
    /// longer in the page.
    #[must_use]
    #[track_caller]
    pub fn value(&self) -> String {
        let element = self.live();
        if let Some(input) = element.dyn_ref::<web_sys::HtmlInputElement>() {
            input.value()
        } else if let Some(textarea) = element.dyn_ref::<web_sys::HtmlTextAreaElement>() {
            textarea.value()
        } else if let Some(select) = element.dyn_ref::<web_sys::HtmlSelectElement>() {
            select.value()
        } else {
            panic!("leptotes: `value` reads an <input>, <textarea>, or <select>, not: {self}")
        }
    }

    /// How many of the element's descendants match `selector`.
    ///
    /// # Panics
    ///
    /// If the browser rejects `selector`, or the element is no longer in
    /// the page.
    #[must_use]
    #[track_caller]
    pub fn count(&self, selector: &str) -> usize {
        self.find_all(selector).len()
    }

    /// The one descendant that matches `selector`.
    ///
    /// # Panics
    ///
    /// Unless exactly one descendant matches, naming the selector and the
    /// number found and printing this element's markup; or if the browser
    /// rejects `selector`, or the element is no longer in the page.
    #[must_use]
    #[track_caller]
    pub fn find(&self, selector: &str) -> Element {
        the_match(self.find_all(selector), selector, || self.to_string())
    }

    /// Every descendant that matches `selector`, none included.
    ///
    /// # Panics
    ///
    /// If the browser rejects `selector`, or the element is no longer in
    /// the page.
    #[must_use]
    #[track_caller]
    pub fn find_all(&self, selector: &str) -> Vec<Element> {
        let found = match self.live().query_selector_all(selector) {
            Ok(found) => found,
            Err(error) => {
                panic!("leptotes: the browser rejects the selector `{selector}`: {error:?}")
            }
        };
        (0..found.length())
            .filter_map(|index| found.item(index))
            .map(|node| Element(node.unchecked_into()))
            .collect()
    }

    /// The [text](Element::text) of each descendant that matches `selector`.
    ///
    /// # Panics
    ///
    /// If the browser rejects `selector`, or the element is no longer in
    /// the page.
    #[must_use]
    #[track_caller]
    pub fn texts(&self, selector: &str) -> Vec<String> {
        self.find_all(selector).iter().map(Element::text).collect()
    }

    /// The value of attribute `name` on each descendant that matches
    /// `selector`, `None` for a match without it.
    ///
    /// # Panics
    ///
    /// If the browser rejects `selector`, or the element is no longer in
    /// the page.
    #[must_use]
    #[track_caller]
    pub fn attrs(&self, selector: &str, name: &str) -> Vec<Option<String>> {
        self.find_all(selector)
            .iter()
            .map(|element| element.attr(name))
            .collect()
    }

    /// The [text content](Element::text_content) of each descendant that
    /// matches `selector`.
    ///
    /// # Panics
    ///
    /// If the browser rejects `selector`, or the element is no longer in
    /// the page.
    #[must_use]
    #[track_caller]
    pub fn text_contents(&self, selector: &str) -> Vec<String> {
        self.find_all(selector)
            .iter()
            .map(Element::text_content)
            .collect()
    }

    /// Click the element, as `HTMLElement.click()` does, then let Leptos
    /// react.
    ///
    /// # Panics
    ///
    /// If the element is not an HTML element (an SVG one, say), printing it;
    /// or if it is no longer in the page, where a click would reach nothing.
    pub async fn click(&self) {
        let Some(element) = self.live().dyn_ref::<web_sys::HtmlElement>() else {
            panic!("leptotes: cannot click a non-HTML element: {self}")
        };
        element.click();
        leptos::task::tick().await;
    }
}

impl fmt::Display for Element {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0.outer_html())
    }
}

impl fmt::Debug for Element {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Element").field(&self.to_string()).finish()
    }
}
