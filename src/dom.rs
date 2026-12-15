//! The native lane: a view rendered to its HTML string, and parsed so a test
//! can query it by CSS selector.

use std::borrow::Cow;
use std::collections::{BTreeSet, HashSet};
use std::fmt;
use std::ops::Deref;

use cssparser::{
    AtRuleParser, CowRcStr, DeclarationParser, ParseError, Parser, ParserState,
    QualifiedRuleParser, RuleBodyItemParser, RuleBodyParser, StyleSheetParser, Token,
    parse_important,
};
use html5ever::tendril::TendrilSink;
use html5ever::tree_builder::TreeBuilderOpts;
use html5ever::{ParseOpts, QualName, driver, local_name, ns};
use leptos::prelude::Owner;
use leptos::tachys::view::RenderHtml;
use scraper::{ElementRef, Html, HtmlTreeSink, Selector};

use crate::common::{TOP_LEVEL, collapse_whitespace, the_match, the_root};

/// Render a Leptos view to its server-side HTML string.
///
/// Takes a closure so the view (and any signals it creates) is constructed
/// inside the temporary [`Owner`], matching how Leptos renders in production.
///
/// The string is Leptos's SSR output as is, hydration markers included: reactive
/// text next to static text comes out as `<button>Clicked <!>3<!> times</button>`.
/// An exact comparison holds only where no marker appears.
#[must_use]
pub fn render<F, V>(view_fn: F) -> String
where
    F: FnOnce() -> V,
    V: RenderHtml,
{
    let owner = Owner::new();
    owner.with(|| view_fn().to_html())
}

/// Render a view as [`render`] does and parse the HTML for querying.
///
/// ```
/// use leptos::prelude::*;
///
/// let dom = leptotes::dom(|| {
///     let n = RwSignal::new(3);
///     view! { <button class="primary">"Clicked " {move || n.get()} " times"</button> }
/// });
/// assert_eq!(dom.find("button.primary").text(), "Clicked 3 times", "{dom}");
/// ```
#[must_use]
pub fn dom<F, V>(view_fn: F) -> Dom
where
    F: FnOnce() -> V,
    V: RenderHtml,
{
    Dom::from_html(render(view_fn))
}

/// Rendered HTML, parsed so a test can query it by CSS selector.
///
/// Every query takes a CSS selector and sees the elements in document
/// order, leaving out what is inside a `<template>`, as a browser's queries
/// do. `:scope > *` selects the top-level elements, and
/// [`root`](Self::root) is the one element a component renders at its root
/// (for a whole document, the top level is what its `<head>` and `<body>`
/// held). A `Dom` prints as the HTML it was parsed from, `<!>` markers and
/// all, so `"{dom}"` in an assertion's message shows what was rendered.
pub struct Dom {
    html: String,
    tree: Html,
}

impl Dom {
    /// Parse an HTML fragment, such as the string [`render`](crate::render)
    /// returns.
    ///
    /// A fragment whose first element is one only SVG has (`<g>`, `<line>`,
    /// `<marker>`) is parsed as the contents of an `<svg>`, and any other as
    /// the contents of a `<template>`. Either way the `<html>`, `<head>`, and
    /// `<body>` tags of a whole document are dropped.
    #[must_use]
    pub fn parse(html: &str) -> Self {
        Self::from_html(html.to_owned())
    }

    fn from_html(html: String) -> Self {
        // A `<template>` rather than scraper's `<body>`, so that a component
        // whose root is a `<tr>` or `<td>` keeps its tags, as it does in a
        // browser's `template.innerHTML`.
        let context = if first_tag(&html).is_some_and(is_svg_only) {
            QualName::new(None, ns!(svg), local_name!("svg"))
        } else {
            QualName::new(None, ns!(html), local_name!("template"))
        };
        // Scripting off, or a `<noscript>`'s children are text.
        let options = ParseOpts {
            tree_builder: TreeBuilderOpts {
                scripting_enabled: false,
                ..TreeBuilderOpts::default()
            },
            ..ParseOpts::default()
        };
        let sink = HtmlTreeSink::new(Html::new_fragment());
        let tree = driver::parse_fragment(sink, options, context, Vec::new(), false).one(&*html);
        Self { html, tree }
    }

    fn top(&self) -> Element<'_> {
        Element(self.tree.root_element())
    }

    /// The one top-level element: a component's root.
    ///
    /// ```
    /// use leptos::prelude::*;
    ///
    /// let dom = leptotes::dom(|| view! { <nav class="bar sticky"><a href="/">"Home"</a></nav> });
    /// assert_eq!(dom.root().attr("class"), Some("bar sticky"), "{dom}");
    /// ```
    ///
    /// # Panics
    ///
    /// Unless exactly one element is at the top level, printing the HTML
    /// as parsed. Text beside it is not counted.
    #[must_use]
    #[track_caller]
    pub fn root(&self) -> Element<'_> {
        the_root(self.top().find_all(TOP_LEVEL), || self.top().0.inner_html())
    }

    /// How many elements match `selector`.
    ///
    /// # Panics
    ///
    /// If `selector` is not a selector leptotes supports.
    #[must_use]
    #[track_caller]
    pub fn count(&self, selector: &str) -> usize {
        self.top().count(selector)
    }

    /// The one element that matches `selector`.
    ///
    /// # Panics
    ///
    /// Unless exactly one element matches, naming the selector and the
    /// number found and printing the HTML as it was parsed; or if `selector`
    /// is not a selector leptotes supports.
    #[must_use]
    #[track_caller]
    pub fn find(&self, selector: &str) -> Element<'_> {
        the_match(self.top().find_all(selector), selector, || {
            self.top().0.inner_html()
        })
    }

    /// Every element that matches `selector`, none included.
    ///
    /// # Panics
    ///
    /// If `selector` is not a selector leptotes supports.
    #[must_use]
    #[track_caller]
    pub fn find_all(&self, selector: &str) -> Vec<Element<'_>> {
        self.top().find_all(selector)
    }

    /// The [text](Element::text) of each element that matches `selector`.
    ///
    /// # Panics
    ///
    /// If `selector` is not a selector leptotes supports.
    #[must_use]
    #[track_caller]
    pub fn texts(&self, selector: &str) -> Vec<String> {
        self.top().texts(selector)
    }

    /// The value of attribute `name` on each element that matches
    /// `selector`, `None` for a match without it. To read only the matches
    /// that have it, put it in the selector: `attrs("a[href]", "href")`.
    ///
    /// # Panics
    ///
    /// If `selector` is not a selector leptotes supports.
    #[must_use]
    #[track_caller]
    pub fn attrs(&self, selector: &str, name: &str) -> Vec<Option<&str>> {
        self.top().attrs(selector, name)
    }

    /// The [text content](Element::text_content) of each element that
    /// matches `selector`.
    ///
    /// # Panics
    ///
    /// If `selector` is not a selector leptotes supports.
    #[must_use]
    #[track_caller]
    pub fn text_contents(&self, selector: &str) -> Vec<String> {
        self.top().text_contents(selector)
    }

    /// Every class name an element in this `Dom` carries that appears in no
    /// selector of `css`, sorted and deduplicated.
    ///
    /// ```
    /// use leptos::prelude::*;
    ///
    /// let dom = leptotes::dom(|| view! { <button class="btn primary missing">"Go"</button> });
    /// let css = "@layer app { .btn { color: inherit; } .btn.primary:hover { opacity: 0.9; } }";
    /// assert_eq!(dom.classes_without_a_rule(css), ["missing"], "{dom}");
    /// ```
    #[must_use]
    pub fn classes_without_a_rule(&self, css: &str) -> Vec<&str> {
        let ruled = stylesheet_classes(css);
        let classes: BTreeSet<&str> = self
            .attrs("[class]", "class")
            .into_iter()
            .flatten()
            .flat_map(str::split_ascii_whitespace)
            .collect();
        classes
            .into_iter()
            .filter(|class| !ruled.contains(*class))
            .collect()
    }
}

