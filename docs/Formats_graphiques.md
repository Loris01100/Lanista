# Formats graphiques et sonores

Ce document fixe les formats des sprites, arènes, effets et sons du jeu, et la façon de les exporter depuis Aseprite. Il complète la [feuille de route](feuille_de_route/README.md) (phase 6 : apparence aléatoire des combattants).

## Règles communes

- PNG RGBA, fond transparent.
- Pixel art sans anticrénelage : le jeu affiche les textures en filtrage `Nearest`, un bord adouci devient un halo.
- Échelle unique : **1 m = 20 px**. Combattants, sols, taches et décors sont dessinés à cette échelle ; le jeu agrandit l'ensemble à l'affichage d'un facteur entier (voir « Agrandissement »).
- Palette limitée (16 à 32 couleurs, par exemple « Endesga 32 » sur Lospec), commune à tout le jeu.
- Les fichiers exportés vont dans `assets/` (chargés par le jeu) ; les fichiers sources `.aseprite` vont dans `art/` (non livrés). Git LFS suit les deux.

## Combattants

### Case et orientation

- Une image fait **32 × 32 px**, soit 1,6 m, la taille d'affichage du combattant.
- Le corps fait environ 20 px de large (1 m, le diamètre du combattant en combat). Le centre de la case est la position du combattant.
- Le combattant regarde vers la droite ; le jeu le retourne quand il regarde à gauche.

### Animations

Une spritesheet de **4 colonnes × 4 lignes, 128 × 128 px** : une ligne par animation, 4 images par animation, dans cet ordre.

| Ligne | Tag Aseprite | Animation | Durée par image | Boucle |
| --- | --- | --- | --- | --- |
| 0 | `idle` | Repos | 0,25 s | oui |
| 1 | `move` | Déplacement | 0,1 s | oui |
| 2 | `attack` | Attaque ou sort | 0,06 s | non, l'impact est la 3ᵉ image |
| 3 | `death` | Mort | 0,15 s | non, la dernière image est le corps au sol |
| 4 | `throw` | Lancer d'une mine, d'un piège ou d'un filet, ou ruée ; facultatif | 0,06 s | non, l'impact est la 3ᵉ image |

Les durées sont celles du jeu ; les mettre aussi dans Aseprite pour que l'aperçu soit fidèle.

La 5ᵉ ligne n'existe que dans les dessins d'une apparence qui lance ou se rue (`throws` dans `art/scripts/fighter_looks.lua`) : ses feuilles font alors **128 × 160 px**, sur 20 images. Le jeu la montre quand le combattant pose une mine ou un piège (événement `Lay`), lance un filet (un sort qui ne fait que retenir) ou se rue sur sa cible (`rushes` dans `data/classes.ron`) : `Look::special`. Une apparence sans elle montre l'attaque à la place, et le jeu le voit à la hauteur de ses dessins (`fighter_sprite::shown_frame`).

### Calques

Le personnage est découpé en calques superposés, un fichier par calque. Chaque classe peut avoir son propre jeu de calques, son **apparence** (`classes` dans `appearance`, `data/fighter.ron`, par clé de classe) ; une classe sans la sienne prend l'apparence commune (`layers`, variante `build`). Chaque calque y a un nom, une teinte (`paint` : `Skin` pour la peau, `Hair` pour les cheveux, `Tunic` pour la tunique, à la couleur du club, ou `Plain`, dessiné dans ses propres couleurs), la partie du corps qu'il suit (`part` : il disparaît avec elle) et, pour l'armement, la main secondaire avec laquelle il est dessiné (`with` : `Shield` ou `Weapon`, selon l'équipement du combattant dans `data/classes.ron`) ou la configuration dans laquelle il l'est (`loadout` : la clé d'une des `loadouts` de sa classe, par exemple l'arc lourd ou l'arc léger du chasseur ; le combattant de combat la garde dans `Fighter::loadout`).

Apparence commune :

| Calque | Ordre de dessin | Teinté |
| --- | --- | --- |
| `leg_back` (jambe arrière) | 1 | peau |
| `arm_back` (bras arrière) | 2 | peau |
| `body` (corps) | 3 | tunique |
| `leg_front` (jambe avant) | 4 | peau |
| `head` (tête) | 5 | peau |
| `hair` (cheveux) | 6 | cheveux |
| `arm_front` (bras avant) | 7 | peau |

