//! The browser lane, run with `scripts/browser-tests.sh`.
//!
//! A panic drops nothing here: the harness catches the trap and runs the
//! next test in the same wasm instance, so the tests of what leptotes does
//! after a panic raise one in an event handler, which the harness only logs.
#![cfg(target_arch = "wasm32")]

use std::cell::Cell;
use std::rc::Rc;

use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use leptotes::browser::{Element, Page, mount};
use wasm_bindgen_test::{wasm_bindgen_test, wasm_bindgen_test_configure};

wasm_bindgen_test_configure!(run_in_browser);

fn counter() -> impl IntoView {
    let count = RwSignal::new(0);
    view! { <button on:click=move |_| count.update(|n| *n += 1)>"Clicked " {count} " times"</button> }
}

#[wasm_bindgen_test]
async fn a_click_updates_the_text_the_page_shows() {
    let page = mount(counter).await;

    page.find("button").click().await;

    assert_eq!(page.find("button").text(), "Clicked 1 times", "{page}");
}

#[wasm_bindgen_test]
async fn the_page_prints_as_its_current_markup() {
    let page = mount(counter).await;

    page.find("button").click().await;

    assert_eq!(page.to_string(), "<button>Clicked 1 times</button>");
}

#[wasm_bindgen_test]
async fn text_trims_and_collapses_whitespace() {
    let page = mount(|| view! { <p>"  two \n   words  "</p> }).await;

    assert_eq!(page.find("p").text(), "two words", "{page}");
}

#[wasm_bindgen_test]
#[should_panic(expected = "leptotes: expected exactly one element matching `li`, found 0")]
async fn find_panics_when_no_element_matches() {
    let page = mount(|| view! { <ul></ul> }).await;

    let _ = page.find("li");
}

#[wasm_bindgen_test]
#[should_panic(
    expected = "leptotes: expected exactly one element matching `li`, found 2, in:\n<ul><li>a</li><li>b</li></ul>"
)]
async fn find_panics_when_several_elements_match_printing_the_page() {
    let page = mount(|| view! { <ul><li>"a"</li><li>"b"</li></ul> }).await;

    let _ = page.find("li");
}

#[wasm_bindgen_test]
#[should_panic(expected = "leptotes: the browser rejects the selector `[`")]
async fn find_panics_naming_a_selector_the_browser_rejects() {
    let page = mount(|| view! { <p>"x"</p> }).await;

    let _ = page.find("[");
}

// The native lane's top level has no `<div>` above it, so a selector that
// reaches past the component must not find one here either.
#[wasm_bindgen_test]
async fn a_query_does_not_match_through_the_page_s_container() {
    let page = mount(|| view! { <p>"x"</p> }).await;

    assert_eq!(page.count("div p"), 0, "{page}");
}

#[wasm_bindgen_test]
async fn a_page_s_queries_see_only_what_it_mounted() {
    let _other = mount(|| view! { <p>"other"</p> }).await;
    let page = mount(|| view! { <p>"mine"</p> }).await;

    assert_eq!(page.texts("p"), ["mine"], "{page}");
}

