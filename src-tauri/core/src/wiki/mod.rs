mod address;
mod blocks;
mod inlines;
mod page;
mod parser;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Serialize;
use serde::de::DeserializeOwned;
use url::Url;

use crate::shared::durable_file::{DurableFileError, JsonFile, UnreadablePolicy, decode};
use crate::shared::file_log::FileLog;
use crate::shared::http::{HttpClient, RequestOptions};
use crate::shared::identity::WIKI_URL;
use crate::shared::locked::locked;

pub use address::is_slug;
pub use page::{WikiGroup, WikiPage};

const FETCH_TIMEOUT: Duration = Duration::from_secs(8);
const HTTP_NOT_FOUND: u16 = 404;
const INDEX_CACHE_NAME: &str = "index";

/// The wiki of the server, kept on the disk for offline reading.
#[derive(Debug)]
pub struct Wiki {
    http: Arc<HttpClient>,
    served_from: String,
    cache_dir: PathBuf,
    log: Arc<FileLog>,
    index: Mutex<Option<Vec<WikiGroup>>>,
    pages: Mutex<HashMap<String, WikiPage>>,
}

#[derive(Debug)]
enum Fetched {
    Html(String),
    Gone,
    Unreachable,
}

impl Wiki {
    /// Reads the wiki through `http` and keeps the pages in `cache_dir`.
    pub fn new(http: Arc<HttpClient>, cache_dir: PathBuf, log: Arc<FileLog>) -> Self {
        Self::served_from(http, WIKI_URL.to_owned(), cache_dir, log)
    }

    fn served_from(
        http: Arc<HttpClient>,
        served_from: String,
        cache_dir: PathBuf,
        log: Arc<FileLog>,
    ) -> Self {
        Self {
            http,
            served_from,
            cache_dir,
            log,
            index: Mutex::default(),
            pages: Mutex::default(),
        }
    }

    /// The pages by group, from the disk when the website does not answer.
    pub fn index(&self) -> Vec<WikiGroup> {
        if let Some(known) = locked(&self.index).clone() {
            return known;
        }
        let groups = match (self.fetch(&self.served_from), Url::parse(WIKI_URL)) {
            (Fetched::Html(html), Ok(home)) => parser::parse_index(&html, &home),
            (Fetched::Html(_) | Fetched::Gone | Fetched::Unreachable, _) => Vec::new(),
        };
        if groups.is_empty() {
            return self.saved(INDEX_CACHE_NAME).unwrap_or_default();
        }
        self.save(INDEX_CACHE_NAME, &groups);
        *locked(&self.index) = Some(groups.clone());
        groups
    }

    /// A page, from the disk when the website does not answer.
    ///
    /// Returns `None` when `slug` names no page.
    pub fn page(&self, slug: &str) -> Option<WikiPage> {
        if !is_slug(slug) {
            return None;
        }
        if let Some(known) = locked(&self.pages).get(slug) {
            return Some(known.clone());
        }
        let cache_name = format!("page-{slug}");
        let parsed = match self.fetch(&format!("{}/{slug}", self.served_from)) {
            Fetched::Gone => return None,
            Fetched::Unreachable => None,
            Fetched::Html(html) => Url::parse(&format!("{WIKI_URL}/{slug}"))
                .ok()
                .and_then(|address| parser::parse_page(slug, &html, &address)),
        };
        let Some(page) = parsed else {
            return self.saved(&cache_name);
        };
        self.save(&cache_name, &page);
        locked(&self.pages).insert(slug.to_owned(), page.clone());
        Some(page)
    }

    fn fetch(&self, url: &str) -> Fetched {
        let options = RequestOptions::default().total(FETCH_TIMEOUT);
        match self.http.get(url, &options) {
            Ok(response) if response.status == HTTP_NOT_FOUND => Fetched::Gone,
            Ok(response) if response.is_success() => {
                Fetched::Html(String::from_utf8_lossy(&response.body).into_owned())
            }
            Ok(_) | Err(_) => Fetched::Unreachable,
        }
    }

