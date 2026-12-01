//! The browser lane, run with `scripts/browser-tests.sh`.
//!
//! A panic drops nothing here: the harness catches the trap and runs the
//! next test in the same wasm instance. So a `should_panic` test leaves its
//! container in the document. Every query is scoped to its own page's
//! container, so the others do not see it, but an id is document-wide, so a
//! test that looks one up through `document()` uses an id no other test has.
#![cfg(target_arch = "wasm32")]

use leptos::prelude::*;
use leptotes::browser::{Element, Page, mount};
use wasm_bindgen_test::{wasm_bindgen_test, wasm_bindgen_test_configure};

wasm_bindgen_test_configure!(run_in_browser);

fn counter() -> impl IntoView {
    let count = RwSignal::new(0);
    view! { <button on:click=move |_| count.update(|n| *n += 1)>"Clicked " {count} " times"</button> }
}

#[wasm_bindgen_test]
async fn a_click_updates_the_text_the_page_shows() {
    let page = mount(counter);

    page.find("button").click().await;

    assert_eq!(page.find("button").text(), "Clicked 1 times", "{page}");
}

#[wasm_bindgen_test]
async fn the_page_prints_as_its_current_markup() {
    let page = mount(counter);

    page.find("button").click().await;

    assert_eq!(page.to_string(), "<button>Clicked 1 times</button>");
}

#[wasm_bindgen_test]
fn text_trims_and_collapses_whitespace() {
    let page = mount(|| view! { <p>"  two \n   words  "</p> });

    assert_eq!(page.find("p").text(), "two words", "{page}");
}

#[wasm_bindgen_test]
#[should_panic(expected = "leptotes: expected exactly one element matching `li`, found 0")]
fn find_panics_when_no_element_matches() {
    let page = mount(|| view! { <ul></ul> });

    let _ = page.find("li");
}

#[wasm_bindgen_test]
#[should_panic(
    expected = "leptotes: expected exactly one element matching `li`, found 2, in:\n<ul><li>a</li><li>b</li></ul>"
)]
fn find_panics_when_several_elements_match_printing_the_page() {
    let page = mount(|| view! { <ul><li>"a"</li><li>"b"</li></ul> });

    let _ = page.find("li");
}

#[wasm_bindgen_test]
#[should_panic(expected = "leptotes: the browser rejects the selector `[`")]
fn find_panics_naming_a_selector_the_browser_rejects() {
    let page = mount(|| view! { <p>"x"</p> });

    let _ = page.find("[");
}

// The native lane's top level has no `<div>` above it, so a selector that
// reaches past the component must not find one here either.
#[wasm_bindgen_test]
fn a_query_does_not_match_through_the_page_s_container() {
    let page = mount(|| view! { <p>"x"</p> });

    assert_eq!(page.count("div p"), 0, "{page}");
}

#[wasm_bindgen_test]
fn a_page_s_queries_see_only_what_it_mounted() {
    let _other = mount(|| view! { <p>"other"</p> });
    let page = mount(|| view! { <p>"mine"</p> });

    assert_eq!(page.texts("p"), ["mine"], "{page}");
}

#[wasm_bindgen_test]
fn dropping_the_page_removes_what_it_mounted() {
    let page = mount(|| view! { <p id="dropped">"gone"</p> });

    drop(page);

    assert_eq!(
        document()
            .get_element_by_id("dropped")
            .map(|found| found.outer_html()),
        None
    );
}

#[wasm_bindgen_test]
#[should_panic(expected = "leptotes: cannot click a non-HTML element: <circle r=\"1\"></circle>")]
async fn clicking_an_svg_element_panics_naming_it() {
    let page = mount(|| view! { <svg><circle r="1" /></svg> });

    page.find("circle").click().await;
}

fn list() -> impl IntoView {
    view! { <ul><li id="a">"one"</li><li class="x">"two"</li><li id="c">"three"</li></ul> }
}

// The `p` and `b` outside the `div` are what an `Element` query that looked
// at the whole page would find. They come first so that the page's markup
// does not begin with the `div`'s, which would let a scoped panic printing
// the whole page pass for one printing the element.
fn nested() -> impl IntoView {
    view! {
        <p id="out" class="x">"outside"</p>
        <b>"out"</b>
        <div><p id="in">"inside"</p><b>"bold"</b></div>
    }
}

#[wasm_bindgen_test]
fn count_is_the_number_of_elements_a_selector_matches() {
    let page = mount(list);

    assert_eq!(page.count("li"), 3, "{page}");
}