Gladiateur (`gladiateur`) : casque de bronze à crête et visière percée, torse nu marqué de cicatrices, large ceinture de cuir et pagne court, manica sur le bras armé, glaive court, bouclier ou second glaive, jambières de métal et sandales de cuir.

| Calque | Ordre de dessin | Teinté | Détail non teinté |
| --- | --- | --- | --- |
| `leg_back` | 1 | peau | jambière, sandale |
| `arm_back` | 2 | peau | |
| `weapon_back` (second glaive, avec `Weapon`) | 3 | non | |
| `body` (torse nu) | 4 | peau | cicatrices, ceinture |
| `loincloth` (pagne) | 5 | tunique | |
| `leg_front` | 6 | peau | jambière, sandale |
| `shield` (bouclier, avec `Shield`) | 7 | non | |
| `head` (visage et cou) | 8 | peau | casque |
| `crest` (crête) | 9 | tunique | |
| `weapon` (glaive) | 10 | non | |
| `arm_front` | 11 | peau | manica |

Maître du terrain (`maitre-terrain`) : cape à capuche à la couleur du club, capuche baissée sur les épaules, tunique de toile, ceinture et sacoche pour le sable et les pierres, bandes de cuir aux avant-bras, pieds enveloppés de bandes, dagues courtes aux runes gravées dans l'acier, bouclier rond de planches rouges cerclé de fer ou seconde dague. La tête a la forme de celle de l'apparence commune, pour que ses cheveux s'y posent. Son attaque est un lancer : le bras avant passe de derrière la tête à droit devant, la dague pointée vers la cible.

| Calque | Ordre de dessin | Teinté | Détail non teinté |
| --- | --- | --- | --- |
| `leg_back` | 1 | peau | bandes du pied |
| `arm_back` | 2 | peau | bandes de cuir |
| `weapon_back` (seconde dague, avec `Weapon`) | 3 | non | |
| `body` (haut de la tunique, ceinture) | 4 | non | |
| `cloak` (cape et capuche) | 5 | tunique | |
| `leg_front` | 6 | peau | bandes du pied |
| `skirt` (bas de la tunique, sacoche) | 7 | non | |
| `shield` (bouclier rond, avec `Shield`) | 8 | non | |
| `head` (visage et cou) | 9 | peau | œil, sourcil, bouche |
| `hair` (cheveux) | 10 | cheveux | |
| `weapon` (dague runique) | 11 | non | |
| `arm_front` | 12 | peau | bandes de cuir |

Chasseur (`chasseur`) : capuche à la couleur du club, qui couvre les cheveux, et petite pèlerine assortie sur les épaules, pourpoint et pantalon de cuir, ceinture avec une bourse, carquois dans le dos, brassard lacé sur le bras de l'arc, bottes à revers de fourrure. Il tient l'arc dans la main avant et tire la corde de la main arrière : un grand arc de bois clair avec l'arc lourd (`heavy-bow`), un arc court sombre aux pointes de corne avec l'arc léger (`light-bow`). Son attaque encoche, bande et lâche une flèche ; son lancer (5ᵉ ligne) jette le piège à ours par en dessous, de la main arrière. Il n'a pas de calque de cheveux.

| Calque | Ordre de dessin | Teinté | Détail non teinté |
| --- | --- | --- | --- |
| `quiver` (carquois) | 1 | non | |
| `leg_back` (pantalon, botte) | 2 | non | |
| `arm_back` | 3 | peau | manche de cuir |
| `trap` (piège à ours, dans le lancer) | 4 | non | |
| `body` (pourpoint, ceinture, bourse) | 5 | non | |
| `mantle` (pèlerine) | 6 | tunique | |
| `leg_front` (pantalon, botte) | 7 | non | |
| `head` (visage et cou) | 8 | peau | œil, sourcil, bouche |
| `hood` (capuche) | 9 | tunique | |
| `bow_heavy` (grand arc, corde, flèche ; avec `heavy-bow`) | 10 | non | |
| `bow_light` (arc court, corde, flèche ; avec `light-bow`) | 11 | non | |
| `arm_front` | 12 | peau | manche et brassard |

