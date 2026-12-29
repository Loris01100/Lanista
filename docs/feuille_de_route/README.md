# Gladiator Manager — Feuille de route technique (Rust)

Version du 11 octobre 2026. Ce document remplace la partie technique du plan de conception du 27 septembre 2026 (architecture Godot, outils, feuille de route). Les règles du jeu (combattants, combat, économie, colisées, compétitions) restent décrites dans le plan de conception, qui demeure la référence pour le gameplay.

## En cours / prochaine étape

À jour au 11 décembre 2026.

- **Terminées** : phases 0 à 6 bis, et [7 bis](phase-7-bis.md), le ludus (étapes 1 à 5 faites, jalon `three_seasons_where_the_player_builds_a_renowned_school_and_loses_it_while_rivals_build` vert). Tags `phase-0` à `phase-6` ; les phases « bis » n'ont pas de tag, un tag ne marque que le jalon d'une phase numérotée.
- **En cours** :
  - [phase 7](phase-7.md), l'IA apprenante : environnement, entraînement et inférence faits, les modèles de `assets/ai/` ne sont que des remplaçants en attendant le vrai entraînement ;
  - [phase 5 bis](phase-5-bis.md) s'enrichit encore au fil des besoins.
- **Prochaine étape** : le vrai entraînement de la phase 7, jusqu'à son jalon (le modèle appris bat nettement l'IA scriptée, mesuré par le binaire `learned`), puis la [phase 8](phase-8.md), les grands événements.

## Changement de cap

