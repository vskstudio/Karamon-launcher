use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct WikiPageRef {
    pub(crate) slug: String,
    pub(crate) title: String,
    pub(crate) icon: String,
}

/// A group of wiki pages, in the order of the website.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WikiGroup {
    pub(crate) name: String,
    pub(crate) pages: Vec<WikiPageRef>,
}

/// A wiki page, cut into blocks the interface draws.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WikiPage {
    pub(crate) slug: String,
    pub(crate) title: String,
    pub(crate) group: String,
    pub(crate) lede: String,
    pub(crate) icon: String,
    pub(crate) cover: Option<String>,
    pub(crate) blocks: Vec<WikiBlock>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum WikiBlock {
    Heading {
        level: u8,
        id: String,
        text: String,
    },
    Paragraph {
        content: Vec<WikiInline>,
    },
    List {
        ordered: bool,
        items: Vec<Vec<WikiInline>>,
    },
    Callout {
        tone: WikiCalloutTone,
        title: String,
        blocks: Vec<Self>,
    },
    Table {
        head: Vec<Vec<WikiInline>>,
        rows: Vec<Vec<Vec<WikiInline>>>,
    },
    Image {
        src: String,
        alt: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum WikiCalloutTone {
    Note,
    Tip,
    Warning,
    Important,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum WikiInline {
    Text {
        text: String,
    },
    Strong {
        children: Vec<Self>,
    },
    Em {
        children: Vec<Self>,
    },
    Code {
        text: String,
    },
    Link {
        href: String,
        wiki_slug: Option<String>,
        children: Vec<Self>,
    },
    Image {
        src: String,
        alt: String,
    },
}