impl fmt::Display for Dom {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.html)
    }
}

impl fmt::Debug for Dom {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Dom").field(&self.html).finish()
    }
}

/// One element of a [`Dom`]. Its queries see only its descendants, not the
/// element itself. It prints as its own markup, serialized again from the
/// parsed tree, so a `<!>` marker prints as `<!---->`.
#[derive(Clone, Copy)]
pub struct Element<'a>(ElementRef<'a>);

impl<'a> Element<'a> {
    /// The element's [`text_content`](Self::text_content) with HTML
    /// whitespace trimmed and collapsed to single spaces, so it compares
    /// exactly: `<p>\n  two   words \n</p>` reads `two words`. A
    /// non-breaking space is not HTML whitespace, so it stays.
    #[must_use]
    pub fn text(&self) -> String {
        collapse_whitespace(&self.text_content())
    }

    /// The element's text as the DOM's `textContent` reads it: the text of
    /// every descendant with its whitespace kept, joined with nothing
    /// between, so `<h1>A</h1><p>B</p>` reads `AB`. For a `<pre>`'s code or a
    /// `<style>`'s stylesheet.
    ///
    /// It is the text a browser's parser yields, not the source: a newline
    /// directly after `<pre>` or `<textarea>` is dropped, and CR and CRLF
    /// become LF. Entities are decoded, except in an HTML `<style>` or
    /// `<script>` (one inside an `<svg>` is decoded). Leptos's `<!>` markers
    /// are left out.
    #[must_use]
    pub fn text_content(&self) -> String {
        self.0
            .descendants()
            .filter(|node| !in_template(node))
            .filter_map(|node| {
                let text: &str = node.value().as_text()?;
                Some(if markers_are_text(&node) {
                    Cow::Owned(text.replace("<!>", ""))
                } else {
                    Cow::Borrowed(text)
                })
            })
            .collect()
    }

    /// The value of attribute `name`, or `None` if the element lacks it.
    #[must_use]
    pub fn attr(&self, name: &str) -> Option<&'a str> {
        self.0.attr(name)
    }

    /// The value of CSS property `property` as the element's `style`
    /// attribute declares it, without `!important`, or `None` if it is not
    /// declared there. A shorthand neither answers for its longhands nor
    /// resets them (`padding` for `padding-left`).
    ///
    /// ```
    /// use leptos::prelude::*;
    ///
    /// let dom = leptotes::dom(|| view! { <a style:padding-left="20px">"In one"</a> });
    /// assert_eq!(dom.find("a").style("padding-left"), Some("20px"), "{dom}");
    /// ```
    #[must_use]
    pub fn style(&self, property: &str) -> Option<&'a str> {
        let mut parser = Parser::new(self.attr("style")?);
        RuleBodyParser::new(&mut parser, &mut StyleAttribute)
            .filter_map(Result::ok)
            .filter(|declaration| {
                if property.starts_with("--") {
                    *declaration.name == *property
                } else {
                    declaration.name.eq_ignore_ascii_case(property)
                }
            })
            // The last of the important ones, else the last.
            .max_by_key(|declaration| declaration.important)
            .map(|declaration| declaration.value)
    }

    /// How many of the element's descendants match `selector`.
    ///
    /// # Panics
    ///
    /// If `selector` is not a selector leptotes supports.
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
    /// number found and printing this element's markup; or if `selector` is
    /// not a selector leptotes supports.
    #[must_use]
    #[track_caller]
    pub fn find(&self, selector: &str) -> Element<'a> {
        the_match(self.find_all(selector), selector, || self.to_string())
    }

    /// Every descendant that matches `selector`, none included.
    ///
    /// # Panics
    ///
    /// If `selector` is not a selector leptotes supports.
    #[must_use]
    #[track_caller]
    pub fn find_all(&self, selector: &str) -> Vec<Element<'a>> {
        self.0
            .select(&parse_selector(selector))
            .filter(|found| !in_template(found))
            .map(Element)
            .collect()
    }

    /// The [text](Element::text) of each descendant that matches `selector`.
    ///
    /// # Panics
    ///
    /// If `selector` is not a selector leptotes supports.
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
    /// If `selector` is not a selector leptotes supports.
    #[must_use]
    #[track_caller]
    pub fn attrs(&self, selector: &str, name: &str) -> Vec<Option<&'a str>> {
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
    /// If `selector` is not a selector leptotes supports.
    #[must_use]
    #[track_caller]
    pub fn text_contents(&self, selector: &str) -> Vec<String> {
        self.find_all(selector)
            .iter()
            .map(Element::text_content)
            .collect()
    }
}