#[wasm_bindgen_test]
async fn dropping_the_page_removes_what_it_mounted() {
    let page = mount(|| view! { <p id="dropped">"gone"</p> }).await;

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
    let page = mount(|| view! { <svg><circle r="1" /></svg> }).await;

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
async fn count_is_the_number_of_elements_a_selector_matches() {
    let page = mount(list).await;

    assert_eq!(page.count("li"), 3, "{page}");
}

#[wasm_bindgen_test]
async fn find_all_returns_the_matches_in_document_order() {
    let page = mount(list).await;

    let found: Vec<_> = page.find_all("li").iter().map(Element::text).collect();

    assert_eq!(found, ["one", "two", "three"], "{page}");
}

#[wasm_bindgen_test]
async fn texts_is_the_text_of_each_match_in_document_order() {
    let page = mount(|| view! { <ul><li>" a  b "</li><li>"c"</li></ul> }).await;

    assert_eq!(page.texts("li"), ["a b", "c"], "{page}");
}

#[wasm_bindgen_test]
async fn attrs_keeps_a_none_in_place_of_a_match_without_the_attribute() {
    let page = mount(list).await;

    assert_eq!(
        page.attrs("li", "id"),
        [Some("a".to_owned()), None, Some("c".to_owned())],
        "{page}"
    );
}

#[wasm_bindgen_test]
async fn text_contents_is_the_text_content_of_each_match_in_document_order() {
    let page = mount(|| view! { <ul><li>" a  b "</li><li>"c"</li></ul> }).await;

    assert_eq!(page.text_contents("li"), [" a  b ", "c"], "{page}");
}

#[wasm_bindgen_test]
async fn root_is_the_one_top_level_element() {
    let page = mount(|| view! { <nav class="bar"><a href="/">"Home"</a></nav> }).await;

    assert_eq!(page.root().attr("class"), Some("bar".to_owned()), "{page}");
}

#[wasm_bindgen_test]
#[should_panic(expected = "exactly one root element, found 2, in:\n<div>a</div><div>b</div>")]
async fn root_panics_when_there_are_two_top_level_elements() {
    let page = mount(|| view! { <div>"a"</div><div>"b"</div> }).await;

    let _ = page.root();
}

#[wasm_bindgen_test]
async fn text_content_keeps_whitespace() {
    let page = mount(|| view! { <p>"  two \n   words  "</p> }).await;

    assert_eq!(
        page.find("p").text_content(),
        "  two \n   words  ",
        "{page}"
    );
}

#[wasm_bindgen_test]
async fn attr_is_the_attribute_s_value() {
    let page = mount(list).await;

    assert_eq!(
        page.find("li.x").attr("class"),
        Some("x".to_owned()),
        "{page}"
    );
}

#[wasm_bindgen_test]
async fn attr_is_none_when_the_element_lacks_the_attribute() {
    let page = mount(list).await;

    assert_eq!(page.find("li.x").attr("id"), None, "{page}");
}

#[wasm_bindgen_test]
async fn an_element_prints_as_its_own_markup() {
    let page = mount(list).await;

    assert_eq!(page.find("li.x").to_string(), r#"<li class="x">two</li>"#);
}

#[wasm_bindgen_test]
async fn an_element_debugs_as_its_markup() {
    let page = mount(|| view! { <p>"a"</p> }).await;

    assert_eq!(format!("{:?}", page.find("p")), r#"Element("<p>a</p>")"#);
}

#[wasm_bindgen_test]
async fn an_element_s_count_sees_only_its_descendants() {
    let page = mount(nested).await;

    assert_eq!(page.find("div").count("p, b"), 2, "{page}");
}

#[wasm_bindgen_test]
async fn an_element_s_queries_do_not_see_the_element_itself() {
    let page = mount(nested).await;

    assert_eq!(page.find("div").count("div"), 0, "{page}");
}

#[wasm_bindgen_test]
async fn an_element_s_find_sees_only_its_descendants() {
    let page = mount(nested).await;

    assert_eq!(
        page.find("div").find("p").attr("id"),
        Some("in".to_owned()),
        "{page}"
    );
}

#[wasm_bindgen_test]
#[should_panic(expected = "in:\n<div><p id=\"in\">inside</p><b>bold</b></div>")]
async fn an_element_s_find_panic_prints_the_element_s_markup() {
    let page = mount(nested).await;

    let _ = page.find("div").find("p.x");
}

#[wasm_bindgen_test]
async fn an_element_s_find_all_sees_only_its_descendants() {
    let page = mount(nested).await;

    let ids: Vec<_> = page
        .find("div")
        .find_all("p")
        .iter()
        .map(|p| p.attr("id"))
        .collect();

    assert_eq!(ids, [Some("in".to_owned())], "{page}");
}

#[wasm_bindgen_test]
async fn an_element_s_texts_sees_only_its_descendants() {
    let page = mount(nested).await;

    assert_eq!(page.find("div").texts("b"), ["bold"], "{page}");
}

#[wasm_bindgen_test]
async fn an_element_s_attrs_sees_only_its_descendants() {
    let page = mount(nested).await;

    assert_eq!(
        page.find("div").attrs("p", "id"),
        [Some("in".to_owned())],
        "{page}"
    );
}

#[wasm_bindgen_test]
async fn an_element_s_text_contents_sees_only_its_descendants() {
    let page = mount(nested).await;

    assert_eq!(page.find("div").text_contents("b"), ["bold"], "{page}");
}

#[wasm_bindgen_test]
async fn style_reads_what_leptos_writes_for_a_style_directive() {
    let page = mount(|| view! { <a style:padding-left="20px">"In one"</a> }).await;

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
    })
    .await;
    let button = page.find("button");

    button.click().await;

    assert_eq!(button.style("width"), Some("20px".to_owned()), "{page}");
}

// The native lane's `style` parses the attribute and gives `None` here.
#[wasm_bindgen_test]
async fn style_answers_for_a_longhand_from_a_shorthand() {
    let page = mount(|| view! { <p style="padding: 1px 2px">"x"</p> }).await;

    assert_eq!(
        page.find("p").style("padding-left"),
        Some("2px".to_owned()),
        "{page}"
    );
}

#[wasm_bindgen_test]
async fn style_is_none_for_a_property_not_declared() {
    let page = mount(|| view! { <p style="color: red">"x"</p> }).await;

    assert_eq!(page.find("p").style("width"), None, "{page}");
}

#[wasm_bindgen_test]
async fn style_leaves_out_an_important_flag() {
    let page = mount(|| view! { <p style="color: red !important">"x"</p> }).await;

    assert_eq!(
        page.find("p").style("color"),
        Some("red".to_owned()),
        "{page}"
    );
}

#[wasm_bindgen_test]
async fn style_reads_an_svg_element_s_style() {
    let page = mount(|| view! { <svg><circle r="1" style="fill: red" /></svg> }).await;

    assert_eq!(
        page.find("circle").style("fill"),
        Some("red".to_owned()),
        "{page}"
    );
}

#[wasm_bindgen_test]
async fn style_reads_a_mathml_element_s_style() {
    let page = mount(|| view! { <math><mi style="color: red">"x"</mi></math> }).await;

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
    })
    .await;

    page.find("button").click().await;

    assert_eq!(page.find("input").value(), "later", "{page}");
}

