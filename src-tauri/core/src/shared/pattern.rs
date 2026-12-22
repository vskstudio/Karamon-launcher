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

    pub(crate) fn replace_where(
        &self,
        text: &str,
        allowed: impl Fn(&str, &str) -> bool,
        with: impl Fn(&str, &str) -> String,
    ) -> String {
        self.regex().map_or_else(
            || text.to_owned(),
            |regex| replace_where(regex, text, allowed, with),
        )
    }

    fn regex(&self) -> Option<&Regex> {
        self.compiled
            .get_or_init(|| Regex::new(self.source).ok())
            .as_ref()
    }
}

pub(crate) fn replace_where(
    regex: &Regex,
    text: &str,
    allowed: impl Fn(&str, &str) -> bool,
    with: impl Fn(&str, &str) -> String,
) -> String {
    let mut replaced = String::new();
    let mut rest = text;
    let mut from = 0;
    while let Some(captures) = regex.captures_at(text, from) {
        let Some(found) = captures.get(0).filter(|found| !found.is_empty()) else {
            break;
        };
        let (before, _) = text.split_at(found.start());
        let (_, after) = text.split_at(found.end());
        if allowed(before, after) {
            let kept = before
                .len()
                .saturating_sub(text.len().saturating_sub(rest.len()));
            replaced.push_str(rest.split_at(kept).0);
            let group = captures.get(1).map_or("", |group| group.as_str());
            replaced.push_str(&with(found.as_str(), group));
            rest = after;
            from = found.end();
        } else {
            let first = found.as_str().chars().next().map_or(1, char::len_utf8);
            from = found.start().saturating_add(first);
        }
    }
    replaced.push_str(rest);
    replaced
}
