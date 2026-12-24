use std::collections::HashSet;

use dom_query::{Document, NodeRef, Selection};
use url::Url;

use super::address::{background_image, site_image, slug_of};
use super::blocks::blocks_of;
use super::inlines::plain_text;
use super::page::{WikiGroup, WikiPage, WikiPageRef};

pub(super) fn parse_index(html: &str, home: &Url) -> Vec<WikiGroup> {
    let mut seen = HashSet::new();
    Document::from(html)
        .select("ul.group__list")
        .nodes()
        .iter()
        .map(|list| {
            let mut group = group_of(*list, home);
            group.pages.retain(|page| seen.insert(page.slug.clone()));
            group
        })
        .filter(|group| !group.name.is_empty() && !group.pages.is_empty())
        .collect()
}

pub(super) fn parse_page(slug: &str, html: &str, address: &Url) -> Option<WikiPage> {
    let document = Document::from(html);
    let article = document.select_single(".doc__body");
    let body = article.select_single(".prose");
    let body = body.nodes().first()?;
    let title = text_in(&article, ".hero__title");
    if title.is_empty() {
        return None;
    }
    let attribute = |selector: &str, name: &str| article.select_single(selector).attr_or(name, "");
    Some(WikiPage {
        slug: slug.to_owned(),
        title,
        group: text_in(&article, ".hero__eyebrow"),
        lede: text_in(&article, ".hero__lede"),
        icon: site_image(&attribute(".hero__icon", "src"), address).unwrap_or_default(),
        cover: background_image(&attribute(".backdrop__art", "style"), address),
        blocks: blocks_of(body.children(), address),
    })
}

fn group_of(list: NodeRef<'_>, home: &Url) -> WikiGroup {
    let name = list.attr_or("aria-label", "");
    WikiGroup {
        name: name.split_whitespace().collect::<Vec<_>>().join(" "),
        pages: Selection::from(list)
            .select("a.item__link")
            .nodes()
            .iter()
            .filter_map(|anchor| page_ref(*anchor, home))
            .collect(),
    }
}

fn page_ref(anchor: NodeRef<'_>, home: &Url) -> Option<WikiPageRef> {
    let slug = slug_of(&home.join(&anchor.attr("href")?).ok()?)?;
    let title = plain_text(anchor);
    let icon = Selection::from(anchor)
        .select_single("img")
        .attr_or("src", "");
    (!title.is_empty()).then(|| WikiPageRef {
        slug,
        title,
        icon: site_image(&icon, home).unwrap_or_default(),
    })
}

fn text_in(article: &Selection<'_>, selector: &str) -> String {
    article
        .select_single(selector)
        .nodes()
        .first()
        .map_or_default(|node| plain_text(*node))
}