Rétiaire (`retiaire`) : un pêcheur, tête nue sous un bandeau à la couleur du club, petite épaulière de cuir et brassard au bras du trident, ceinture de corde, pagne à la couleur du club, pieds nus, corde aux chevilles et à l'autre poignet. Il tient un trident à barbelures dans la main avant et, dans la main arrière, le filet (`trident-net`) ou une dague, le filet alors plié à la ceinture (`trident-dagger`). Chaque équipement a son attaque, donc ses calques de bras et de trident : coup de trident d'un côté, coup de dague de l'autre, trident ramené en arrière. Le lancer (5ᵉ ligne), le même pour les deux, jette le filet de la main arrière. Dans le tableau, `*` vaut `net` (avec `trident-net`) ou `dagger` (avec `trident-dagger`).

| Calque | Ordre de dessin | Teinté | Détail non teinté |
| --- | --- | --- | --- |
| `leg_back` | 1 | peau | corde de la cheville |
| `arm_back_*` (bras arrière, derrière le corps) | 2 | peau | corde du poignet |
| `net` (filet en main ; avec `trident-net`) | 3 | non | |
| `dagger` (dague, ou filet pendant le lancer ; avec `trident-dagger`) | 4 | non | |
| `body` (torse nu) | 5 | peau | cicatrice |
| `leg_front` | 6 | peau | corde de la cheville |
| `loincloth` (pagne) | 7 | tunique | ceinture de corde |
| `net_belt` (filet plié ; avec `trident-dagger`) | 8 | non | |
| `head` (visage et cou) | 9 | peau | œil, bouche |
| `hair` (cheveux) | 10 | cheveux | |
| `headband` (bandeau) | 11 | tunique | |
| `reach_*` (bras arrière, quand il passe devant le corps) | 12 | peau | corde du poignet |
| `trident_*` | 13 | non | |
| `arm_front_*` | 14 | peau | épaulière, brassard |

Pugiliste (`pugiliste`) : un lutteur au crâne rasé, sauf une mèche nouée derrière par un ruban à la couleur du club, torse nu, pagne court à la couleur du club noué sur la hanche, pieds nus, avant-bras bandés de lin jusqu'aux cestes : plaques d'acier sur les phalanges (`leaded-cestus`) ou cuir uni (`leather-cestus`). Chaque équipement a son attaque, donc ses calques de bras : uppercut du bras avant avec les cestes plombés, direct du bras arrière puis du bras avant avec ceux de cuir. Sa 5ᵉ ligne est la ruée, la même pour les deux : ramassé, il bondit penché en avant, le poing tendu. Il n'a pas de calque de cheveux. Dans le tableau, `*` vaut `leaded` ou `leather`.

| Calque | Ordre de dessin | Teinté | Détail non teinté |
| --- | --- | --- | --- |
| `leg_back` | 1 | peau | |
| `arm_back_*` | 2 | peau | bandages, ceste |
| `body` (torse nu) | 3 | peau | |
| `leg_front` | 4 | peau | |
| `loincloth` (pagne) | 5 | tunique | |
| `head` (visage, cou et crâne rasé) | 6 | peau | œil, bouche, cicatrice |
| `ribbon` (ruban) | 7 | tunique | mèche de cheveux |
| `arm_front_*` | 8 | peau | bandages, ceste |

- Une seule teinte par fichier : la tête et les cheveux sont donc deux calques, et ce qui, sur un calque, n'a pas sa teinte (une jambe nue sous la tunique, un col…) va dans un autre calque ou dans le fichier de détail.
- Chaque calque de corps, de membre et d'arme est une feuille complète de 128 × 128 px (128 × 160 avec la 5ᵉ ligne) sur la même grille, transparente hors de sa partie.
- Les calques de tête (`part: Head` : tête, cheveux, crête) sont chacun **une seule image de 32 × 32 px** par variante, placée comme dans l'image de repos. Le jeu les décale et les tourne image par image autour du cou pour suivre le corps : le point de rotation (`head_pivot`) et, pour chacune des 20 images (les 4 dernières, celles de la 5ᵉ ligne, ne servent qu'aux apparences qui l'ont), le décalage en pixels et l'angle en degrés dans le sens horaire (`head_frames`) sont dans `appearance`, dans `data/fighter.ron`. Une nouvelle carrure dont le cou bouge autrement demande d'y reporter ses valeurs.
- « Avant » et « arrière » sont vus du combattant tourné vers la droite. Le côté anatomique (gauche ou droit, main dominante) est géré par le jeu. L'arme principale est dans la main avant, le bouclier ou la seconde arme dans la main arrière.
- Le jeu dessine une classe avec l'apparence commune tant que tous les calques de la sienne ne sont pas dans `assets/fighters/`.
- Les scripts Aseprite lisent les calques de chaque apparence dans `art/scripts/fighter_looks.lua`, à tenir identique à `data/fighter.ron`.