| Avant | Maintenant |
| --- | --- |
| Godot 4.7.2 .NET (C#) | Moteur maison en Rust, construit sur macroquad |
| Interface Godot (Control) | egui, avec un thème personnalisé |
| SubViewports | Render targets de macroquad |
| Godot RL Agents | Module Python compilé depuis Rust avec PyO3 + Stable-Baselines3 |
| ONNX dans Godot via C# | Crate `tract` (100 % Rust) |
| Steamworks.NET | Crate `steamworks` |
| Rider | VS Code + rust-analyzer |

Ce qui ne change pas : la règle d'or. La logique du jeu est séparée de l'affichage, pour pouvoir simuler sans rendu, entraîner l'IA et tester. En Rust, cette règle n'est plus une discipline : c'est le compilateur qui l'impose, puisque la crate de logique ne dépend d'aucune bibliothèque graphique.

## Pile technique

| Besoin | Choix | Remarque |
| --- | --- | --- |
| Langage | Rust stable, édition la plus récente | Installé avec `rustup` |
| Fenêtre, rendu, input, audio | macroquad | Simple, compile vite, Windows et Linux |
| Interface | egui (intégration macroquad) | Tableaux, listes, fiches, pop-ups ; thème à travailler |
| Hasard reproductible | `rand` + `rand_chacha` | Une graine par combat |
| Maths déterministes | `libm` | Mêmes résultats de `sin`, `sqrt`, etc. sur toutes les plateformes |
| Sérialisation | `serde`, `serde_json`, `ron` | JSON compact (sans indentation) pour les sauvegardes, RON pour les données de design |
| Compression des sauvegardes | `flate2` | GZip, écarté pour l'instant (voir ci-dessous) |
| Historique volumineux | `rusqlite` | Écarté pour l'instant (voir ci-dessous) |
| Parallélisme des simulations | `rayon` | Simulation de masse, calibration |
| Inférence ML | `tract` (100 % Rust) | Derrière le trait commun d'IA ; préféré à `ort` en phase 0 : aucune bibliothèque native à livrer |
| Pont Python | `pyo3` + `maturin` | Le moteur de combat devient un module Python |
| Entraînement | Python, Gymnasium, Stable-Baselines3 (PPO) | Environnement virtuel `venv` |
| Steam | crate `steamworks` | Succès, sauvegarde cloud |
| Tests | `cargo test`, `proptest`, `insta` | Invariants, combats de référence |
| Mesures de performance | `criterion`, `gungraun` | Vitesse de simulation (`criterion`, à la main) ; instructions comptées sous Valgrind (`gungraun`, banc `instructions`, Linux seulement) |
| Qualité | `rustfmt`, `clippy`, `cargo-mutants`, `gungraun` | Lancés en CI ; sur les pull requests, en avertissement : `cargo mutants --in-diff` sur les lignes de `lanista_core` qu'elles changent (job `mutants`, sauf vers `main`), et les instructions d'une décision en mêlée (IA utilitaire et apprise), d'un tick de mêlée à 20 et d'une semaine du monde comparées à celles de la base, au-delà de +10 % (job `instructions`) |
| Éditeur | VS Code + rust-analyzer + CodeLLDB | CodeLLDB pour le débogueur |
| Sprites | Aseprite, Kenney.nl, OpenGameArt | Export en spritesheets PNG, formats dans [Formats_graphiques.md](../Formats_graphiques.md) |
| Versionnage | Git + Git LFS + GitHub | LFS pour les PNG, sons, fichiers Aseprite |

Taille des sauvegardes, mesurée avec l'outil `save_size` (graine 7, décisions suggérées, places libres du club pourvues par des agents libres : `GameState::recruiting_decisions`, version optimisée) :

| Saisons | Sauvegarde | Écriture | Lecture | État en mémoire | Combattants partis (part du poids) |
|---|---|---|---|---|---|
| 1 | 0,7 Mo | 1 ms | 16 ms | 0,5 Mo | 15 % |
| 10 | 2,5 Mo | 4 ms | 55 ms | 2,7 Mo | 49 % |
| 25 | 5,9 Mo | 8 ms | 109 ms | 7,3 Mo | 63 % |
| 50 | 12,7 Mo | 26 ms | 357 ms | 18,4 Mo | 70 % |

La sauvegarde grossit d'environ 0,2 Mo par saison au début, 0,3 Mo vers la cinquantième, car les combattants partis et le journal du club s'accumulent. L'état en mémoire est mesuré par un allocateur qui compte les octets d'un clone de l'état (sans la capacité inutilisée des `Vec`). Une semaine, au début d'une saison, prend environ 26 ms dans une partie neuve, 20 ms après dix saisons et 52 ms après cinquante (banc `world`, phase 6). Les combattants des clubs de l'ordinateur font environ 60 % du poids, le journal du club 20 %, et les combattants qui ne sont plus actifs (morts, retraités, vendus, libérés) la moitié à dix saisons : c'est l'histoire du monde, qui croît sans fin. L'indentation multipliait la taille par 2,6 : la sauvegarde s'écrit désormais sans. GZip la diviserait encore par 8 environ (mesuré quand le club du joueur restait vide), et un historique à part dans SQLite allégerait le JSON des combattants partis : le seuil fixé était qu'une partie de cinquante saisons dépasse une dizaine de Mo, ou que l'écriture devienne sensible. Mesuré avec un club en activité (issue #117) : le seuil est passé vers la quarantième saison, et la cinquantième pèse 12,7 Mo, écrite en 26 ms et relue en un tiers de seconde. L'écriture reste insensible, mais compresser la sauvegarde, ou archiver les combattants partis, est à décider. Le test `ten_seasons_save_small_and_reload` borne la sauvegarde de dix saisons à 3,2 Mo pour qu'une régression se voie, et `fifty_seasons_save_under_fifteen_megabytes_and_reload` (ignoré, vingt secondes : `cargo test -p lanista_core fifty_seasons -- --ignored`) celle de cinquante saisons à 15 Mo.

Toutes les versions de crates sont figées par le `Cargo.lock`, versionné dans le dépôt puisque le projet produit un exécutable.

## Moteur et jeu : un seul dépôt

### Décision

Un seul dépôt Git, organisé en **workspace Cargo** avec plusieurs crates. Le moteur et le jeu sont séparés en crates distinctes, pas en dépôts distincts.

### Pourquoi pas deux dépôts avec un fork

- Un fork sert à créer une copie qui diverge de l'original. Ici le jeu doit *utiliser* le moteur, pas en posséder une copie : on passerait son temps à synchroniser les deux.
- Au début, presque chaque fonctionnalité touche les deux côtés (une nouvelle animation demande du code moteur et du code jeu). Avec deux dépôts, chaque changement devient deux commits, deux pushes et une mise à jour de version.
- On ne sait pas encore ce qui est « générique » et ce qui est propre au jeu. Le découpage se clarifie en construisant le jeu.

### Ce qu'apporte le workspace

- La séparation reste stricte : `reesch` ne connaît pas `lanista_core`, et `lanista_core` ne connaît pas `reesch`. Toute dépendance interdite provoque une erreur de compilation.
- Un seul `cargo build`, un seul `cargo test`, un seul historique.
- Extraire le moteur plus tard reste simple.

### Si un jour le moteur doit vivre seul

Quand le moteur sera stable et réutilisé pour un autre projet :

1. Extraire son historique avec `git subtree split` ou `git filter-repo` vers un nouveau dépôt.
2. Publier des versions taguées (`v0.1.0`, `v0.2.0`…).
3. Dans le jeu, remplacer la dépendance locale par une dépendance Git :

```toml
# Aujourd'hui (workspace)
reesch = { path = "../reesch" }

# Plus tard (dépôt séparé)
reesch = { git = "https://github.com/<toi>/reesch", tag = "v0.2.0" }
```

Pas de fork, pas de sous-module Git : Cargo sait récupérer une dépendance depuis un dépôt et une version précise.

## Architecture du workspace

```
lanista/
├── Cargo.toml              # workspace, profils de compilation
├── Cargo.lock
├── crates/
│   ├── reesch/             # générique : boucle, sprites, animations, input, audio,
│   │                       # ressources, caméra, render targets, egui, pile d'écrans
│   ├── lanista_core/       # logique pure : combat, IA scriptée et apprise, combattants,
│   │                       # monde, économie, classements, rivaux, sauvegarde
│   ├── lanista_ia_onnx/    # inférence ONNX (tract), pour les tests seulement : le jeu
│   │                       # joue l'IA apprise dans lanista_core::learned
│   ├── lanista/            # l'exécutable du jeu : écrans, rendu des combats, Steam
│   ├── lanista_py/         # module Python (PyO3) pour l'entraînement
│   └── tools/              # binaires en ligne de commande
├── python/                 # environnement Gymnasium, entraînement, export ONNX
├── data/                   # classes, sorts, arènes, noms (RON)
├── assets/                 # sprites, sons, polices (Git LFS)
└── docs/                   # plan de conception, cette feuille de route
```

### Règles de dépendance

```mermaid
flowchart TD
  CORE[lanista_core<br/>logique pure]
  MOTEUR[reesch<br/>rendu, input, UI]
  ONNX[lanista_ia_onnx<br/>inférence]
  JEU[lanista<br/>exécutable]
  PY[lanista_py<br/>module Python]
  OUT[tools<br/>CLI]
  ONNX --> CORE
  JEU --> CORE
  JEU --> MOTEUR
  PY --> CORE
  OUT --> CORE
```

| Crate | Peut dépendre de | Ne doit jamais dépendre de |
| --- | --- | --- |
| `lanista_core` | serde, rand, libm | macroquad, egui, tract, pyo3 |
| `reesch` | macroquad, egui | `lanista_core` (il reste générique) |
| `lanista_ia_onnx` | `lanista_core`, tract | macroquad |
| `lanista` | tout | — |
| `lanista_py` | `lanista_core`, pyo3 | macroquad, egui |
| `tools` | `lanista_core`, rayon | macroquad |

### Modules de `lanista_core`

| Module | Responsabilité |
| --- | --- |
| `state` | `GameState` : état global de la partie, point d'entrée de la sauvegarde |
| `calendar` | Semaines, saisons, grands événements, intersaison |
| `fighter` | Stats, forme, blessures, maladies, soins, progression, âge, retraite, mort |
| `combat` | Arène, déplacements, collisions, dégâts, sorts, équipement, pas de temps fixe |
| `duel` | Le duel standard tiré d'une graine, le même dans le jeu, les outils et les tests |
| `melee` | La mêlée (King of the hill) : jusqu'à 20 combattants, pactes, éliminations |
| `log` | Journal de combat et compte rendu |
| `ai` | Trait `CombatAi`, utility AI |
| `learning` | Environnement d'entraînement de l'IA apprise, exposé à Python par `lanista_py` |
| `learned` | IA apprise jouée en jeu avec `libm`, depuis `assets/ai/` |
| `stat_model` | Résolution statistique des combats entre rivaux |
| `rivals` | Profils, effectifs et décisions hebdomadaires des clubs rivaux |
| `relations` | Ce que chaque club rival pense du club du joueur, et ses effets sur les prix et les défis |
| `names` | Cultures du monde : noms des clubs et des combattants |
| `journal` | Journal du club : les semaines de chaque combattant, la dernière semaine jouée |
| `economy`, `market`, `staff` | Argent, achats, ventes, libérations, personnel |
| `colosseum` | Colisées, résidents, classement Elo, champion et défis de chaque colisée |
| `save` | JSON versionné, migrations entre versions |
| `competitions` (phase 8) | Les trois grandes compétitions |
| `achievements` (phase 8) | Succès du jeu, indépendants de Steam |
| `design_data` | Chargement des classes, sorts et arènes depuis `data/` |

### Principes Rust pour ce projet

- **Le code est en anglais.** Modules, types, fonctions, variables, constantes, tests, fichiers de code et commentaires sont en anglais. Restent en français : les textes affichés au joueur et les documents de `docs/`. Les abréviations des stats du plan de conception sont traduites (PV → `hp`, AC → `melee_attack`, AL → `ranged_attack`, VIT → `speed`, DC → `melee_defense`, DL → `ranged_defense`).
- **Le français est la langue de référence.** Les textes du joueur ne sont pas dans le code mais dans les fichiers Fluent `assets/lang/<langue>.ftl`, lus par clé (`tr!("clé", …)`). `fr.ftl` est écrit en premier et fait foi : une nouvelle clé y entre d'abord, et un test exige que chaque clé de `fr.ftl` (comme chaque clé du code et des données) existe dans le fichier de chaque autre langue, si bien qu'une traduction incomplète fait échouer les tests. Le français est aussi la langue par défaut, la première de `lang::LANGUAGES` : les tests ne lisent pas le choix du joueur, et ceux qui comparent des textes les comparent en français, quelles que soient les langues ajoutées.
- **Des identifiants plutôt que des références.** Les combattants vivent dans des `Vec` ou des tables, et se désignent par un `FighterId(u32)`. Un combattant qui cible un adversaire stocke son identifiant, jamais une référence. C'est ce qui évite de se battre avec le borrow checker.
- **Une semaine est une fonction.** `fn next_week(state: &mut GameState, decisions: &Decisions)`. L'interface ne fait que construire les décisions et lire l'état.
- **Un combat est une fonction.** `fn tick(arena: &mut Arena, ais: &mut [Box<dyn CombatAi>])`. Le même code tourne à l'écran, en arrière-plan, dans les outils et dans Python.
- **Les données de design hors du code.** Classes, sorts et arènes en fichiers RON, rechargés à chaud pendant l'équilibrage.

### Déterminisme : les pièges à éviter

| Piège | Pourquoi | Parade |
| --- | --- | --- |
| `HashMap` / `HashSet` | Ordre de parcours aléatoire à chaque lancement | `BTreeMap`, `Vec` triés, ou un hasher fixe ; une règle clippy `disallowed_types` pour l'interdire dans `lanista_core` |
| `f32::sin`, `sqrt`, etc. | Peuvent différer entre Windows et Linux | Passer par `libm` partout dans la logique |
| `thread_rng()` | Hasard non reproductible | Un seul `ChaCha8Rng` par combat, créé depuis la graine |
| Temps réel (`Instant::now`) | Dépend de la machine | La logique ne connaît que des ticks |
| Parallélisme | Ordre d'exécution variable | Paralléliser entre combats indépendants, jamais à l'intérieur d'un combat |

Ce point compte d'autant plus qu'une sauvegarde peut passer de Windows au Steam Deck par la sauvegarde cloud, et que les graines servent à revoir les combats.

### Boucle de jeu

La logique avance à cadence fixe (par exemple 30 ticks par seconde), l'IA décide quelques fois par seconde (par exemple 5), et l'affichage interpole entre deux ticks pour rester fluide à n'importe quelle fréquence d'écran. Les vitesses x0,5, x1 et x1,5 exécutent simplement moins ou plus de ticks par image ; « passer au résultat » exécute tous les ticks restants sans rendu.

### Outils de debug

En build debug seulement (`lanista/src/debug.rs`, branchés dans `ClubScreen::debug_tools`) :

- **Rechargement à chaud** : `DataWatch` relit la date de modification des fichiers de `data/` une fois par seconde ; dès qu'un fichier change, l'écran du club recharge `DesignData` et le dit dans la barre du haut (ou l'erreur RON). Seul l'écran du club prend les nouvelles valeurs, le combat en cours garde les siennes. Ajouter ou retirer une classe, un colisée… casse les indices de la partie : relancer le jeu pour cela.
- **Console** (F2) : `money <n>` ajoute de l'argent (négatif pour en retirer), `weeks <n>` joue n semaines avec les décisions suggérées sans regarder les combats, `fight [indice]` envoie un combattant du club (ou tous) au premier colisée de son continent et joue la semaine.

## Feuille de route

Le développement se fait en onze phases (0 à 10), plus les phases 5 bis, 6 bis et 7 bis, chacune terminée par un jalon vérifiable. Par rapport au plan Godot, une phase est ajoutée (phase 2 : le socle du moteur). À la fin de la phase 6, le jeu est complet avec l'IA scriptée ; le machine learning arrive ensuite comme amélioration.

| Phase | Contenu | Jalon |
| --- | --- | --- |
| 0. Préparation | Outils, workspace, Git, trois prototypes techniques | Une fenêtre avec un sprite et un bouton egui ; Python importe le module Rust |
| 1. Combat de base | Moteur de combat en duel, sans affichage | La même graine redonne le même combat ; 10 000 duels simulés en ligne de commande |
| 2. Socle du moteur | Crate `reesch` : boucle, sprites, animations, UI, écrans | Le duel de la phase 1 s'affiche en sprites animés avec contrôles de vitesse |
| 3. Le combattant complet | Forme, blessures, maladies, personnalité, mort, progression | Un combattant enchaîne 10 semaines avec des effets visibles |
| 4. Management | Calendrier, économie, écrans principaux, sauvegarde | Une saison entière jouable avec un seul club |
| 5. Le monde | Colisées, Elo, rivaux, marché, personnel, modèle statistique | Plusieurs saisons où les classements vivent sans le joueur |
| 5 bis. Précision et personnel | Précision en combat, blessures à la tête sur la précision, étourdissement selon l'arme, personnel sur le marché et chez les rivaux, mortalité revue, free agents qui combattent, niveaux de richesse des clubs, tempérament des combattants | Une blessure à la tête fait rater des coups ; les rivaux engagent du personnel sur le marché ; les libérations de l'intersaison arrivent |
| 6. Formats et spectacle | Mêlée (King of the hill) d'ouverture de saison, équipement refusable, types d'arène, apparence, vue multi-combats | Regarder 3 combats du joueur en même temps, dont une mêlée à 20 |
| 6 bis. Un monde vivant | Des dizaines de clubs générés aux influences du monde entier, colisées sur cinq continents, relations entre clubs, rivalités déclarées | Trois saisons où un club devient rival du joueur par ce qui s'est passé entre eux, et où un club ferme et un autre se crée |
| 7. IA apprenante | PyO3, Gymnasium, PPO en self-play, export et inférence ONNX | Le modèle appris bat nettement l'IA scriptée |
| 7 bis. Le ludus | Terrains et parcelles, bâtiments en exemplaires au rendement décroissant, construction et démolition, spécialités par famille, ludus des clubs de l'ordinateur | Trois saisons où le joueur bâtit une École renommée puis la perd en démolissant, pendant que deux clubs de l'ordinateur bâtissent des ludus différents |
| 8. Grands événements | Championnat du monde, Inter-Coliseum, succès, tutoriel | Un cycle complet de 4 saisons avec les deux événements |
| 9. Contenu et équilibrage | Classes, sorts, arènes, simulations de masse, finitions | Taux de victoire par classe entre 45 et 55 % |
| 10. Publication Steam | Steamworks, page du magasin, builds, test Steam Deck | Le jeu est disponible gratuitement sur Steam |

### Détail des phases

Chaque phase a son fichier : ce qu'elle contient, comment elle est faite, son jalon.

- [Phase 0 — Préparation](phase-0.md)
- [Phase 1 — Combat de base](phase-1.md)
- [Phase 2 — Socle du moteur](phase-2.md)
- [Phase 3 — Le combattant complet](phase-3.md)
- [Phase 4 — Management](phase-4.md)
- [Phase 5 — Le monde](phase-5.md)
- [Phase 5 bis — Précision et personnel](phase-5-bis.md)
- [Phase 6 — Formats et spectacle](phase-6.md)
- [Phase 6 bis — Un monde vivant](phase-6-bis.md)
- [Phase 7 — IA apprenante](phase-7.md)
- [Phase 7 bis — Le ludus](phase-7-bis.md)
- [Phase 8 — Grands événements](phase-8.md)
- [Phase 9 — Contenu et équilibrage](phase-9.md)
- [Phase 10 — Publication Steam](phase-10.md)

## Risques

| Risque | Conséquence | Parade |
| --- | --- | --- |
| Apprentissage de Rust | Phases 0 et 1 plus lentes | Phase 1 sans affichage, idéale pour apprendre ; identifiants plutôt que références |
| Portée trop large pour un développeur seul | Projet jamais terminé | Respecter l'ordre des phases, 2 classes et 2 colisées au départ ; le moteur ne contient que ce dont le jeu a besoin |
| Moteur qui grossit pour lui-même | Le jeu n'avance plus | Toute fonctionnalité du moteur doit servir une phase du jeu en cours |
| Compatibilité macroquad / egui | Blocage à la mise à jour | Vérifier en phase 0, figer les versions, solution de repli avec egui sur miniquad |
| Interface sous-estimée | Retard général | Écrans inclus explicitement dans chaque phase, thème egui commencé en phase 2 |
| Déterminisme cassé | Graines qui ne redonnent pas le même combat | `libm`, pas de `HashMap` dans la logique, tests de combats de référence en CI sous Windows et Linux |
| Pont PyO3 et versions de Python | Module qui ne se charge plus | Mode `abi3` (`abi3-py312`), environnement virtuel `python/.venv` |
| Distribution d'ONNX Runtime | Jeu qui ne se lance pas sur Linux ou Steam Deck | Tester tôt, `tract` en solution de secours |
| Entraînement ML lent ou instable | Phase 7 qui s'éternise | Jeu complet dès la phase 6 avec l'IA scriptée |
| Récompenses mal conçues | Comportements absurdes | Récompenses simples, revoir des combats régulièrement |
| Performances en mêlée à 20 avec multi-vue | Ralentissements | IA à basse fréquence, mesures `criterion`, nombre de vignettes limité |
| Écart entre modèle statistique et vrais combats | Résultats incohérents | Outil `compare`, recalibrage après chaque changement d'équilibrage |
| Monde de 40 clubs et jusqu'à 15 colisées | Saisons lentes, sauvegarde lourde, équilibre perdu | Combats entre clubs de l'ordinateur par le modèle statistique, mesure d'une saison, sauvegarde mesurée par `save_size` et bornée par un test, recalibrage par étapes |
| Graphismes et sons sans auteur désigné | Jeu publié avec des formes et des sons provisoires, ou phase 9 bloquée | Décider tôt qui les produit (points ouverts), formats fixés dans [Formats_graphiques.md](../Formats_graphiques.md) pour remplacer les fichiers sans toucher au code |
| Temps de compilation | Itérations lentes | Workspace découpé, profil dev optimisé pour les dépendances, données en RON hors du code |

## Points encore ouverts

- [ ] Taille du monde : nombre de colisées et de clubs (15 colisées sur cinq continents et 40 clubs générés au départ, au plus 100 ouverts à la fois, dans `data/world.ron`). Décidé pour la phase 6 bis : un colisée majeur par continent (Rome, Karakorum, Tenochtitlan, Musumba, Ngāpuhi), un ou deux colisées mineurs autour, une quarantaine de clubs générés de toutes cultures ; les nombres exacts restent à caler.
- [ ] Liste des classes et de leurs sorts.
- [ ] Calendrier des grands événements : confirmer l'Inter-Coliseum aux saisons impaires.
- [x] `ort` ou `tract` pour l'inférence : `tract`, tranché en phase 0.
- [x] Cadence de la logique et fréquence de décision de l'IA : 30 ticks par seconde, 5 décisions par seconde, retenus en phase 1 (à revoir si l'équilibrage l'exige).
- [ ] Production des graphismes et des sons (sprites, arènes, effets, interface, musique), à décider avant la phase 9 : dessinés soi-même dans Aseprite, repris de bibliothèques libres (Kenney.nl en CC0, OpenGameArt en vérifiant la licence de chaque fichier), ou commandés à un artiste et un compositeur (budget, droits cédés par contrat). Le choix dépend aussi de la licence retenue pour les graphismes et les sons (point suivant). Inventaire de ce qui est provisoire : [phase 9](phase-9.md).
- [ ] Extraction du moteur dans son propre dépôt : à reconsidérer après la publication, pas avant.
- [x] Licence : le jeu sera gratuit, sans microtransactions, et son code open-source sur GitHub. Tranché le 8 décembre 2026 : le code sous MIT ou Apache-2.0 au choix (`LICENSE-MIT`, `LICENSE-APACHE`, `license` dans `[workspace.package]`, que `deny.toml` vérifie maintenant pour les crates du workspace), tout `assets/` (graphismes, sons, textes, modèles) tous droits réservés (`assets/LICENSE`), sauf les fichiers repris d'ailleurs, qui gardent leur licence (les polices, sous OFL ; crédits prévus en [phase 9](phase-9.md)).
- [x] Ouverture aux contributeurs : tranché le 14 décembre 2026. [`CONTRIBUTING.md`](../../CONTRIBUTING.md), en anglais comme le README racine, donne les prérequis, les commandes de vérification, l'architecture, les règles de déterminisme, le format des commits, les branches et les licences. Les documents de conception (`docs/`) restent en français et font foi ; le code et les pull requests sont en anglais ; les formulaires d'issues restent en français mais acceptent une issue écrite en anglais.
