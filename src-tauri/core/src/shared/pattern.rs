use std::sync::OnceLock;

use regex::{Captures, Regex};

#[derive(Debug)]
pub(crate) struct Pattern {
    source: &'static str,
    compiled: OnceLock<Option<Regex>>,
}

impl Pattern {
    pub(crate) const fn new(source: &'static str) -> Self {
        Self {
            source,
            compiled: OnceLock::new(),
        }
    }

    pub(crate) fn is_match(&self, text: &str) -> bool {
        self.regex().is_some_and(|regex| regex.is_match(text))
    }

    pub(crate) fn captures<'text>(&self, text: &'text str) -> Option<Captures<'text>> {
        self.regex()?.captures(text)
    }

    pub(crate) fn captures_all<'text>(&self, text: &'text str) -> Vec<Captures<'text>> {
        self.regex()
            .map_or_default(|regex| regex.captures_iter(text).collect())
    }

    pub(crate) fn replace_all(&self, text: &str, with: &str) -> String {
        self.regex().map_or_else(
            || text.to_owned(),
            |regex| regex.replace_all(text, with).into_owned(),
        )
    }

    fn regex(&self) -> Option<&Regex> {
        self.compiled
            .get_or_init(|| Regex::new(self.source).ok())
            .as_ref()
    }
}
