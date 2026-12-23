use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::shared::identity::WEBSITE_URL;

const STRIPE_BILLING: &str = "https://billing.stripe.com";

/// How an offer is paid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ShopOfferKind {
    /// Once.
    Pack,
    /// Every month, until the player stops.
    Subscription,
}

/// An offer of the shop, as the interface shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShopOffer {
    pub(crate) id: String,
    pub(crate) kind: ShopOfferKind,
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) image: String,
    pub(crate) lumis: u64,
    pub(crate) bonus: u64,
    pub(crate) price_cents: u64,
    pub(crate) currency: String,
    pub(crate) tax_exclusive: bool,
    pub(crate) features: Vec<String>,
}

/// The offers of the shop and the page that manages subscriptions.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShopCatalog {
    pub(crate) offers: Vec<ShopOffer>,
    pub(crate) portal_url: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RawOffer {
    id: Value,
    kind: Value,
    name: Value,
    description: Value,
    image: Value,
    koins: Value,
    bonus: Value,
    unit_amount: Value,
    currency: Value,
    rank: Value,
    tax_exclusive: Value,
    features: Value,
}

impl ShopCatalog {
    pub(super) fn from_payload(payload: &Value) -> Self {
        let Some(list) = payload.get("offers").and_then(Value::as_array) else {
            return Self::default();
        };
        let mut ranked: Vec<(u64, ShopOffer)> = list
            .iter()
            .filter_map(|offer| RawOffer::deserialize(offer).ok())
            .filter_map(|offer| Some((count(&offer.rank), offer.checked()?)))
            .collect();
        ranked.sort_by_key(|(rank, _)| *rank);
        Self {
            offers: ranked.into_iter().map(|(_, offer)| offer).collect(),
            portal_url: payload
                .get("portal_url")
                .map(text)
                .filter(|url| is_under(url, WEBSITE_URL) || is_under(url, STRIPE_BILLING)),
        }
    }
}

impl RawOffer {
    fn checked(&self) -> Option<ShopOffer> {
        let offer = ShopOffer {
            id: text(&self.id),
            kind: if self.kind == "subscription" {
                ShopOfferKind::Subscription
            } else {
                ShopOfferKind::Pack
            },
            name: text(&self.name),
            description: text(&self.description),
            image: Some(text(&self.image))
                .filter(|image| is_under(image, WEBSITE_URL))
                .unwrap_or_default(),
            lumis: count(&self.koins),
            bonus: count(&self.bonus),
            price_cents: count(&self.unit_amount),
            currency: text(&self.currency).to_ascii_lowercase(),
            tax_exclusive: self.tax_exclusive == true,
            features: self
                .features
                .as_array()
                .into_iter()
                .flatten()
                .map(text)
                .filter(|feature| !feature.is_empty())
                .collect(),
        };
        let sellable = !offer.id.is_empty()
            && !offer.name.is_empty()
            && offer.price_cents > 0
            && offer.currency.len() == 3
            && offer.currency.bytes().all(|byte| byte.is_ascii_lowercase());
        sellable.then_some(offer)
    }
}

pub(super) fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

fn count(value: &Value) -> u64 {
    value.as_u64().unwrap_or_default()
}

fn is_under(address: &str, origin: &str) -> bool {
    address
        .strip_prefix(origin)
        .is_some_and(|path| path.starts_with('/'))
}

#[cfg(test)]
mod tests {
    use serde_json::{json, to_value};

    use super::*;

    fn offer(changes: &Value) -> Value {
        let mut offer = json!({
            "id": "karamon_koins_100",
            "name": "200 Lumis",
            "description": "Monnaie du menu Karamon.",
            "image": "https://karamon.fr/img/lumis/stripe-1.png",
            "koins": 200,
            "bonus": 0,
            "unit_amount": 199,
            "currency": "EUR",
            "rank": 1,
        });
        for (name, value) in changes.as_object().unwrap() {
            offer[name] = value.clone();
        }
        offer
    }

    fn catalog(offers: &Value, portal_url: &Value) -> ShopCatalog {
        ShopCatalog::from_payload(&json!({ "offers": offers, "portal_url": portal_url }))
    }

    #[test]
    fn the_catalogue_is_sorted_by_rank_and_keeps_the_perks_and_the_tax_mode() {
        let pass = offer(&json!({
            "id": "pass",
            "name": "Pass Lumineux",
            "kind": "subscription",
            "koins": 600,
            "unit_amount": 500,
            "tax_exclusive": true,
            "features": ["600 Lumis à chaque mois payé", "", 42, "/pc : ton PC à distance"],
            "rank": 7,
        }));
        let portal = "https://billing.stripe.com/p/login/abc";
        let found = catalog(&json!([pass, offer(&json!({}))]), &json!(portal));
        assert_eq!(
            to_value(found).unwrap(),
            json!({
                "offers": [
                    {
                        "id": "karamon_koins_100",
                        "kind": "pack",
                        "name": "200 Lumis",
                        "description": "Monnaie du menu Karamon.",
                        "image": "https://karamon.fr/img/lumis/stripe-1.png",
                        "lumis": 200,
                        "bonus": 0,
                        "priceCents": 199,
                        "currency": "eur",
                        "taxExclusive": false,
                        "features": [],
                    },
                    {
                        "id": "pass",
                        "kind": "subscription",
                        "name": "Pass Lumineux",
                        "description": "Monnaie du menu Karamon.",
                        "image": "https://karamon.fr/img/lumis/stripe-1.png",
                        "lumis": 600,
                        "bonus": 0,
                        "priceCents": 500,
                        "currency": "eur",
                        "taxExclusive": true,
                        "features": ["600 Lumis à chaque mois payé", "/pc : ton PC à distance"],
                    },
                ],
                "portalUrl": portal,
            })
        );
    }

    #[test]
    fn an_offer_that_cannot_be_sold_is_dropped() {
        let offers = json!([
            offer(&json!({ "unit_amount": 0 })),
            offer(&json!({ "unit_amount": 1.5 })),
            offer(&json!({ "name": "" })),
            offer(&json!({ "currency": "euro" })),
            "pas une offre",
            offer(&json!({ "id": "ok" })),
        ]);
        let ids: Vec<String> = catalog(&offers, &Value::Null)
            .offers
            .into_iter()
            .map(|offer| offer.id)
            .collect();
        assert_eq!(ids, ["ok"]);
    }

    #[test]
    fn addresses_outside_the_site_are_not_offered() {
        let image = offer(&json!({ "image": "https://evil.example/x.png" }));
        assert_eq!(catalog(&json!([image]), &Value::Null).offers[0].image, "");
        for portal in [
            json!("https://evil.example/portal"),
            json!("http://billing.stripe.com/p/login/abc"),
            json!("https://billing.stripe.com.evil.example/"),
            json!(42),
        ] {
            assert_eq!(catalog(&json!([]), &portal).portal_url, None);
        }
        let account = "https://karamon.fr/compte";
        assert_eq!(
            catalog(&json!([]), &json!(account)).portal_url.as_deref(),
            Some(account)
        );
    }
}