#[wasm_bindgen_test]
async fn value_of_a_select_is_the_selected_option_s_value() {
    let page = mount(|| {
        view! {
            <select>
                <option value="dev">"dev"</option>
                <option value="0.14.0" selected>"v0.14.0"</option>
            </select>
        }
    })
    .await;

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
    })
    .await;

    page.find("button").click().await;

    assert_eq!(page.find("textarea").value(), "later", "{page}");
}

#[wasm_bindgen_test]
#[should_panic(expected = "`value` reads an <input>, <textarea>, or <select>, not: <p>x</p>")]
async fn value_panics_naming_an_element_without_one() {
    let page = mount(|| view! { <p>"x"</p> }).await;

    let _ = page.find("p").value();
}

#[wasm_bindgen_test]
async fn value_of_a_checkbox_is_its_value_not_whether_it_is_checked() {
    let page = mount(|| view! { <input type="checkbox" checked /> }).await;

    assert_eq!(page.find("input").value(), "on", "{page}");
}

// The native lane reads `Some("")` here too.
#[wasm_bindgen_test]
async fn style_of_a_custom_property_declared_empty_is_the_empty_string() {
    let page = mount(|| view! { <p style="--x:;color:red">"x"</p> }).await;

    assert_eq!(page.find("p").style("--x"), Some(String::new()), "{page}");
}

// The native lane's `style` gives the value as written, `#ff0000`.
#[wasm_bindgen_test]
async fn style_reads_a_value_as_the_browser_serializes_it() {
    let page = mount(|| view! { <p style="color: #ff0000">"x"</p> }).await;

    assert_eq!(
        page.find("p").style("color"),
        Some("rgb(255, 0, 0)".to_owned()),
        "{page}"
    );
}

// The native lane's `style` gives `Some("notacolor")`.
#[wasm_bindgen_test]
async fn style_is_none_for_a_value_the_browser_rejects() {
    let page = mount(|| view! { <p style="color: notacolor">"x"</p> }).await;

    assert_eq!(page.find("p").style("color"), None, "{page}");
}

// No `view!` makes an element in another namespace, so the test adds one.
#[wasm_bindgen_test]
async fn style_is_none_for_an_element_outside_html_svg_and_mathml() {
    let page = mount(|| view! { <div id="other-namespace"></div> }).await;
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
    let page = mount(counter).await;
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
    let page = mount(removable).await;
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
async fn an_element_panics_once_its_page_is_dropped() {
    let p = mount(|| view! { <p>"x"</p> }).await.find("p");

    let _ = p.text();
}

// A log the test holds, so an assertion reads the events a handler saw
// rather than the text a view prints.
fn log() -> RwSignal<Vec<String>> {
    RwSignal::new(Vec::new())
}

fn note(log: RwSignal<Vec<String>>, entry: impl Into<String>) {
    log.update(|log| log.push(entry.into()));
}

#[wasm_bindgen_test]
async fn type_text_fires_input_then_change() {
    let seen = log();
    let page = mount(move || {
        view! { <input on:input=move |_| note(seen, "input") on:change=move |_| note(seen, "change") /> }
    }).await;

    page.find("input").type_text("hi").await;

    assert_eq!(seen.get_untracked(), ["input", "change"], "{page}");
}

#[wasm_bindgen_test]
async fn an_input_handler_sees_the_typed_text() {
    let seen = log();
    let page =
        mount(move || view! { <input on:input=move |ev| note(seen, event_target_value(&ev)) /> })
            .await;

    page.find("input").type_text("hi").await;

    assert_eq!(seen.get_untracked(), ["hi"], "{page}");
}

#[wasm_bindgen_test]
async fn type_text_replaces_what_the_box_held() {
    let page = mount(|| view! { <input value="old" /> }).await;

    page.find("input").type_text("new").await;

    assert_eq!(page.find("input").value(), "new", "{page}");
}

#[wasm_bindgen_test]
async fn type_text_types_into_a_textarea() {
    let page = mount(|| view! { <textarea>"old"</textarea> }).await;

    page.find("textarea").type_text("new").await;

    assert_eq!(page.find("textarea").value(), "new", "{page}");
}

// The browser sanitizes the value as it does a user's, so a range takes
// its bound.
#[wasm_bindgen_test]
async fn type_text_into_a_range_leaves_the_value_the_browser_clamps_it_to() {
    let page = mount(|| view! { <input type="range" min="0" max="1" step="any" /> }).await;

    page.find("input").type_text("7").await;

    assert_eq!(page.find("input").value(), "1", "{page}");
}

#[wasm_bindgen_test]
#[should_panic(expected = "leptotes: `type_text` types into a text field, not: <p>x</p>")]
async fn type_text_panics_naming_an_element_that_takes_no_text() {
    let page = mount(|| view! { <p>"x"</p> }).await;

    page.find("p").type_text("hi").await;
}

fn choices(seen: RwSignal<Vec<String>>) -> impl IntoView {
    view! {
        <select on:input=move |_| note(seen, "input") on:change=move |ev| note(seen, format!("change {}", event_target_value(&ev)))>
            <option value="a">"A"</option>
            <option value="b">"B"</option>
        </select>
    }
}

#[wasm_bindgen_test]
async fn choose_fires_input_then_change_with_the_option_chosen() {
    let seen = log();
    let page = mount(move || choices(seen)).await;

    page.find("select").choose("b").await;

    assert_eq!(seen.get_untracked(), ["input", "change b"], "{page}");
}

#[wasm_bindgen_test]
#[should_panic(expected = "leptotes: no option of this <select> has the value `z`: <select>")]
async fn choose_panics_naming_a_value_no_option_has() {
    let page = mount(|| choices(log())).await;

    page.find("select").choose("z").await;
}

// An empty value is one no option here has.
#[wasm_bindgen_test]
#[should_panic(expected = "leptotes: no option of this <select> has the value ``")]
async fn choose_panics_for_an_empty_value_no_option_has() {
    let page = mount(|| choices(log())).await;

    page.find("select").choose("").await;
}

#[wasm_bindgen_test]
#[should_panic(expected = "leptotes: `choose` picks an option of a <select>, not: <p>x</p>")]
async fn choose_panics_naming_an_element_that_is_not_a_select() {
    let page = mount(|| view! { <p>"x"</p> }).await;

    page.find("p").choose("a").await;
}

#[wasm_bindgen_test]
async fn check_checks_a_box_and_its_change_handler_sees_it() {
    let seen = log();
    let page = mount(move || {
        view! { <input type="checkbox" on:change=move |ev| note(seen, event_target_checked(&ev).to_string()) /> }
    }).await;

    page.find("input").check().await;

    assert_eq!(seen.get_untracked(), ["true"], "{page}");
}

#[wasm_bindgen_test]
async fn check_checks_a_radio_button() {
    let page = mount(|| view! { <input type="radio" name="size" /> }).await;

    page.find("input").check().await;

    assert_eq!(page.count("input:checked"), 1, "{page}");
}

#[wasm_bindgen_test]
async fn check_leaves_a_checked_box_alone_firing_nothing() {
    let seen = log();
    let page = mount(move || {
        view! { <input type="checkbox" checked on:click=move |_| note(seen, "click") on:change=move |_| note(seen, "change") /> }
    }).await;

    page.find("input").check().await;

    assert_eq!(seen.get_untracked(), Vec::<String>::new(), "{page}");
}

#[wasm_bindgen_test]
#[should_panic(
    expected = "leptotes: the box is still unchecked after a click: <input type=\"checkbox\">"
)]
async fn check_panics_when_a_handler_keeps_the_box_unchecked() {
    let page =
        mount(|| view! { <input type="checkbox" on:click=|ev| ev.prevent_default() /> }).await;

    page.find("input").check().await;
}