    fn cache(&self, name: &str) -> JsonFile {
        let path = self.cache_dir.join(format!("{name}.json"));
        JsonFile::new(path, UnreadablePolicy::Replace).compact()
    }

    fn saved<T: DeserializeOwned>(&self, name: &str) -> Option<T> {
        decode(self.cache(name).read())
    }

    fn save(&self, name: &str, value: &impl Serialize) {
        let written = serde_json::to_value(value)
            .map_err(DurableFileError::from)
            .and_then(|encoded| self.cache(name).write(&encoded));
        if let Err(cause) = written {
            self.log
                .warn(&format!("Page du wiki non gardée hors ligne : {cause}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use serde_json::{Value, json, to_value};

    use super::*;
    use crate::shared::http::test_server::{Reply, serve};

    const HOME: &str = include_str!("fixtures/home.html");
    const ARTICLE: &str = include_str!("fixtures/article.html");
    const OFFLINE: &str = "http://127.0.0.1:9/wiki";

    fn wiki_on(served_from: &str, cache_dir: &Path) -> Wiki {
        Wiki::served_from(
            Arc::new(HttpClient::for_local_tests()),
            served_from.to_owned(),
            cache_dir.to_owned(),
            Arc::new(FileLog::new(cache_dir.join("launcher.log"))),
        )
    }

    fn site() -> String {
        let origin = serve(|seen| match seen.path.as_str() {
            "/wiki" => Reply::ok(HOME),
            "/wiki/mondes" => Reply::ok(ARTICLE),
            _ => Reply::status(404),
        });
        format!("{origin}/wiki")
    }

    fn text(value: &str) -> Value {
        json!({ "kind": "text", "text": value })
    }

    fn icon(name: &str) -> String {
        format!("https://karamon.fr/img/wiki/gui/{name}.png")
    }

    fn page_ref(slug: &str, title: &str, picture: &str) -> Value {
        json!({ "slug": slug, "title": title, "icon": icon(picture) })
    }

    #[test]
    fn the_home_and_an_article_both_give_the_index() {
        let home = Url::parse(WIKI_URL).unwrap();
        let index = |html: &str| to_value(parser::parse_index(html, &home)).unwrap();
        let start = json!({ "name": "Bien commencer", "pages": [
            page_ref("bien-debuter", "Bien débuter", "star"),
            page_ref("mondes", "Les mondes", "globe"),
        ] });
        assert_eq!(
            index(HOME),
            json!([start, { "name": "Économie", "pages": [page_ref("monnaies", "Monnaies", "koin")] }])
        );
        assert_eq!(
            index(ARTICLE),
            json!([start, {
                "name": "Progresser",
                "pages": [page_ref("progression", "Niveau & rangs", "profile")],
            }])
        );
    }

    #[test]
    fn an_article_becomes_typed_blocks() {
        let address = Url::parse("https://karamon.fr/wiki/mondes").unwrap();
        let page = to_value(parser::parse_page("mondes", ARTICLE, &address).unwrap()).unwrap();
        let paragraph = |content: Value| json!({ "kind": "paragraph", "content": content });
        let code = |value: &str| json!({ "kind": "code", "text": value });
        let link = |href: &str, slug: Value, label: &str| json!({ "kind": "link", "href": href, "wikiSlug": slug, "children": [text(label)] });
        let callout = |tone: &str, title: &str, blocks: Value| json!({ "kind": "callout", "tone": tone, "title": title, "blocks": blocks });
        let expected = json!({
            "slug": "mondes",
            "title": "Les mondes",
            "group": "Bien commencer",
            "lede": "La Ville, Ressources, Aventure, les Arènes, le Safari et ton île.",
            "icon": icon("globe"),
            "cover": "https://karamon.fr/img/wiki/art/backdrop_portal.webp",
            "blocks": [
                paragraph(json!([
                    text("Karamon est découpé en plusieurs mondes. Le plus simple : "),
                    code("K"),
                    text(" › "),
                    { "kind": "strong", "children": [text("Téléportation")] },
                    text(", ou "),
                    { "kind": "em", "children": [text("les commandes")] },
                    text(" ci-dessous."),
                ])),
                { "kind": "table", "head": [[text("Monde")], [text("Commande")]], "rows": [
                    [
                        [{ "kind": "image", "src": "https://karamon.fr/img/wiki/items/karaball.png", "alt": "" }, text(" Ville")],
                        [code("/spawn")],
                    ],
                    [[text("Îles")], [code("/ile"), text(", "), code("/ile guilde")]],
                ] },
                callout("note", "À savoir", json!([
                    paragraph(json!([text("L'inventaire est conservé à la mort.")])),
                    paragraph(json!([text("Les cultures ne se piétinent plus.")])),
                ])),
                { "kind": "heading", "level": 2, "id": "ville", "text": "La Ville" },
                { "kind": "image", "src": "https://karamon.fr/img/wiki/worlds/spawn.webp", "alt": "La Ville, le monde de départ" },
                paragraph(json!([{ "kind": "em", "children": [text("La Ville")] }])),
                { "kind": "list", "ordered": false, "items": [
                    [
                        text("le centre Pokémon (voir "),
                        link("https://karamon.fr/wiki/objets#soins", json!("objets"), "Objets"),
                        text(") ;"),
                    ],
                    [
                        text("la salle des portails, voir "),
                        link("https://karamon.fr/wiki/mondes#ville", json!("mondes"), "plus haut"),
                        text("."),
                    ],
                ] },
                { "kind": "heading", "level": 3, "id": "le-safari", "text": "Le Safari" },
                { "kind": "list", "ordered": true, "items": [
                    [
                        text("Achète un ticket sur "),
                        link("https://karamon.fr/boutique", Value::Null, "la boutique"),
                        text("."),
                    ],
                    [
                        text("Rejoins le "),
                        link("https://discord.gg/karamon", Value::Null, "Discord"),
                        text(" ou vote sur le top."),
                    ],
                ] },
                callout("warning", "Attention", json!([paragraph(json!([text("Une seule vie par raid.")]))])),
                callout("note", "Écran d'accueil du jeu", json!([paragraph(json!([text("Capture de l'écran titre.")]))])),
                paragraph(json!([
                    text("Le Safari ferme "),
                    { "kind": "strong", "children": [text("chaque lundi")] },
                    text("."),
                ])),
                callout("tip", "Astuce", json!([paragraph(json!([
                    text("Pose un home avec "),
                    code("/sethome"),
                    text("."),
                ]))])),
            ],
        });
        assert_eq!(page, expected);
        assert_eq!(parser::parse_page("mondes", HOME, &address), None);
    }

    #[test]
    fn the_wiki_opens_offline_with_the_copy_saved_by_an_earlier_session() {
        let dir = tempfile::tempdir().unwrap();
        let online = wiki_on(&site(), dir.path());
        let (index, page) = (online.index(), online.page("mondes"));
        assert_eq!((index.len(), page.is_some()), (2, true));

        let later = wiki_on(OFFLINE, dir.path());
        assert_eq!((later.index(), later.page("mondes")), (index, page));
        assert_eq!(later.page("raids"), None);
    }

    #[test]
    fn a_page_the_site_no_longer_has_is_not_served_from_the_cache() {
        let dir = tempfile::tempdir().unwrap();
        assert!(wiki_on(&site(), dir.path()).page("mondes").is_some());
        let emptied = serve(|_| Reply::status(404));
        assert_eq!(wiki_on(&emptied, dir.path()).page("mondes"), None);
    }

    #[test]
    fn without_network_nor_cache_the_wiki_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        let wiki = wiki_on(OFFLINE, dir.path());
        assert_eq!((wiki.index(), wiki.page("mondes")), (Vec::new(), None));
    }

    #[test]
    fn a_slug_never_leaves_the_cache_folder() {
        for refused in ["../../config", "", "Mondes", "a/b", &"x".repeat(65)] {
            assert!(!is_slug(refused), "{refused}");
        }
        assert!(is_slug("bien-debuter") && is_slug(&"x".repeat(64)));
    }
}
