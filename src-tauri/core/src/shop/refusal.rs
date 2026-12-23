use serde::Deserialize;
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Error)]
#[serde(rename_all = "snake_case")]
pub enum ShopRefusal {
    #[error("Ton pseudo Minecraft n'est pas accepté par la boutique.")]
    InvalidUsername,
    #[error(
        "La boutique ne connaît pas encore ce compte. Connecte-toi une première fois au serveur avec ce pseudo, puis réessaie."
    )]
    UnknownPlayer,
    #[error("Cette offre n'existe plus. Rouvre la boutique pour voir les offres à jour.")]
    UnknownOffer,
    #[error("La vérification de ton compte a échoué. Réessaie dans un instant.")]
    PlayerLookupFailed,
    #[error("Le paiement n'a pas pu démarrer. Réessaie dans un instant.")]
    CheckoutFailed,
    #[error("La boutique est momentanément indisponible.")]
    CatalogUnavailable,
    #[error("La boutique ouvre bientôt.")]
    ShopDisabled,
    #[error("Coche la case des conditions de vente pour continuer.")]
    TermsNotAccepted,
    #[error(
        "Les conditions de vente ont changé. Mets à jour le launcher pour accepter la nouvelle version."
    )]
    TermsOutdated,
    #[error("Ce pseudo a changé de propriétaire entre-temps. Reconnecte-toi puis réessaie.")]
    PlayerChanged,
    #[error("Trop de tentatives. Réessaie dans quelques minutes.")]
    RateLimited,
    #[error("Une erreur est survenue. Réessaie dans un instant.")]
    #[serde(other)]
    Unknown,
}
