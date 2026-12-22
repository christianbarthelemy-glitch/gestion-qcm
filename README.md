# Gestion de QCM

Logiciel de gestion de QCM en deux parties :

- **Concepteur** (Windows, Linux, macOS) : crée, modifie et supprime les questions, génère les PDF remplissables et exporte un paquet chiffré pour les candidats.
- **Candidat** (Windows 10 et 11, hors ligne) : propose des séries de questions à partir du paquet chiffré, sans pouvoir le déchiffrer ni l'exporter.

Technologies : Tauri 2, Rust, SQLite, interface web. Tout est open source.

## Organisation du code

| Dossier | Contenu |
| --- | --- |
| `crates/qcm-core` | Cœur commun : modèle des questions, règles de cohérence, base SQLite, tirage sans doublon, score « tout ou rien » |

## Lancer les tests

```sh
cargo test
```
