# Karamon · Accueil V2

Maquette autonome, sans appel au serveur. Ouvrir [index.html](index.html). Les points, onglets, repli, menu et interrupteur sont interactifs. Jouer simule une mise à jour. Les autres commandes indiquent les emplacements prévus. Ajouter `?etat=maj`, `?etat=erreur`, `?etat=jeu` ou `?etat=connexion` pour comparer les états.

## Composition

Fenêtre 16:9 de 1366 × 768, minimum 1024 × 576. Illustration en couverture centrée. Réserver le tiers gauche et le coin inférieur droit. Le logo 450 et l’emblème proviennent directement de `textures/gui/title/` du mod Karamon. Garder les proportions de KaramonLogo et choisir la résolution selon la densité de l’écran.

Noto Sans 14 px pour les commandes, 24 px gras pour Jouer. Jouer et le menu forment un seul bouton ivoire : Jouer à gauche, les trois barres à droite, un fin séparateur entre les deux. Chaque partie garde son propre clic. Ce bouton et l’interrupteur de fermeture sont posés directement sur l’illustration, sans cadre derrière. Les icônes sont seules, sans carré ni pastille : une ombre portée assure la lisibilité. Toute la ligne de l’interrupteur est cliquable. Le curseur passe à droite sur fond or quand la fermeture est activée. Cartes bleu nuit #0B0F1C à 89 %, flou de 18 px, filet blanc à 27 %, rayon de 8 px. Or #FFDF9C pour l’onglet étoilé et les actions secondaires. Jouer en ivoire #FFFAF0 avec filet intérieur. Pendant la synchronisation, le remplissage et le pourcentage avancent ensemble. Une erreur affiche sa cause et Réessayer. La disponibilité du serveur reste indépendante de la connexion du compte.

## Destination des fonctions

| Zone | Contenu conservé |
|---|---|
| Bandeau | Logo vers Accueil, site, Discord, wiki, boutique, réparation avec confirmation, réglages, déplacement, réduction, agrandissement et fermeture. |
| Cartes repliables | Carrousel des mondes, du menu K, de l’île et de la boutique. Guides de démarrage et commandes. À découvrir ouvre les arènes et le Pass. Décompte de saison et lien wiki uniquement avant échéance. Adresse copiable avec confirmation, état du serveur, fréquentation, courbe et pic de session au dépliage. |
| Profil | Pseudo, skin, temps local, sessions, première et dernière parties, mémoire. Sélecteur des comptes, compte actif, ajout Microsoft ou pseudo sans licence, utilisation et déconnexion confirmée. Skins avec aperçu rotatif, import PNG, largeur des bras, application ou lien minecraft.net. |
| Lancement | Connexion, Jouer, installation Java 21 et jeu, synchronisation différentielle, statut, progression, jeu actif et second compte. Fermeture au lancement et réouverture au retour. |
| Menu près de Jouer | Neuf destinations de la barre latérale avec badges et console. Console avec copie, export, effacement et fermeture. |
| Wiki | Recherche, catégories, articles, sommaire, pages voisines, liens web, cache hors ligne, page absente, retour et nouvel essai. |
| Boutique | Lumis, grades, Pass, abonnement et gestion, boutique web, récapitulatif, CGV, paiement Stripe, attente, succès, annulation et nouvel essai. |
| Captures | Dossier, recherche, tri, groupes par date, visionneuse, précédent et suivant, copie, affichage du fichier et suppression confirmée. |
| Modpack et outils | Nom et état du pack, versions du pack, de Minecraft et de Fabric, taille, nombre, recherche et état des mods, dossier, synchronisation, réparation. Diagnostic Java et mémoire, envoi des journaux avec consentement, sauvegardes des mondes et configurations, création et suppression. Rapports récents, détail ou extrait, copie, fichier et suppression. |
| Réglages | RAM du jeu et du second lancement, profils graphiques et mods associés, Sodium, fermeture, dossier, Java automatique, détection et chemin manuel, profils JVM et arguments libres, rapports automatiques, développement. Enregistrer ou annuler, informations PC, activité et remise à zéro, version et vérification des mises à jour. |
| Au-dessus de l’accueil | Notifications, confirmations, erreurs, attente et listes vides, proposition du mode Léger, mise à jour du launcher avec report ou relance, consentement aux rapports et raccourci Konami. |

Profil local, activité vide, mémoire par défaut et progression à 64 % illustrent des états de démonstration. Niveau, UID, inventaire et actualités datées restent hors maquette tant qu’une source ne les fournit pas.

## Illustrations

Deux fonds, JPEG 2560 × 1440 px, réservés à l’accueil.

- [Karaball](accueil.png), par défaut : dresseuse à la Karaball et Feunard d’Alola à droite, place du spawn en découpes de papier à gauche.
- [Noël](accueil-noel.png), `?fond=noel` : la même scène sous la neige, avec sapin et aurores. Pas de bascule automatique par date.

Un dégradé bleu nuit assombrit le côté gauche derrière les cartes : 90 % au bord, puis il s’efface jusqu’au milieu de la fenêtre. Le bloc Jouer mesure environ 270 px de large. Sur les deux fonds, le visage, la Karaball et la tête de Feunard restent dégagés en 1280 × 720 et en 1920 × 1080. Le bout d’une queue de Feunard passe derrière les commandes de fenêtre.

## Pages

Les autres pages sont dans `pages/`. Ouvrir `index.html` puis le menu ☰, Boutique ou ⚙, ou directement `pages/index.html?page=settings` (`shop`, `account`, `skins`, `captures`, `wiki`, `pack`, `tools`).

- Ce sont les vrais composants Preact de `src/renderer`, sans modification. Seul `pages/theme.css` change l'habillage : c'est lui qu'il faudra reprendre dans le launcher.
- Reconstruire après une modification : `bun install --ignore-scripts`, puis `docs/v2-launcher-da/pages/construire.sh`.
- États : `&etat=vide` (aucun compte, aucune capture), `&etat=erreur` (offres, wiki et mods absents), `&console` (console ouverte).
- `launcher-demo.ts` remplace le launcher : comptes, statistiques, sauvegardes et mods sont des données de démonstration. Les offres et le wiki (`contenu-public.json`) viennent de karamon.fr. Rien n'est lancé ni payé.

Règles du thème :

- Fond uni bleu nuit sur toutes les pages, aucune illustration derrière, même floutée ou assombrie.
- Menu classique à gauche, 216 px. Page active : fond bleu nuit, texte or et trait or à gauche.
- Surfaces unies, sans halo ni dégradé. Rayons de 4 à 8 px, Noto Sans.
- Un bouton principal ivoire à filet, celui de Jouer. Désactivé, il devient une surface sombre.
- Icônes posées seules, jamais dans un carré ni une pastille.