impl fmt::Display for Element<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0.html())
    }
}

impl fmt::Debug for Element<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Element").field(&self.0.html()).finish()
    }
}

// ego-tree's `NodeRef`, which scraper does not re-export.
type Node<'a> = <ElementRef<'a> as Deref>::Target;

// scraper keeps a `<template>`'s contents under a fragment node below the
// element, where its traversals reach them and a browser's do not.
fn in_template(node: &Node<'_>) -> bool {
    node.ancestors()
        .any(|ancestor| ancestor.value().is_fragment() && ancestor.parent().is_some())
}

// Whether `node` is text in an HTML element whose contents the parser reads
// as text alone, so that a `<!>` marker there is no comment node. A
// `<textarea>` or `<title>` whose own text spells `&lt;!&gt;` loses that too.
fn markers_are_text(node: &Node<'_>) -> bool {
    const TEXT_ONLY: [&str; 8] = [
        "iframe", "noembed", "noframes", "script", "style", "textarea", "title", "xmp",
    ];
    node.parent()
        .and_then(|parent| parent.value().as_element())
        .is_some_and(|parent| parent.name.ns == ns!(html) && TEXT_ONLY.contains(&parent.name()))
}

/// The name of the first element in `html`.
fn first_tag(html: &str) -> Option<&str> {
    html.split('<')
        .skip(1)
        .find(|rest| rest.starts_with(|c: char| c.is_ascii_alphabetic()))
        .map(|rest| {
            // The whole name, so that `line-chart` is not `line`.
            let end = rest
                .find(|c: char| c.is_ascii_whitespace() || c == '/' || c == '>')
                .unwrap_or(rest.len());
            &rest[..end]
        })
}

/// Whether SVG has an element of this name and HTML does not. `a`, `script`,
/// `style`, and `title` are in both, so a fragment that starts with one is
/// parsed as HTML.
fn is_svg_only(name: &str) -> bool {
    const SVG_ONLY: [&str; 33] = [
        "animate",
        "animateMotion",
        "animateTransform",
        "circle",
        "clipPath",
        "defs",
        "desc",
        "ellipse",
        "filter",
        "foreignObject",
        "g",
        "image",
        "line",
        "linearGradient",
        "marker",
        "mask",
        "metadata",
        "mpath",
        "path",
        "pattern",
        "polygon",
        "polyline",
        "radialGradient",
        "rect",
        "set",
        "stop",
        "switch",
        "symbol",
        "text",
        "textPath",
        "tspan",
        "use",
        "view",
    ];
    // The filter primitives: `feBlend`, `feGaussianBlur`, and the rest.
    let filter_primitive = name
        .strip_prefix("fe")
        .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_uppercase()));
    filter_primitive || SVG_ONLY.contains(&name)
}

/// One declaration of a `style` attribute, its value as written.
struct Declaration<'i> {
    name: CowRcStr<'i>,
    value: &'i str,
    important: bool,
}

/// Reads a `style` attribute's declarations, as cssparser tokenizes them.
struct StyleAttribute;

impl<'i> DeclarationParser<'i> for StyleAttribute {
    type Declaration = Declaration<'i>;
    type Error = ();

    fn parse_value(
        &mut self,
        name: CowRcStr<'i>,
        input: &mut Parser<'i>,
        _: &ParserState,
    ) -> Result<Declaration<'i>, ParseError<()>> {
        input.skip_whitespace();
        let start = input.position();
        let mut end = start;
        let mut important = false;
        loop {
            if input
                .try_parse(|input| {
                    parse_important(input)?;
                    input.expect_exhausted()
                })
                .is_ok()
            {
                important = true;
                break;
            }
            let Ok(token) = input.next() else { break };
            if matches!(token, Token::Delim('!')) {
                return Err(ParseError::custom(()));
            }
            if matches!(
                token,
                Token::Function(_)
                    | Token::ParenthesisBlock
                    | Token::SquareBracketBlock
                    | Token::CurlyBracketBlock
            ) {
                // Consumed now, so that `end` falls after the block.
                input.parse_nested_block(|block| {
                    while block.next().is_ok() {}
                    Ok::<_, ParseError<()>>(())
                })?;
            }
            end = input.position();
        }
        if start == end && !name.starts_with("--") {
            return Err(ParseError::custom(()));
        }
        Ok(Declaration {
            name,
            value: input.slice(start..end),
            important,
        })
    }
}

impl<'i> AtRuleParser<'i> for StyleAttribute {
    type Prelude = ();
    type AtRule = Declaration<'i>;
    type Error = ();
}

impl<'i> QualifiedRuleParser<'i> for StyleAttribute {
    type Prelude = ();
    type QualifiedRule = Declaration<'i>;
    type Error = ();
}

impl<'i> RuleBodyItemParser<'i, Declaration<'i>, ()> for StyleAttribute {
    fn parse_declarations(&self) -> bool {
        true
    }

    fn parse_qualified(&self) -> bool {
        true
    }
}

fn stylesheet_classes(css: &str) -> HashSet<String> {
    let mut classes = StylesheetClasses(HashSet::new());
    let mut parser = Parser::new(css);
    for _ in StyleSheetParser::new(&mut parser, &mut classes) {}
    classes.0
}

fn collect_selector_classes(
    input: &mut Parser<'_>,
    classes: &mut Vec<String>,
) -> Result<(), ParseError<()>> {
    while let Ok(token) = input.next() {
        match token {
            Token::Semicolon => return Err(ParseError::custom(())),
            Token::Delim('.') => match input.next_including_whitespace() {
                Ok(Token::Ident(name)) => classes.push(name.to_string()),
                Ok(Token::Semicolon) => return Err(ParseError::custom(())),
                _ => {}
            },
            Token::Function(_) => {
                input.parse_nested_block(|block| collect_selector_classes(block, classes))?;
            }
            _ => {}
        }
    }
    Ok(())
}

struct StylesheetClasses(HashSet<String>);

