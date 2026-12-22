# Parité du launcher V2 (Rust et Tauri) avec le launcher Electron

Référence du portage. Chaque ligne décrit ce que fait aujourd'hui le processus principal Electron (`src/main`) et dit où en est son équivalent Rust (`src-tauri`).

États :

- **porté** : écrit en Rust et couvert par un test ou par l'essai d'installation ;
- **porté, non vérifié** : écrit, mais jamais exécuté pour de vrai (la raison est donnée) ;
- **lot suivant** : hors de ce lot, la route répond une erreur claire à l'interface.

## 1. Canaux entre l'interface et le processus principal

Contrat : `src/ipc/contract.ts`. L'interface ne voit que `window.launcher`, construit par `src/preload/LauncherBridge.ts`. Toute réponse est une enveloppe `{ ok: true, value }` ou `{ ok: false, message }`. Une entrée invalide donne « Demande invalide reçue par le launcher : X attendu. ». Une erreur sans message donne « Le launcher n’a pas pu traiter la demande. Redémarre-le si ça continue. ».

### Envois sans réponse

| Canal | Effet | État |
|---|---|---|
| `window:minimize`, `window:maximize`, `window:close` | fenêtre | porté |
| `update:install` | redémarre sur la mise à jour, ou ouvre la page des versions sur macOS | lot suivant |

### Demandes avec réponse

| Canal | Entrée | Effet | État |
|---|---|---|---|
| `config:get` | | réglages lus dans `config.json` | porté |
| `config:set` | objet partiel | fusionne, écrit, applique les choix aux mods | porté |
| `minecraft:setup` | | Fabric, serveur et profil dans le `.minecraft` officiel | porté |
| `launch:play` | | synchronise puis lance le jeu | porté jusqu’à la commande ; démarrage du jeu non vérifié |
| `launch:sync-mods` | | synchronise seulement | porté |
| `launch:repair` | | vérifie et répare tout le pack | porté |
| `server:ping` | | état du serveur (protocole de statut Minecraft, 5 s, nom public puis adresse de repli) | porté, testé contre un faux serveur local |
| `folder:instance`, `folder:data` | | ouvre le dossier, créé au besoin | porté, non vérifié (ouvre une fenêtre du système) |
| `logs:export` | texte, 16 Mo au plus | dialogue d'enregistrement, `karamon-logs-<ms>.txt` | porté, non vérifié (dialogue du système) |
| `update:check` | | cherche une mise à jour | lot suivant |
| `mods:list` | | jars de `mods/` | porté |
| `system:info` | | mémoire, processeur, système, raisons « petite machine » | porté |
| `java:list` | | Java trouvés sur la machine | porté |
| `stats:get`, `stats:reset` | | temps de jeu | lot suivant |
| `screenshots:list`, `screenshots:delete` | nom de fichier | captures, servies par `karamon-shot:` | lot suivant |
| `shell:open-external` | adresse http(s), 2048 caractères au plus | navigateur du système | porté, non vérifié (ouvre le navigateur) |
| `crashes:list`, `read`, `delete`, `copy`, `reveal` | nom de fichier | rapports de plantage du jeu | porté |
| `reports:send-manual`, `reports:consent` | identifiant, envoi, toujours | rapports d'erreur envoyés à l'équipe | lot suivant |
| `backup:create`, `backup:list`, `backup:delete` | nom de fichier | zip de `saves/` et `config/`, 10 gardés | lot suivant |
| `shop:offers`, `shop:checkout`, `shop:portal` | offre | boutique | lot suivant |
| `wiki:index`, `wiki:page` | nom de page | wiki du site, avec cache | lot suivant |
| `pack:info` | | version installée, à jour ou non | porté |
| `skin:url` | profil | skin Mojang ou ely.by | porté |
| `skin:offline-set`, `skin:offline-reset` | nom, PNG, modèle | skin d'un joueur sans compte Microsoft | porté |
| `auth:login` | | connexion Microsoft | porté, non vérifié (aucun vrai compte utilisé) |
| `auth:login-offline`, `auth:check-name` | pseudo | jeu sans compte Microsoft | porté |
| `auth:switch`, `auth:logout`, `auth:get-session` | identifiant | comptes enregistrés | porté (rafraîchissement Microsoft non vérifié) |

### Événements envoyés à l'interface

| Canal | Contenu | État |
|---|---|---|
| `status:update` | ligne de texte, aussi écrite au journal | porté |
| `progress:update` | nombre de 0 à 1 | porté |
| `game:state` | le jeu démarre ou s'arrête | porté, non vérifié (le jeu n’a pas été démarré) |
| `repair:offer` | réparation proposée après un plantage | porté, non vérifié (demande un vrai plantage du jeu) |
| `update:ready` | mise à jour prête | lot suivant |
| `reports:consent-request` | accord demandé avant un envoi | lot suivant |

