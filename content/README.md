# Réglages du pack embarqués

Le launcher télécharge le pack client depuis `https://karamon.fr/downloads/`. Les deux fichiers de ce dossier sont copiés dans le launcher au moment du build et servent de valeurs par défaut.

| Fichier               | Rôle                                                                                  |
| --------------------- | ------------------------------------------------------------------------------------- |
| `pack.json`           | Versions de Minecraft et de Fabric, adresse du pack (`cdnBaseUrl`), jars à désactiver |
| `client-options.json` | Ordre imposé des resource packs, shader par défaut                                    |

La source qui fait foi est le dossier `content/` du dépôt du serveur, dont la CI construit et publie le pack. Quand elle change, recopie ces deux fichiers ici. Le test `src/main/features/minecraft/OptionsWriter.test.ts` vérifie le haut de la pile de resource packs et le shader : ajuste-le dans le même commit.