impl<'i> QualifiedRuleParser<'i> for StylesheetClasses {
    type Prelude = Vec<String>;
    type QualifiedRule = ();
    type Error = ();

    fn parse_prelude(
        &mut self,
        input: &mut Parser<'i>,
    ) -> Result<Self::Prelude, ParseError<Self::Error>> {
        let mut found = Vec::new();
        collect_selector_classes(input, &mut found)?;
        Ok(found)
    }

    fn parse_block(
        &mut self,
        prelude: Self::Prelude,
        _: &ParserState,
        input: &mut Parser<'i>,
    ) -> Result<Self::QualifiedRule, ParseError<Self::Error>> {
        self.0.extend(prelude);
        for _ in RuleBodyParser::new(input, self) {}
        Ok(())
    }
}

impl<'i> AtRuleParser<'i> for StylesheetClasses {
    type Prelude = ();
    type AtRule = ();
    type Error = ();

    fn parse_prelude(
        &mut self,
        _: CowRcStr<'i>,
        input: &mut Parser<'i>,
    ) -> Result<Self::Prelude, ParseError<Self::Error>> {
        while input.next().is_ok() {}
        Ok(())
    }

    fn parse_block(
        &mut self,
        (): Self::Prelude,
        _: &ParserState,
        input: &mut Parser<'i>,
    ) -> Result<Self::AtRule, ParseError<Self::Error>> {
        for _ in RuleBodyParser::new(input, self) {}
        Ok(())
    }
}

impl DeclarationParser<'_> for StylesheetClasses {
    type Declaration = ();
    type Error = ();
}

impl RuleBodyItemParser<'_, (), ()> for StylesheetClasses {
    fn parse_declarations(&self) -> bool {
        true
    }

    fn parse_qualified(&self) -> bool {
        true
    }
}

#[track_caller]
fn parse_selector(selector: &str) -> Selector {
    match Selector::parse(selector) {
        Ok(parsed) => parsed,
        Err(error) => {
            panic!("leptotes: `{selector}` is not a selector leptotes supports: {error:?}")
        }
    }
}

#[cfg(test)]
mod tests {
    use leptos::prelude::*;

    use super::{Dom, Element, dom, render};

    #[test]
    fn renders_static_markup_to_html() {
        assert_eq!(render(|| view! { <p>"hello"</p> }), "<p>hello</p>");
    }

    #[test]
    fn renders_the_current_value_of_a_signal() {
        let html = render(|| {
            let n = RwSignal::new(3);
            view! { <span>{move || n.get()}</span> }
        });
        assert_eq!(html, "<span>3</span>");
    }

    #[test]
    fn reactive_text_beside_static_text_keeps_its_hydration_markers() {
        let html = render(|| {
            let n = RwSignal::new(3);
            view! { <button>"Clicked " {move || n.get()} " times"</button> }
        });
        assert_eq!(html, "<button>Clicked <!>3<!> times</button>");
    }

    #[test]
    fn the_view_sees_context_provided_inside_render() {
        // Without the owner, `provide_context` has nowhere to store the
        // value and `use_context` falls back to -1.
        let html = render(|| {
            provide_context(42_i32);
            view! { <span>{use_context::<i32>().unwrap_or(-1)}</span> }
        });
        assert_eq!(html, "<span>42</span>");
    }

    fn list() -> Dom {
        Dom::parse(r#"<ul><li id="a">one</li><li class="x">two</li><li id="c">three</li></ul>"#)
    }

    // The `p` and `b` outside the `div` are what an `Element` query that
    // looked at the whole document would find. They come first so that the
    // document's HTML does not begin with the `div`'s markup, which would
    // let a scoped panic printing the whole document pass for one printing
    // the element.
    fn nested() -> Dom {
        Dom::parse(
            r#"<p id="out" class="x">outside</p><b>out</b><div><p id="in">inside</p><b>bold</b></div>"#,
        )
    }

    #[test]
    fn count_is_the_number_of_elements_a_selector_matches() {
        assert_eq!(list().count("li"), 3);
    }

    #[test]
    fn count_is_zero_when_nothing_matches() {
        assert_eq!(list().count("ol"), 0);
    }

    #[test]
    fn find_returns_the_one_element_a_selector_matches() {
        assert_eq!(list().find("li.x").text(), "two");
    }

    #[test]
    #[should_panic(expected = "matching `li.y`, found 0")]
    fn find_panics_when_no_element_matches() {
        let _ = list().find("li.y");
    }

    #[test]
    #[should_panic(expected = "matching `li`, found 3")]
    fn find_panics_when_several_elements_match() {
        let _ = list().find("li");
    }

    // The parser's `<tbody>` is why `table > tr` matches nothing, and the
    // HTML as written would not show it.
    #[test]
    #[should_panic(expected = "<table><tbody><tr><td>cell</td></tr></tbody></table>")]
    fn find_s_panic_prints_the_html_as_parsed() {
        let _ = Dom::parse("<table><tr><td>cell</td></tr></table>").find("table > tr");
    }

    thread_local! {
        static PANICKED_AT: std::cell::RefCell<Option<(String, u32)>> =
            const { std::cell::RefCell::new(None) };
        static RECORDING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    // `#[track_caller]` on every function between the query and its
    // `panic!` is what puts the test's own line in the report. Nothing else
    // checks it, and a panic moved into a closure would lose it.
    //
    // The hook is the whole process's, and under `cargo test` other tests
    // panic on other threads while it is in place, so it records only for
    // this thread and hands every other panic to the hook it replaced.
    #[test]
    fn a_failed_find_reports_the_line_that_called_it() {
        let previous = std::sync::Arc::new(std::panic::take_hook());
        let theirs = std::sync::Arc::clone(&previous);
        std::panic::set_hook(Box::new(move |info| {
            if RECORDING.get() {
                let at = info.location().map(|l| (l.file().to_owned(), l.line()));
                PANICKED_AT.with(|cell| *cell.borrow_mut() = at);
            } else {
                theirs(info);
            }
        }));
        let dom = list();
        RECORDING.set(true);
        let line = line!() + 1;
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| dom.find("li.y")));
        RECORDING.set(false);
        std::panic::set_hook(Box::new(move |info| previous(info)));
        assert_eq!(
            PANICKED_AT.with(|cell| cell.borrow().clone()),
            Some((file!().to_owned(), line))
        );
    }

