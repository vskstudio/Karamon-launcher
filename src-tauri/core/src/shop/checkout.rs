use url::Url;

use crate::shared::identity::WEBSITE_HOST;

const STRIPE_HOST: &str = "stripe.com";
const STRIPE_CHECKOUT_HOST: &str = "checkout.stripe.com";
const PURCHASE_OUTCOME_PARAM: &str = "achat";

/// What an address means for the payment window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckoutNavigation {
    /// The shop confirms the payment.
    Paid,
    /// The player gave up.
    Cancelled,
    /// A page of the payment, to be shown.
    Allowed,
    /// A page the payment window must not open.
    Blocked,
}

impl CheckoutNavigation {
    /// Reads an address the payment window is about to open.
    pub fn of(url: &Url) -> Self {
        let Some(host) = secure_host(url) else {
            return Self::Blocked;
        };
        if host == WEBSITE_HOST {
            let outcome = url
                .query_pairs()
                .find(|(name, _)| name == PURCHASE_OUTCOME_PARAM);
            return match outcome.as_ref().map(|(_, value)| &**value) {
                Some("ok") => Self::Paid,
                Some("annule") => Self::Cancelled,
                _ => Self::Allowed,
            };
        }
        let on_stripe = host
            .strip_suffix(STRIPE_HOST)
            .is_some_and(|sub| sub.is_empty() || sub.ends_with('.'));
        if on_stripe {
            Self::Allowed
        } else {
            Self::Blocked
        }
    }
}

pub(super) fn stripe_checkout_page(address: &str) -> Option<Url> {
    let url = Url::parse(address).ok()?;
    (secure_host(&url) == Some(STRIPE_CHECKOUT_HOST)).then_some(url)
}

fn secure_host(url: &Url) -> Option<&str> {
    let secure = url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none();
    url.host_str().filter(|_| secure)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_payment_window_follows_stripe_and_the_site_and_stops_on_the_return_pages() {
        use CheckoutNavigation::{Allowed, Blocked, Cancelled, Paid};
        for (address, expected) in [
            ("https://karamon.fr/boutique?achat=ok&type=koins", Paid),
            ("https://karamon.fr/boutique?achat=ok&type=abonnement", Paid),
            ("https://karamon.fr/boutique?achat=annule", Cancelled),
            ("https://checkout.stripe.com/c/pay/cs_live_abc#fid", Allowed),
            ("https://hooks.stripe.com/3d_secure_2/hosted", Allowed),
            ("https://stripe.com/fr/legal", Allowed),
            ("https://karamon.fr/cgv", Allowed),
            ("http://karamon.fr/boutique?achat=ok", Blocked),
            ("https://karamon.fr:8443/boutique?achat=ok", Blocked),
            ("https://moi@karamon.fr/boutique?achat=ok", Blocked),
            (
                "https://evil.example/?next=https://checkout.stripe.com",
                Blocked,
            ),
            ("https://stripe.com.evil.example/", Blocked),
            ("https://evilstripe.com/", Blocked),
            ("https://karamon.fr.evil.example/boutique?achat=ok", Blocked),
            ("javascript:alert(1)", Blocked),
            ("file:///etc/passwd", Blocked),
            ("about:blank", Blocked),
        ] {
            let url = Url::parse(address).unwrap();
            assert_eq!(CheckoutNavigation::of(&url), expected, "{address}");
        }
    }

    #[test]
    fn only_a_stripe_checkout_page_starts_a_payment() {
        assert!(stripe_checkout_page("https://checkout.stripe.com/c/pay/cs_live_abc").is_some());
        for address in [
            "https://evil.example/pay",
            "http://checkout.stripe.com/c/pay/x",
            "https://checkout.stripe.com.evil.example/",
            "",
        ] {
            assert_eq!(stripe_checkout_page(address), None, "{address}");
        }
    }
}
