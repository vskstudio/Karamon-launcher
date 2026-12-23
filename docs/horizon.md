# Horizon dans le launcher

Horizon est un client Minecraft écrit en Rust, proposé à côté du client Java. Le launcher sait l'installer, le lancer, le réparer et le désinstaller. **L'option est masquée** tant que `pack.json` ne l'ouvre pas : le client n'affiche encore ni Pokémon, ni combats, ni nos menus.

## Ce que dit Horizon

Relevé dans les sources de `horizon-rust/horizon`, révision `2f4abdc0a36b6c0612b4c2151015dece77f49b90`, surtout `docs/api/launch.md` et `docs/api/launch-guide.md`. Rien n'a été vérifié sur une version publiée en ligne.

| Sujet              | Conclusion                                                                                                                                                                            |
| ------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Autre launcher     | Prévu : une « Launch API » officielle existe, marquée expérimentale. Les deux programmes la décrivent avec `--launch-api`. Une option inconnue fait sortir avec le code 2.            |
| Compte             | Compte Microsoft qui possède Minecraft Java, contrôlé avant chaque lancement (`entitlements/mcstore`, Game Pass compris). Pas de pseudo hors ligne.                                   |
| Connexion          | Un autre launcher utilise sa propre application Microsoft, jamais celle d'Horizon. C'est déjà notre cas.                                                                              |
| Session            | Un objet JSON sur l'entrée standard, avec `--session-stdin`. Jamais en argument.                                                                                                      |
| Fichiers de Mojang | Horizon n'en contient et n'en télécharge aucun : le launcher fournit le client, le serveur, les bibliothèques et les ressources de Minecraft 26.4.1.                                  |
| Préparation        | `horizon-prepare --prepare` avec Java 25, une à trois minutes et environ 1 Go de mémoire selon la documentation. `--check` rend 0 si le résultat est à jour, 1 s'il faut recommencer. |
| Dossiers           | `--resources` pour les fichiers préparés, `--game-dir` et `--home` pour le jeu. Journaux dans `logs/latest.log`, plantages dans `crash-reports/`.                                     |
| Fin de partie      | 0 fermeture normale, 1 erreur, 2 commande refusée, 101 plantage.                                                                                                                      |
| Mise à jour        | Aucune mise à jour automatique du moteur : c'est au launcher de remplacer le dossier entier.                                                                                          |
| Systèmes           | Windows x64 et ARM64, Linux x86_64, macOS 12 ou plus (Apple Silicon et Intel). Signature macOS ad hoc seulement.                                                                      |
| Licence            | LGPL-3.0-or-later.                                                                                                                                                                    |

Les versions officielles ne conviennent pas : il leur manque nos modifications pour Fabric, donc elles n'entrent pas sur notre serveur. Il faudra publier notre propre version du moteur.

## Ce que fait le launcher

Le code est dans `src-tauri/core/src/minecraft/horizon/`. Le launcher Electron ne propose pas Horizon.

Le client se choisit sur l'accueil, avec l'interrupteur au-dessus de « Jouer », ou dans les Réglages. Les deux écrivent `client` dans la configuration. L'interrupteur suit la même règle que l'option : masqué tant qu'elle est fermée, bloqué sur Java avec une explication pour un compte hors ligne, bloqué pendant une installation.

Quand Horizon est actif, l'interface passe au bleu nuit : seules les couleurs changent, par les valeurs de `:root[data-theme='horizon']` dans `ui/tokens.css`. `app/theme.ts` applique le thème avec un fondu court, ou directement si le système demande moins de mouvement ou si le moteur web ne connaît pas `startViewTransition`. Le dernier thème est gardé dans `localStorage` pour ouvrir la fenêtre avec les bonnes couleurs ; la configuration garde le dernier mot.

1. `HorizonOffer` lit la disponibilité et la version à installer.
2. Le compte est contrôlé auprès de Microsoft. Hors ligne, le client Java démarre et la console dit pourquoi. Un compte Microsoft sans Minecraft Java est refusé avec la même explication.
3. L'archive du moteur est téléchargée, reprise après une coupure, puis comparée à son SHA-256. Une archive abîmée n'est jamais extraite.
4. Minecraft 26.4.1 et Java 25 sont installés, puis les ressources préparées.
5. Le jeu démarre sur le serveur Karamon. Le jeton passe par l'entrée standard et il est masqué dans la console.

En cas d'échec, l'accueil propose « Jouer avec le client Java ». Ce bouton ne change pas le choix enregistré.

Tout est rangé dans un dossier `horizon`, séparé du client Java :

| Dossier                                    | Contenu                                   |
| ------------------------------------------ | ----------------------------------------- |
| `engine/<empreinte>`                       | Moteur extrait                            |
| `prepared/<empreinte>`                     | Ressources préparées pour ce moteur       |
| `instance`                                 | Réglages, journaux et plantages du joueur |
| `versions`, `libraries`, `assets`, Java 25 | Fichiers de Minecraft propres à Horizon   |