#[wasm_bindgen_test]
#[should_panic(
    expected = "leptotes: `check` checks a checkbox or a radio button, not: <input type=\"text\">"
)]
async fn check_panics_naming_an_input_that_is_not_a_box() {
    let page = mount(|| view! { <input type="text" /> }).await;

    page.find("input").check().await;
}

#[wasm_bindgen_test]
#[should_panic(expected = "leptotes: `check` checks a checkbox or a radio button, not: <p>x</p>")]
async fn check_panics_naming_an_element_that_is_not_an_input() {
    let page = mount(|| view! { <p>"x"</p> }).await;

    page.find("p").check().await;
}

// `blur` does not bubble; `focusout`, which follows it, does.
#[wasm_bindgen_test]
async fn blur_fires_focusout_which_reaches_an_ancestor() {
    let seen = log();
    let page =
        mount(move || view! { <div on:focusout=move |_| note(seen, "focusout")><input /></div> })
            .await;

    page.find("input").blur().await;

    assert_eq!(seen.get_untracked(), ["focusout"], "{page}");
}

#[wasm_bindgen_test]
async fn press_fires_keydown_then_keyup_naming_the_key() {
    let seen = log();
    let page = mount(move || {
        view! {
            <input
                on:keydown=move |ev| note(seen, format!("down {}", ev.key()))
                on:keyup=move |ev| note(seen, format!("up {}", ev.key()))
            />
        }
    })
    .await;

    page.find("input").press("Enter").await;

    assert_eq!(seen.get_untracked(), ["down Enter", "up Enter"], "{page}");
}

#[wasm_bindgen_test]
#[should_panic(expected = "leptotes: the element is no longer in the page: <p>old</p>")]
async fn type_text_panics_for_an_element_no_longer_in_the_page() {
    let (_page, p) = a_removed_element().await;

    p.type_text("x").await;
}

#[wasm_bindgen_test]
#[should_panic(expected = "leptotes: the element is no longer in the page: <p>old</p>")]
async fn choose_panics_for_an_element_no_longer_in_the_page() {
    let (_page, p) = a_removed_element().await;

    p.choose("x").await;
}

#[wasm_bindgen_test]
#[should_panic(expected = "leptotes: the element is no longer in the page: <p>old</p>")]
async fn check_panics_for_an_element_no_longer_in_the_page() {
    let (_page, p) = a_removed_element().await;

    p.check().await;
}

#[wasm_bindgen_test]
#[should_panic(expected = "leptotes: the element is no longer in the page: <p>old</p>")]
async fn blur_panics_for_an_element_no_longer_in_the_page() {
    let (_page, p) = a_removed_element().await;

    p.blur().await;
}

#[wasm_bindgen_test]
#[should_panic(expected = "leptotes: the element is no longer in the page: <p>old</p>")]
async fn press_panics_for_an_element_no_longer_in_the_page() {
    let (_page, p) = a_removed_element().await;

    p.press("Enter").await;
}

