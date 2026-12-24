# Qualité graphique et réglages du jeu

Ce que le launcher change dans le jeu, et ce qu'il ne touche jamais.

## Les trois préréglages

Dans les paramètres, « Qualité graphique » propose trois préréglages :

- **Léger**, pour les petites configs : le jeu le plus fluide possible, au prix du décor ;
- **Équilibré**, le compromis : plus fluide que Beau, sans trop sacrifier le décor ;
- **Beau** : le launcher ne touche à rien, tes réglages et tous les mods restent comme tu les as laissés.

### Choix automatique

À la première installation, le launcher choisit Léger si ton PC a 8,5 Go de RAM ou moins (un PC vendu avec 8 Go en fait partie), seulement une carte graphique Intel, ou seulement une petite puce AMD intégrée, ou 4 threads ou moins, et Beau sinon, pour que tu profites des shaders du pack. Si la carte graphique ne peut pas être lue, seules la RAM et les threads comptent. La mémoire du jeu est alors réglée sur 2 Go jusqu'à 4,5 Go de RAM, 4 Go jusqu'à 8,5 Go, puis 60 % de ta RAM, 12 Go au plus. Si tu avais déjà le launcher ou si le jeu a déjà tourné dans ce dossier, rien ne change : l'ancien mode PC modeste devient Léger, sinon tu restes en Beau. Sur un PC modeste resté en Équilibré ou en Beau, le launcher te propose Léger, sans rien changer tant que tu n'as pas accepté, et n'en reparle plus une fois que tu as répondu.

Les puces AMD intégrées sont reconnues à leur identifiant : celles des Ryzen avec Radeon Vega, les Radeon 610M, et les plus anciennes (Kaveri, Kabini, Mullins, Carrizo, Stoney). Un PC qui a aussi une carte dédiée n'est pas modeste, et une carte dédiée AMD ne l'est jamais. Les puces plus récentes et plus puissantes (Radeon 660M, 680M, 740M à 780M, 840M à 890M, 8050S, 8060S, Steam Deck) démarrent en Beau : si le jeu rame, passe en Équilibré ou en Léger. Une puce AMD inconnue du launcher n'est pas comptée comme modeste.

Une exception pour la mémoire : si ton réglage est resté sur l'ancien défaut de 12 Go, le launcher le ramène une fois à 60 % de ta RAM (4 Go au plus sur un PC à 8,5 Go ou moins). Si tu remets 12 Go ensuite, il n'y touche plus. Les paramètres signalent une mémoire au-dessus de 60 % de ta RAM.

### Ce que fait Léger

En Léger, avant chaque lancement :

- les shaders sont coupés. Ton shader reste sélectionné, et tu peux les rallumer en jeu jusqu'au lancement suivant ;
- les graphismes sont baissés : distance de rendu 6 et simulation 5 (comme le serveur), mode rapide, sans occlusion ambiante, nuages, ombres d'entités ni flou des menus, particules minimales, pas de mélange des biomes ni de mipmaps, entités affichées moins loin, feuilles et météo rapides dans Sodium ;
- trois mods qui ne servent qu'à l'image et au son, et que le serveur ne demande pas, sont désactivés : Voxy, Particle Rain et Sound Physics Remastered. Particular reste actif, parce que le serveur le demande ;
- si ton PC a 8,5 Go de RAM ou moins, le jeu démarre avec 4 Go au plus, le minimum du pack (2 Go jusqu'à 4,5 Go de RAM, trop peu pour le pack : le launcher le signale), avec des réglages de mémoire légers si tu n'as pas choisi les tiens.

### Ce que fait Équilibré

En Équilibré, avant chaque lancement :

- les shaders sont coupés, comme en Léger ;
- distance de rendu 8 et simulation 5, nuages rapides, particules réduites ;
- dans Sodium, les optimisations qui ne changent pas l'image sont activées : entités cachées non dessinées, occlusion par le brouillard, faces de blocs cachées non dessinées, textures animées seulement quand elles sont visibles. Le reste de tes réglages est gardé ;
- seul Voxy (vue lointaine) est désactivé.

### Tes réglages

Un réglage que tu as déjà mis plus bas n'est jamais remonté. En repassant sur Beau, tes réglages d'avant et les mods reviennent, et en changeant de préréglage le launcher repart de tes réglages d'avant. Un réglage que tu as changé toi-même entre-temps reste comme tu l'as mis. Les mods désactivés restent vérifiés par « Réparer l'installation » : ils sont gardés en `.jar.disabled` et ne sont pas retéléchargés.

## Désactiver Sodium

Si le jeu plante ou reste bloqué au démarrage à cause de Sodium, coche « Désactiver Sodium » dans les paramètres. Sodium est désactivé avec les mods qui en ont besoin pour démarrer : Iris (plus de shaders), Voxy (plus de terrain lointain), Sodium Extra et Reese's Sodium Options. Le jeu tourne avec moins de FPS. Le serveur ne demande pas Sodium, tu peux toujours te connecter.

Décoche l'option pour tout remettre. Comme pour les préréglages graphiques, les mods sont gardés en `.jar.disabled` et ne sont pas retéléchargés.