## 2. Réglages (`config.json`)

| Champ | Défaut | Règle de lecture |
|---|---|---|
| `mcGameDir` | dossier de l'instance | texte, 4096 caractères au plus |
| `memoryMb` | 12288, ramené à la machine au premier démarrage | 512 à 1048576 |
| `secondInstanceMemoryMb` | 6144 | 512 à 1048576 |
| `javaPath`, `jvmArgs` | vide | texte, 4096 caractères au plus |
| `closeLauncherOnGameStart` | faux | vrai ou faux |
| `devMode` | faux | vrai ou faux |
| `graphicsPreset` | `full` | `light`, `balanced`, `full` ; l'ancien `potatoMode: true` devient `light` |
| `potatoHintDismissed`, `memorySizedToMachine`, `disableSodium`, `autoSendReports` | faux | vrai ou faux |
| `server.host`, `server.port` | serveur Karamon | port 1 à 65535 |

Règles communes : une valeur invalide reprend son défaut, une clé inconnue disparaît au prochain enregistrement, un fichier illisible est gardé à côté sous un autre nom avant d'être remplacé, et tout enregistrement est refusé tant que le fichier est verrouillé. État : **porté**.

## 3. Fichiers du dossier de données

Dossier : `.karamon-launcher` dans `%APPDATA%` (Windows), `~/Library/Application Support` (macOS), `$XDG_CONFIG_HOME` ou `~/.config` (Linux). Même dossier et mêmes noms en V2.

| Fichier ou dossier | Contenu | État |
|---|---|---|
| `config.json` | réglages | porté |
| `auth.json` | jeton Microsoft chiffré, profil, date | porté, voir section 6 |
| `accounts.json` | compte actif, joueurs sans compte Microsoft | porté |
| `pack-versions.json` | versions du pack vues et installées | porté |
| `instances/<nom>/` | dossier du jeu | porté |
| `versions`, `libraries`, `assets` | Minecraft et Fabric | porté |
| `runtime/jre-21` | Java installé par le launcher | porté |
| `logs/launcher.log` | journal | porté |
| `cache` | manifestes Minecraft (ce lot), wiki (lot suivant) | porté pour Minecraft, lot suivant pour le wiki |
| `stats.json`, `backups`, `reports` | temps de jeu, sauvegardes, rapports en attente | lot suivant, jamais touchés |

Dans le dossier du jeu :

| Fichier | Rôle | État |
|---|---|---|
| état de synchronisation | clés du pack, jars, CRC des dossiers extraits | porté, relu tel qu'Electron l'écrit |
| cache d'intégrité | taille, date et CRC des fichiers vérifiés | porté |
| état des mods écartés, ancien état Sodium | mods retirés par un réglage | porté |
| état du préréglage graphique | valeurs d'origine à rendre au joueur | porté |
| `.karamon-shader-state.json` | révision et CRC des réglages de shader | porté |
| `options.txt`, `config/iris.properties` | options du client | porté |
| `servers.dat` | serveur Karamon ajouté, autres serveurs gardés | porté |
| `karamon/skins/` | skins sans compte Microsoft | porté |