### Variantes et teintes

- Une variante par **forme** seulement (chauve, cheveux courts, longs, crête…), jamais une par couleur.
- Les parties qui changent de couleur (peau, cheveux, tunique) sont dessinées en **niveaux de gris clairs**. Le jeu multiplie le dessin par une couleur : le blanc donne la couleur pure, les gris ses ombres.
- La teinte s'applique à tout un fichier. Ce qui garde sa couleur (yeux, métal, cuir, contours sombres) va dans un **fichier de détail non teinté** du même calque, suffixé `_detail`.
- Pour débuter : 2 formes de cheveux, 3 teintes de cheveux et 3 de peau.
- La tunique a la **couleur du club** (`tunics` dans `appearance`, `data/fighter.ron`) : d'abord le tissu écru, porté par les combattants sans club, puis les 10 couleurs des clubs. Le joueur choisit la sienne à la création du club et aucun rival ne la porte ; deux clubs rivaux d'un même continent n'en partagent une qu'une fois toutes prises. Dans un combat, chacun garde la sienne : l'adversaire d'un duel n'a donc jamais celle du joueur, mais deux rivaux d'une mêlée peuvent avoir la même.
- Une couleur ajoutée va à la fin de la liste (les sauvegardes gardent son rang) et doit se distinguer des autres, du sable et de la peau, de jour comme de nuit.

### Fichiers

```text
art/fighters/<apparence>.aseprite         source (une par apparence)
assets/fighters/<calque>/<variante>.png   teinté
assets/fighters/<calque>/<variante>_detail.png   non teinté, facultatif
```