#[wasm_bindgen_test]
fn find_all_returns_the_matches_in_document_order() {
    let page = mount(list);

    let found: Vec<_> = page.find_all("li").iter().map(Element::text).collect();

    assert_eq!(found, ["one", "two", "three"], "{page}");
}

#[wasm_bindgen_test]
fn texts_is_the_text_of_each_match_in_document_order() {
    let page = mount(|| view! { <ul><li>" a  b "</li><li>"c"</li></ul> });

    assert_eq!(page.texts("li"), ["a b", "c"], "{page}");
}

#[wasm_bindgen_test]
fn attrs_keeps_a_none_in_place_of_a_match_without_the_attribute() {
    let page = mount(list);

    assert_eq!(
        page.attrs("li", "id"),
        [Some("a".to_owned()), None, Some("c".to_owned())],
        "{page}"
    );
}

#[wasm_bindgen_test]
fn text_contents_is_the_text_content_of_each_match_in_document_order() {
    let page = mount(|| view! { <ul><li>" a  b "</li><li>"c"</li></ul> });

    assert_eq!(page.text_contents("li"), [" a  b ", "c"], "{page}");
}

#[wasm_bindgen_test]
fn root_is_the_one_top_level_element() {
    let page = mount(|| view! { <nav class="bar"><a href="/">"Home"</a></nav> });

    assert_eq!(page.root().attr("class"), Some("bar".to_owned()), "{page}");
}

#[wasm_bindgen_test]
#[should_panic(expected = "exactly one root element, found 2, in:\n<div>a</div><div>b</div>")]
fn root_panics_when_there_are_two_top_level_elements() {
    let page = mount(|| view! { <div>"a"</div><div>"b"</div> });

    let _ = page.root();
}

#[wasm_bindgen_test]
fn text_content_keeps_whitespace() {
    let page = mount(|| view! { <p>"  two \n   words  "</p> });

    assert_eq!(
        page.find("p").text_content(),
        "  two \n   words  ",
        "{page}"
    );
}

#[wasm_bindgen_test]
fn attr_is_the_attribute_s_value() {
    let page = mount(list);

    assert_eq!(
        page.find("li.x").attr("class"),
        Some("x".to_owned()),
        "{page}"
    );
}

#[wasm_bindgen_test]
fn attr_is_none_when_the_element_lacks_the_attribute() {
    let page = mount(list);

    assert_eq!(page.find("li.x").attr("id"), None, "{page}");
}

