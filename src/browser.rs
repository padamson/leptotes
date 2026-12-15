//! Mount a component in the browser and act on it.
//!
//! The queries take a CSS selector, as the native lane's do, and the
//! browser's own `querySelectorAll` answers them, so a selector the browser
//! supports works here whether or not the native lane supports it. The
//! browser matches a selector against the whole document, so one that names
//! something above the component (`html`, `body`, `:root`) can answer
//! differently here than in the native lane, whose document is the
//! component alone under an `html` root.
//!
//! A test is a `wasm-bindgen-test` test, in a file compiled for wasm32 only:
//!
//! ```no_run
//! use leptos::prelude::*;
//! use leptotes::browser::mount;
//! use wasm_bindgen_test::{wasm_bindgen_test, wasm_bindgen_test_configure};
//!
//! wasm_bindgen_test_configure!(run_in_browser);
//!
//! #[wasm_bindgen_test]
//! async fn a_typed_name_reaches_the_signal() {
//!     let name = RwSignal::new(String::new());
//!     let page = mount(move || {
//!         view! { <input on:input:target=move |ev| name.set(ev.target().value()) /> }
//!     })
//!     .await;
//!
//!     page.find("input").type_text("Ada").await;
//!
//!     assert_eq!(name.get_untracked(), "Ada", "{page}");
//! }
//! ```

use std::any::Any;
use std::fmt;
use std::sync::Once;
use std::sync::atomic::{AtomicBool, Ordering};

use leptos::mount::mount_to;
use leptos::prelude::*;
use web_sys::wasm_bindgen::JsCast;

use crate::common::{TOP_LEVEL, collapse_whitespace, the_match, the_root};

/// Mount the view `view_fn` builds into a fresh container in the page's
/// `<body>`, wait for the first render's microtasks to settle, and return
/// a [`Page`] a test can act on.
///
/// # Panics
///
/// If the page has no `<body>` to mount into.
pub async fn mount<F, V>(view_fn: F) -> Page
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
        .create_element(CONTAINER)
        .expect("leptotes: cannot create a container")
        .unchecked_into();
    note_panics();
    if PANICKED.swap(false, Ordering::Relaxed) {
        while let Ok(Some(left)) = document.query_selector(CONTAINER) {
            left.remove();
        }
        // The panic may have come inside `Owner::with`, which restores the
        // owner before it only on a return.
        if let Some(left) = Owner::current() {
            left.unset();
        }
    }
    document
        .body()
        .expect("leptotes: no <body> to mount into")
        .append_child(&container)
        .expect("leptotes: cannot append the container");
    let unmount = mount_to(container.clone(), view_fn);
    let page = Page {
        container: Element(container.into()),
        _unmount: Box::new(unmount),
    };
    react().await;
    page
}

const CONTAINER: &str = "leptotes-page";

// Set at a panic, and cleared by the next call that shows the test went on.
static PANICKED: AtomicBool = AtomicBool::new(false);

/// A panic in a test traps without dropping its `Page`, and the harness runs
/// the next test in the same document, so a hook in front of the harness's
/// notes the panic for the next `mount`, which removes the pages it finds.
/// The hook removes nothing itself, because a panic in an event handler does
/// not end the test, which goes on reading its page.
fn note_panics() {
    static INSTALLED: Once = Once::new();
    INSTALLED.call_once(|| {
        let next = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            PANICKED.store(true, Ordering::Relaxed);
            next(info);
        }));
    });
}

// A test that reads or acts on a page is still running, so the pages in the
// document are its own and the next `mount` keeps them.
fn went_on() {
    PANICKED.store(false, Ordering::Relaxed);
}

// Let Leptos react to what an action fired. A handler's panic is behind the
// action by now, and the test went on.
async fn react() {
    leptos::task::tick().await;
    went_on();
}

