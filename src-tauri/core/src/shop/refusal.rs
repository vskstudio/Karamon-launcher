use serde::Deserialize;
use thiserror::Error;

/// Why the shop refuses a purchase, worded for the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Error)]
#[serde(rename_all = "snake_case")]
pub enum ShopRefusal {
    /// The shop does not accept the name of the player.
    #[error("Ton pseudo Minecraft n'est pas accepté par la boutique.")]
    InvalidUsername,
    /// The player never joined the server.
    #[error(
        "La boutique ne connaît pas encore ce compte. Connecte-toi une première fois au serveur avec ce pseudo, puis réessaie."
    )]
    UnknownPlayer,
    /// The offer is not sold anymore.
    #[error("Cette offre n'existe plus. Rouvre la boutique pour voir les offres à jour.")]
    UnknownOffer,
    /// The shop could not check the player.
    #[error("La vérification de ton compte a échoué. Réessaie dans un instant.")]
    PlayerLookupFailed,
    /// The shop could not start the payment.
    #[error("Le paiement n'a pas pu démarrer. Réessaie dans un instant.")]
    CheckoutFailed,
    /// The shop could not read its offers.
    #[error("La boutique est momentanément indisponible.")]
    CatalogUnavailable,
    /// The shop is closed.
    #[error("La boutique ouvre bientôt.")]
    ShopDisabled,
    /// The conditions of sale were not accepted.
    #[error("Coche la case des conditions de vente pour continuer.")]
    TermsNotAccepted,
    /// The accepted conditions of sale are not the current ones.
    #[error(
        "Les conditions de vente ont changé. Mets à jour le launcher pour accepter la nouvelle version."
    )]
    TermsOutdated,
    /// The name of the player now belongs to someone else.
    #[error("Ce pseudo a changé de propriétaire entre-temps. Reconnecte-toi puis réessaie.")]
    PlayerChanged,
    /// The player tried too many times.
    #[error("Trop de tentatives. Réessaie dans quelques minutes.")]
    RateLimited,
    /// A refusal this launcher does not know.
    #[error("Une erreur est survenue. Réessaie dans un instant.")]
    #[serde(other)]
    Unknown,
}
