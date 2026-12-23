# Parité du launcher V2 (Rust et Tauri) avec le launcher Electron

« V2 » désigne ici le launcher Rust. Il est publié sous le numéro 3.0.0, à l'ouverture de la saison du 1er février 2027.

Référence du portage. Chaque ligne décrit ce que fait aujourd'hui le processus principal Electron (`src/main`) et dit où en est son équivalent Rust (`src-tauri`).

États :

- **porté** : écrit en Rust et couvert par un test ou par l'essai d'installation ;
- **porté, non vérifié** : écrit, mais jamais exécuté pour de vrai (la raison est donnée).

Toutes les routes du contrat répondent.

## 1. Canaux entre l'interface et le processus principal

Contrat : `src/ipc/contract.ts`. L'interface ne voit que `window.launcher`, construit par `src/preload/LauncherBridge.ts`. Toute réponse est une enveloppe `{ ok: true, value }` ou `{ ok: false, message }`. Une entrée invalide donne « Demande invalide reçue par le launcher : X attendu. ». Une erreur sans message donne « Le launcher n’a pas pu traiter la demande. Redémarre-le si ça continue. ».

### Envois sans réponse

| Canal                                                | Effet                                                                 | État                                                          |
| ---------------------------------------------------- | --------------------------------------------------------------------- | ------------------------------------------------------------- |
| `window:minimize`, `window:maximize`, `window:close` | fenêtre                                                               | porté                                                         |
| `update:install`                                     | redémarre sur la mise à jour, ou ouvre la page des versions sur macOS | porté, vérifié sous Linux ; non vérifié sous Windows et macOS |

### Demandes avec réponse