/// A mounted component. Its queries see only what it mounted. It prints as
/// the container's live markup, so `"{page}"` makes a failure message show
/// what the page shows. Dropping it unmounts the component and removes its
/// container.
///
/// A test that panics does not drop its `Page`, and the next test runs in
/// the same document, so the next `mount` after a panic removes the
/// containers it finds. The component itself is never unmounted: an effect,
/// a timer, or a listener it set on the window keeps running. A test that
/// survives a panic (one in an event handler, which the harness only logs)
/// keeps its pages, provided it reads or acts on one before it next calls
/// `mount`.
///
/// That needs leptotes's panic hook, installed at the first `mount`, which
/// a test that sets its own hook after that replaces. A failure that is not
/// a Rust panic (an exception a browser API throws) leaves the container in
/// place.
#[must_use = "dropping the Page unmounts the component"]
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
        went_on();
        assert!(
            self.0.is_connected(),
            "leptotes: the element is no longer in the page: {self}"
        );
        &self.0
    }

    // What a user can act on: in the page, and not disabled. `:disabled`
    // also covers a control that a disabled `<fieldset>` holds.
    fn actionable(&self, action: &str) -> &web_sys::Element {
        let element = self.live();
        assert!(
            !is_disabled(element),
            "leptotes: `{action}` cannot act on a disabled element: {self}"
        );
        element
    }

    fn writable(&self, read_only: bool) {
        assert!(
            !read_only,
            "leptotes: `type_text` cannot type into a read-only field: {self}"
        );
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
    /// If the element is not an HTML element (an SVG one, say) or is
    /// disabled, where a click does nothing, printing it; or if it is no
    /// longer in the page, where a click would reach nothing.
    pub async fn click(&self) {
        let Some(element) = self.actionable("click").dyn_ref::<web_sys::HtmlElement>() else {
            panic!("leptotes: cannot click a non-HTML element: {self}")
        };
        element.click();
        react().await;
    }

    /// Replace the value of an `<input>` or `<textarea>` with `text`, fire
    /// `input` and then `change` at it, and let Leptos react.
    ///
    /// The browser takes the value as it would a user's, so a range clamps
    /// it to its bounds and a number box reads what is not a number as
    /// empty, and the text stops at the field's `maxlength`. A browser
    /// fires `change` when the field is committed, on blur or Enter; here
    /// it follows `input` at once, unless the field holds what it held
    /// before.
    ///
    /// # Panics
    ///
    /// If the element is not a field a user types into (a checkbox or a
    /// file input, say), or is disabled or read-only, printing it; or if it
    /// is no longer in the page.
    pub async fn type_text(&self, text: &str) {
        let element = self.actionable("type_text");
        let changed = if let Some(input) = element
            .dyn_ref::<web_sys::HtmlInputElement>()
            .filter(|input| TEXT_INPUTS.contains(&input.type_().as_str()))
        {
            let kind = input.type_();
            // `readonly` does not apply to a range or a color.
            self.writable(input.read_only() && !matches!(kind.as_str(), "range" | "color"));
            let held = input.value();
            let limit = if LENGTH_LIMITED.contains(&kind.as_str()) {
                input.max_length()
            } else {
                NO_LIMIT
            };
            input.set_value(within(text, limit));
            input.value() != held
        } else if let Some(textarea) = element.dyn_ref::<web_sys::HtmlTextAreaElement>() {
            self.writable(textarea.read_only());
            let held = textarea.value();
            textarea.set_value(within(text, textarea.max_length()));
            textarea.value() != held
        } else {
            panic!("leptotes: `type_text` types into a text field, not: {self}")
        };
        dispatch(element, &event("input", false));
        if changed {
            dispatch(element, &event("change", false));
        }
        react().await;
    }

    /// Choose the option of a `<select>` whose value is `value`, fire
    /// `input` and then `change` at it, as a browser does when a user picks
    /// one, and let Leptos react. The option is left the only one chosen,
    /// in a `multiple` select too, as after a plain click on it. If it
    /// already was, nothing fires.
    ///
    /// # Panics
    ///
    /// If the element is not a `<select>`, is disabled, or has no enabled
    /// option with `value`, printing it; or if it is no longer in the page.
    /// A `choose` that panics leaves the `<select>` as it was.
    pub async fn choose(&self, value: &str) {
        let element = self.actionable("choose");
        let Some(select) = element.dyn_ref::<web_sys::HtmlSelectElement>() else {
            panic!("leptotes: `choose` picks an option of a <select>, not: {self}")
        };
        let options: Vec<web_sys::HtmlOptionElement> = (0..select.length())
            .filter_map(|index| select.item(index))
            .map(JsCast::unchecked_into)
            .collect();
        let mut named = options.iter().filter(|option| option.value() == value);
        let Some(option) = named.clone().find(|option| !is_disabled(option)) else {
            assert!(
                named.next().is_some(),
                "leptotes: no option of this <select> has the value `{value}`: {self}"
            );
            panic!("leptotes: `choose` cannot pick the disabled option `{value}`: {self}")
        };
        let alone = options
            .iter()
            .all(|other| other.selected() == (other == option));
        if !alone {
            option.set_selected(true);
            for other in options.iter().filter(|other| *other != option) {
                other.set_selected(false);
            }
            dispatch(element, &event("input", false));
            dispatch(element, &event("change", false));
        }
        react().await;
    }

    /// Check a checkbox or radio button by clicking it, which fires `click`,
    /// `input`, and `change`, and let Leptos react. One already checked is
    /// left alone, and fires nothing.
    ///
    /// # Panics
    ///
    /// If the element is neither, is disabled, or a click handler keeps it
    /// unchecked, printing it; or if it is no longer in the page.
    pub async fn check(&self) {
        let Some(input) = self
            .actionable("check")
            .dyn_ref::<web_sys::HtmlInputElement>()
            .filter(|input| matches!(input.type_().as_str(), "checkbox" | "radio"))
        else {
            panic!("leptotes: `check` checks a checkbox or a radio button, not: {self}")
        };
        if !input.checked() {
            input.click();
            assert!(
                input.checked(),
                "leptotes: the box is still unchecked after a click: {self}"
            );
        }
        react().await;
    }

    /// Fire `blur` and then `focusout`, which bubbles, at the element, as a
    /// browser does when focus leaves it, and let Leptos react. It moves no
    /// focus: the element need not have had it.
    ///
    /// # Panics
    ///
    /// If the element is disabled, which a user cannot focus, printing it;
    /// or if it is no longer in the page.
    pub async fn blur(&self) {
        let element = self.actionable("blur");
        dispatch(element, &focus_event("blur", false));
        dispatch(element, &focus_event("focusout", true));
        react().await;
    }

    /// Fire `keydown` and then `keyup` for `key` (a `KeyboardEvent.key`,
    /// such as `Enter` or `a`) at the element, and let Leptos react. The
    /// browser does nothing more with them: no character is typed, and
    /// Enter submits no form. The events carry the key alone: their `code`
    /// is empty and their `keyCode` is 0, so a handler that reads either
    /// sees no key.
    ///
    /// # Panics
    ///
    /// If the element is disabled, which a user cannot focus, printing it;
    /// or if it is no longer in the page.
    pub async fn press(&self, key: &str) {
        let element = self.actionable("press");
        dispatch(element, &key_event("keydown", key));
        dispatch(element, &key_event("keyup", key));
        react().await;
    }

    /// Fire a bubbling, cancelable `Event` named `name` at the element,
    /// with no default action, and let Leptos react.
    ///
    /// # Panics
    ///
    /// If the element is disabled, printing it; or if it is no longer in
    /// the page.
    pub async fn dispatch(&self, name: &str) {
        let element = self.actionable("dispatch");
        dispatch(element, &event(name, true));
        react().await;
    }
}

