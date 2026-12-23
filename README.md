<p align="center">
  <img src="docs/readme/launcher.jpg" alt="L'accueil du launcher : guides, compte du joueur et bouton Jouer" width="100%" />
</p>

<p align="center">
  Le launcher officiel de <a href="https://karamon.fr">Karamon</a>, serveur Minecraft Cobblemon francophone.
</p>

<p align="center">
  <a href="https://github.com/vskstudio/Karamon-launcher/releases/latest"><img src="https://img.shields.io/github/v/release/vskstudio/Karamon-launcher?filter=launcher-v*&label=version&style=flat-square&color=c8304a" alt="Version" /></a>
  <img src="https://img.shields.io/badge/Minecraft-1.21.1-7a5af8?style=flat-square" alt="Minecraft 1.21.1" />
  <img src="https://img.shields.io/badge/Windows%20%C2%B7%20macOS%20%C2%B7%20Linux-555?style=flat-square" alt="Windows, macOS, Linux" />
</p>

Clique sur Jouer, et tu es sur `play.karamon.fr`. Le launcher installe Minecraft, Fabric, Java et les mods du serveur, puis les garde à jour.

[Installer](#installer) · [Jouer](#jouer) · [Un problème ?](#un-problème-) · [Développer](#développer) · [Licence](#licence)

## Installer

Prends la dernière version sur la page [Releases](https://github.com/vskstudio/Karamon-launcher/releases/latest).

| Système              | Fichier                            | Au premier lancement                                                                  |
| -------------------- | ---------------------------------- | ------------------------------------------------------------------------------------- |
| Windows              | `Karamon-Launcher-Setup-x.y.z.exe` | SmartScreen prévient : « Informations complémentaires », puis « Exécuter quand même » |
| macOS, Apple Silicon | `Karamon-Launcher-x.y.z-arm64.dmg` | Réglages Système, « Confidentialité et sécurité », puis « Ouvrir quand même »         |
| macOS, Intel         | `Karamon-Launcher-x.y.z-x64.dmg`   | Réglages Système, « Confidentialité et sécurité », puis « Ouvrir quand même »         |
| Linux                | `Karamon-Launcher-x.y.z.AppImage`  | `chmod +x Karamon-Launcher-*.AppImage`                                                |

Ces avertissements s'affichent parce que le launcher n'a pas de certificat Microsoft ni Apple. Chaque version contient un fichier `checksums.txt` pour vérifier ton téléchargement.

### Tu viens de la version 2 ?

Tes comptes, tes réglages, tes mondes et tes captures restent en place, et le jeu n'est pas retéléchargé. Sur Windows et Linux, la version 3 arrive comme une mise à jour normale. Sur macOS, télécharge le `.dmg` et remplace l'application.

## Jouer

1. Ouvre le launcher et connecte-toi avec le compte Microsoft de ton Minecraft Java.
2. Clique sur Jouer. La première fois, le launcher télécharge environ 650 Mo de mods et de ressources, puis Minecraft, et installe Java 21 s'il ne le trouve pas.
3. Les fois suivantes, il ne télécharge que ce qui a changé.

### Sans licence Minecraft

Choisis « Jouer sans compte Microsoft » et un pseudo de 3 à 16 caractères (lettres sans accent, chiffres et `_`). Le launcher te prévient si le pseudo appartient déjà à un compte Minecraft officiel, car le serveur le refuserait.

Le jeu te demande de choisir un mot de passe à ta première connexion au serveur, puis te le redemande à chaque fois. Pour ton skin, passe par la page Skins du launcher ou par `/skin` en jeu.

## Ce que fait le launcher

- **Il suit le serveur.** Mods, resource packs et réglages imposés arrivent tout seuls, et les anciens fichiers du pack sont retirés.
- **Il garde ce qui est à toi.** Tes shaders, tes resource packs, tes mondes, tes captures et tes réglages ne sont pas supprimés.
- **Il répare.** Un fichier abîmé par une coupure est détecté et remplacé. « Réparer l'installation », dans les réglages, revérifie tout.
- **Il s'adapte à ton PC.** Trois préréglages, Léger, Équilibré et Beau, et une mémoire calculée d'après ta RAM. Le détail est dans [Qualité graphique et réglages du jeu](docs/qualite-graphique.md).
- **Il se met à jour.** Sur Windows et Linux, la nouvelle version s'installe à la fermeture, une fois sa signature vérifiée. Sur macOS, il ouvre la page de téléchargement.

Il réunit aussi le wiki, la boutique, tes captures d'écran, les sauvegardes de tes mondes et tes rapports de plantage.

## Un problème ?

1. Lance « Réparer l'installation » dans les réglages.
2. Si le jeu plante au démarrage à cause de Sodium, coche « Désactiver Sodium » ([ce que ça change](docs/qualite-graphique.md#désactiver-sodium)).
3. Sinon, ouvre une [issue](https://github.com/vskstudio/Karamon-launcher/issues) qui décrit ce qui se passe, avec le fichier `logs/launcher.log` du dossier du launcher. Tes jetons de connexion y sont masqués.

| Système | Dossier du launcher                               |
| ------- | ------------------------------------------------- |
| Windows | `%APPDATA%\.karamon-launcher`                     |
| macOS   | `~/Library/Application Support/.karamon-launcher` |
| Linux   | `~/.config/.karamon-launcher`                     |

## Développer

Le launcher est une application [Tauri](https://tauri.app) : le cœur en Rust, l'interface en TypeScript et [Svelte](https://svelte.dev). Il te faut :

- [Bun](https://bun.sh), à la version écrite dans `.bun-version` ;
- [Rust](https://rustup.rs), qui prend tout seul la version de `src-tauri/rust-toolchain.toml` ;
- les [bibliothèques système de Tauri](https://tauri.app/start/prerequisites/).

```bash
git clone https://github.com/vskstudio/Karamon-launcher.git
cd Karamon-launcher
bun install
bun run dev
```

| Commande                                       | Rôle                                                      |
| ---------------------------------------------- | --------------------------------------------------------- |
| `bun run dev`                                  | Construit et ouvre le launcher                            |
| `bun run fmt`                                  | Met le code en forme                                      |
| `bun run lint`                                 | Passe les règles de `.oxlintrc.json`, types compris       |
| `bun run typecheck`                            | Vérifie les types                                         |
| `bun run test`                                 | Lance les tests de l'interface et des scripts             |
| `cargo test --workspace`, depuis `src-tauri`   | Lance les tests Rust                                      |
| `cargo clippy --workspace`, depuis `src-tauri` | Passe les règles Rust                                     |
| `src-tauri/check.sh`                           | Lance toute la chaîne qualité Rust, après `bun run build` |

`src-tauri/check.sh` demande `cargo-deny` 0.20.2 et `cargo-machete` 0.10.1.

| Dossier                  | Contenu                                                                          |
| ------------------------ | -------------------------------------------------------------------------------- |
| `src-tauri/core`         | Le cœur, sans fenêtre : comptes, synchronisation du pack, Java, lancement du jeu |
| `src-tauri/src`          | L'application : fenêtres, routes de l'interface, mise à jour                     |
| `src/ipc`                | Table unique des routes entre l'interface et le cœur                             |
| `src/renderer`           | Interface                                                                        |
| `content`                | Réglages du pack embarqués par défaut                                            |
| `scripts`                | Construction et contrôles de la release                                          |
| `tooling/oxlint-karamon` | Règles de lint maison, dont les frontières entre dossiers                        |

Pour aller plus loin : [l'interface](docs/renderer.md), [la qualité graphique](docs/qualite-graphique.md), [la parité avec Electron et ce qui reste à vérifier](docs/parite-v2.md), [Horizon](docs/horizon.md).

### Contribuer

Ouvre une issue avant un gros changement. La CI lance la mise en forme, le lint, les types, les tests TypeScript et Rust, clippy, le contrôle des dépendances et la construction, et montre chaque échec. Le code ne porte pas de commentaire : un nom clair le remplace. Seule la rustdoc des éléments publics fait exception.

Côté Rust, `karamon-core` est la bibliothèque sans fenêtre et `karamon-launcher` l'application qui l'utilise. Les erreurs sont typées de bout en bout : `anyhow` et `eyre` sont refusés en dépendance directe.

### Publier

Un changement du code fusionné sur `main` est publié à tous les joueurs, sans autre étape. Pour essayer les installeurs signés avant, lance « Launcher Release » à la main sur ta branche et récupère ses artefacts. Les nouveautés affichées viennent de `docs/releases/<version>.md` s'il existe, sinon des titres de commits.

## Licence

Le code est sous licence [GPL-3.0](LICENSE) : tu peux le lire, le modifier et le redistribuer, à condition de publier tes modifications sous la même licence.

Cette licence ne couvre ni le nom Karamon, ni son logo, ni les visuels (`assets`, `src/renderer/assets` et `docs/readme`). Ils restent la propriété de leurs auteurs, tous droits réservés. Une version modifiée doit porter un autre nom et utiliser ses propres images.

---

<p align="center">
  <img src="docs/readme/icon.png" alt="" width="48" /><br/>
  <sub><a href="https://karamon.fr">karamon.fr</a>. Karamon n'est affilié ni à Mojang, ni à Microsoft, ni à The Pokémon Company.</sub>
</p>