La variante d'un calque est la clé de la classe pour une apparence de classe (`gladiateur`), la carrure pour l'apparence commune (`build` dans `data/fighter.ron`, `average` pour l'instant), et la forme pour les cheveux (`hair`). Exemples : `assets/fighters/head/average.png`, `assets/fighters/head/average_detail.png` (les yeux), `assets/fighters/hair/long.png`, `assets/fighters/shield/gladiateur.png`.

Les calques de l'apparence commune sont **provisoires** : des formes simples en gris clair (carrure `average`, cheveux `short` et `long`), générées par un script en attendant les vrais dessins, qui les remplacent sous les mêmes noms. Ceux du gladiateur, du maître du terrain, du chasseur, du rétiaire et du pugiliste sont dessinés par `art/scripts/draw_gladiator.lua`, `art/scripts/draw_maitre_terrain.lua`, `art/scripts/draw_chasseur.lua`, `art/scripts/draw_retiaire.lua` et `art/scripts/draw_pugiliste.lua` (voir « Aseprite »), des bases à reprendre à la main.

### Personnages uniques

Un personnage unique est dessiné à la main, sans calques générés ni teintes :

- Même case (32 × 32 px), même orientation, mêmes 4 animations, même feuille de 128 × 128 px que les autres. Il peut ajouter ses propres animations en lignes supplémentaires, une fois que le jeu lira les animations depuis `data/`.
- Fichiers : `art/uniques/<nom>.aseprite` et `assets/uniques/<nom>.png`, une seule feuille exportée avec tous les calques visibles.
- Dans `lanista_core`, son `Appearance` vaut `Unique(<nom>)` au lieu des indices de forme et de teinte ; `lanista` dessine alors cette feuille seule. Blessures et équipement restent des calques par-dessus, comme pour les autres.

## Arènes

Le décor d'un combat (`crates/lanista/src/arena_scene.rs`) dépend de son colisée et de son enjeu (`Setting`) :

- le **continent** donne les couleurs : sable, pierre, bois, bannières et habits de la foule ;
- le **prestige** donne la construction : en bois, aux gradins clairsemés, au prestige 1 ; en pierre, pleine et pavoisée, à partir du prestige 2 (`STONE_PRESTIGE`) ;
- un **combat de titre** se joue la nuit, aux torches, bannières dehors même dans un petit colisée. La nuit n'a pas de dessins à elle : le jeu assombrit le décor (`NIGHT`) et pose les torches et leur lumière ; les combattants gardent leurs couleurs.

Une planche par continent et par construction, `assets/arenas/<continent>_<wood|stone>.png` (sources dans `art/arenas/`), de **160 × 712 px**. Tout s'y répète sur 160 px (8 m), bord à bord, sauf les pièces du bas ; les places sont les constantes en tête d'`arena_scene.rs` :

| Place (x, y) | Taille | Dessin |
| --- | --- | --- |
| 0, 0 | 160 × 160 | sable ; ses taches restent discrètes, sinon la répétition se voit |
| 0, 160 | 160 × 160 | sable profond, qui ralentit : ses vaguelettes le font reconnaître sans la couleur |
| 0, 320 | 160 × 36 | mur du fond, vu de face, son faîte sur les 6 premiers pixels |
| 0, 356 | 160 × 10 | faîte du mur de devant |
| 0, 366 | 160 × 15, 4 fois | rangées de gradins au-dessus du sol, l'arène en bas |
| 0, 426 | 160 × 15, 4 fois | rangées en dessous, l'arène en haut |
| 0, 486 | 15 × 160, 4 fois | rangées à gauche, l'arène à droite |
| 60, 486 | 15 × 160, 4 fois | rangées à droite, l'arène à gauche |
| 120, 486 | 10 × 160 | faîte des murs de côté |
| 130, 486 et 145, 486 | 15 × 15 | escaliers des rangées du haut et du bas, puis des côtés |
| 0, 646 | 56 × 66 | pilier de 1,2 m de rayon, son centre en (24, 38), son ombre comprise |
| 56, 646 | 40 × 36 | porte dans le mur du fond |
| 56, 682 | 40 × 12 | porte dans le mur de devant, vue d'en haut |
| 96, 646 | 14 × 23 | bannière |

Une pièce ne déborde jamais sur sa voisine. Communs à toutes les arènes : `shadow.png` (32 × 32 px, l'ombre d'un combattant debout, dans sa case), `torch.png` (4 images de 12 × 24 px) et `glow.png` (200 × 200 px, la lumière d'une torche).

Le sol prend la taille de l'arène (`arenas` et `melee` dans `data/combat.ron` : 20 × 20 m, 8 × 6 m, environ 24,5 m de côté dans une mêlée à 20). Les gradins vont jusqu'au bord de l'écran, de plus en plus sombres.

Première version par `art/scripts/draw_arenas.lua` (`Aseprite.exe -b --script art/scripts/draw_arenas.lua`), qui remplace toutes les sources et tous les PNG. Un nouveau continent est une entrée de `CONTINENTS`. Une planche reprise à la main s'exporte par File > Export As.

## Effets

- Tache de sang : 1,4 m de diamètre, environ **28 × 28 px**. Le jeu la fait grandir.
- Projectiles et sorts : cases de 16 × 16 ou 32 × 32 px, même échelle.
- Filet du rétiaire (`assets/effects/net.png`, source `art/effects/net.aseprite`) : deux cases de **32 × 32 px** côte à côte, ouvert en vol, puis retombé sur un combattant ; le jeu dessine la seconde par-dessus la cible retenue, donc les mailles restent ouvertes. Première version par `art/scripts/draw_net.lua` (`Aseprite.exe -b --script art/scripts/draw_net.lua`), qui remplace la source et le PNG.
- Mine au sol : 0,6 m de diamètre (`radius` de `mines` dans `data/combat.ron`), soit une case de **16 × 16 px**, en deux images : posée, puis armée. Le jeu la dessine pour l'instant en cercles. Son explosion : 3 m de diamètre (`blast_radius`), soit **64 × 64 px**, à venir.

## Interface

- L'interface (egui) est conçue pour 800 px de haut et agrandie au-delà ; icônes de 16 ou 32 px.
- Portraits des combattants (`crates/lanista/src/portrait.rs`) : les dessins du combat, sur un carré de bois clair, agrandis d'un facteur entier. En entier et animés au repos : ×5 sur la fiche, ×3 sur les cartes de la liste et du marché (à 800 px de haut). En buste et immobiles dans les lignes du marché, ×2 : le jeu y montre le haut de l'image de repos, environ 20 px de large centrés dans la case, donc la tête et les épaules doivent y tenir.
- Polices : TTF ou OTF.
- Cadres (`assets/ui/`, `wood.png` pour les fenêtres du combat, `parchment.png` pour le journal) : PNG découpé en 9 (« 9-slice ») de **24 × 24 px**, bordure de **8 px** de chaque côté (`theme::FRAME_BORDER`). Les coins gardent leur taille ; les bords et le centre sont étirés, donc un bord ne doit varier que perpendiculairement à sa longueur, et le centre rester uni.
- Plaque des étiquettes (`assets/ui/plaque.png`) : même découpe en 9, **16 × 16 px**, bordure de **4 px** (`theme::PLAQUE_BORDER`), sans couleur : une seule plaque sombre, incrustée dans le bois, pour toutes les étiquettes.
- Carte du monde (`assets/ui/world_west.png`, `world_east.png`) : pas dessinée à la main, mais tirée des contours Natural Earth par `cargo run --release -p tools --bin world_map` ; deux carrés de **2048 × 2048 px**, le monde de -180° à 0° puis de 0° à 180° de longitude, de 90° N à 90° S, en projection équirectangulaire, mer transparente. Les couleurs des terres et des côtes sont dans l'outil.
- Icônes des étiquettes (`assets/ui/icons.png`) : un atlas de cases de **16 × 16 px**, **8 par rangée**, fond transparent, affichées à un point par pixel. C'est l'icône qui porte la couleur (laurier vert, goutte rouge…), pas la plaque. L'ordre des cases est celui de `theme::Icon`, rangée par rangée : origine, main, classe, configuration, renommée, niveau, prestige, arène ; victoire, défaite, nul, abandon, mort, retraite, bourse (vendu, prime), libéré ; blessure, séquelle, maladie, en forme, soins, sans armure, exception (« ! »), faute d'argent ; repos, entraînement, combat, arrivé récemment, hausse ▲, baisse ▼, argent, couronne du champion ; en vente, invendable, effectif complet, allié, titre. Une icône ajoutée prend la case suivante et une variante de `theme::Icon` à la même place. Dans Aseprite : *File › Export Sprite Sheet*, *By Rows*, 8 colonnes, sans marge ni espacement, échelle 1×.

## Sons

- Effets en WAV, musique en OGG (jouée en boucle), 44,1 kHz.

## Aseprite

### Créer le fichier

Les scripts sont dans `art/scripts/` ; les copier avec `fighter_looks.lua` dans le dossier des scripts d'Aseprite (File > Scripts > Open Scripts Folder). Ils retiennent le dossier du dépôt dans `lanista_root.txt`, à côté d'eux.

Le script `fighter_template.lua` crée ce fichier pour une apparence (`art/fighters/<apparence>.aseprite`, `average` ou une clé de classe) : images, tags, durées et calques de l'apparence comme ci-dessous, remplis avec les dessins déjà présents dans `assets/fighters/` (la tête et les cheveux sur la première image seulement), la palette `art/palette.gpl` si elle existe, et un calque verrouillé `_guide` (centre de la case et cercle de 1 m) que l'exportation ignore, comme tout calque dont le nom commence par `_`. À faire à la main sinon :

- Nouveau sprite de 32 × 32 px, mode de couleur RGBA, fond transparent.
- Charger la palette du jeu (Palette > Load Palette).
- Un calque par partie, nommé comme dans le tableau des calques (`leg_back`, `arm_back`, `body`, `leg_front`, `head`, `hair`, `arm_front`), plus un calque `_detail` à côté de chaque partie qui en a.
- 16 images ; un tag par animation (`idle` images 1 à 4, `move` 5 à 8, `attack` 9 à 12, `death` 13 à 16), et 20 avec le lancer (`throw` 17 à 20).
- Utiliser le papier calque (Onion Skin) pour animer.

Dessiner d'abord un personnage complet, puis le répartir en calques à la place des calques provisoires de `assets/fighters/` (même grille, mêmes noms) et créer les variantes.

Pour le gladiateur, `draw_gladiator.lua` dessine une première version sur le `gladiateur.aseprite` ouvert (créé par le gabarit avec l'apparence `gladiateur`) : les 16 images, le corps suivant les mouvements de la tête de `head_frames` (en mort, tout le corps tourne autour du cou comme la tête), les calques de tête sur la première image. Il remplace ce que ses calques contiennent (Ctrl+Z annule).

`draw_maitre_terrain.lua` fait de même pour le maître du terrain sur `maitre-terrain.aseprite` (gabarit avec l'apparence `maitre-terrain`) ; la cape s'envole un peu en arrière quand il marche et lance. Sans l'interface : `Aseprite.exe -b art/fighters/maitre-terrain.aseprite --script-param save=yes --script art/scripts/draw_maitre_terrain.lua`, puis `export_fighter.lua`.

`draw_chasseur.lua` fait de même pour le chasseur sur `chasseur.aseprite` (gabarit avec l'apparence `chasseur`, qui crée les 20 images) : les deux arcs, chacun sur son calque, la corde tendue jusqu'à la main arrière et la flèche encochée pendant l'attaque, le piège dans la main puis en vol pendant le lancer. Sans l'interface : `Aseprite.exe -b art/fighters/chasseur.aseprite --script-param save=yes --script art/scripts/draw_chasseur.lua`, puis `export_fighter.lua`.

`draw_retiaire.lua` fait de même pour le rétiaire sur `retiaire.aseprite` (gabarit avec l'apparence `retiaire`, 20 images), sans toucher aux cheveux, communs à toutes les apparences. Sans l'interface : `Aseprite.exe -b art/fighters/retiaire.aseprite --script-param save=yes --script art/scripts/draw_retiaire.lua`, puis `export_fighter.lua`.

`draw_pugiliste.lua` fait de même pour le pugiliste sur `pugiliste.aseprite` (gabarit avec l'apparence `pugiliste`, 20 images). Sans l'interface : `Aseprite.exe -b art/fighters/pugiliste.aseprite --script-param save=yes --script art/scripts/draw_pugiliste.lua`, puis `export_fighter.lua`.

### Exporter

Le script `art/scripts/export_fighter.lua` exporte d'un coup le fichier ouvert, apparence tirée du nom du fichier : chaque calque vers `assets/fighters/<calque>/<apparence>.png`, chaque calque `_detail` non vide vers `<apparence>_detail.png` (un calque de détail vidé supprime l'ancien fichier), les calques de tête depuis la première image, les cheveux sous leur forme (retenue sur le calque `hair` par `fighter_template.lua`). Il exporte des feuilles de 5 lignes pour un fichier de 20 images, et refuse un fichier dont le nombre d'images ne va pas avec `throws` dans `fighter_looks.lua`. Il ignore les calques dont le nom commence par `_` et signale ceux qu'il ne connaît pas ou qui sont vides. À la main sinon, File > Export Sprite Sheet, une exportation par calque :

- Layout : Sheet Type « By Rows », Constraints « Fixed # of Columns » = 4.
- Sprite : Layers = le calque à exporter ; Frames = toutes.
- Borders : tout à 0 (pas de marge ni d'espacement entre les images).
- Output : Output File = `assets/fighters/<calque>/<variante>.png` ; décocher JSON Data.

Pour la tête et les cheveux, exporter seulement la première image des calques `head` et `hair` (File > Export As, Frames = 1).

## Agrandissement

Le combat en grand est agrandi d'un facteur entier, le plus grand qui montre les combattants encore debout entre les panneaux (`lanista::fight_camera`) : une fois la caméra posée, chaque pixel d'un dessin couvre le même nombre de pixels d'écran. Un duel sur 20 m va de ×2, de loin, à ×3, au contact, sur un écran de 800 px de haut (Steam Deck), et de ×2 à ×4 en 1080p ; une mêlée à 20 part de ×1. Le reste de l'écran montre plus de gradins. Un écran trop petit pour montrer l'arène à ×1 la réduit sans facteur entier, comme les vignettes de la vue multi-combats. Cela ne change rien aux dessins.