fn is_disabled(element: &web_sys::Element) -> bool {
    element.matches(":disabled").unwrap_or(false)
}

// The `<input>` types a user types into. The rest take a click, a file, or
// nothing, and a file input throws for any value but empty.
const TEXT_INPUTS: &[&str] = &[
    "text",
    "search",
    "email",
    "url",
    "tel",
    "password",
    "number",
    "range",
    "color",
    "date",
    "month",
    "week",
    "time",
    "datetime-local",
];

// The `<input>` types `maxlength` applies to.
const LENGTH_LIMITED: &[&str] = &["text", "search", "email", "url", "tel", "password"];

// What `maxLength` reads where the attribute is not set.
const NO_LIMIT: i32 = -1;

// As much of `text` as `limit` allows. A browser counts `maxlength` in
// UTF-16 code units, and a character that would straddle the limit is left
// out.
fn within(text: &str, limit: i32) -> &str {
    let Ok(limit) = usize::try_from(limit) else {
        return text;
    };
    let mut units = 0;
    for (at, character) in text.char_indices() {
        units += character.len_utf16();
        if units > limit {
            return &text[..at];
        }
    }
    text
}

fn dispatch(element: &web_sys::Element, event: &web_sys::Event) {
    element
        .dispatch_event(event)
        .expect("leptotes: the browser cannot dispatch an event");
}

fn event(name: &str, cancelable: bool) -> web_sys::Event {
    let init = web_sys::EventInit::new();
    init.set_bubbles(true);
    init.set_cancelable(cancelable);
    web_sys::Event::new_with_event_init_dict(name, &init)
        .expect("leptotes: the browser cannot create an event")
}

fn focus_event(name: &str, bubbles: bool) -> web_sys::Event {
    let init = web_sys::FocusEventInit::new();
    init.set_bubbles(bubbles);
    web_sys::FocusEvent::new_with_focus_event_init_dict(name, &init)
        .expect("leptotes: the browser cannot create a focus event")
        .into()
}

fn key_event(name: &str, key: &str) -> web_sys::Event {
    let init = web_sys::KeyboardEventInit::new();
    init.set_bubbles(true);
    init.set_cancelable(true);
    init.set_key(key);
    web_sys::KeyboardEvent::new_with_keyboard_event_init_dict(name, &init)
        .expect("leptotes: the browser cannot create a keyboard event")
        .into()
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
