use dom_query::NodeRef;
use url::Url;

use super::address::{site_image, slug_of};
use super::page::WikiInline;
use crate::shared::pattern::Pattern;

static BLANKS: Pattern = Pattern::new(r"\s+");

pub(super) fn plain_text(node: NodeRef<'_>) -> String {
    collapse(&node.text()).trim().to_owned()
}

pub(super) fn is_skipped(tag: &str) -> bool {
    matches!(
        tag,
        "script" | "style" | "noscript" | "svg" | "button" | "input" | "template" | "hr"
    )
}

pub(super) fn inlines_of<'a>(
    nodes: impl IntoIterator<Item = NodeRef<'a>>,
    page: &Url,
) -> Vec<WikiInline> {
    let mut reader = InlineReader {
        page,
        items: Vec::new(),
    };
    for node in nodes {
        reader.add(node);
    }
    trimmed(reader.items)
}

struct InlineReader<'page> {
    page: &'page Url,
    items: Vec<WikiInline>,
}

impl InlineReader<'_> {
    fn add(&mut self, node: NodeRef<'_>) {
        if node.is_text() {
            self.push_text(&node.text());
            return;
        }
        let Some(tag) = node.node_name().filter(|_| node.is_element()) else {
            return;
        };
        if is_skipped(&tag) || node.has_class("wiki-anchor") {
            return;
        }
        match &*tag {
            "strong" | "b" => {
                self.push_wrapped(node, |children| WikiInline::Strong { children });
            }
            "em" | "i" => self.push_wrapped(node, |children| WikiInline::Em { children }),
            "code" | "kbd" => {
                let text = plain_text(node);
                if !text.is_empty() {
                    self.items.push(WikiInline::Code { text });
                }
            }
            "br" => self.push_text(" "),
            "img" => {
                if let Some(src) = site_image(&node.attr_or("src", ""), self.page) {
                    let alt = node.attr_or("alt", "").to_string();
                    self.items.push(WikiInline::Image { src, alt });
                }
            }
            "a" => self.push_link(node),
            _ => self.push_container(node, is_block(&tag)),
        }
    }

    fn push_container(&mut self, node: NodeRef<'_>, spaced: bool) {
        let around = if spaced { " " } else { "" };
        self.push_text(around);
        for child in node.children() {
            self.add(child);
        }
        self.push_text(around);
    }

    fn push_text(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        if let Some(WikiInline::Text { text: last }) = self.items.last_mut() {
            *last = collapse(&format!("{last}{text}"));
        } else {
            self.items.push(WikiInline::Text {
                text: collapse(text),
            });
        }
    }

    fn push_wrapped(&mut self, node: NodeRef<'_>, wrap: impl Fn(Vec<WikiInline>) -> WikiInline) {
        let children = inlines_of(node.children(), self.page);
        if !children.is_empty() {
            self.items.push(wrap(children));
        }
    }

    fn push_link(&mut self, anchor: NodeRef<'_>) {
        let children = inlines_of(anchor.children(), self.page);
        let target = self
            .page
            .join(&anchor.attr_or("href", ""))
            .ok()
            .filter(|target| target.scheme() == "https" && !children.is_empty());
        if let Some(target) = target {
            self.items.push(WikiInline::Link {
                href: target.to_string(),
                wiki_slug: slug_of(&target),
                children,
            });
            return;
        }
        for child in children {
            if let WikiInline::Text { text } = child {
                self.push_text(&text);
            } else {
                self.items.push(child);
            }
        }
    }
}

fn collapse(text: &str) -> String {
    BLANKS.replace_all(text, " ")
}

fn is_block(tag: &str) -> bool {
    matches!(
        tag,
        "p" | "div"
            | "ul"
            | "ol"
            | "li"
            | "table"
            | "tr"
            | "aside"
            | "figure"
            | "figcaption"
            | "h2"
            | "h3"
            | "h4"
            | "section"
    )
}

fn trimmed(mut items: Vec<WikiInline>) -> Vec<WikiInline> {
    if let Some(WikiInline::Text { text }) = items.first_mut() {
        *text = text.trim_start().to_owned();
    }
    if let Some(WikiInline::Text { text }) = items.last_mut() {
        *text = text.trim_end().to_owned();
    }
    items.retain(|item| !matches!(item, WikiInline::Text { text } if text.is_empty()));
    items
}