// A click leptotes does not make, on a button whose handler panics. The
// harness logs the panic and the test goes on, and since no leptotes call
// follows, leptotes cannot tell the test from one the panic ended.
fn click_unseen(selector: &str) {
    document()
        .query_selector(selector)
        .expect("a valid selector")
        .expect("a match")
        .unchecked_into::<leptos::web_sys::HtmlElement>()
        .click();
}

#[wasm_bindgen_test]
async fn the_next_mount_removes_a_page_a_panic_left() {
    let _left = mount(
        || view! { <button id="left-by-a-panic" on:click=|_| panic!("a handler panicked on purpose")>"x"</button> },
    ).await;
    click_unseen("#left-by-a-panic");

    let _page = mount(|| view! { <p>"next"</p> }).await;

    assert_eq!(
        document()
            .get_element_by_id("left-by-a-panic")
            .map(|found| found.outer_html()),
        None
    );
}

#[wasm_bindgen_test]
async fn only_the_first_mount_after_a_panic_removes_pages() {
    let _left = mount(
        || view! { <button id="before-two-mounts" on:click=|_| panic!("a handler panicked on purpose")>"x"</button> },
    ).await;
    click_unseen("#before-two-mounts");

    let first = mount(|| view! { <p>"first"</p> }).await;
    let _second = mount(|| view! { <p>"second"</p> }).await;

    assert_eq!(first.count("p"), 1);
}

#[wasm_bindgen_test]
async fn a_page_read_after_a_panic_outlives_the_next_mount() {
    let page = mount(
        || view! { <button id="read-after-a-panic" on:click=|_| panic!("a handler panicked on purpose")>"x"</button> },
    ).await;
    click_unseen("#read-after-a-panic");

    let _ = page.count("button");
    let _next = mount(|| view! { <p>"next"</p> }).await;

    assert_eq!(page.count("button"), 1);
}

#[wasm_bindgen_test]
async fn a_page_outlives_its_handler_s_panic_and_the_next_mount() {
    let page = mount(
        || view! { <button on:click=|_| panic!("a handler panicked on purpose")>"x"</button> },
    )
    .await;

    page.find("button").click().await;
    let _next = mount(|| view! { <p>"next"</p> }).await;

    assert_eq!(page.count("button"), 1);
}

#[derive(Clone)]
struct Theme;

// A panic inside `Owner::with` leaves that owner the current one, and a
// component mounted under it would inherit its context.
#[wasm_bindgen_test]
async fn the_next_mount_is_outside_the_owner_a_panic_left() {
    let owner = Owner::new();
    owner.with(|| provide_context(Theme));
    let _left = mount(move || {
        view! { <button id="owner-left-by-a-panic" on:click=move |_| owner.with(|| panic!("a handler panicked on purpose"))>"x"</button> }
    }).await;
    click_unseen("#owner-left-by-a-panic");

    let inherited = Rc::new(Cell::new(None));
    let _page = mount({
        let inherited = Rc::clone(&inherited);
        move || {
            inherited.set(Some(use_context::<Theme>().is_some()));
            view! { <p>"next"</p> }
        }
    })
    .await;

    assert_eq!(inherited.get(), Some(false));
}

// Leptos attaches a handler to its element unless its `delegation` feature
// is on, so only a handler on an ancestor needs these events to bubble.
#[wasm_bindgen_test]
async fn type_text_s_input_and_change_reach_an_ancestor() {
    let seen = log();
    let page = mount(move || {
        view! { <form on:input=move |_| note(seen, "input") on:change=move |_| note(seen, "change")><input /></form> }
    }).await;

    page.find("input").type_text("hi").await;

    assert_eq!(seen.get_untracked(), ["input", "change"], "{page}");
}

#[wasm_bindgen_test]
async fn press_s_keys_reach_an_ancestor() {
    let seen = log();
    let page = mount(move || {
        view! { <form on:keydown=move |_| note(seen, "down") on:keyup=move |_| note(seen, "up")><input /></form> }
    }).await;

    page.find("input").press("Enter").await;

    assert_eq!(seen.get_untracked(), ["down", "up"], "{page}");
}

#[wasm_bindgen_test]
#[should_panic(
    expected = "leptotes: `type_text` types into a text field, not: <input type=\"checkbox\">"
)]
async fn type_text_panics_naming_an_input_that_takes_no_text() {
    let page = mount(|| view! { <input type="checkbox" /> }).await;

    page.find("input").type_text("x").await;
}

// The browser throws for a file input's value, which would skip the panic
// hook and leave the page mounted.
#[wasm_bindgen_test]
#[should_panic(
    expected = "leptotes: `type_text` types into a text field, not: <input type=\"file\">"
)]
async fn type_text_panics_naming_a_file_input() {
    let page = mount(|| view! { <input type="file" /> }).await;

    page.find("input").type_text("a.txt").await;
}

#[wasm_bindgen_test]
async fn type_text_into_a_number_box_reads_what_is_not_a_number_as_empty() {
    let page = mount(|| view! { <input type="number" value="2" /> }).await;

    page.find("input").type_text("two").await;

    assert_eq!(page.find("input").value(), "", "{page}");
}

#[wasm_bindgen_test]
#[should_panic(
    expected = "leptotes: `type_text` cannot act on a disabled element: <input disabled=\"\">"
)]
async fn type_text_panics_naming_a_disabled_input() {
    let page = mount(|| view! { <input disabled /> }).await;

    page.find("input").type_text("x").await;
}

