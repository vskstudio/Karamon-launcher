# Renderer du launcher

Svelte 5 en runes, compilé par `Bun.build` avec `bun-plugin-svelte` (`build.ts`). Pas de framework CSS : des tokens, quelques surfaces communes et un CSS colocalisé par composant.

## Où vit quoi

| Dossier                        | Rôle                                                                                                  |
| ------------------------------ | ----------------------------------------------------------------------------------------------------- |
| `src/renderer/ui/`             | Bibliothèque de composants. Aucune dépendance vers l'état de l'app.                                   |
| `src/renderer/ui/tokens.css`   | Couleurs, espacements, polices, tailles de contrôle. Toute valeur visuelle passe par là.              |
| `src/renderer/ui/surfaces.css` | Les surfaces communes aux composants, dessinées en CSS.                                               |
| `src/renderer/state/`          | Un store par domaine. Les composants lisent `store.value` et appellent ses fonctions.                 |
| `src/renderer/app/`            | Coquille : barre de titre, sidebar, console, bandeaux, liste des pages, démarrage.                    |
| `src/renderer/pages/<id>/`     | Une page par dossier : `<Id>Page.svelte`, ses sous-composants, son CSS.                               |
| `src/renderer/features/`       | Ce qui n'est pas une page mais vit au-dessus d'elles (dialog des comptes, consentement des rapports). |
| `src/renderer/assets/`         | Icônes pixel, illustrations, marque. Importés en ES, `Bun.build` les embarque.                        |

## Direction artistique

- Le fond animé n'existe que sur l'accueil. Les autres pages ont un fond uni, sans dessin.
- L'accueil n'a ni barre de titre ni sidebar : `HomeHeader` porte les liens et les boutons de fenêtre, le bouton à trois traits à côté de Jouer ouvre la navigation. Les autres pages gardent la barre de titre et la sidebar.
- `HomeArt` joue `accueil.mp4` en boucle et sans son au-dessus de sa première image, `accueil.webp`. `artMode` la met en pause fenêtre cachée ou réduite (signalée par `windowVisible`, car `document.hidden` reste faux sous Windows) ou jeu lancé, et ne garde que l'image si la vidéo est illisible ou en mouvement réduit.
- Sous Linux, WebKitGTK lit la vidéo avec GStreamer. Sans décodeur H.264, `canPlayLoop` évite de créer la vidéo : la créer sans les greffons fait planter le processus web, et la fenêtre ne s'affiche jamais. Le protocole `tauri:` ne sait pas envoyer un morceau de fichier, donc `loopSource` passe par une adresse `blob:`.
- La scène de Noël (`accueil-noel.webp`) existe mais reste éteinte : `CHRISTMAS_SCENE` dans `HomeArt` vaut `false`. Allumée, elle remplace la boucle en décembre, selon la date du PC (`isChristmas`).
- Le libellé du bouton de jeu et la ligne au-dessus viennent de `playState`, une fonction pure testée.
- Pas de cadre derrière un bouton qui se suffit, pas d'icône dans un carré ou une pastille. Sur l'illustration, la lisibilité passe par une ombre portée ou un voile léger.
- Un panneau se détache par son fond, sans bordure, et ne contient pas d'autre cadre. Les panneaux d'une même liste partagent le même fond.
- Pas de surtitre au-dessus d'un titre, pas de phrase qui répète le titre ou le bouton, pas de point médian pour enchaîner des infos.
- Un `Tag` est un texte coloré, un `Banner` n'a ni bordure ni barre de couleur. La couleur signale un état, jamais un décor.
- Un seul bouton principal par vue ou par bandeau, les autres sont secondaires ou discrets.
- Un avatar est la tête du skin, jamais des initiales.
- La fenêtre se déplace par `.titlebar` et `.home-header`. Sous Tauri, ces zones sont listées dans `DRAGGED_AREA` (`src/tauri/bridge.ts`).

## Ajouter une page

1. Créer `src/renderer/pages/<id>/<Id>Page.svelte`, qui rend un `<Page label="…">`.
2. Ajouter l'id au type `PageId` de `state/navigation.ts`.
3. Ajouter une ligne dans `destinations` de `app/destinations.ts` (libellé, icône pixel, section). La sidebar et le menu de l'accueil se génèrent tout seuls.
4. Ajouter la page dans `app/CurrentPage.svelte`.

Pour ouvrir une page depuis ailleurs : `navigate('wiki', 'fin-de-saison')`. Le second argument arrive dans la propriété `param`, que `CurrentPage.svelte` ne passe qu'aux pages qui s'en servent.

## Ajouter un composant

1. `src/renderer/ui/components/<Nom>.svelte` et `<Nom>.css` à côté, importé par le composant.
2. L'exporter depuis `src/renderer/ui/index.ts`.
3. Couleurs, rayons et ombres viennent de `tokens.css`, jamais d'une valeur écrite dans le composant.

Règles de la bibliothèque :

- pas d'élément natif brut dans les pages : slider, case à cocher, interrupteur, champs et onglets passent par `ui` ;
- tout le texte est en Noto Sans, le code et les chemins en JetBrains Mono ; `.num` aligne les chiffres ;
- chaque composant interactif a un focus visible, un survol discret et un nom accessible court ;
- une propriété d'événement s'écrit en minuscules, comme en HTML : `onclick`, `onclose`, `onindexchange` ;
- `Dialog` et `Menu` s'empilent : Échap ne ferme que le dessus de la pile, le focus revient à l'élément d'origine ;
- ce qui se dessine au-dessus de la page passe par `openModalLayer` ou `raiseToBody` (`ui/overlayStack.ts`). Svelte ne retire pas du DOM un élément déplacé dans `body` : ces fonctions le font à la fermeture.

## Ajouter un store

Un fichier `src/renderer/state/<domaine>.ts` qui exporte ses valeurs et ses actions. Les valeurs viennent de `util/reactive.svelte.ts` : `signal` pour ce qui change, `computed` pour ce qui s'en déduit, `followForever` pour réagir pendant toute la vie du launcher. On remplace toujours la valeur entière (`store.value = { … }`) : modifier un champ sur place ne redessine rien. Les appels au cœur Rust passent par `api` (`state/api.ts`), typé par `src/ipc/contract.ts`.

Toute action longue sur l'installation (jouer, synchroniser, réparer, se connecter) passe par `state/tasks.ts` : une seule à la fois, progression et état du jeu centralisés, `onTaskCompleted` pour recharger ce qui en dépend.

## Tailles de fenêtre

La fenêtre est en 16:9, de 1024 × 576 jusqu'au plein écran, et `WindowSize.ts` agrandit toute l'interface sur les grands écrans (1,25 en 1440p, 1,75 sur un écran 4K à 100 %, 2 au plus). Les mises en page ne dépendent donc pas de la fenêtre mais de la zone de contenu, à droite de la barre latérale quand elle est là : `.shell__main` est un conteneur nommé `content`.

| Requête                                  | Zone de contenu | Usage                                         |
| ---------------------------------------- | --------------- | --------------------------------------------- |
| `@container content (max-width: 719px)`  | très étroite    | grilles de cartes qui passent sur une colonne |
| `@container content (max-width: 959px)`  | compacte        | colonnes doubles qui s'empilent               |
| `@container content (min-width: 1360px)` | large           | grilles qui gagnent une colonne               |

Un composant qui doit s'adapter à sa propre largeur (carte du Pass) déclare son conteneur sur un enveloppant, car une requête de conteneur ne s'applique pas au conteneur lui-même. Les hauteurs basses restent des `@media (max-height: …)`.
