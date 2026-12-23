use dom_query::NodeRef;
use url::Url;

use super::address::site_image;
use super::inlines::{inlines_of, is_skipped, plain_text};
use super::page::{WikiBlock, WikiCalloutTone, WikiInline};

pub(super) fn blocks_of<'a>(
    nodes: impl IntoIterator<Item = NodeRef<'a>>,
    page: &Url,
) -> Vec<WikiBlock> {
    let mut reader = BlockReader {
        page,
        blocks: Vec::new(),
    };
    for node in nodes {
        reader.add(node);
    }
    reader.blocks
}

struct BlockReader<'page> {
    page: &'page Url,
    blocks: Vec<WikiBlock>,
}

impl BlockReader<'_> {
    fn add(&mut self, node: NodeRef<'_>) {
        if node.is_text() {
            self.push_paragraph([node]);
            return;
        }
        let Some(tag) = node.node_name().filter(|_| node.is_element()) else {
            return;
        };
        if is_skipped(&tag) {
            return;
        }
        match &*tag {
            "p" => self.push_paragraph(node.children()),
            "h2" => self.push_heading(node, 2),
            "h3" | "h4" => self.push_heading(node, 3),
            "ul" => self.push_list(node, false),
            "ol" => self.push_list(node, true),
            "aside" => self.push_callout(node),
            "table" => self.push_table(node),
            "figure" => self.push_figure(node),
            "img" => self.push_image(node, ""),
            "div" | "section" => {
                for child in node.children() {
                    self.add(child);
                }
            }
            _ => self.push_paragraph([node]),
        }
    }

    fn push_paragraph<'node>(&mut self, nodes: impl IntoIterator<Item = NodeRef<'node>>) {
        let content = inlines_of(nodes, self.page);
        if !content.is_empty() {
            self.blocks.push(WikiBlock::Paragraph { content });
        }
    }

    fn push_heading(&mut self, node: NodeRef<'_>, level: u8) {
        let text = plain_text(node);
        if !text.is_empty() {
            let id = node.attr_or("id", "").to_string();
            self.blocks.push(WikiBlock::Heading { level, id, text });
        }
    }

    fn push_list(&mut self, node: NodeRef<'_>, ordered: bool) {
        let items: Vec<_> = node
            .children()
            .into_iter()
            .filter(|child| child.has_name("li"))
            .map(|item| inlines_of(item.children(), self.page))
            .filter(|item| !item.is_empty())
            .collect();
        if !items.is_empty() {
            self.blocks.push(WikiBlock::List { ordered, items });
        }
    }

    fn push_callout(&mut self, node: NodeRef<'_>) {
        let mut children = node.children();
        let title = children
            .iter()
            .position(|child| child.has_class("callout__title"))
            .map_or_default(|found| plain_text(children.remove(found)));
        let blocks = blocks_of(children, self.page);
        if title.is_empty() && blocks.is_empty() {
            return;
        }
        self.blocks.push(WikiBlock::Callout {
            tone: tone_of(node),
            title,
            blocks,
        });
    }

    fn push_table(&mut self, node: NodeRef<'_>) {
        let table_rows: Vec<_> = node
            .descendants_it()
            .filter(|child| child.has_name("tr"))
            .collect();
        let head_rows = usize::from(table_rows.first().is_some_and(is_head_row));
        let mut cells = table_rows.into_iter().map(|row| self.cells_of(row));
        let head: Vec<_> = cells.by_ref().take(head_rows).flatten().collect();
        let rows: Vec<_> = cells.filter(|cells| !cells.is_empty()).collect();
        if !head.is_empty() || !rows.is_empty() {
            self.blocks.push(WikiBlock::Table { head, rows });
        }
    }

    fn cells_of(&self, row: NodeRef<'_>) -> Vec<Vec<WikiInline>> {
        row.children()
            .into_iter()
            .filter(|cell| cell.has_name("td") || cell.has_name("th"))
            .map(|cell| inlines_of(cell.children(), self.page))
            .collect()
    }

    fn push_figure(&mut self, node: NodeRef<'_>) {
        let named = |name: &'static str| {
            node.descendants_it()
                .filter(move |child| child.has_name(name))
        };
        let caption = named("figcaption").next();
        let fallback = caption.map_or_default(plain_text);
        for image in named("img") {
            self.push_image(image, &fallback);
        }
        let children = caption.map_or_default(|caption| inlines_of(caption.children(), self.page));
        if !children.is_empty() {
            self.blocks.push(WikiBlock::Paragraph {
                content: vec![WikiInline::Em { children }],
            });
        }
    }

    fn push_image(&mut self, node: NodeRef<'_>, fallback: &str) {
        let Some(src) = site_image(&node.attr_or("src", ""), self.page) else {
            return;
        };
        let alt = node
            .attr("alt")
            .filter(|alt| !alt.is_empty())
            .map_or_else(|| fallback.to_owned(), |alt| alt.to_string());
        self.blocks.push(WikiBlock::Image { src, alt });
    }
}

fn is_head_row(row: &NodeRef<'_>) -> bool {
    row.parent().is_some_and(|parent| parent.has_name("thead"))
        || row
            .children()
            .iter()
            .filter(|cell| cell.is_element())
            .all(|cell| cell.has_name("th"))
}

fn tone_of(callout: NodeRef<'_>) -> WikiCalloutTone {
    let classes = callout.attr_or("class", "");
    let tone = classes
        .split_whitespace()
        .find_map(|class| class.strip_prefix("callout--"));
    match tone {
        Some("tip") => WikiCalloutTone::Tip,
        Some("warning") => WikiCalloutTone::Warning,
        Some("important") => WikiCalloutTone::Important,
        _ => WikiCalloutTone::Note,
    }
}