// `<fieldset disabled>` disables what it holds, which the field's own
// `disabled` does not show.
#[wasm_bindgen_test]
#[should_panic(expected = "leptotes: `type_text` cannot act on a disabled element: <textarea>")]
async fn type_text_panics_inside_a_disabled_fieldset() {
    let page = mount(|| view! { <fieldset disabled><textarea></textarea></fieldset> }).await;

    page.find("textarea").type_text("x").await;
}

#[wasm_bindgen_test]
#[should_panic(
    expected = "leptotes: `type_text` cannot type into a read-only field: <input readonly=\"\">"
)]
async fn type_text_panics_naming_a_read_only_input() {
    let page = mount(|| view! { <input readonly /> }).await;

    page.find("input").type_text("x").await;
}

#[wasm_bindgen_test]
#[should_panic(
    expected = "leptotes: `type_text` cannot type into a read-only field: <textarea readonly=\"\">"
)]
async fn type_text_panics_naming_a_read_only_textarea() {
    let page = mount(|| view! { <textarea readonly></textarea> }).await;

    page.find("textarea").type_text("x").await;
}

// Preselected `b`, so that choosing `a`, at index 0, is a change.
#[wasm_bindgen_test]
async fn choose_picks_the_first_option() {
    let page = mount(|| {
        view! { <select><option value="a">"A"</option><option value="b" selected>"B"</option></select> }
    }).await;

    page.find("select").choose("a").await;

    assert_eq!(page.find("select").value(), "a", "{page}");
}

#[wasm_bindgen_test]
#[should_panic(
    expected = "leptotes: `choose` cannot act on a disabled element: <select disabled=\"\">"
)]
async fn choose_panics_naming_a_disabled_select() {
    let page = mount(|| view! { <select disabled><option value="a">"A"</option></select> }).await;

    page.find("select").choose("a").await;
}

#[wasm_bindgen_test]
#[should_panic(expected = "leptotes: `choose` cannot pick the disabled option `b`: <select>")]
async fn choose_panics_naming_a_disabled_option() {
    let page = mount(|| {
        view! { <select><option value="a">"A"</option><option value="b" disabled>"B"</option></select> }
    }).await;

    page.find("select").choose("b").await;
}

#[wasm_bindgen_test]
#[should_panic(
    expected = "leptotes: `check` cannot act on a disabled element: <input type=\"checkbox\" disabled=\"\">"
)]
async fn check_panics_naming_a_disabled_box() {
    let page = mount(|| view! { <input type="checkbox" disabled /> }).await;

    page.find("input").check().await;
}

#[wasm_bindgen_test]
async fn blur_fires_blur_then_focusout() {
    let seen = log();
    let page = mount(move || {
        view! { <input on:blur=move |_| note(seen, "blur") on:focusout=move |_| note(seen, "focusout") /> }
    }).await;

    page.find("input").blur().await;

    assert_eq!(seen.get_untracked(), ["blur", "focusout"], "{page}");
}

#[wasm_bindgen_test]
async fn blur_does_not_reach_an_ancestor() {
    let seen = log();
    let page =
        mount(move || view! { <form on:blur=move |_| note(seen, "blur")><input /></form> }).await;

    page.find("input").blur().await;

    assert_eq!(seen.get_untracked(), Vec::<String>::new(), "{page}");
}

// A handler can cancel a key, as a real one can.
#[wasm_bindgen_test]
async fn press_s_keydown_can_be_cancelled() {
    let seen = log();
    let page = mount(move || {
        view! {
            <input on:keydown=move |ev| {
                ev.prevent_default();
                note(seen, ev.default_prevented().to_string());
            } />
        }
    })
    .await;

    page.find("input").press("a").await;

    assert_eq!(seen.get_untracked(), ["true"], "{page}");
}

#[wasm_bindgen_test]
async fn press_enter_submits_no_form() {
    let seen = log();
    let page = mount(move || {
        view! { <form on:submit=move |ev| { ev.prevent_default(); note(seen, "submit") }><input /></form> }
    }).await;

    page.find("input").press("Enter").await;

    assert_eq!(seen.get_untracked(), Vec::<String>::new(), "{page}");
}

// Leptos redraws from a task it queues, so each of these reads the page
// only after the action's wait for Leptos.
#[wasm_bindgen_test]
async fn the_page_shows_what_a_typed_value_changed() {
    let page = mount(|| {
        let text = RwSignal::new(String::new());
        view! { <input on:input=move |ev| text.set(event_target_value(&ev)) /><p>{text}</p> }
    })
    .await;

    page.find("input").type_text("hi").await;

    assert_eq!(page.find("p").text(), "hi", "{page}");
}

#[wasm_bindgen_test]
async fn the_page_shows_what_a_chosen_option_changed() {
    let page = mount(|| {
        let chosen = RwSignal::new(String::new());
        view! {
            <select on:change=move |ev| chosen.set(event_target_value(&ev))>
                <option value="a">"A"</option><option value="b">"B"</option>
            </select>
            <p>{chosen}</p>
        }
    })
    .await;

    page.find("select").choose("b").await;

    assert_eq!(page.find("p").text(), "b", "{page}");
}