    #[test]
    #[should_panic(expected = "`li[` is not a selector leptotes supports")]
    fn a_query_with_a_selector_leptotes_cannot_use_panics_naming_it() {
        let _ = list().count("li[");
    }

    #[test]
    fn find_all_returns_the_matches_in_document_order() {
        let dom = list();
        let ids: Vec<_> = dom
            .find_all("li[id]")
            .iter()
            .map(|li| li.attr("id"))
            .collect();
        assert_eq!(ids, [Some("a"), Some("c")]);
    }

    #[test]
    fn texts_is_the_text_of_each_match_in_document_order() {
        assert_eq!(list().texts("li"), ["one", "two", "three"]);
    }

    #[test]
    fn attrs_keeps_a_none_in_place_of_a_match_without_the_attribute() {
        assert_eq!(list().attrs("li", "id"), [Some("a"), None, Some("c")]);
    }

    #[test]
    fn text_contents_is_the_text_content_of_each_match_in_document_order() {
        let dom = Dom::parse("<pre> a </pre><pre>b\n  c</pre>");
        assert_eq!(dom.text_contents("pre"), [" a ", "b\n  c"], "{dom}");
    }

    #[test]
    fn text_leaves_out_the_hydration_markers_beside_reactive_text() {
        let dom = dom(|| {
            let n = RwSignal::new(3);
            view! { <button>"Clicked " {move || n.get()} " times"</button> }
        });
        assert_eq!(dom.find("button").text(), "Clicked 3 times", "{dom}");
    }

    #[test]
    fn text_trims_and_collapses_whitespace() {
        let dom = Dom::parse("<p>\n  two   words \n</p>");
        assert_eq!(dom.find("p").text(), "two words");
    }

    #[test]
    fn text_decodes_entities() {
        let dom = Dom::parse("<span>Signal&lt;f64&gt;</span>");
        assert_eq!(dom.find("span").text(), "Signal<f64>");
    }

    #[test]
    fn text_joins_adjacent_elements_with_nothing_between() {
        let dom = Dom::parse("<div><h1>Title</h1><p>Body</p></div>");
        assert_eq!(dom.find("div").text(), "TitleBody");
    }

    #[test]
    fn text_keeps_a_non_breaking_space() {
        let dom = Dom::parse("<span>10&nbsp;km</span>");
        assert_eq!(dom.find("span").text(), "10\u{a0}km");
    }

    #[test]
    fn text_leaves_out_what_is_inside_a_template() {
        let dom = Dom::parse("<div>shown<template>hidden</template></div>");
        assert_eq!(dom.find("div").text(), "shown");
    }

    #[test]
    fn text_content_keeps_whitespace() {
        let dom = Dom::parse("<pre>  a\n    b  </pre>");
        assert_eq!(dom.find("pre").text_content(), "  a\n    b  ", "{dom}");
    }

    #[test]
    fn text_content_leaves_out_the_hydration_markers_beside_reactive_text() {
        let dom = dom(|| {
            let n = RwSignal::new(3);
            view! { <button>"Clicked " {move || n.get()} " times"</button> }
        });
        assert_eq!(
            dom.find("button").text_content(),
            "Clicked 3 times",
            "{dom}"
        );
    }

    #[test]
    fn text_content_leaves_out_what_is_inside_a_template() {
        let dom = Dom::parse("<div> shown <template>hidden</template></div>");
        assert_eq!(dom.find("div").text_content(), " shown ", "{dom}");
    }

    // In a `<style>` the parser reads a `<!>` as text, not as a comment.
    #[test]
    fn text_content_leaves_out_the_markers_in_a_style_element() {
        let dom = dom(|| {
            let color = RwSignal::new("red");
            view! { <style>":root { color: " {move || color.get()} "; }"</style> }
        });
        assert_eq!(
            dom.find("style").text_content(),
            ":root { color: red; }",
            "{dom}"
        );
    }

    #[test]
    fn text_content_leaves_out_the_markers_in_a_textarea() {
        let dom = dom(|| {
            let n = RwSignal::new(3);
            view! { <textarea>"a " {move || n.get()} " b"</textarea> }
        });
        assert_eq!(dom.find("textarea").text_content(), "a 3 b", "{dom}");
    }

    // Anywhere else a marker is a comment, so a `<!>` in the text is text.
    #[test]
    fn text_content_keeps_text_that_spells_a_marker() {
        let dom = Dom::parse("<p>a&lt;!&gt;b</p>");
        assert_eq!(dom.find("p").text_content(), "a<!>b", "{dom}");
    }

    #[test]
    fn text_content_keeps_text_that_spells_a_marker_in_an_svg_style() {
        let dom = Dom::parse("<svg><style>a&lt;!&gt;b</style></svg>");
        assert_eq!(dom.find("style").text_content(), "a<!>b", "{dom}");
    }

    #[test]
    fn text_content_drops_the_newline_that_opens_a_pre() {
        let dom = Dom::parse("<pre>\ncode\n</pre>");
        assert_eq!(dom.find("pre").text_content(), "code\n", "{dom}");
    }

