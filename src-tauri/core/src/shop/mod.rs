mod catalog;
mod checkout;
mod refusal;

use std::sync::{Arc, Mutex, TryLockError};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use thiserror::Error;
use url::Url;

use self::catalog::text;
use self::checkout::stripe_checkout_page;
use crate::auth::MinecraftProfile;
use crate::shared::github_pack::encode_uri_component;
use crate::shared::http::{HttpClient, HttpError, HttpResponse, RequestOptions};
use crate::shared::identity::SHOP_API_URL;
use crate::shared::locked::locked;

pub use catalog::{ShopCatalog, ShopOffer, ShopOfferKind};
pub use checkout::CheckoutNavigation;
pub use refusal::ShopRefusal;

const TERMS_VERSION: &str = "2026-10-17";
const HTTP_TOO_MANY_REQUESTS: u16 = 429;
const OFFER_ID_MAX: usize = 128;

/// Why a payment could not start, worded for the player.
#[derive(Debug, Error)]
pub enum ShopError {
    /// Nobody is signed in.
    #[error("Connecte-toi pour acheter.")]
    SignedOut,
    /// A payment window is already open.
    #[error("Un paiement est déjà ouvert.")]
    AlreadyOpen,
    /// The shop could not be reached.
    #[error("Impossible de joindre la boutique. Vérifie ta connexion puis réessaie.")]
    Unreachable(#[from] HttpError),
    /// The payment page did not open.
    #[error("La page de paiement n'a pas pu s'ouvrir. Vérifie ta connexion puis réessaie.")]
    PageFailed,
    /// The shop refused the purchase.
    #[error(transparent)]
    Refused(#[from] ShopRefusal),
}

/// How the payment window ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckoutOutcome {
    /// The player paid.
    Paid,
    /// The player closed the window or gave up.
    Cancelled,
    /// The page did not load.
    Failed,
}

/// The end of a payment, for the interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "lowercase")]
pub enum ShopCheckoutResult {
    /// The player paid.
    Paid,
    /// The player gave up.
    Cancelled,
}

/// The Karamon shop: its offers and its payments.
#[derive(Debug)]
pub struct Shop {
    http: Arc<HttpClient>,
    api_url: String,
    portal_url: Mutex<Option<String>>,
    checkout_open: Mutex<()>,
}

impl Shop {
    /// Builds a shop that asks the Karamon website through `http`.
    pub fn new(http: Arc<HttpClient>) -> Self {
        Self::served_from(http, SHOP_API_URL.to_owned())
    }

    fn served_from(http: Arc<HttpClient>, api_url: String) -> Self {
        Self {
            http,
            api_url,
            portal_url: Mutex::default(),
            checkout_open: Mutex::default(),
        }
    }

    /// The offers of the shop, or an empty catalog when it does not answer.
    pub fn catalog(&self) -> ShopCatalog {
        let offers_url = format!("{}/offers", self.api_url);
        let Ok(payload) = self.http.get_json(&offers_url) else {
            return ShopCatalog::default();
        };
        let catalog = ShopCatalog::from_payload(&payload);
        locked(&self.portal_url).clone_from(&catalog.portal_url);
        catalog
    }

    /// The page that manages subscriptions, if the shop gives one.
    pub fn portal_url(&self) -> Option<String> {
        let known = locked(&self.portal_url).clone();
        known.or_else(|| self.catalog().portal_url)
    }

    /// Buys an offer for `buyer` in the page shown by `open_page`.
    ///
    /// # Errors
    ///
    /// Returns [`ShopError::SignedOut`] without a buyer, [`ShopError::AlreadyOpen`]
    /// during another payment, [`ShopError::Refused`] or [`ShopError::Unreachable`]
    /// when the shop gives no payment page, and [`ShopError::PageFailed`] when that
    /// page does not load.
    pub fn checkout(
        &self,
        offer_id: &str,
        buyer: Option<&MinecraftProfile>,
        open_page: impl FnOnce(Url) -> CheckoutOutcome,
    ) -> Result<ShopCheckoutResult, ShopError> {
        if offer_id.trim().is_empty() || offer_id.encode_utf16().count() > OFFER_ID_MAX {
            return Err(ShopRefusal::UnknownOffer.into());
        }
        let buyer = buyer.ok_or(ShopError::SignedOut)?;
        let _open = match self.checkout_open.try_lock() {
            Ok(open) => open,
            Err(TryLockError::Poisoned(open)) => open.into_inner(),
            Err(TryLockError::WouldBlock) => return Err(ShopError::AlreadyOpen),
        };
        match open_page(self.payment_page(offer_id, &buyer.name)?) {
            CheckoutOutcome::Paid => Ok(ShopCheckoutResult::Paid),
            CheckoutOutcome::Cancelled => Ok(ShopCheckoutResult::Cancelled),
            CheckoutOutcome::Failed => Err(ShopError::PageFailed),
        }
    }