#[wasm_bindgen_test]
async fn the_page_shows_what_a_checked_box_changed() {
    let page = mount(|| {
        let on = RwSignal::new(false);
        view! { <input type="checkbox" on:change=move |ev| on.set(event_target_checked(&ev)) /><p>{move || on.get().to_string()}</p> }
    }).await;

    page.find("input").check().await;

    assert_eq!(page.find("p").text(), "true", "{page}");
}

#[wasm_bindgen_test]
async fn the_page_shows_what_a_blur_changed() {
    let page = mount(|| {
        let left = RwSignal::new(false);
        view! { <input on:blur=move |_| left.set(true) /><p>{move || left.get().to_string()}</p> }
    })
    .await;

    page.find("input").blur().await;

    assert_eq!(page.find("p").text(), "true", "{page}");
}

#[wasm_bindgen_test]
async fn the_page_shows_what_a_pressed_key_changed() {
    let page = mount(|| {
        let key = RwSignal::new(String::new());
        view! { <input on:keydown=move |ev| key.set(ev.key()) /><p>{key}</p> }
    })
    .await;

    page.find("input").press("Enter").await;

    assert_eq!(page.find("p").text(), "Enter", "{page}");
}

// The harness logs a handler's panic and runs the rest of the test, so the
// page stays until the test ends. The panic's message shows in the output.
#[wasm_bindgen_test]
async fn a_handler_s_panic_leaves_the_page_mounted() {
    let page = mount(
        || view! { <button on:click=|_| panic!("a handler panicked on purpose")>"x"</button> },
    )
    .await;

    page.find("button").click().await;

    assert_eq!(page.count("button"), 1, "{page}");
}

#[wasm_bindgen_test]
#[should_panic(
    expected = "leptotes: `click` cannot act on a disabled element: <button disabled=\"\">"
)]
async fn click_panics_naming_a_disabled_button() {
    let page = mount(|| view! { <button disabled>"x"</button> }).await;

    page.find("button").click().await;
}

#[wasm_bindgen_test]
#[should_panic(
    expected = "leptotes: `blur` cannot act on a disabled element: <input disabled=\"\">"
)]
async fn blur_panics_naming_a_disabled_input() {
    let page = mount(|| view! { <input disabled /> }).await;

    page.find("input").blur().await;
}

#[wasm_bindgen_test]
#[should_panic(
    expected = "leptotes: `press` cannot act on a disabled element: <input disabled=\"\">"
)]
async fn press_panics_naming_a_disabled_input() {
    let page = mount(|| view! { <input disabled /> }).await;

    page.find("input").press("Enter").await;
}

// `readonly` does not apply to a range, so a user can still drag it.
#[wasm_bindgen_test]
async fn type_text_moves_a_range_marked_read_only() {
    let page = mount(|| view! { <input type="range" readonly min="0" max="10" /> }).await;

    page.find("input").type_text("3").await;

    assert_eq!(page.find("input").value(), "3", "{page}");
}

#[wasm_bindgen_test]
async fn type_text_sets_a_color_marked_read_only() {
    let page = mount(|| view! { <input type="color" readonly /> }).await;

    page.find("input").type_text("#ff0000").await;

    assert_eq!(page.find("input").value(), "#ff0000", "{page}");
}

#[wasm_bindgen_test]
async fn choose_picks_an_enabled_option_past_a_disabled_one_with_the_same_value() {
    let page = mount(|| {
        view! {
            <select>
                <option value="a">"first"</option>
                <option value="x" disabled>"second"</option>
                <option value="x">"third"</option>
            </select>
        }
    })
    .await;

    page.find("select").choose("x").await;

    assert_eq!(page.texts("option:checked"), ["third"], "{page}");
}

#[wasm_bindgen_test]
async fn choose_fires_nothing_for_the_option_already_chosen() {
    let seen = log();
    let page = mount(move || choices(seen)).await;

    page.find("select").choose("a").await;

    assert_eq!(seen.get_untracked(), Vec::<String>::new(), "{page}");
}

fn multiple_choices(seen: RwSignal<Vec<String>>) -> impl IntoView {
    view! {
        <select multiple on:input=move |_| note(seen, "input") on:change=move |_| note(seen, "change")>
            <option value="a" selected>"A"</option>
            <option value="b" selected>"B"</option>
            <option value="c">"C"</option>
        </select>
    }
}

#[wasm_bindgen_test]
async fn choose_leaves_its_option_the_only_one_chosen_in_a_multiple_select() {
    let page = mount(|| multiple_choices(log())).await;

    page.find("select").choose("c").await;

    assert_eq!(page.texts("option:checked"), ["C"], "{page}");
}

#[wasm_bindgen_test]
async fn choose_fires_input_then_change_when_it_narrows_a_multiple_selection() {
    let seen = log();
    let page = mount(move || multiple_choices(seen)).await;

    page.find("select").choose("b").await;

    assert_eq!(seen.get_untracked(), ["input", "change"], "{page}");
}

#[wasm_bindgen_test]
async fn type_text_stops_at_an_input_s_maxlength() {
    let page = mount(|| view! { <input maxlength="3" /> }).await;

    page.find("input").type_text("abcdef").await;

    assert_eq!(page.find("input").value(), "abc", "{page}");
}