    // A stylesheet is raw text to the parser: `>` and `&amp;` stay as written.
    #[test]
    fn a_style_element_s_text_content_is_its_stylesheet() {
        let css = ".a > .b {\n  content: \"&amp;\";\n}\n";
        let dom = Dom::parse(&format!(r#"<style id="s">{css}</style>"#));
        assert_eq!(dom.find("style#s").text_content(), css, "{dom}");
    }

    #[test]
    fn scope_children_are_the_top_level_elements() {
        let dom = Dom::parse("<div><p>a</p></div><main>b</main>");
        assert_eq!(dom.texts(":scope > *"), ["a", "b"], "{dom}");
    }

    #[test]
    fn root_is_the_one_top_level_element() {
        let dom = Dom::parse(r#"<div class="page"><p>a</p><p>b</p></div>"#);
        assert_eq!(dom.root().attr("class"), Some("page"), "{dom}");
    }

    #[test]
    #[should_panic(expected = "exactly one root element, found 2")]
    fn root_panics_when_there_are_two_top_level_elements() {
        let _ = Dom::parse("<div>a</div><div>b</div>").root();
    }

    // The case a count of zero lets through: `count(":scope > :not(.page)")`
    // is 0 for an empty render too.
    #[test]
    #[should_panic(expected = "exactly one root element, found 0")]
    fn root_panics_when_nothing_was_rendered() {
        let _ = Dom::parse("").root();
    }

    #[test]
    fn root_does_not_count_top_level_text() {
        let dom = Dom::parse(r#"Label: <div class="page">a</div>"#);
        assert_eq!(dom.root().attr("class"), Some("page"), "{dom}");
    }

    #[test]
    fn an_element_s_scope_children_are_its_children() {
        let dom = Dom::parse("<ul><li>a<ul><li>b</li></ul></li></ul>");
        assert_eq!(
            dom.find(":scope > ul").texts(":scope > li"),
            ["ab"],
            "{dom}"
        );
    }

    #[test]
    fn a_query_does_not_see_inside_a_template() {
        let dom = Dom::parse("<template><p>hidden</p></template><p>shown</p>");
        assert_eq!(dom.texts("p"), ["shown"]);
    }

    #[test]
    fn a_noscript_s_children_are_elements() {
        let dom = Dom::parse(r#"<noscript><p class="warn">Enable JS</p></noscript>"#);
        assert_eq!(dom.texts("noscript p.warn"), ["Enable JS"], "{dom}");
    }

    // Parsed as HTML, `<image>` becomes `<img>`.
    #[test]
    fn a_fragment_that_starts_with_an_svg_element_is_parsed_as_svg() {
        let dom = Dom::parse(r#"<g><image href="a.png"></image></g>"#);
        assert_eq!(dom.attrs("g > image", "href"), [Some("a.png")], "{dom}");
    }

    // Parsed as HTML, `refX` becomes `refx`.
    #[test]
    fn an_svg_part_keeps_the_case_of_its_attributes() {
        let dom = Dom::parse(r#"<marker refX="5"></marker>"#);
        assert_eq!(dom.attrs("marker", "refX"), [Some("5")], "{dom}");
    }

    #[test]
    fn a_filter_primitive_is_an_svg_element() {
        let dom = Dom::parse(r#"<feGaussianBlur stdDeviation="2"></feGaussianBlur>"#);
        assert_eq!(
            dom.attrs("feGaussianBlur", "stdDeviation"),
            [Some("2")],
            "{dom}"
        );
    }

    #[test]
    fn the_first_element_decides_past_a_hydration_marker() {
        let dom = Dom::parse(r#"<!><marker refX="5"></marker>"#);
        assert_eq!(dom.attrs("marker", "refX"), [Some("5")], "{dom}");
    }

    // Parsed as SVG, a custom element's HTML children are moved out of it.
    #[test]
    fn a_custom_element_named_like_an_svg_element_is_parsed_as_html() {
        let dom = Dom::parse("<line-chart><b>in</b></line-chart>");
        assert_eq!(dom.texts("line-chart > b"), ["in"], "{dom}");
    }

    #[test]
    fn a_custom_element_that_starts_with_fe_is_parsed_as_html() {
        let dom = Dom::parse("<feed-list><b>in</b></feed-list>");
        assert_eq!(dom.texts("feed-list > b"), ["in"], "{dom}");
    }

    // Parsed as SVG, `<input>` is no void element and would hold the text.
    #[test]
    fn a_fragment_that_starts_with_an_html_element_is_parsed_as_html() {
        let dom = Dom::parse("<input>after");
        assert_eq!(dom.find("input").text(), "", "{dom}");
    }

    #[test]
    fn a_whole_document_loses_its_html_head_and_body_tags() {
        let dom = Dom::parse(
            r#"<!DOCTYPE html><html><head><title>T</title></head><body class="b"><p>x</p></body></html>"#,
        );
        assert_eq!(
            (dom.count("html, head, body"), dom.texts("title, p")),
            (0, vec!["T".to_string(), "x".to_string()]),
            "{dom}"
        );
    }

    #[test]
    fn text_includes_the_text_of_descendants() {
        let dom = Dom::parse("<p>a <b>bold</b> word</p>");
        assert_eq!(dom.find("p").text(), "a bold word");
    }

    #[test]
    fn a_table_row_outside_a_table_keeps_its_tags() {
        let dom = Dom::parse("<tr><td>cell</td></tr>");
        assert_eq!(dom.count("tr > td"), 1, "{dom}");
    }

    // The README warns that the parser adds a `<tbody>`.
    #[test]
    fn a_table_row_inside_a_table_keeps_its_tags_under_a_tbody() {
        let dom = Dom::parse("<table><tr><td>cell</td></tr></table>");
        assert_eq!(dom.count("table > tbody > tr > td"), 1, "{dom}");
    }

    #[test]
    fn attr_is_the_attribute_s_value() {
        assert_eq!(list().find("li.x").attr("class"), Some("x"));
    }

    #[test]
    fn attr_is_none_when_the_element_lacks_the_attribute() {
        assert_eq!(list().find("li.x").attr("id"), None);
    }

    #[test]
    fn a_dom_prints_as_the_html_it_was_parsed_from() {
        let html = crate::render(|| {
            let n = RwSignal::new(3);
            view! { <p>"n is " {move || n.get()}</p> }
        });
        assert_eq!(Dom::parse(&html).to_string(), html);
    }

    #[test]
    fn an_element_prints_as_its_own_markup() {
        assert_eq!(
            nested().find("div").to_string(),
            r#"<div><p id="in">inside</p><b>bold</b></div>"#
        );
    }

    #[test]
    fn an_element_prints_a_hydration_marker_as_an_empty_comment() {
        let dom = Dom::parse("<p>a<!>b</p>");
        assert_eq!(dom.find("p").to_string(), "<p>a<!---->b</p>");
    }

    #[test]
    fn a_dom_debugs_as_its_html() {
        assert_eq!(
            format!("{:?}", Dom::parse("<p>a</p>")),
            r#"Dom("<p>a</p>")"#
        );
    }

    #[test]
    fn an_element_debugs_as_its_markup() {
        let dom = Dom::parse("<p>a</p>");
        assert_eq!(format!("{:?}", dom.find("p")), r#"Element("<p>a</p>")"#);
    }

    #[test]
    fn an_element_s_count_sees_only_its_descendants() {
        let dom = nested();
        assert_eq!(dom.find("div").count("p, b"), 2);
    }

    #[test]
    fn an_element_s_queries_do_not_see_the_element_itself() {
        let dom = nested();
        assert_eq!(dom.find("div").count("div"), 0);
    }

    #[test]
    fn an_element_s_find_sees_only_its_descendants() {
        let dom = nested();
        assert_eq!(dom.find("div").find("p").attr("id"), Some("in"));
    }

    #[test]
    #[should_panic(expected = "in:\n<div><p id=\"in\">inside</p><b>bold</b></div>")]
    fn an_element_s_find_panic_prints_the_element_s_markup() {
        let dom = nested();
        let _ = dom.find("div").find("p.x");
    }

    #[test]
    fn an_element_s_find_all_sees_only_its_descendants() {
        let dom = nested();
        let found: Vec<_> = dom
            .find("div")
            .find_all("p")
            .iter()
            .map(Element::text)
            .collect();
        assert_eq!(found, ["inside"]);
    }

    #[test]
    fn an_element_s_texts_sees_only_its_descendants() {
        let dom = nested();
        assert_eq!(dom.find("div").texts("p"), ["inside"]);
    }

    #[test]
    fn an_element_s_attrs_sees_only_its_descendants() {
        let dom = nested();
        assert_eq!(dom.find("div").attrs("p", "id"), [Some("in")]);
    }

    #[test]
    fn an_element_s_text_contents_sees_only_its_descendants() {
        let dom = nested();
        assert_eq!(dom.find("div").text_contents("p"), ["inside"]);
    }

    fn styled(style: &str) -> Dom {
        Dom::parse(&format!("<p style='{style}'>a</p>"))
    }

    #[test]
    fn style_is_the_value_of_the_named_declaration() {
        let dom = styled("color: red; padding-left: 8px;");
        assert_eq!(dom.find("p").style("padding-left"), Some("8px"), "{dom}");
    }

    #[test]
    fn style_reads_what_leptos_writes_for_a_style_directive() {
        let dom = dom(|| view! { <p style:padding-left="8px">"a"</p> });
        assert_eq!(dom.find("p").style("padding-left"), Some("8px"), "{dom}");
    }

    #[test]
    fn style_is_none_for_a_property_not_declared() {
        let dom = styled("color: red");
        assert_eq!(dom.find("p").style("margin"), None, "{dom}");
    }

    #[test]
    fn style_is_none_without_a_style_attribute() {
        assert_eq!(list().find("li.x").style("color"), None);
    }

    #[test]
    fn style_reads_the_last_declaration_of_a_property() {
        let dom = styled("color: red; color: blue");
        assert_eq!(dom.find("p").style("color"), Some("blue"), "{dom}");
    }

    #[test]
    fn style_matches_a_property_name_in_any_case() {
        let dom = styled("PADDING-LEFT: 8px");
        assert_eq!(dom.find("p").style("padding-left"), Some("8px"), "{dom}");
    }

    #[test]
    fn style_matches_a_custom_property_s_name_in_its_own_case_only() {
        let dom = styled("--Gap: 1px");
        let p = dom.find("p");
        assert_eq!(
            (p.style("--gap"), p.style("--Gap")),
            (None, Some("1px")),
            "{dom}"
        );
    }

    #[test]
    fn style_does_not_split_at_a_semicolon_in_a_quoted_string() {
        let dom = styled(r#"content: "a;b"; color: red"#);
        assert_eq!(dom.find("p").style("content"), Some(r#""a;b""#), "{dom}");
    }

    #[test]
    fn style_does_not_split_at_a_semicolon_in_a_function() {
        let dom = styled("--x: f(a;b); color: red");
        assert_eq!(dom.find("p").style("--x"), Some("f(a;b)"), "{dom}");
    }

    // What Leptos writes for `style:display=""`, which a browser drops.
    #[test]
    fn style_skips_a_declaration_with_no_value() {
        let dom = styled("display: block;display:;");
        assert_eq!(dom.find("p").style("display"), Some("block"), "{dom}");
    }

    #[test]
    fn style_reads_a_custom_property_with_no_value() {
        let dom = styled("--x:;");
        assert_eq!(dom.find("p").style("--x"), Some(""), "{dom}");
    }

    #[test]
    fn style_skips_a_declaration_with_a_bang_before_its_end() {
        let dom = styled("color: red; color: blue !important x");
        assert_eq!(dom.find("p").style("color"), Some("red"), "{dom}");
    }

    // A browser reads a style attribute as a block that may nest rules.
    #[test]
    fn style_reads_a_declaration_after_a_nested_rule() {
        let dom = styled("{color: blue} margin: 0; color: red");
        assert_eq!(dom.find("p").style("margin"), Some("0"), "{dom}");
    }

    #[test]
    fn style_does_not_reset_a_longhand_for_a_later_shorthand() {
        let dom = styled("padding-left: 1px; padding: 0");
        assert_eq!(dom.find("p").style("padding-left"), Some("1px"), "{dom}");
    }

    // As the DOM's `style.getPropertyValue` reads it.
    #[test]
    fn style_leaves_out_an_important_flag() {
        let dom = styled("color: red ! IMPORTANT");
        assert_eq!(dom.find("p").style("color"), Some("red"), "{dom}");
    }

    // A later plain declaration does not replace an important one, in a
    // browser's style block.
    #[test]
    fn style_reads_an_important_declaration_over_a_later_one() {
        let dom = styled("color: red !important; color: blue");
        assert_eq!(dom.find("p").style("color"), Some("red"), "{dom}");
    }

    #[test]
    fn style_reads_the_last_of_two_important_declarations() {
        let dom = styled("color: red !important; color: blue !important");
        assert_eq!(dom.find("p").style("color"), Some("blue"), "{dom}");
    }

    #[test]
    fn style_skips_a_comment() {
        let dom = styled("/* a; b */ color: /* c */ red /* d */");
        assert_eq!(dom.find("p").style("color"), Some("red"), "{dom}");
    }

    #[test]
    fn classes_without_a_rule_is_empty_when_every_class_has_a_rule() {
        let dom = Dom::parse(r#"<div class="card"><button class="btn primary">Go</button></div>"#);
        let css =
            ".card { display: block; } .btn { color: inherit; } .primary { font-weight: 700; }";
        assert_eq!(dom.classes_without_a_rule(css), Vec::<&str>::new(), "{dom}");
    }

    #[test]
    fn classes_without_a_rule_returns_missing_classes_sorted_and_deduplicated() {
        let dom = Dom::parse(r#"<div class="zeta alpha"><span class="beta alpha">x</span></div>"#);
        let css = ".beta { color: red; }";
        assert_eq!(dom.classes_without_a_rule(css), ["alpha", "zeta"], "{dom}");
    }

    #[test]
    fn classes_without_a_rule_ignores_elements_without_classes_and_templates() {
        let dom = Dom::parse(
            r#"<div class="  ">plain<template><span class="in-template">x</span></template></div>"#,
        );
        assert_eq!(dom.classes_without_a_rule(""), Vec::<&str>::new(), "{dom}");
    }

    #[test]
    fn classes_without_a_rule_accepts_compound_pseudo_combinator_and_list_selectors() {
        let dom = Dom::parse(r#"<div class="a b c d e f g"><button class="h">x</button></div>"#);
        let css = "
            .a.b { color: red; }
            .c:hover { color: blue; }
            .d::before { content: ''; }
            .e > .f { margin: 0; }
            .g, button.h { padding: 0; }
        ";
        assert_eq!(dom.classes_without_a_rule(css), Vec::<&str>::new(), "{dom}");
    }

    #[test]
    fn classes_without_a_rule_accepts_classes_inside_functional_pseudo_classes() {
        let dom = Dom::parse(r#"<div class="a b c d">x</div>"#);
        let css = ":is(.a, .b) { color: red; } :where(.c):not(.d) { color: blue; }";
        assert_eq!(dom.classes_without_a_rule(css), Vec::<&str>::new(), "{dom}");
    }

    #[test]
    fn classes_without_a_rule_accepts_rules_inside_at_rules() {
        let dom = Dom::parse(r#"<div class="layered dark supported">x</div>"#);
        let css = "
            @layer pyle {
                .layered { display: block; }
                @media (prefers-color-scheme: dark) {
                    .dark { color: white; }
                }
            }
            @supports (display: grid) {
                .supported { display: grid; }
            }
        ";
        assert_eq!(dom.classes_without_a_rule(css), Vec::<&str>::new(), "{dom}");
    }

    #[test]
    fn classes_without_a_rule_accepts_nested_rules() {
        let dom = Dom::parse(r#"<div class="parent child sub nested-media">x</div>"#);
        let css = "
            .parent {
                color: black;
                & .child { color: red; }
                a:hover .sub { color: green; }
                @media (min-width: 1px) {
                    .nested-media { color: blue; }
                }
            }
        ";
        assert_eq!(dom.classes_without_a_rule(css), Vec::<&str>::new(), "{dom}");
    }

    #[test]
    fn classes_without_a_rule_ignores_comments_strings_and_attribute_selectors() {
        let dom = Dom::parse(r#"<div class="in-comment in-content in-attr">x</div>"#);
        let css = r#"
            /* .in-comment { color: red; } */
            .real { content: ".in-content { color: red; }"; }
            [class=".in-attr"] { color: blue; }
        "#;
        assert_eq!(
            dom.classes_without_a_rule(css),
            ["in-attr", "in-comment", "in-content"],
            "{dom}"
        );
    }

    #[test]
    fn classes_without_a_rule_ignores_a_dot_separated_by_whitespace() {
        let dom = Dom::parse(r#"<div class="spaced">x</div>"#);
        let css = ". spaced { color: red; }";
        assert_eq!(dom.classes_without_a_rule(css), ["spaced"], "{dom}");
    }

    #[test]
    fn classes_without_a_rule_ignores_a_class_like_token_in_a_declaration_value() {
        let dom = Dom::parse(r#"<div class="other orphan">x</div>"#);
        let css = ".other { background: image-set(foo.orphan 1x); }";
        assert_eq!(dom.classes_without_a_rule(css), ["orphan"], "{dom}");
    }

    #[test]
    fn classes_without_a_rule_ignores_a_prelude_containing_a_semicolon() {
        let dom = Dom::parse(r#"<div class="orphan after">x</div>"#);
        let css = ".orphan; .after { color: red; }";
        assert_eq!(
            dom.classes_without_a_rule(css),
            ["after", "orphan"],
            "{dom}"
        );
    }

    #[test]
    fn classes_without_a_rule_ignores_a_prelude_with_a_semicolon_directly_after_a_dot() {
        let dom = Dom::parse(r#"<div class="after">x</div>"#);
        let css = ".; .after { color: red; }";
        assert_eq!(dom.classes_without_a_rule(css), ["after"], "{dom}");
    }

    #[test]
    fn classes_without_a_rule_splits_classes_on_ascii_whitespace_only() {
        let dom = Dom::parse("<div class=\"a\u{a0}b\">x</div>");
        let css = ".a { color: red; } .b { color: blue; }";
        assert_eq!(dom.classes_without_a_rule(css), ["a\u{a0}b"], "{dom}");
    }

    #[test]
    fn classes_without_a_rule_decodes_css_escapes_and_is_case_sensitive() {
        let dom = Dom::parse(r#"<div class="foo:bar btn">x</div>"#);
        let css = r".foo\:bar { color: red; } .Btn { color: blue; }";
        assert_eq!(dom.classes_without_a_rule(css), ["btn"], "{dom}");
    }

    #[test]
    fn classes_without_a_rule_recovers_after_an_at_rule_without_a_block() {
        let dom = Dom::parse(r#"<div class="after">x</div>"#);
        let css = "@layer base, app; .after { color: red; }";
        assert_eq!(dom.classes_without_a_rule(css), Vec::<&str>::new(), "{dom}");
    }
}
