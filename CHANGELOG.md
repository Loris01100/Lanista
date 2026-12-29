# Journal des changements

Généré par [git-cliff](https://git-cliff.org) depuis les messages de commit (`cliff.toml`), une section par jalon de phase. Ne pas modifier à la main : `uvx git-cliff -o CHANGELOG.md`.

## En cours

### Fonctionnalités

- fluent-bundle porte les textes du joueur (assets/lang/fr.ftl), en commençant par le nom et l'état d'un combattant
- player-facing text now uses Fluent keys (assets/lang/fr.ftl), with a test that verifies each key
- design data names (classes, colosseums, cultures, club names) now come from Fluent keys, with 'de' elision moved to fr.ftl
- the player picks the game's language in the general menu, kept in language.txt beside the saves; key tests cover every language
- lanista_py exposes the learning environment (reset, step) of lanista_core::learning, built as an abi3 wheel
- Gymnasium wrapper (DuelEnv) around lanista_py's Environment, with parallel duels through vector_env, and the over getter to tell an ended fight from the time limit
- the learning environment's observation covers stats, form, injuries, illness, personality, morale, refused equipment, class, the arena, spell cooldowns and the 4 nearest opponents and allies; spells aim at the nearest opponent
- fights played in the learning environment can be reviewed (Environment.log, review in lanista_env.py), and a test checks that waiting out the clock costs both fighters
- PPO training with Stable-Baselines3 (python/train.py), duel then melee, against snapshots of the model and the utility AI; the learning environment plays melees, lets the utility AI decide for a fighter and gives -1 as soon as a fighter is out
- one learned model per class (python/train.py <class>), exported to ONNX by python/export.py as a lightly trained recruit model and the most advanced veteran model, versioned in assets/ai/ and checked against the learning environment with tract
- the learning environment's duel is a career duel, two generated fighters on a drawn arena kind (CareerFighter::duel_arena, shared with the game's duels), instead of the bare standard duel
- the learned AI plays in the game (lanista_core::learned): export.py writes each model's network as JSON, played with libm so fights replay the same everywhere, recruit or veteran model by fights fought, and the utility AI when a network is missing
- each colosseum keeps its honours, every reign with its club, defenses and how it ended
- training curves in TensorBoard (python/models/<class>/logs/), with the win rate against the utility AI measured at each snapshot
- hits land on a body part, cuts sever only the part hit
- per-spell accuracy and a sure cut from the second hit on a target
- lasting effects, bleeding per body part and stacking accuracy drops
- an auto attack per weapon type, struck once no spell is affordable
- two loadouts per class, shield and second weapon, ambidexterity, chosen each week
- ease with each loadout, drawn for recruits, weakening below comfortable, growing with fights
- only the armour can be refused, never the weapons
- floor elements, spells with several costs, gathering and throwing
- mines laid at the target's feet, armed then blasting on contact, avoided by the utility AI
- gladiator and field master classes, blows sharing one hit roll, two mines for the double dagger, bleeding in the stat model
- stage names for fighters by culture, unique among those in activity, origin on the sheet
- three save slots, confirmation before a new game, a load or overwriting a slot
- week journal and fight summaries saved, fights rebuilt from their seed to watch again
- the player's club has a name, chosen or drawn in a culture of its continent
- sound volumes kept in settings.txt next to the language
- options window with language, volumes, full screen and interface size, kept in settings.txt
- panics written to crash.txt in the saves folder
- hit points, mana and endurance shown bottom left of the combat screen
- body map of hit points lost per part under each fighter's gauges
- injuries carried into the fight marked on the body map, detail on hover
- aseprite script creating a fighter build's source file from the layout of Formats_graphiques
- aseprite script creating a fighter build's source file from the layout of Formats_graphiques
- add short.png for sprite
- one look per class, the gladiator drawn by an aseprite script, weapons drawn by loadout
- export in .png for gladiateur
- slimmer market, a fighter's details on his sheet
- roster shows the week in a few words, planned on the fighter's sheet
- fighter's win, loss and draw record on the roster and the sheet
- market filters by age, fame, wins and win rate
- options laid over the screen in graphics, audio and language tabs
- audio volumes shown in percent
- main menu at launch with continue, load and new game, saving moved to a game window
- pause menu on escape during fights, holding the options
- challenges from rival clubs removed, only the player's own challenges remain
- the fight screen lists each fighter's spells, their cost and whether they are ready
- the week's news read as a newspaper, the Acta Diurna, with sections, headlines and past weeks grouped
- the fight screen shows a timer counting down to the fight's time limit
- the fighter sheet drawn with tags and bars instead of sentences, its history in weekly cards
- the fight summary laid out in coloured cards, two side by side, the fighters face to face stat by stat
- the fight summary laid out in coloured cards, two side by side, the fighters face to face stat by stat
- the colosseums view split into colosseums and rival clubs tabs, each colosseum in a card with tags, the clubs in a table, the ranking without the club repeated in the name
- the staff view as a card per post side by side, what each one brings as tags, the candidates in green where better than the holder and red where worse
- the staff view as a card per post side by side, what each one brings as tags, the candidates in green where better than the holder and red where worse
- the staff view as one post at a time in tabs, what each one brings as tags, the candidates in green where better than the holder and red where worse
- the fighter list as a card per fighter, form, morale and fame as coloured bars, health and the week as tags, the former fighters folded below
- a Roman calendar on the general menu, the season's year ab Urbe condita in Roman numerals and its weeks coloured by phase, the Acta Diurna in its own view as a parchment page read one issue at a time
- the fight's result as the club's verdict, victory in green or defeat in red, then who won, the opponent told as such, and how each loser went out in a sentence
- the fight summary ends with the Elo ranking of each colosseum the club fought in, the top and the ranks around the club's fighters, each with the places and Elo won or lost in the week
- each hit shows its damage over its target, a miss, a wound or a fall rising and fading, a feed under the timer tells the fight's last moments in sentences, and the gauges tell what still lasts on each fighter, stunned, bleeding or blinded
- a temperament replaces the four personality gauges, two hidden axes (boldness, ego) drawn around it, each temperament with its trade-off on fame, morale losses and injuries, the berserker fearless and pressing harder when hurt, the proud never giving up against a weaker opponent; the sheet tells the temperament in a sentence, the stat model is recalibrated, the placeholder learned models are retrained for the new observation, and a rival club keeps next week's upkeep before paying for care
- temperaments balanced over whole careers with the new 	emperaments tool: morale swings both ways, boldness centres drawn in, the reckless and the berserker paid in fame, the proud only halving its surrender threshold against a weaker opponent; the stat model ranks the loser's death by surrender threshold and calibrates over every boldness and ego; clubs are ruined below 1750 to keep their bankruptcies with fewer deaths, and the two weeks of upkeep kept by rival clubs are dropped, as they stopped every bankruptcy
- fighters draw 0 to 2 traits for life, the workaholic gaining more from training and sulking at rest, the nonchalant enjoying rest and worn by training, the vain lifted by great colosseums and title fights and sulking in small ones; the sheet and the recruiter tell them, and the temperaments tool tallies careers by trait
- spiteful, superstitious and pack leader traits: the spiteful fights harder in a duel against whoever beat it until it wins one back, the superstitious on the floor of its first win and sulks when its loadout changes, the pack leader lifts its club's morale every week; the sheet tells grudges and lucky floors
- every fighter gets a number of its own as it comes into the world, which grudges follow; the spiteful, the superstitious and the pack leader are also earned for life, after 4 duels lost to the same fighter, 5 duels won in a row on the same floor, 25 wins in a career; the fighter's week tells the trait earned
- rival clubs mind their fighters' traits, seeking revenge then the lucky floor, resting a workaholic only below half their form threshold and keeping a superstitious one's loadout, two outsiders with a grudge paired before the Elo order; melees count for the vain, the spiteful and the superstitious, the winner having beaten all the others, a spiteful fighter hunting its grudges first
- a spiteful fighter of the club meets first the one it bears a grudge against when both are registered in the colosseum, rival clubs rest a nonchalant fighter rather than train it; the fighter's week tells the grudges kept and the revenges taken, and the challenge list marks the revenges to take
- a fight names the fighters outside the club by name and class, and its gauges and summary tell each fighter's Elo in the colosseum
- a club's fighter meets the registered fighter closest to it in Elo instead of one at random, so well-ranked fighters meet well-ranked ones
- a title's defense deadline, the week it was taken and the defense alert tell the season and the week within it rather than the week since the start
- the club's fighters are under contract: a weekly wage on top of the upkeep, asked from their value and ego, for two more seasons; renewed in their last season at their new asked wage unless their morale is too low, else they leave as free agents when the off-season starts; the market shows each contract, the renewal and the wage a fighter would ask
- signing or renewing, the player offers a fighter terms, a wage, a bonus for each duel won and one to four seasons, which it accepts down to a rebate growing with its morale, counting the bonus at its own share of fights won; a refused renewal costs morale; the wages fall to 1% of the value, the career tool showing 2% left an average fighter's club with nothing
- the « Semaine suivante » button moves to the end of the top bar, in bronze, so the week is played from any view rather than only from the menu
- each alert of the general menu is a link to where the player acts on it: the fighter's sheet, the market's own fighters or free agents, the rival club's page
- a navigation history: « Retour », now at the start of the top bar and on the mouse's back button, goes back view by view; last week's free agents leave it
- « ← » and « → » at the start of the top bar, and the mouse's back and forward buttons, go through the navigation history as in a browser; « Retour » and « Suivant » show on hover, the arrows are painted, the font having none
- the market's free agents and rival fighters sort by a click on a column's title (age, fame, wins, estimated value, asked wage), highest first then reversed, a painted arrow marking the sorted column
- a rival club's offer for one of the club's fighters can be refused, « Refuser » beside « Accepter », which takes it off the market and the alerts at once
- the sheet of a free agent or rival fighter compares it stat by stat with a club fighter picked under « Comparer avec », face to face as in a fight's summary, the outsider's bar reaching the middle of the recruiter's range
- hovering a health tag tells what it takes off the stats and for how long, the cap of all injuries together, and for an illness the slower rest and the risk of fighting
- fighters are born without traits and earn them all in their career, the workaholic after weeks of training in a row, the nonchalant after weeks in a row of rest it did not need, the vain after many fights on great stages
- the engine's setup_ui also receives the assets, so a font loaded with Assets::load_font can be given to egui
- Africa and Oceania each get a second free prestige-1 colosseum, Great Zimbabwe and Rapa Nui
- an encyclopedia button in the club's top bar opens the game's wiki view, empty for now
- the encyclopedia, laid out as a civilopedia, with pages for classes and weapons
- the shield gets its encyclopedia page, and loadouts are called configurations there
- the encyclopedia shows one configuration of a class at a time, picked by tabs
- the encyclopedia gets colosseums and calculations pages, the formulas with the design data's figures
- signing and renewing open a negotiation window with sliders, the fighter's reaction and the cost
- fighters keep a tie with each club they were in, loyalty and grudges weigh on moves
- training can focus on one stat, which progresses more often while the others progress less
- the fighter sheet shows the colosseum's arena and the likely opponent with its stat ranges before the fight
- a fighter giving up must run out through the arena's door, still hit until through it
- the week cannot be played without a fighter, a window sends the player to the market
- le chasseur, arc lourd ou léger, tir précis, pluie de flèches et piège à ours
- the hunter's bow takes both hands, the light bow shoots at half the heavy bow's power
- each continent offers its own element to gather, obsidian bleeds, kelp holds and poisons, jade ignores shields
- the encyclopedia shows each colosseum's floor element and how it hits when thrown
- arenas get a second door opposite the first, a fighter giving up runs for the nearest
- keep the last three autosaves, and test the size of a ten-season save
- present the fighters before each fight: class, loadout, Elo, season and career records, armour refused
- fighters walk in from the door and are shown in turn with their card and stats before a fight, cutscenes can be turned off in the options
- fighters walk in from the door and are shown in turn with their card before a fight, cutscenes can be turned off in the options
- show a duel's fatal blow slowed down, then replayed close on the killer and mirrored on the victim
- choose in the options which cutscenes play, the fighters' entrance and the fatal blow apart
- open the fighters' presentation from a button during the fights instead of before each one
- lay the combat view out like a broadcast, a scoreboard on top, a sheet per fighter on each side, the feed under the arena and the result over it
- give each fighter standing orders, set from the roster card or for the whole club, kept in the save, the sheet changing only this week unless made the orders
- warn the player, in the menu's alerts, beside the next week button and on the roster card, of a fighter whose week the club's money will not pay for
- show each title's deadline on the champion's roster card, with a box to defend it or let it go, kept in its orders and told by the menu's alert
- let the player pick the club's first fighter among one free agent of each class, the others staying on the market
- show the whole sheet of a fighter out of the club, with what the recruiter does not see hidden, and the starters' exact stats before picking one
- give the interface roman capitals for titles (Cinzel) and Alegreya for text, embedded in the theme with egui's fonts as fallbacks
- frame the newspaper in parchment and the combat windows in wood, drawn from 9-slice textures by reesch's NineSlice
- draw a bronze greek key in code in place of the horizontal separators, the vertical ones kept as egui's
- maitre terrain appearance
- hunter appearance
- tags on one inset plaque with a pixel-art icon in place of the coloured fills
- batch plays every loadout in every arena and floor, and fails out of balance
- ranged fighters back away from melee while their spells cool down
- first class tuning, every class between 45 and 55 %
- fleeing fighters are rarely killed and the player orders when to give up
- add the ludus's plots, buildings and parcels, paid when decided and upkept each week
- add the ludus tab, named after the club's culture, to build, demolish and buy parcels
- show each ludus family's standing buildings toward its specialty
- alert in the menu when a ludus construction is finished
- count the ludus's moves and upkeep in the forecast cash
- lay out the ludus view as a plan of tiles beside the chosen plot's card
- lay out the ludus plan three tiles to a row
- cap each club's ludus at twelve plots
- start each ludus with one plot and sell only the parcels next to the club's plots
- lay out the fighter sheet in three columns with a forecast of the week and keyboard shortcuts
- lay out the market in three columns with the picked fighter's card and the week's moves below
- redraw the market as full-width clickable rows with a scouting card in bands, closer to the mockup
- draw the market's rows, tabs and record at fixed places, add search, class and observed filters
- fighters travel between continents a week at a time, and a world map sends them to its colosseums
- draw the world map over the whole view, from real outlines and coordinates
- make ludus buildings act on training, care, rest, morale and upkeep
- give ludus specialty titles their effects and let the rival clubs build their own ludus
- add hold and step one decision, slow motion on deaths, severs and knock-outs, and hints on lasting effects in the combat screen
- travelling costs form, so a fighter arrives abroad tired
- add a 'same plan' button and a window that stops the week for a hurt fighter entered in a fight or a contract ending
- add the English translation, a text size option and shapes beside colour-only signs
- reload data/ files on change and add a debug console in debug builds
- batch flags loadouts out of range, lopsided within a class and twin loadouts (Closes #45)
- read the learning rewards' weights from data/learning.ron (Closes #59)

### Corrections

- a melee with an unknown entry begins nobody's week
- everyone ages at the start of the off-season, whenever they arrived
- assets and data found next to the executable when launched from elsewhere
- club top bar wraps, message on its own line, options under the bar
- club top bar wraps, message on its own line, options under the bar, roster week choices wrap
- roster week choices wrap within the screen width
- interface size option scales the ui again
- the anatomy counts the hit points lost to bleeding and mine
- a fearful fighter backs away only with room to get out of reach, and strikes with its weapon when no affordable spell is of use
- the fighter list show if the form and morale are good or no with colors and renomee as tag
- painted arrows for the places won or lost in the ranking recap, and guillemets on the newspaper's buttons, the game's font having neither triangle
- the club's fighters on the market keep their moves on one row, a wrapped row in a grid's cell broke after each letter, and the moves' column has its title
- the ranking recap finds a fighter signed during the week where it fights now, no longer new with its whole Elo counted as the week's gain
- the stat bars of the fighter's sheet fill against the world's best active fighter for each stat, the same scale for everyone, which their hover tells
- the encyclopedia shows chances in percent instead of raw weights
- continents read 'dans les Amériques' in sentences, plurals for fighters and stats, unused texts removed
- consistent wording for win prizes and bonuses, abilities, the showman profile, the narrow arena, stuns and dates
- combat texts filed under the combat screen, clearer new game and staff wording, shared injury texts, consistent typography
- combat texts filed under the combat screen, clearer wording, shared injury texts, consistent typography, de elided before a silent h
- dates read 'la saison …' in every sentence, reigns 'de la … à la …'
- a fighter who lost a limb and died is told dead in the fight result, 'dégât' singular for 0 and 1, refusal names 'votre club'
- a fighter out of the club meets only one club fighter a week in a title fight or a challenge, the others rest
- a NaN volume in a hand-edited settings file is ignored
- a fighter fights at most once a week, outsider title defenses settled before the week and their fighters kept out of other fights
- the standard duel is fought on a floor of a random element, so two field masters always have something to throw
- keep each sentence of the fight's result on one line beside the controls
- stack the other fights' thumbnails in the bottom left corner so the club's sheet starts at the top
- put the fight's feed above the controls as they are laid out, so it no longer covers the presentation button
- start the fatal blow's slow motion and its replays a real second before the death instead of seven, the swing itself only starting on the death's tick
- play as many season-opening melees per colosseum as it takes for everyone registered to fight, of even sizes and twenty at most, the club's fighters together in the first
- the interface fits from 75 to 200 %, the top bar in two rows and the fight's windows kept at 100 %
- plain separators in place of the Greek key borders
- keep each ludus catalog row as tall as its text
- call the fighter's tie to the club loyalty on the sheet
- size the market's rows from the font and line up the card's stat bands
- shrink the market's text and widgets to the mockup's sizes so its columns hold more
- cap the market's name column and widen the other columns into the room left
- cancel the tests from a separate job, so a failed lint shows as failed rather than cancelled
- update serde_json and url past their security advisories
- save the CI cache only on pushes, so a cancelled pull request run cannot leave a half-built one
- translate the same plan and week blocker texts added on develop

### Performances

- colosseum odds computed once a week, market standings only for free agents on the market, one ranking sort in in_danger
- a fighter gone elsewhere leaves only where it went, saves 58 % smaller
- measure the save's size and write it as compact JSON (Closes #65)

### Refactorisation

- split combat.rs, state.rs and club_screen.rs into topic modules and move their tests out
- drop the GameState::entry_fee passthrough, reesch's unused re-exports and the onnx result alias
- drop GameState::start, new games and their tests found the club and sign its first starter

### Documentation

- state French as the reference language in the roadmap's architecture principles
- update for class training
- design of the gladiator and terrain master classes
- classes answers (auto attack, bleeding, guillotine, configurations, costs)
- classes answers (configuration ease, thrown elements, mines)
- classes answers (shield, ambidexterity, refused armour only, bleeding, elements, mines)
- implementation plan for the gladiator and terrain master classes
- split the roadmap per phase and slim AGENTS.md down to rules
- final art and sound listed in phase 9, who makes them left open
- bring the design plan, roadmap and classes doc in line with the game
- add the ludus to the design plan, plots holding up to three copies of a building with diminishing returns, bought parcels and specialty titles per building family
- add phase 7 bis, the ludus, to the roadmap, and the ludus rules to the design plan
- name the ludus screen after the club's culture and give buildings names shared by every culture
- relicense the code under MIT or Apache-2.0, rename crates in the docs, add the roadmap's current state
- bring the roadmap, README and AGENTS.md up to date with the code and give /pr a template

### Tests

- check that the theme's font has a glyph for every character of every language file and of the clubs' drawn names
- check that every key of fr.ftl exists in every other language's file
- every club view drawn once, headless, to cover the screens
- ego and morale in contract terms, draws in the win rate, and bleeding healing weeks
- start the receipts test after the season opening and pick a market test seed whose fighter lives through it
- build on the club's starting plot in the unpaid-week test, since plot 0 is no longer owned
- move the phase 6 bis milestone to seed 3 now that travel tires fighters
- cover the ludus parcel neighbours on a wider plan and the renowned and doctors titles, caught by cargo mutants
- bench ten seasons of weeks and one week before and after them

## phase-6 (2026-10-21)

### Fonctionnalités

- arena kinds slow, block shots or cramp the fight, one stat model per arena
- fighters may refuse armour or weapon for fame
- melee arena, pacts between fighters and walls closing in
- career melees, only the last one standing wins
- the season opens with a melee in every colosseum
- random tinted layered looks for every fighter
- watch the week's fights together, one big and the others as thumbnails
- melee benchmarks, reference snapshots and the phase 6 milestone
- melee fighters who deal too little damage are out every 15 seconds
- the least damaging melee fighters are out every 15 seconds, down to a final duel*
- a severed limb is lost for good, with its own maluses, and left undrawn on screen
- a fighter who loses a second arm or a second leg retires at once
- mana and endurance recover in fights, whole-factor pixel scaling, doc fixes
- fighters gain a few stats at the season's end from their yearly record
- remove the patron, money comes only from the fighters
- forty rival clubs drawn from the world's cultures, named by data/names.ron
- colosseums on five continents, a home continent and the journey abroad
- ruined clubs close, new ones are founded at the off-season, and a world news feed
- rival clubs' relations with the player's club, their reasons and their standing
- a rival club declares a rivalry, whose fights bring more receipts and fame
- in a melee, a rival club's fighters go for the player's first
- a club's standing makes its fighters more or less willing to ally with the player's in a melee
- a melee pays money and fame by place alone, the same for every fighter
- a melee pays its first twelve places, the twelfth at least the entry fee
- spontaneous offer and fighter not at sell, filter by coliseum and coliseum tiers
- trainer, veteran, and showman profiles—each evaluating the fighters in their own way

### Corrections

- a fighter who joins a club stays half a season before being sold again

### Documentation

- roadmap phase 6 bis, a living world of cosmopolitan clubs and relations
- remove agreement

### Tests

- a milestone in phase 6b—a club becomes a rival over the course of three seasons, while others are in the process of developing or being formed.

## phase-5 (2026-10-17)

### Fonctionnalités

- colosseums with arena type, prestige, residents, Elo ranking and champion (Capua, Rome)
- melee Elo from the elimination order, everyone compared with everyone, K / (n - 1) per pair
- champion titles change hands only in title fights, defended every 4 weeks, champion bonus
- challenges sent to and received from residents, Elo-based acceptance, refusal without fighting costs fame and Elo
- rival clubs with cautious, aggressive and merchant profiles own the residents and play weekly rules
- market with free agents, rookies, buying, selling, releasing and observation ranges
- rival clubs own real rosters, buying by negotiation, selling from a transfer list, prices from stats, fame and record, stats revealed by observation
- add transaction for clubs when their limit of fighter is not reach
- docs : add phase 5 bis, combat accuracy and head injuries lowering accuracy instead of damage
- trainer staff with levels 1 to 5, weekly salary, better training gains and less form lost, personnel view
- doctor and recruiter staff, care keeping fewer weeks and sparing after-effects, more and narrower observation with potential and personality
- statistical model fitted by the calibrate tool, logistic regression on the winner and tables for time limit, death and spectacular hits, resolving fights between rival fighters
- compare tool setting real duels against the statistical model, time limit, stronger, class, death and injury rates within a tolerance, the first fighter's edge in the duel engine shown unchecked
- colosseums, market and staff views in their own modules, sheet of a fighter out of the club and rival club page opened by clicking names
- reviewed death rate, the most determined giving up at 10 % of their HP and half of those brought to 0 HP surviving with a severe wound, model recalibrated; docs : free agents fighting in the colosseums added to phase 5 bis
- combat accuracy, a seventh stat (PRÉ) against the target's speed sets the chance to hit (data/combat.ron), misses logged and shown, AI weighing casts by their chance to hit, model recalibrated, saves v10; fix : a rival club that just sold no longer buys the fighter back
- head injuries lower accuracy instead of melee and ranged attack (10 % for a medium wound, 20 % as an after-effect), model recalibrated
- stun by damage kind (blunt more than cutting, neutral never), raised by head injuries; a stunned fighter stays down unhit, gets up by determination or is knocked out (a defeat alive), and may keep a severe head wound; model draws knock-outs and stuns, recalibrated; compare checks head injuries
- cutting hits stun a third as often as blunt ones but may sever a limb (out of the fight alive, a permanent injury) or the head (mostly on a fatal blow, no survival), CutRules in data/combat.ron; model draws lost limbs and beheadings, recalibrated; compare checks after-effects; fix : a fighter down is no longer pushed by one walking into it
- free agents fight in the colosseums (Contender::FreeAgent), registering where entry is free as managers without money (free_agents profile in data/world.ron), paired with rival fighters and met by the club's, earning Elo, record and fame but no money; free agents who leave the market keep their entry; a fighter's Elo and title follow it to another club or the market (Colosseum::transfer); market shows their standings; saves v11
- rival clubs hire a trainer then a doctor (Rival::staff, rivals::hired_staff: the best level whose salaries they could pay staff_weeks weeks by profile, kept while they could pay half as many; no recruiter), pay salaries weekly, and their fighters train, heal and are cared for at their staff's level, each side's doctor counting after modelled fights and duels; rival club page shows its staff; saves v12
- staff is hired on the market among candidates shared by the club and the rival clubs (GameState::staff_market, staff::Candidate: a level with its own stats and salary drawn around the level's, three per post, staying 2 to 6 weeks, rules in staff.market of data/economy.ron); Staff holds the members hired, StaffMove::Hire takes a candidate, rivals::staff_moves picks the best then cheapest candidate; staff view lists each post's candidates; saves v13
- clubs are poor, modest or rich, with a patron, salaries by roster size and rival behaviour by wealth; rival money hidden; saves v14
- a survivor of the fatal blow falls and lies down alive on screen

### Corrections

- of two fighters striking in the same tick, the faster strikes first, a draw settling equal speeds (combat::cast_order), ending FighterId(0)'s edge; model recalibrated, compare now checks the first fighter's win rate
- rival clubs release fighters from 30 instead of 33, so off-season releases happen

### Documentation

- phase 5 bis takes up staff hired on the market, rival clubs' staff and a reviewed death rate
- roadmap lists opening the code (free game, open-source on GitHub) as an open point: licences, repository updates, contributors

### Tests

- career tool and theme tests, main.rs out of Sonar coverage
- phase 5 milestone, three seasons where titles, rankings and rival markets change without the player

## phase-4 (2026-10-14)

### Fonctionnalités

- GameState and next_week, used by the career screen and tool
- calendar, 30-week seasons with competition, great event and off-season
- club economy, free colosseum and free agents as safety net
- club screen with general menu, fighter list, fighter sheet and fight summary
- versioned JSON saves with migrations, autosave each week, manual save
- at most 3 fighters in activity per club, injury details in the menu alerts

### Corrections

- loading or starting a game rewrites the autosave; phase 4 milestone test
- back button in the standard duel

### Refactorisation

- shared design data, capped personality traits, tests load data/

### Documentation

- add spritesheets creation with asperite
- update docs for unique characters
- phase 4 tagged

### Tests

- save reload proptest and kept save files for migrations

## phase-3 (2026-10-13)

### Fonctionnalités

- form and risk formula
- injuries
- illness
- player-decided care
- personnality, surrender and death
- morale and fame
- progression, potential, age and retirement
- condition as utility AI input
- blood stain on death
- career fighter and career tool
- career screen

## phase-2 (2026-10-13)

### Fonctionnalités

- add fixed-step loop to reesch
- add stack screen to reesch
- egui intergration
- resources management by id
- add animation with spridesheets
- 2D camera and scaling
- input m&k
- first theme egui
- combat screen with fighters, animation
- speed control x0,5, x1, x1,5
- seed choices and move to lanista_core
- jalon verify with seed
- add sound effect

### Corrections

- fixed-steps now ignore not real numbers
- remove unnecessary files
- style_mut only for active themes
- remove duplicate

### Documentation

- mark phase 1 done
- update
- mark phase 2 done

## phase-1 (2026-10-13)

### Fonctionnalités

- basic types, fighter, combattant, jauge, arena
- simulation step by step
- add damage, melee and range
- add data in ron files fort spells and classes
- add rand chacha for ai fight
- add Ai comnbat trait and utility ai
- add logs and snapshot for fight
- add crate too with two binaries
- add sonar scan
- add proptest

### Corrections

- change from french to english for variable,comments and function

### Documentation

- move claude.md into agents.md

## phase-0 (2026-10-12)

### Fonctionnalités

- workspace initialization
- add missing crates 'lanista_core'
- add linter in each crate and src
- add clippy.toml for better code
- add deny.toml
- add githooks pre-commit for fmt mandatory
- add dependabots
- claude.md
- update gitignore
- add gitattributes
- add readme, licence ans some cargo.toml changes
- update claude.md
- update claude.md
- add lanista_py pyo3 prototype
- add prototype 2, marcroquad and egui
- add prototype 3, onnx, new crate for ia onnx

### Documentation

- add conception plan for lanista
- add CLAUDE.md
- add conception plan
- update