#[wasm_bindgen_test]
async fn type_text_stops_at_a_textarea_s_maxlength() {
    let page = mount(|| view! { <textarea maxlength="3"></textarea> }).await;

    page.find("textarea").type_text("abcdef").await;

    assert_eq!(page.find("textarea").value(), "abc", "{page}");
}

// A browser counts `maxlength` in UTF-16 code units, and the emoji is two.
#[wasm_bindgen_test]
async fn type_text_leaves_out_a_character_that_straddles_maxlength() {
    let page = mount(|| view! { <input maxlength="2" /> }).await;

    page.find("input").type_text("a\u{1f600}").await;

    assert_eq!(page.find("input").value(), "a", "{page}");
}

// `maxlength` applies to the text types alone.
#[wasm_bindgen_test]
async fn type_text_ignores_maxlength_on_a_number_box() {
    let page = mount(|| view! { <input type="number" maxlength="3" /> }).await;

    page.find("input").type_text("123456").await;

    assert_eq!(page.find("input").value(), "123456", "{page}");
}

#[wasm_bindgen_test]
async fn type_text_fires_no_change_for_the_text_the_box_holds() {
    let seen = log();
    let page = mount(move || {
        view! { <input value="same" on:input=move |_| note(seen, "input") on:change=move |_| note(seen, "change") /> }
    }).await;

    page.find("input").type_text("same").await;

    assert_eq!(seen.get_untracked(), ["input"], "{page}");
}

#[wasm_bindgen_test]
async fn press_s_events_name_the_key_and_carry_no_code() {
    let seen = log();
    let page = mount(move || {
        view! { <input on:keydown=move |ev| note(seen, format!("{} {:?} {}", ev.key(), ev.code(), ev.key_code())) /> }
    }).await;

    page.find("input").press("Enter").await;

    assert_eq!(seen.get_untracked(), ["Enter \"\" 0"], "{page}");
}

// tachys queues `prop:value` writes in a microtask; `mount` must settle them
// before returning so reads and actions right after `mount` see the starting
// value instead of racing with it.
#[wasm_bindgen_test]
async fn mount_settles_prop_value_before_returning() {
    let page = mount(|| view! { <input type="number" prop:value="0.25" /> }).await;

    assert_eq!(page.find("input").value(), "0.25", "{page}");
}

#[wasm_bindgen_test]
async fn typing_right_after_mount_is_not_overwritten_by_prop_value() {
    let page = mount(|| view! { <input type="number" prop:value="0.25" /> }).await;

    page.find("input").type_text("7").await;

    assert_eq!(page.find("input").value(), "7", "{page}");
}

#[wasm_bindgen_test]
async fn dispatch_fires_the_named_event_and_updates_the_page() {
    let page = mount(|| {
        let clicked = RwSignal::new(false);
        view! {
            <input type="color" on:click=move |_| clicked.set(true) />
            <p>{move || clicked.get().to_string()}</p>
        }
    })
    .await;

    page.find("input").dispatch("click").await;

    assert_eq!(page.find("p").text(), "true", "{page}");
}

#[wasm_bindgen_test]
async fn dispatch_s_event_bubbles_to_an_ancestor() {
    let seen = log();
    let page = mount(move || {
        view! { <div on:click=move |_| note(seen, "click")><button>"x"</button></div> }
    })
    .await;

    page.find("button").dispatch("click").await;

    assert_eq!(seen.get_untracked(), ["click"], "{page}");
}

#[wasm_bindgen_test]
async fn dispatch_runs_no_default_action() {
    let seen = log();
    let page = mount(move || {
        view! { <input type="checkbox" on:click=move |_| note(seen, "click") /> }
    })
    .await;

    page.find("input").dispatch("click").await;

    assert_eq!(seen.get_untracked(), ["click"], "{page}");
    assert_eq!(page.count("input:checked"), 0, "{page}");
}

#[wasm_bindgen_test]
#[should_panic(
    expected = "leptotes: `dispatch` cannot act on a disabled element: <button disabled=\"\">"
)]
async fn dispatch_panics_naming_a_disabled_element() {
    let page = mount(|| view! { <button disabled>"x"</button> }).await;

    page.find("button").dispatch("click").await;
}

#[wasm_bindgen_test]
async fn dispatch_fires_a_custom_event() {
    let seen = log();
    let page = mount(move || {
        leptos::html::div().on(
            leptos::ev::Custom::new("ping"),
            move |_: leptos::web_sys::Event| note(seen, "ping"),
        )
    })
    .await;

    page.find("div").dispatch("ping").await;

    assert_eq!(seen.get_untracked(), ["ping"], "{page}");
}

#[wasm_bindgen_test]
async fn dispatch_s_event_is_cancelable() {
    let prevented = RwSignal::new(false);
    let page = mount(move || {
        view! {
            <button on:click=move |ev| {
                ev.prevent_default();
                prevented.set(ev.default_prevented());
            }>"x"</button>
        }
    })
    .await;

    page.find("button").dispatch("click").await;

    assert!(prevented.get_untracked(), "{page}");
}

#[wasm_bindgen_test]
#[should_panic(expected = "leptotes: the element is no longer in the page: <p>old</p>")]
async fn dispatch_panics_on_a_detached_element() {
    let (_page, p) = a_removed_element().await;

    p.dispatch("click").await;
}