#[wasm_bindgen_test]
fn an_element_prints_as_its_own_markup() {
    let page = mount(list);

    assert_eq!(page.find("li.x").to_string(), r#"<li class="x">two</li>"#);
}

#[wasm_bindgen_test]
fn an_element_debugs_as_its_markup() {
    let page = mount(|| view! { <p>"a"</p> });

    assert_eq!(format!("{:?}", page.find("p")), r#"Element("<p>a</p>")"#);
}

#[wasm_bindgen_test]
fn an_element_s_count_sees_only_its_descendants() {
    let page = mount(nested);

    assert_eq!(page.find("div").count("p, b"), 2, "{page}");
}

#[wasm_bindgen_test]
fn an_element_s_queries_do_not_see_the_element_itself() {
    let page = mount(nested);

    assert_eq!(page.find("div").count("div"), 0, "{page}");
}

#[wasm_bindgen_test]
fn an_element_s_find_sees_only_its_descendants() {
    let page = mount(nested);

    assert_eq!(
        page.find("div").find("p").attr("id"),
        Some("in".to_owned()),
        "{page}"
    );
}

#[wasm_bindgen_test]
#[should_panic(expected = "in:\n<div><p id=\"in\">inside</p><b>bold</b></div>")]
fn an_element_s_find_panic_prints_the_element_s_markup() {
    let page = mount(nested);

    let _ = page.find("div").find("p.x");
}

#[wasm_bindgen_test]
fn an_element_s_find_all_sees_only_its_descendants() {
    let page = mount(nested);

    let ids: Vec<_> = page
        .find("div")
        .find_all("p")
        .iter()
        .map(|p| p.attr("id"))
        .collect();

    assert_eq!(ids, [Some("in".to_owned())], "{page}");
}

#[wasm_bindgen_test]
fn an_element_s_texts_sees_only_its_descendants() {
    let page = mount(nested);

    assert_eq!(page.find("div").texts("b"), ["bold"], "{page}");
}

#[wasm_bindgen_test]
fn an_element_s_attrs_sees_only_its_descendants() {
    let page = mount(nested);

    assert_eq!(
        page.find("div").attrs("p", "id"),
        [Some("in".to_owned())],
        "{page}"
    );
}

#[wasm_bindgen_test]
fn an_element_s_text_contents_sees_only_its_descendants() {
    let page = mount(nested);

    assert_eq!(page.find("div").text_contents("b"), ["bold"], "{page}");
}

#[wasm_bindgen_test]
fn style_reads_what_leptos_writes_for_a_style_directive() {
    let page = mount(|| view! { <a style:padding-left="20px">"In one"</a> });

    assert_eq!(
        page.find("a").style("padding-left"),
        Some("20px".to_owned()),
        "{page}"
    );
}

// One handle across the change, so an `Element` that kept what it read when
// found would fail.
#[wasm_bindgen_test]
async fn an_element_reads_its_current_style_after_a_change() {
    let page = mount(|| {
        let wide = RwSignal::new(false);
        view! {
            <button
                style:width=move || if wide.get() { "20px" } else { "10px" }
                on:click=move |_| wide.set(true)
            >"widen"</button>
        }
    });
    let button = page.find("button");

    button.click().await;

    assert_eq!(button.style("width"), Some("20px".to_owned()), "{page}");
}

// The native lane's `style` parses the attribute and gives `None` here.
#[wasm_bindgen_test]
fn style_answers_for_a_longhand_from_a_shorthand() {
    let page = mount(|| view! { <p style="padding: 1px 2px">"x"</p> });

    assert_eq!(
        page.find("p").style("padding-left"),
        Some("2px".to_owned()),
        "{page}"
    );
}

#[wasm_bindgen_test]
fn style_is_none_for_a_property_not_declared() {
    let page = mount(|| view! { <p style="color: red">"x"</p> });

    assert_eq!(page.find("p").style("width"), None, "{page}");
}

#[wasm_bindgen_test]
fn style_leaves_out_an_important_flag() {
    let page = mount(|| view! { <p style="color: red !important">"x"</p> });

    assert_eq!(
        page.find("p").style("color"),
        Some("red".to_owned()),
        "{page}"
    );
}

#[wasm_bindgen_test]
fn style_reads_an_svg_element_s_style() {
    let page = mount(|| view! { <svg><circle r="1" style="fill: red" /></svg> });

    assert_eq!(
        page.find("circle").style("fill"),
        Some("red".to_owned()),
        "{page}"
    );
}

#[wasm_bindgen_test]
fn style_reads_a_mathml_element_s_style() {
    let page = mount(|| view! { <math><mi style="color: red">"x"</mi></math> });

    assert_eq!(
        page.find("mi").style("color"),
        Some("red".to_owned()),
        "{page}"
    );
}

// `prop:value` sets the property and leaves the attribute as written, as
// typing does.
#[wasm_bindgen_test]
async fn value_is_the_current_value_which_the_attribute_does_not_follow() {
    let page = mount(|| {
        let text = RwSignal::new("first");
        view! {
            <input value="first" prop:value=move || text.get() />
            <button on:click=move |_| text.set("later")>"change"</button>
        }
    });

    page.find("button").click().await;

    assert_eq!(page.find("input").value(), "later", "{page}");
}

#[wasm_bindgen_test]
fn value_of_a_select_is_the_selected_option_s_value() {
    let page = mount(|| {
        view! {
            <select>
                <option value="dev">"dev"</option>
                <option value="0.14.0" selected>"v0.14.0"</option>
            </select>
        }
    });

    assert_eq!(page.find("select").value(), "0.14.0", "{page}");
}

// The text stays `first`, so reading the text in place of the value fails.
#[wasm_bindgen_test]
async fn value_of_a_textarea_is_its_current_value_not_its_text() {
    let page = mount(|| {
        let text = RwSignal::new("first");
        view! {
            <textarea prop:value=move || text.get()>"first"</textarea>
            <button on:click=move |_| text.set("later")>"change"</button>
        }
    });

    page.find("button").click().await;

    assert_eq!(page.find("textarea").value(), "later", "{page}");
}

#[wasm_bindgen_test]
#[should_panic(expected = "`value` reads an <input>, <textarea>, or <select>, not: <p>x</p>")]
fn value_panics_naming_an_element_without_one() {
    let page = mount(|| view! { <p>"x"</p> });

    let _ = page.find("p").value();
}

#[wasm_bindgen_test]
fn value_of_a_checkbox_is_its_value_not_whether_it_is_checked() {
    let page = mount(|| view! { <input type="checkbox" checked /> });

    assert_eq!(page.find("input").value(), "on", "{page}");
}

// The native lane reads `Some("")` here too.
#[wasm_bindgen_test]
fn style_of_a_custom_property_declared_empty_is_the_empty_string() {
    let page = mount(|| view! { <p style="--x:;color:red">"x"</p> });

    assert_eq!(page.find("p").style("--x"), Some(String::new()), "{page}");
}

// The native lane's `style` gives the value as written, `#ff0000`.
#[wasm_bindgen_test]
fn style_reads_a_value_as_the_browser_serializes_it() {
    let page = mount(|| view! { <p style="color: #ff0000">"x"</p> });

    assert_eq!(
        page.find("p").style("color"),
        Some("rgb(255, 0, 0)".to_owned()),
        "{page}"
    );
}

// The native lane's `style` gives `Some("notacolor")`.
#[wasm_bindgen_test]
fn style_is_none_for_a_value_the_browser_rejects() {
    let page = mount(|| view! { <p style="color: notacolor">"x"</p> });

    assert_eq!(page.find("p").style("color"), None, "{page}");
}

// No `view!` makes an element in another namespace, so the test adds one.
#[wasm_bindgen_test]
fn style_is_none_for_an_element_outside_html_svg_and_mathml() {
    let page = mount(|| view! { <div id="other-namespace"></div> });
    let other = document()
        .create_element_ns(Some("urn:example"), "other")
        .unwrap();
    other.set_attribute("style", "color: red").unwrap();
    document()
        .get_element_by_id("other-namespace")
        .unwrap()
        .append_child(&other)
        .unwrap();

    assert_eq!(page.find("other").style("color"), None, "{page}");
}

#[wasm_bindgen_test]
async fn a_cloned_element_reads_the_same_node() {
    let page = mount(counter);
    let button = page.find("button");
    let clone = button.clone();

    button.click().await;

    assert_eq!(clone.text(), "Clicked 1 times", "{page}");
}

fn removable() -> impl IntoView {
    let shown = RwSignal::new(true);
    view! {
        <button on:click=move |_| shown.set(false)>"remove"</button>
        <Show when=move || shown.get()><p>"old"</p></Show>
    }
}

// The `<p>` as found before a click removed it, and its page, which has to
// outlive the test's use of it.
async fn a_removed_element() -> (Page, Element) {
    let page = mount(removable);
    let p = page.find("p");
    page.find("button").click().await;
    (page, p)
}

#[wasm_bindgen_test]
#[should_panic(expected = "leptotes: the element is no longer in the page: <p>old</p>")]
async fn text_content_panics_for_an_element_no_longer_in_the_page() {
    let (_page, p) = a_removed_element().await;

    let _ = p.text_content();
}

#[wasm_bindgen_test]
#[should_panic(expected = "leptotes: the element is no longer in the page: <p>old</p>")]
async fn attr_panics_for_an_element_no_longer_in_the_page() {
    let (_page, p) = a_removed_element().await;

    let _ = p.attr("id");
}

#[wasm_bindgen_test]
#[should_panic(expected = "leptotes: the element is no longer in the page: <p>old</p>")]
async fn style_panics_for_an_element_no_longer_in_the_page() {
    let (_page, p) = a_removed_element().await;

    let _ = p.style("color");
}

#[wasm_bindgen_test]
#[should_panic(expected = "leptotes: the element is no longer in the page: <p>old</p>")]
async fn value_panics_for_an_element_no_longer_in_the_page() {
    let (_page, p) = a_removed_element().await;

    let _ = p.value();
}

#[wasm_bindgen_test]
#[should_panic(expected = "leptotes: the element is no longer in the page: <p>old</p>")]
async fn a_query_panics_for_an_element_no_longer_in_the_page() {
    let (_page, p) = a_removed_element().await;

    let _ = p.find_all("b");
}

// Leptos listens for a click on the document, which a click on a removed
// element never reaches, so without the panic this click does nothing.
#[wasm_bindgen_test]
#[should_panic(expected = "leptotes: the element is no longer in the page: <p>old</p>")]
async fn click_panics_for_an_element_no_longer_in_the_page() {
    let (_page, p) = a_removed_element().await;

    p.click().await;
}

#[wasm_bindgen_test]
#[should_panic(expected = "leptotes: the element is no longer in the page: <p>x</p>")]
fn an_element_panics_once_its_page_is_dropped() {
    let p = mount(|| view! { <p>"x"</p> }).find("p");

    let _ = p.text();
}
