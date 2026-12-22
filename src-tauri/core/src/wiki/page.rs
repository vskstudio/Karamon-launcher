use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WikiPageRef {
    pub slug: String,
    pub title: String,
    pub icon: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WikiGroup {
    pub name: String,
    pub pages: Vec<WikiPageRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WikiPage {
    pub slug: String,
    pub title: String,
    pub group: String,
    pub lede: String,
    pub icon: String,
    pub cover: Option<String>,
    pub blocks: Vec<WikiBlock>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum WikiBlock {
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
pub enum WikiCalloutTone {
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
pub enum WikiInline {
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
