//! The browser lane, run with `scripts/browser-tests.sh`.
//!
//! A panic aborts the wasm instance before a `Page` drops, so a
//! `should_panic` test leaves its container in the document. Every query is
//! scoped to its own page's container, so the others do not see it.
#![cfg(target_arch = "wasm32")]

use leptos::prelude::*;
use leptotes::browser::mount;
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