Dans le `.minecraft` officiel (bouton « installer pour le launcher Minecraft ») : version Fabric, `servers.dat`, `launcher_profiles.json` (jamais écrasé s'il est illisible). État : **porté**.

## 4. Comportement par domaine

| Domaine | Ce qui est fait | État |
|---|---|---|
| Téléchargement | https seulement, reprises réseau, délais, SHA-1 ou SHA-256, écriture par fichier temporaire puis renommage | porté |
| Certificats | Electron ajoute les certificats du système à Node ; en Rust, le vérificateur de la plateforme les lit directement | porté |
| Pack par différence | compare le zip distant aux fichiers installés, ne lit que les plages utiles, repli sur le zip complet, puis fichier par fichier | porté |
| Mise à jour du pack pendant la synchronisation | une seule reprise, puis erreur | porté |
| Fichiers du joueur | configs modifiées, réglages de shader, packs et mods ajoutés hors pack : règles inchangées | porté |
| Réparation | vérification complète, configs cassées remises d'aplomb avec copie de secours | porté |
| Diagnostic après plantage | plantage précoce, zip ou classe corrompus | porté |
| Mods écartés | Sodium désactivé, préréglage graphique, mods de l'interface | porté |
| Préréglage graphique | léger, équilibré, complet, retour aux valeurs du joueur | porté |
| Petite machine | mémoire, cœurs, carte graphique ; plafond de mémoire | porté ; carte graphique lue par le système (sysfs, `reg query`, `system_profiler`), Linux seul vérifié |
| Première installation | mémoire et préréglage selon la machine, une seule fois | porté |
| Java 21 | réglage, puis Java du launcher, puis Java trouvé, puis Adoptium (SHA-256 exigé) | porté |
| Minecraft | manifeste, version, bibliothèques, natives, assets, règles par système | porté |
| Fabric | profil de `meta.fabricmc.net` | porté |
| Lancement | mémoire, arguments, un compte par partie, processus détaché, sorties au journal | porté jusqu’à la commande ; démarrage du jeu non vérifié |
| Deuxième instance | mémoire réduite si une partie tourne déjà | porté, non vérifié (demande deux parties) |
| Fenêtre pendant le jeu | masquée 2 s après le démarrage si réglé, rendue en cas de plantage | porté, non vérifié (le jeu n’a pas été démarré) |
| Instance unique | un second lancement ramène la fenêtre | porté |
| Mode développeur | `--dev`, `KARAMON_DEV=1`, `-Dkaramon.dev=true` | porté |
| Discord | présence, nombre de joueurs toutes les minutes | lot suivant |
| Mise à jour automatique | toutes les 30 min, en pause pendant le jeu | lot suivant |
| Rapports d'erreur | anonymisés, 3 en attente, 10 min entre deux envois automatiques, 5 essais | lot suivant |

## 5. Différences entre systèmes

| Sujet | Windows | macOS | Linux |
|---|---|---|---|
| Dossier de données | `%APPDATA%` | `~/Library/Application Support` | `$XDG_CONFIG_HOME` ou `~/.config` |
| `.minecraft` officiel | `%APPDATA%\.minecraft` | `~/Library/Application Support/minecraft` | `~/.minecraft` |
| Java géré | zip, `bin\java.exe` | tar.gz, `Contents/Home/bin/java` | tar.gz, `bin/java` |
| Arguments propres | | `-XstartOnFirstThread` par les règles Mojang | |
| Mise à jour | installée au redémarrage | page de téléchargement | installée au redémarrage |
| Fermeture de la fenêtre | quitte | l'application reste | quitte |

## 6. Comptes déjà enregistrés

`accounts.json` (joueurs sans compte Microsoft) n'est pas chiffré : il est repris tel quel.

`auth.json` contient le jeton de rafraîchissement Microsoft chiffré par `safeStorage` d'Electron. Ce que chaque système permet :

| Système | Chiffrement d'Electron | V2 |
|---|---|---|
| Linux avec trousseau | préfixe `v11`, AES-128-CBC, clé dérivée (PBKDF2, 1 tour) d'un mot de passe rangé dans le trousseau (libsecret) | possible : lire ce mot de passe dans le trousseau |
| Linux sans trousseau | préfixe `v10`, même calcul avec le mot de passe fixe `peanuts` | possible, sans rien demander |
| macOS | préfixe `v10`, AES-128-CBC, PBKDF2 1003 tours, mot de passe du trousseau « … Safe Storage » | possible, mais macOS demande au joueur d'autoriser la nouvelle application |
| Windows | préfixe `v10`, AES-256-GCM, clé dans `Local State`, elle-même protégée par DPAPI | possible pour le même utilisateur Windows |

La V2 lit et écrit ce même format : un joueur peut revenir au launcher Electron sans perdre son compte. Vérifié sous Linux avec Electron 45.6.1 dans un trousseau d'essai, pour `v10` et `v11`. **Non vérifié** sous Windows et macOS, faute de machine : le code est écrit d'après celui de Chromium.

Si la relecture échoue, le joueur se reconnecte une fois. Son pseudo affiché, ses réglages et son instance ne dépendent pas de ce jeton.

## 7. Démarrage

Ordre à garder : journal « Karamon Launcher X démarré », instance unique, valeurs de première installation, routes, fenêtre, puis (lot suivant) rapports en attente, mise à jour et Discord.

Fenêtre : sans cadre, fond `#0a0a0a`, rapport 16/9, contenu mis à l'échelle, montrée une fois prête, navigation bloquée hors de l'interface, liens http(s) ouverts dans le navigateur.

## 8. Écarts assumés avec Electron

| Sujet | Electron | V2 |
|---|---|---|
| Rapport 16/9 de la fenêtre | imposé pendant le redimensionnement | taille de départ en 16/9, redimensionnement libre : Tauri ne sait pas l'imposer |
| Interface plantée | écrit au journal | pas d'événement équivalent dans Tauri |
| Jeu arrêté sans code de sortie | « null » | « inconnu » |
| Déplacement de la fenêtre | zone CSS `-webkit-app-region` | géré par le pont sur la barre de titre |
| Sous-routes du lot suivant | | « pas encore disponible dans cette version d’essai du launcher » |