- **Mise à jour** : une nouvelle empreinte dans `pack.json` installe le nouveau moteur. L'ancien est supprimé une fois le nouveau préparé et contrôlé.
- **Réparation** : réinstalle le moteur, les ressources préparées et le client Minecraft. Garde `instance`.
- **Désinstallation** : supprime le dossier `horizon`, réglages compris. Rien du client Java n'est touché.

## Ouvrir l'option aux joueurs

Ajouter ce bloc à `content/pack.json` du dépôt Karamon. La publication du pack copie ce fichier tel quel.

```json
"horizon": {
  "enabled": true,
  "builds": {
    "windows-x86_64": { "url": "https://…/horizon-windows-x64.zip", "sha256": "…" },
    "linux-x86_64": { "url": "https://…/horizon-linux-x86_64.tar.gz", "sha256": "…" },
    "macos-aarch64": { "url": "https://…/horizon-macos-arm64.zip", "sha256": "…" }
  }
}
```

- Bloc absent, illisible, `enabled` différent de `true` ou `pack.json` injoignable : l'option est masquée et le client Java démarre.
- Système absent de `builds` : l'option reste masquée pour ses joueurs.
- Le launcher ne lit que des adresses HTTPS et une empreinte de 64 caractères hexadécimaux.

Si l'option est refermée, un joueur qui avait installé Horizon ne voit plus les boutons de désinstallation. Le dossier reste sur son disque.

### Essayer pendant le développement

1. Construire le moteur dans le dépôt Karamon (`docs/v2-horizon.md`), avec `horizon-client`, `horizon-prepare`, `research-lock.json` et `exporters/` dans le même dossier.
2. Lancer le launcher avec `KARAMON_HORIZON_DIR=<ce dossier>`.
3. Activer le mode développeur dans les réglages : l'option apparaît.

Le contrôle du compte reste le même. L'option `--developer-single-player` d'Horizon n'est pas utilisée.

## Avant de diffuser le moteur

Notre moteur est une version modifiée d'un logiciel sous LGPL-3.0-or-later. Chaque version publiée doit être accompagnée :

- du code source exact correspondant, avec nos modifications et de quoi le reconstruire, à côté des archives ;
- des textes de la LGPL-3.0 et de la GPL-3.0, et des mentions des bibliothèques tierces d'Horizon ;
- d'une indication claire que le moteur est modifié, avec la date, sans se présenter comme la version officielle ;
- d'archives sans aucun fichier de Mojang.

Restent à prévoir : la compilation pour chaque système, l'hébergement, et une signature pour Windows et macOS. Sans signature, ces systèmes peuvent bloquer le programme.

## Paquet de contenu `karamon_pack.hmod`

Il ajoute à Horizon les blocs et objets de nos mods. Il contient leurs modèles et textures, dont les licences n'ont pas été vérifiées : il doit donc être fabriqué chez le joueur, jamais téléchargé tout fait. **Ce n'est pas fait.**

Le générateur actuel (`scripts/horizon/content.mjs` du dépôt Karamon, 382 lignes) demande trois choses :

| Entrée                                | Chez le joueur                                       |
| ------------------------------------- | ---------------------------------------------------- |
| Jars des mods                         | Déjà installés par le client Java                    |
| Jar de Minecraft 1.21.1               | Déjà installé, sert seulement au rapport             |
| `block_states.json` et `content.json` | Absents : ils viennent d'un export du serveur de dev |

Trois voies ont été comparées :

| Voie                                                                               | Avis                                                                          |
| ---------------------------------------------------------------------------------- | ----------------------------------------------------------------------------- |
| Livrer Bun avec le script                                                          | Un moteur JavaScript entier à livrer pour chaque système, pour un seul script |
| Réécrire le générateur dans le launcher                                            | Il faudrait mettre à jour le launcher à chaque évolution du format            |
| **Réécrire le générateur en petit programme Rust, livré dans l'archive du moteur** | Retenue : moteur, format et exports restent toujours assortis                 |

Travail restant pour la voie retenue :

1. Dépôt Karamon : porter `content.mjs` et ses tests en Rust, avec un résultat identique au script sur le pack complet.
2. Joindre ce programme et les deux exports à l'archive du moteur. Vérifier que l'export ne contient que des noms, des formes et des réglages.
3. Launcher : après la préparation, lancer le programme sur les jars du client Java et écrire le paquet dans `instance/horizon-mods/`, avec la ligne `mod.karamon_pack:true` dans `horizon-mods.txt`.
4. Le refaire quand le moteur ou les jars changent. Installer d'abord le pack si le joueur n'a jamais lancé le client Java.
5. Mesurer la durée et la mémoire sur un PC modeste : le paquet actuel compte 86 487 fichiers et 37,4 Mo.

## Pas encore essayé

- Une partie complète avec un vrai compte Microsoft.
- Windows et macOS.
- Une vraie archive du moteur, faute de version publiée. Les tests utilisent un faux moteur.
