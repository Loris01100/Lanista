# Pistes — ajouts, modifications, suppressions

Version du 8 décembre 2026. Une liste d'idées, pas une décision : rien n'est fait dans le code. Elle complète [Propositions.md](Propositions.md) (29 octobre 2026), dont elle reprend certaines idées.

Repères : **[S]** une session, **[M]** quelques sessions, **[L]** gros chantier. **✗PC** demande le PC des assets ou de l'entraînement de l'IA. Le jeu garde l'utility AI quand un modèle manque, donc même une nouvelle classe peut se coder sans ce PC ; seul l'entraînement attend.

## État au 8 décembre 2026

- Dernier chantier : le voyage entre continents et la carte du monde. Avant : refonte du marché et de la fiche, puis le ludus.
- Phase 7 bis (ludus) à moitié faite : étapes 1 et 3 faites (données, écran). Manquent **l'étape 2 (les effets)**, si bien qu'un bâtiment coûte sans rien rapporter, l'étape 4 (spécialités, commencée) et l'étape 5 (les clubs de l'ordinateur bâtissent).
- Tags manquants : `phase-5-bis`, `phase-6-bis`, puis `phase-7` quand son jalon sera atteint.

## 0. Remise en route et workflow

1. **[S]** AGENTS.md dit encore « commit directly to `main` until the Steam release » : le mettre d'accord avec la règle d'une branche par fonctionnalité. La CI tourne déjà sur `pull_request` ; reste à protéger `main` sur GitHub (PR obligatoire, CI verte).
2. **[S]** Poser les tags `phase-5-bis` et `phase-6-bis`, ou décider que les phases « bis » n'en ont pas.
3. **[S]** Mettre à jour [Propositions.md](Propositions.md) : sa section 7 refuse les installations du ludus à acheter, que la phase 7 bis a faites.
4. **[S]** Une section « En cours / prochaine étape » en tête du README de la feuille de route, pour reprendre le fil après une pause.
5. **[S]** Des issues GitHub par phase, avec des tâches d'une heure.
6. **[M]** Découper les gros fichiers : `club_screen.rs` (4 470 lignes), `state.rs` (3 765), `combat.rs` (3 176).
7. **[S]** Trancher la licence : elle bloque la page Steam, le README public et `deny.toml`.
8. **[S]** Supprimer le tableau des noms provisoires (`gladiator_core` → `lanista_core`…) en renommant dans les docs.

## 1. Finir l'existant

9. **[M]** Ludus, étape 2 : les effets des bâtiments. La priorité de fond.
10. **[M]** Ludus, étapes 4 et 5 : les titres de spécialité, les clubs de l'ordinateur qui bâtissent, puis `calibrate` et `compare`.
11. **[S]** Voyage : un coût et de la fatigue à l'arrivée, les combattants en route visibles sur la carte.
12. **[M]** Phase 6 bis : les profils de club manquants (formateur, vétéran, spectacle).
13. **[S]** Écran de combat : vitesses ×2 et ×4 (`SPEEDS` n'en a que trois), pause et avance d'une décision à la fois.
14. **[S]** Un ralenti d'une seconde sur une mort, un membre tranché ou un K.-O.
15. **[S]** Des infobulles sur les effets en cours (saignement, retenu, précision baissée), qu'on ne lit aujourd'hui que dans le journal.
16. **[S]** « Même plan que la semaine dernière », et des alertes bloquantes avant « Semaine suivante » (blessé inscrit, contrat qui finit).
17. **[S]** Accessibilité : des formes en plus des couleurs (daltonisme), une taille du texte réglable.
18. **[M]** Rechargement à chaud des fichiers RON en debug, pour équilibrer sans relancer.

## 2. Gestion

19. **[L]** Phase 8 : Championnat du monde, Inter-Coliseum, succès, tutoriel.
20. **[M]** Nécropole et panthéon : la mémoire des morts du club et des grands champions du monde.
21. **[S]** Renégociation des contrats à l'intersaison, selon la renommée gagnée et l'ego.
22. **[M]** Préparer un adversaire : revoir ses combats déjà livrés contre les combattants du joueur.
23. **[S]** Sparring entre combattants du club, armes émoussées.
24. **[M]** Un vétéran retraité devient entraîneur ou médecin du club, en réutilisant le personnel déjà en place.
25. **[M]** Des prothèses pour les amputés (crochet, jambe de bois) : une seconde carrière pour un manchot.
26. **[M]** Des événements hebdomadaires à choix : lettre d'un sénateur, épidémie, émeute.
27. **[M]** Paris et combats truqués, avec un risque d'être découvert (renommée, relations).
28. **[L]** Relations entre clubs de l'ordinateur : alliances, débauchage, haines.
29. **[M]** Saisons et climat : la chaleur pèse sur l'endurance, l'hiver ferme certains colisées.
30. **[M]** Faveur politique par continent : un gouverneur qui ouvre ou ferme des portes.

## 3. Combat et spectacle

31. **[M]** *Missio* : la foule décide de la grâce ou de la mort. Garder ces morts rares et les mesurer avec `temperaments`.
32. **[L]** Nouvelles classes : le rétiaire (dégâts perforants) et le pugiliste (contondant) sont faits ; reste un soutien pour le 5 contre 5. À coder ici ; leur entraînement plus tard (✗PC).
33. **[M]** Nouvelles arènes : fosses, eau peu profonde, nuit aux torches.
34. **[L]** *Venatio* : des bêtes (lion, ours) qui combattent avec leur propre utility AI.
35. **[M]** Une arène qui change pendant le combat : une herse qui s'ouvre, une trappe, des bêtes lâchées à mi-combat.
36. **[M]** Combats en équipe à 2 contre 2, une marche vers l'Inter-Coliseum.
37. **[M]** Une jauge de foule qui joue sur le moral pendant le combat.
38. **[S]** Un crieur : un commentaire en direct, généré à partir du journal du combat.
39. **[M]** Un ordre par combat : le joueur crie une consigne une fois (« recule ! »), qui modifie l'IA.

## 4. Modes de jeu et rejouabilité

40. **[S]** Mode Ironman : une seule sauvegarde, pas de retour en arrière.
41. **[M]** Graine de la semaine : tout le monde joue le même monde. Le déterminisme le rend presque gratuit ; un classement Steam plus tard.
42. **[M]** Des replays partageables en une courte chaîne (graine et combattants), qui rejoue le même combat chez un ami.
43. **[M]** Un bac à sable hors campagne : composer deux combattants et regarder. Différent de l'exhibition refusée en campagne.
44. **[M]** Mode « le monde sans moi » : regarder l'histoire défiler en accéléré avec l'*Acta Diurna*, l'outil `temperaments` habillé en mode de jeu.
45. **[L]** Mode carrière d'un seul combattant, en RPG.
46. **[L]** Contrôle direct d'un combattant : le joueur devient une implémentation de `CombatAi` branchée sur les touches.
47. **[L]** Asynchrone : exporter son club comme « fantôme » et affronter celui d'un ami.

## 5. Technique

48. **[M]** Un build web (wasm) pour une démo sur itch.io : macroquad le permet, il faudrait isoler rayon et la lecture des fichiers.
49. **[M]** Mods : un dossier `mods/` qui surcharge `data/`, puis le Workshop Steam.
50. **[S]** Une console de debug en jeu : argent, sauter des semaines, forcer un combat.
51. **[S]** Un proptest de la sauvegarde : sauvegarder puis recharger donne le même état, sur des états tirés au hasard.
52. **[S]** `cargo mutants` sur `economy.rs` ou `ludus.rs`.
53. **[S]** `/ponytail-audit` sur le dépôt pour repérer ce qui peut être supprimé.
54. **[M]** Traduction anglaise : l'infrastructure Fluent est prête, il n'y a que `fr.ftl`. Un vrai gain pour Steam.
55. **[S]** Mesurer le temps d'une semaine sur dix saisons et le surveiller (bench).

## 6. Suppressions possibles

56. Fait : le constructeur gardé pour les tests à côté de `GameState::found` est supprimé.
57. `assets/placeholder/` (des WAV), dès que de vrais sons existent (✗PC).
58. Les sections faites ou obsolètes de [Propositions.md](Propositions.md).
59. Un AGENTS.md plus court, qui renvoie le détail aux docs, comme le prévoit déjà l'accueil des contributeurs.
60. La limite de trois combattants actifs : à questionner une fois les clics réduits (n° 16).

## 7. Plus farfelu

61. **L'oracle** : un augure vend sa prédiction d'un combat. C'est le `StatModel` avec du bruit, plus précis s'il est mieux payé.
62. **Offrandes aux dieux** avant un combat : des présages tirés au sort, un petit effet sur le moral.
63. **Un fantôme hante le ludus** après une mort mal vécue, jusqu'à une cérémonie funéraire payante.
64. **Lignées** : les enfants d'un champion arrivent en recrues quinze saisons plus tard, avec une partie de ses traits.
65. **Lettres à la famille** : le journal intime d'un combattant, généré selon son tempérament et ses blessures.
66. **Révolte** : des combattants au moral trop bas s'enfuient ou se soulèvent, et le joueur gère la crise.
67. **Musique procédurale** en code, qui suit la tension du combat, sans aucun asset.
68. ***Missio* au gyroscope du Steam Deck** : pencher la console pour lever ou baisser le pouce.
69. **Le chat Twitch vote la *missio***, pour les streamers.
70. **Les époques** : l'empire tombe au bout de N saisons, le monde passe aux tournois médiévaux (de nouvelles classes en RON).
71. **Reliques** : l'arme d'un champion mort, exposée au ludus, apporte de la renommée sans toucher à l'égalité matérielle.
72. **Le club « Académie »** : un rival dont les combattants utilisent le modèle le plus entraîné, présenté comme une école scientifique.
73. **Calendrier réel** : les Ides de mars et les Saturnales donnent des événements spéciaux.

## Ordre conseillé

D'abord le n° 1 (AGENTS.md et la protection de `main`), puis le n° 9 (les effets du ludus) sur sa propre branche : finir une phase ouverte plutôt qu'en ouvrir une nouvelle. Ensuite, les n° 13 à 16 pour les sessions courtes.