| Canal                                              | Entrée                                   | Effet                                                                                  | État                                                          |
| -------------------------------------------------- | ---------------------------------------- | -------------------------------------------------------------------------------------- | ------------------------------------------------------------- |
| `config:get`                                       |                                          | réglages lus dans `config.json`                                                        | porté                                                         |
| `config:set`                                       | objet partiel                            | fusionne, écrit, applique les choix aux mods                                           | porté                                                         |
| `minecraft:setup`                                  |                                          | Fabric, serveur et profil dans le `.minecraft` officiel                                | porté                                                         |
| `launch:play`                                      |                                          | synchronise puis lance le jeu                                                          | porté jusqu’à la commande ; démarrage du jeu non vérifié      |
| `launch:sync-mods`                                 |                                          | synchronise seulement                                                                  | porté                                                         |
| `launch:repair`                                    |                                          | vérifie et répare tout le pack                                                         | porté                                                         |
| `server:ping`                                      |                                          | état du serveur (protocole de statut Minecraft, 5 s, nom public puis adresse de repli) | porté, testé contre un faux serveur local                     |
| `folder:instance`                                  |                                          | ouvre le dossier, créé au besoin                                                       | porté, non vérifié (ouvre une fenêtre du système)             |
| `logs:export`                                      | texte, 16 Mo au plus                     | dialogue d'enregistrement, `karamon-logs-<ms>.txt`                                     | porté, non vérifié (dialogue du système)                      |
| `update:check`                                     |                                          | cherche une mise à jour                                                                | porté, vérifié sous Linux ; non vérifié sous Windows et macOS |
| `mods:list`                                        |                                          | jars de `mods/`                                                                        | porté                                                         |
| `system:info`                                      |                                          | mémoire, processeur, système, raisons « petite machine »                               | porté                                                         |
| `java:list`                                        |                                          | Java trouvés sur la machine                                                            | porté                                                         |
| `stats:get`, `stats:reset`                         |                                          | temps de jeu                                                                           | porté                                                         |
| `screenshots:list`, `screenshots:delete`           | nom de fichier                           | captures, servies par `karamon-shot:` en taille réelle ou en vignette                  | porté ; affichage non vérifié sous Windows                    |
| `screenshots:copy`                                 | nom de fichier                           | capture copiée dans le presse-papiers                                                  | porté, non vérifié (le presse-papiers n'a pas été essayé)     |
| `shell:open-external`                              | adresse http(s), 2048 caractères au plus | navigateur du système                                                                  | porté, non vérifié (ouvre le navigateur)                      |
| `crashes:list`, `read`, `delete`, `copy`, `reveal` | nom de fichier                           | rapports de plantage du jeu                                                            | porté                                                         |
| `reports:send-manual`, `reports:consent`           | identifiant, envoi, toujours             | rapports d'erreur envoyés à l'équipe                                                   | porté, testé contre un faux serveur local                     |
| `backup:create`, `backup:list`, `backup:delete`    | nom de fichier                           | zip de `saves/` et `config/`, 10 gardés                                                | porté                                                         |
| `shop:offers`, `shop:checkout`, `shop:portal`      | offre                                    | boutique                                                                               | porté ; aucun vrai paiement essayé                            |
| `wiki:index`, `wiki:page`                          | nom de page                              | wiki du site, avec cache                                                               | porté, voir section 11                                        |
| `pack:info`                                        |                                          | version installée, à jour ou non                                                       | porté                                                         |
| `skin:url`                                         | profil                                   | skin Mojang ou ely.by                                                                  | porté                                                         |
| `skin:offline-set`, `skin:offline-reset`           | nom, PNG, modèle                         | skin d'un joueur sans compte Microsoft                                                 | porté                                                         |
| `auth:login`                                       |                                          | connexion Microsoft                                                                    | porté, non vérifié (aucun vrai compte utilisé)                |
| `auth:login-offline`, `auth:check-name`            | pseudo                                   | jeu sans compte Microsoft                                                              | porté                                                         |
| `auth:switch`, `auth:logout`, `auth:get-session`   | identifiant                              | comptes enregistrés                                                                    | porté (rafraîchissement Microsoft non vérifié)                |

### Événements envoyés à l'interface

| Canal                     | Contenu                                                                            | État                                                          |
| ------------------------- | ---------------------------------------------------------------------------------- | ------------------------------------------------------------- |
| `status:update`           | ligne de texte, aussi écrite au journal                                            | porté                                                         |
| `progress:update`         | nombre de 0 à 1                                                                    | porté                                                         |
| `game:state`              | jeu lancé ou non, fenêtre en cours d'ouverture, raison d'une fermeture par Windows | porté, non vérifié (le jeu n’a pas été démarré)               |
| `repair:offer`            | réparation proposée après un plantage                                              | porté, non vérifié (demande un vrai plantage du jeu)          |
| `update:ready`            | mise à jour prête                                                                  | porté, vérifié sous Linux ; non vérifié sous Windows et macOS |
| `reports:consent-request` | accord demandé avant un envoi                                                      | porté, non vérifié (demande un vrai plantage du jeu)          |

## 2. Réglages (`config.json`)

| Champ                                                                             | Défaut                                          | Règle de lecture                                                          |
| --------------------------------------------------------------------------------- | ----------------------------------------------- | ------------------------------------------------------------------------- |
| `mcGameDir`                                                                       | dossier de l'instance                           | texte, 4096 caractères au plus                                            |
| `memoryMb`                                                                        | 12288, ramené à la machine au premier démarrage | 512 à 1048576                                                             |
| `secondInstanceMemoryMb`                                                          | 6144                                            | 512 à 1048576                                                             |
| `javaPath`, `jvmArgs`                                                             | vide                                            | texte, 4096 caractères au plus                                            |
| `closeLauncherOnGameStart`                                                        | faux                                            | vrai ou faux                                                              |
| `devMode`                                                                         | faux                                            | vrai ou faux                                                              |
| `graphicsPreset`                                                                  | `full`                                          | `light`, `balanced`, `full` ; l'ancien `potatoMode: true` devient `light` |
| `potatoHintDismissed`, `memorySizedToMachine`, `disableSodium`, `autoSendReports` | faux                                            | vrai ou faux                                                              |
| `server.host`, `server.port`                                                      | serveur Karamon                                 | port 1 à 65535                                                            |

Règles communes : une valeur invalide reprend son défaut, une clé inconnue disparaît au prochain enregistrement, un fichier illisible est gardé à côté sous un autre nom avant d'être remplacé, et tout enregistrement est refusé tant que le fichier est verrouillé. État : **porté**.

## 3. Fichiers du dossier de données

Dossier : `.karamon-launcher` dans `%APPDATA%` (Windows), `~/Library/Application Support` (macOS), `$XDG_CONFIG_HOME` ou `~/.config` (Linux). Même dossier et mêmes noms en V2.

| Fichier ou dossier                 | Contenu                                        | État                                    |
| ---------------------------------- | ---------------------------------------------- | --------------------------------------- |
| `config.json`                      | réglages                                       | porté                                   |
| `auth.json`                        | jeton Microsoft chiffré, profil, date          | porté, voir section 6                   |
| `accounts.json`                    | compte actif, joueurs sans compte Microsoft    | porté                                   |
| `pack-versions.json`               | versions du pack vues et installées            | porté                                   |
| `instances/<nom>/`                 | dossier du jeu                                 | porté                                   |
| `versions`, `libraries`, `assets`  | Minecraft et Fabric                            | porté                                   |
| `runtime/jre-21`                   | Java installé par le launcher                  | porté                                   |
| `logs/launcher.log`                | journal                                        | porté                                   |
| `cache`                            | manifestes Minecraft, pages du wiki            | porté                                   |
| `stats.json`, `backups`, `reports` | temps de jeu, sauvegardes, rapports en attente | porté, relus tels qu'Electron les écrit |

Dans le dossier du jeu :

| Fichier                                   | Rôle                                           | État                                |
| ----------------------------------------- | ---------------------------------------------- | ----------------------------------- |
| état de synchronisation                   | clés du pack, jars, CRC des dossiers extraits  | porté, relu tel qu'Electron l'écrit |
| cache d'intégrité                         | taille, date et CRC des fichiers vérifiés      | porté                               |
| état des mods écartés, ancien état Sodium | mods retirés par un réglage                    | porté                               |
| état du préréglage graphique              | valeurs d'origine à rendre au joueur           | porté                               |
| `.karamon-shader-state.json`              | révision et CRC des réglages de shader         | porté                               |
| `options.txt`, `config/iris.properties`   | options du client                              | porté                               |
| `servers.dat`                             | serveur Karamon ajouté, autres serveurs gardés | porté                               |
| `karamon/skins/`                          | skins sans compte Microsoft                    | porté                               |

Dans le `.minecraft` officiel (bouton « installer pour le launcher Minecraft ») : version Fabric, `servers.dat`, `launcher_profiles.json` (jamais écrasé s'il est illisible). État : **porté**.

## 4. Comportement par domaine

| Domaine                                        | Ce qui est fait                                                                                                                 | État                                                                                                   |
| ---------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------ |
| Téléchargement                                 | https seulement, reprises réseau, délais, SHA-1 ou SHA-256, écriture par fichier temporaire puis renommage                      | porté                                                                                                  |
| Certificats                                    | Electron ajoute les certificats du système à Node ; en Rust, le vérificateur de la plateforme les lit directement               | porté                                                                                                  |
| Pack par différence                            | compare le zip distant aux fichiers installés, ne lit que les plages utiles, repli sur le zip complet, puis fichier par fichier | porté                                                                                                  |
| Mise à jour du pack pendant la synchronisation | une seule reprise, puis erreur                                                                                                  | porté                                                                                                  |
| Fichiers du joueur                             | configs modifiées, réglages de shader, packs et mods ajoutés hors pack : règles inchangées                                      | porté                                                                                                  |
| Réparation                                     | vérification complète, configs cassées remises d'aplomb avec copie de secours                                                   | porté                                                                                                  |
| Diagnostic après plantage                      | plantage précoce, zip ou classe corrompus                                                                                       | porté                                                                                                  |
| Mods écartés                                   | Sodium désactivé, préréglage graphique, mods de l'interface                                                                     | porté                                                                                                  |
| Préréglage graphique                           | léger, équilibré, complet, retour aux valeurs du joueur                                                                         | porté                                                                                                  |
| Petite machine                                 | mémoire, cœurs, carte graphique ; plafond de mémoire                                                                            | porté ; carte graphique lue par le système (sysfs, `reg query`, `system_profiler`), Linux seul vérifié |
| Première installation                          | mémoire et préréglage selon la machine, une seule fois                                                                          | porté                                                                                                  |
| Java 21                                        | réglage, puis Java du launcher, puis Java trouvé, puis Adoptium (SHA-256 exigé)                                                 | porté                                                                                                  |
| Minecraft                                      | manifeste, version, bibliothèques, natives, assets, règles par système                                                          | porté                                                                                                  |
| Fabric                                         | profil de `meta.fabricmc.net`                                                                                                   | porté                                                                                                  |
| Lancement                                      | mémoire, arguments, un compte par partie, processus détaché, sorties au journal                                                 | porté jusqu’à la commande ; démarrage du jeu non vérifié                                               |
| Deuxième instance                              | mémoire réduite si une partie tourne déjà                                                                                       | porté, non vérifié (demande deux parties)                                                              |
| Fenêtre pendant le jeu                         | masquée 2 s après le démarrage si réglé, rendue en cas de plantage                                                              | porté, non vérifié (le jeu n’a pas été démarré)                                                        |
| Instance unique                                | un second lancement ramène la fenêtre                                                                                           | porté                                                                                                  |
| Mode développeur                               | `--dev`, `KARAMON_DEV=1`, `-Dkaramon.dev=true`                                                                                  | porté                                                                                                  |
| Discord                                        | présence, nombre de joueurs toutes les minutes                                                                                  | porté, non vérifié (aucun client Discord utilisé)                                                      |
| Mise à jour automatique                        | toutes les 30 min, en pause pendant le jeu                                                                                      | porté, vérifié sous Linux ; non vérifié sous Windows et macOS, voir section 9                          |
| Rapports d'erreur                              | anonymisés, 3 en attente, 10 min entre deux envois automatiques, 5 essais                                                       | porté                                                                                                  |

## 5. Différences entre systèmes

| Sujet                   | Windows                  | macOS                                        | Linux                             |
| ----------------------- | ------------------------ | -------------------------------------------- | --------------------------------- |
| Dossier de données      | `%APPDATA%`              | `~/Library/Application Support`              | `$XDG_CONFIG_HOME` ou `~/.config` |
| `.minecraft` officiel   | `%APPDATA%\.minecraft`   | `~/Library/Application Support/minecraft`    | `~/.minecraft`                    |
| Java géré               | zip, `bin\java.exe`      | tar.gz, `Contents/Home/bin/java`             | tar.gz, `bin/java`                |
| Arguments propres       |                          | `-XstartOnFirstThread` par les règles Mojang |                                   |
| Mise à jour             | installée au redémarrage | page de téléchargement                       | installée au redémarrage          |
| Fermeture de la fenêtre | quitte                   | l'application reste                          | quitte                            |

## 6. Comptes déjà enregistrés

`accounts.json` (joueurs sans compte Microsoft) n'est pas chiffré : il est repris tel quel.

`auth.json` contient le jeton de rafraîchissement Microsoft chiffré par `safeStorage` d'Electron. Ce que chaque système permet :

| Système              | Chiffrement d'Electron                                                                                         | V2                                                                         |
| -------------------- | -------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------- |
| Linux avec trousseau | préfixe `v11`, AES-128-CBC, clé dérivée (PBKDF2, 1 tour) d'un mot de passe rangé dans le trousseau (libsecret) | possible : lire ce mot de passe dans le trousseau                          |
| Linux sans trousseau | préfixe `v10`, même calcul avec le mot de passe fixe `peanuts`                                                 | possible, sans rien demander                                               |
| macOS                | préfixe `v10`, AES-128-CBC, PBKDF2 1003 tours, mot de passe du trousseau « … Safe Storage »                    | possible, mais macOS demande au joueur d'autoriser la nouvelle application |
| Windows              | préfixe `v10`, AES-256-GCM, clé dans `Local State`, elle-même protégée par DPAPI                               | possible pour le même utilisateur Windows                                  |

La V2 lit et écrit ce même format : un joueur peut revenir au launcher Electron sans perdre son compte. Vérifié sous Linux avec Electron 45.6.1 dans un trousseau d'essai, pour `v10` et `v11`. Sous Windows, `tauri.yml` fait chiffrer un jeton par le `TokenStore` d'Electron, le fait relire et réécrire par le code Rust, puis le fait relire par Electron. **Non vérifié** sous macOS : le code est écrit d'après celui de Chromium.

Si la relecture échoue, le joueur se reconnecte une fois. Son pseudo affiché, ses réglages et son instance ne dépendent pas de ce jeton.

## 7. Démarrage

Ordre à garder : journal « Karamon Launcher X démarré », instance unique, valeurs de première installation, routes, fenêtre, puis rapports en attente, départ de l'ancien launcher Electron, mise à jour et Discord.

Fenêtre : sans cadre, fond `#0a0a0a`, rapport 16/9, contenu mis à l'échelle, montrée une fois prête, navigation bloquée hors de l'interface, liens http(s) ouverts dans le navigateur.

## 8. Écarts assumés avec Electron

| Sujet                                    | Electron                            | V2                                                                                                                    |
| ---------------------------------------- | ----------------------------------- | --------------------------------------------------------------------------------------------------------------------- |
| Rapport 16/9 de la fenêtre               | imposé pendant le redimensionnement | taille de départ en 16/9, redimensionnement libre : Tauri ne sait pas l'imposer                                       |
| Interface plantée                        | écrit au journal                    | pas d'événement équivalent dans Tauri                                                                                 |
| Jeu arrêté sans code de sortie           | « null »                            | « inconnu »                                                                                                           |
| Déplacement de la fenêtre                | zone CSS `-webkit-app-region`       | géré par le pont sur la barre de titre                                                                                |
| Page de paiement impossible à charger    | la fenêtre se ferme avec une erreur | la page d'erreur du navigateur reste affichée, le joueur ferme la fenêtre                                             |
| Navigation étrangère pendant le paiement | bloquée                             | bloquée sous Windows ; ailleurs la fenêtre se ferme avec une erreur, car Tauri ne distingue pas la page de ses cadres |
| Mise à jour à la fermeture               | installée en silence                | installée en silence, sans relancer le launcher                                                                       |

## 9. Mise à jour automatique

Source : `latest.json` de la dernière version publiée sur GitHub. Le launcher cherche au démarrage puis toutes les 30 minutes, sauf pendant le jeu.

1. L'installeur est téléchargé dans le dossier de données, sous un nom temporaire, puis renommé une fois complet.
2. Sa signature est vérifiée avec la clé publique du launcher, version comprise. Un fichier refusé est supprimé.
3. Un échec laisse le launcher en place et l'essai suivant recommence. Un installeur déjà complet n'est pas retéléchargé.
4. À l'installation, la signature est vérifiée une deuxième fois. Sous Linux, l'AppImage est écrite à côté puis renommée : une coupure laisse l'ancienne ou la nouvelle, jamais un mélange. Sous Windows, l'installeur NSIS écrit sur place : une coupure de courant à cet instant peut demander de relancer l'installeur.

Sans clé publique, la mise à jour répond « non prise en charge » et ne télécharge rien. C'est le cas d'une construction de développement : la clé n'est que dans `src-tauri/tauri.release.conf.json`.

Vérifié sous Linux avec deux AppImage signées par une clé jetable et un faux GitHub local : téléchargement coupé, puis fichier altéré refusé, puis bon fichier installé et launcher relancé dans la nouvelle version.

La paire de clés existe, protégée par un mot de passe :

- la clé publique est dans `plugins.updater.pubkey` de `src-tauri/tauri.release.conf.json` ;
- la clé privée et son mot de passe sont dans les secrets GitHub `TAURI_SIGNING_PRIVATE_KEY` et `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, avec une copie gardée hors du dépôt. Sans elle, plus aucune mise à jour possible pour les launchers installés.

Publication : `launcher-release.yml` construit et signe chaque système avec `tauri.release.conf.json`, puis lance trois scripts sur les fichiers obtenus.

1. `update-manifests.ts` renomme les fichiers et écrit les manifestes des deux launchers. Il refuse un installeur absent, non signé ou signé pour une autre version.
2. `verify-manifests.ts` vérifie que chaque manifeste pointe vers un fichier présent, et que les fichiers de `latest.json` sont signés par la clé publique embarquée.
3. `checksums.ts` écrit les sommes de contrôle.

Un push sur `main` publie. Une pull request fait tout sauf publier, avec une clé jetable : elle ne voit jamais la vraie. Lancé à la main, le workflow fait la même chose avec la vraie clé, et ses artefacts servent à la bêta fermée.

## 10. Passage d'Electron à la V2

Les deux launchers utilisent le même dossier `.karamon-launcher` : comptes, réglages, jeu, captures, sauvegardes et temps de jeu restent en place, rien n'est retéléchargé.

| Système | Ce qui se passe                                                                                                                                                                                                                                                                                                                                                   |
| ------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Windows | le launcher Electron télécharge l'installeur V2 grâce à `latest.yml`. « Redémarrer » montre une fois l'assistant d'installation, en français. Quand l'interface V2 s'est affichée une première fois, elle désinstalle l'ancien programme en silence. Les données d'Electron (`%APPDATA%\karamon-launcher`) restent : elles contiennent la clé du compte Microsoft |
| Linux   | le launcher Electron remplace lui-même son AppImage par celle de la V2, avant son premier démarrage. Ce comportement vient de l'ancien launcher                                                                                                                                                                                                                   |
| macOS   | le joueur télécharge le `.dmg` et remplace l'application, comme aujourd'hui                                                                                                                                                                                                                                                                                       |

À chaque construction, `scripts/windows-handover.ts` rejoue ce passage sur un Windows neuf avec le launcher Electron publié : installation, démarrage, départ de l'ancien programme, données et raccourcis gardés, désinstallation.

Une épingle de la barre des tâches qui vise l'ancien programme peut cesser de fonctionner. **Non vérifié** : l'assistant d'installation vu par un joueur, et une installation qui a déjà servi.

## 11. Wiki

Le site est passé à Svelte et la liste des pages n'était plus trouvée. La lecture suit maintenant les nouvelles pages, dans le launcher Electron comme en V2.

## 12. Sécurité de l'interface

- Une seule source pour la CSP : la balise de `src/index.html`. `scripts/tauri-page.ts` y ajoute le canal de Tauri et l'adresse des captures sous Windows, rien d'autre. `csp` reste `null` dans `tauri.conf.json`, et un test le vérifie.
- La commande `request` refuse toute fenêtre autre que `main`. Les droits de Tauri ne visent que `main`, et les événements ne sont envoyés qu'à elle.
- Vérifié dans l'AppImage, avec de faux sites locaux : script en ligne, `eval`, requête, cadre et image externes sont bloqués dans la fenêtre principale. Une page ouverte dans la fenêtre de connexion Microsoft se voit refuser `request`, les événements, la mise à jour, l'ouverture de liens et la fermeture de fenêtre.

## 13. Essais

`tauri.yml` lance clippy et les tests sous Windows, macOS et Linux. `launcher-release.yml` ouvre le launcher construit sur chaque système et attend que son interface s'affiche ; sous Windows, il rejoue aussi le passage depuis Electron. Le `.dmg` Intel est construit sans être ouvert.

Les installeurs signés se récupèrent dans les artefacts d'un lancement manuel de `launcher-release.yml`. Reste à essayer par une personne :

1. **Migration** : partir du launcher Electron avec un compte, des réglages et des captures. Installer la V2 et l'ouvrir : tout est là, le compte Microsoft est encore connecté, l'ancien programme a disparu des applications installées, les raccourcis ouvrent la V2.
2. **Connexion Microsoft** : se déconnecter, se reconnecter, fermer la fenêtre avant la fin, puis redémarrer le launcher : le compte reste connecté.
3. **Jeu** : cliquer sur Jouer, rejoindre le serveur, quitter. Vérifier le temps de jeu, l'affichage d'une capture et la présence Discord.
4. **Mise à jour** : avec deux versions signées sur un dépôt d'essai, couper le réseau pendant le téléchargement puis le rétablir, installer par « Redémarrer », puis une autre fois en fermant le launcher.
5. **Boutique** : ouvrir un paiement et l'annuler.