    fn payment_page(&self, offer_id: &str, buyer_name: &str) -> Result<Url, ShopError> {
        let options = RequestOptions::default();
        let player_url = format!(
            "{}/players/{}",
            self.api_url,
            encode_uri_component(buyer_name)
        );
        let player = accepted(&self.http.get(&player_url, &options)?)?;
        let field = |name: &str| player.get(name).map(text).filter(|found| !found.is_empty());
        let (Some(uuid), Some(username)) = (field("uuid"), field("username")) else {
            return Err(ShopRefusal::PlayerLookupFailed.into());
        };
        let order = json!({
            "offer_id": offer_id,
            "player_uuid": uuid,
            "username": username,
            "accept_terms": true,
            "terms_version": TERMS_VERSION,
        });
        let checkout_url = format!("{}/checkout", self.api_url);
        let started = accepted(&self.http.post_json(&checkout_url, &order, &options)?)?;
        started
            .get("url")
            .and_then(Value::as_str)
            .and_then(stripe_checkout_page)
            .ok_or(ShopError::Refused(ShopRefusal::CheckoutFailed))
    }
}

fn accepted(response: &HttpResponse) -> Result<Map<String, Value>, ShopError> {
    let body: Map<String, Value> = response.json().unwrap_or_default();
    if response.is_success() {
        return Ok(body);
    }
    let unnamed = if response.status == HTTP_TOO_MANY_REQUESTS {
        ShopRefusal::RateLimited
    } else {
        ShopRefusal::Unknown
    };
    let named = body
        .get("error")
        .and_then(|code| ShopRefusal::deserialize(code).ok());
    Err(named.unwrap_or(unnamed).into())
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::thread;

    use serde_json::to_value;

    use super::*;
    use crate::auth::AccountKind;
    use crate::shared::http::test_server::{Reply, Seen, serve};

    const STRIPE_PAGE: &str = "https://checkout.stripe.com/c/pay/cs_live_abc";
    const PLAYER: &str =
        r#"{"uuid":"6a1c7d2e-0000-3000-8000-000000000001","username":"Pikachu_Fan"}"#;

    struct FakeShop {
        shop: Shop,
        asked: mpsc::Receiver<Seen>,
    }

    fn shop_answering(player: Reply, checkout: Reply) -> FakeShop {
        let (sender, asked) = mpsc::channel();
        let origin = serve(move |seen| {
            drop(sender.send(seen.clone()));
            if seen.path == "/checkout" {
                checkout.clone()
            } else {
                player.clone()
            }
        });
        let shop = Shop::served_from(Arc::new(HttpClient::for_local_tests()), origin);
        FakeShop { shop, asked }
    }

    fn selling() -> FakeShop {
        let page = json!({ "url": STRIPE_PAGE }).to_string();
        shop_answering(Reply::ok(PLAYER), Reply::ok(page))
    }

    fn buyer() -> MinecraftProfile {
        MinecraftProfile {
            id: "ffffffff-ffff-3fff-bfff-ffffffffffff".to_owned(),
            name: "pikachu_fan".to_owned(),
            kind: AccountKind::Offline,
        }
    }

    fn failing(status: u16, body: &str) -> Reply {
        Reply {
            status,
            ..Reply::ok(body)
        }
    }

    fn failure(shop: &Shop, offer_id: &str) -> ShopError {
        shop.checkout(offer_id, Some(&buyer()), |url| panic!("{url} ouverte"))
            .unwrap_err()
    }

    #[test]
    fn checkout_pays_for_the_account_the_shop_resolves_with_the_terms_accepted() {
        let FakeShop { shop, asked } = selling();
        let result = shop.checkout("karamon_koins_300", Some(&buyer()), |url| {
            assert_eq!(url.as_str(), STRIPE_PAGE);
            CheckoutOutcome::Paid
        });
        assert_eq!(
            to_value(result.unwrap()).unwrap(),
            json!({ "status": "paid" })
        );
        let seen: Vec<Seen> = asked.try_iter().collect();
        assert_eq!(seen.len(), 2);
        assert_eq!(seen[0].path, "/players/pikachu_fan");
        assert_eq!(
            serde_json::from_slice::<Value>(&seen[1].body).unwrap(),
            json!({
                "offer_id": "karamon_koins_300",
                "player_uuid": "6a1c7d2e-0000-3000-8000-000000000001",
                "username": "Pikachu_Fan",
                "accept_terms": true,
                "terms_version": TERMS_VERSION,
            })
        );
    }

    #[test]
    fn a_purchase_that_cannot_start_never_calls_the_shop() {
        let FakeShop { shop, asked } = selling();
        let signed_out = shop.checkout("pack", None, |_| CheckoutOutcome::Paid);
        assert!(matches!(signed_out, Err(ShopError::SignedOut)));
        for offer_id in ["", "   ", &"x".repeat(129)] {
            assert!(matches!(
                failure(&shop, offer_id),
                ShopError::Refused(ShopRefusal::UnknownOffer)
            ));
        }
        assert_eq!(asked.try_iter().count(), 0);
    }

    #[test]
    fn closing_the_payment_window_cancels_and_a_broken_page_is_explained() {
        let shop = selling().shop;
        let ending = |outcome| shop.checkout("pack", Some(&buyer()), |_| outcome);
        assert!(matches!(
            ending(CheckoutOutcome::Cancelled),
            Ok(ShopCheckoutResult::Cancelled)
        ));
        assert!(matches!(
            ending(CheckoutOutcome::Failed),
            Err(ShopError::PageFailed)
        ));
    }

    #[test]
    fn each_refusal_of_the_shop_is_recognised() {
        for (player, checkout, expected) in [
            (
                Reply::ok(PLAYER),
                failing(409, r#"{"error":"player_changed"}"#),
                ShopRefusal::PlayerChanged,
            ),
            (
                Reply::ok(PLAYER),
                failing(429, "Too Many Requests"),
                ShopRefusal::RateLimited,
            ),
            (
                failing(404, r#"{"error":"unknown_player"}"#),
                Reply::status(500),
                ShopRefusal::UnknownPlayer,
            ),
            (
                Reply::ok(PLAYER),
                failing(502, r#"{"error":"something_new"}"#),
                ShopRefusal::Unknown,
            ),
            (
                Reply::ok("{}"),
                Reply::status(500),
                ShopRefusal::PlayerLookupFailed,
            ),
            (
                Reply::ok(PLAYER),
                Reply::ok(r#"{"url":"https://evil.example/pay"}"#),
                ShopRefusal::CheckoutFailed,
            ),
        ] {
            let shop = shop_answering(player, checkout).shop;
            let failed = failure(&shop, "pack");
            assert!(
                matches!(failed, ShopError::Refused(refusal) if refusal == expected),
                "{failed:?}"
            );
        }
    }

    #[test]
    fn a_second_purchase_waits_for_the_first_one_to_end() {
        let shop = selling().shop;
        let first = shop.checkout("pack", Some(&buyer()), |_| {
            thread::scope(|scope| {
                scope
                    .spawn(|| assert!(matches!(failure(&shop, "autre"), ShopError::AlreadyOpen)))
                    .join()
                    .unwrap();
            });
            CheckoutOutcome::Paid
        });
        first.unwrap();
        shop.checkout("pack", Some(&buyer()), |_| CheckoutOutcome::Paid)
            .unwrap();
    }

    #[test]
    fn an_unreachable_shop_has_nothing_to_sell() {
        let http = Arc::new(HttpClient::for_local_tests());
        let shop = Shop::served_from(http, "http://127.0.0.1:9".to_owned());
        assert_eq!(shop.catalog(), ShopCatalog::default());
        assert_eq!(shop.portal_url(), None);
        assert!(matches!(failure(&shop, "pack"), ShopError::Unreachable(_)));
    }
}
