# Textes du jeu en français (Fluent : https://projectfluent.org).
# Une variante choisie par une clé anglaise ($role, $side, $stronger…) suit le code ;
# {""} est une variante vide.

## Combattants

stat-hp = PV
stat-melee-attack = AC
stat-ranged-attack = AL
stat-accuracy = PRÉ
stat-speed = VIT
stat-melee-defense = DC
stat-ranged-defense = DL

fighter-name = { $name } ({ $class })
fighter-elo = { $name } · Elo { $elo }
fighter-unnamed = { $class } n° { $number }
fighter-numbered = { $name } { $number }
free-agent-name = { $name } ({ $class }, free agent)
free-agent-unnamed = Free agent n° { $number } ({ $class })
rival-fighter-name = { $name } ({ $class }, { $club })
rival-fighter-unnamed = { $class } n° { $number } ({ $club })
contender-yours = { $fighter } ({ $club })

condition-dead = mort
condition-retired = retraité
condition-sold = vendu
condition-released = libéré
condition-injured = blessé
condition-ill = malade
condition-fit = en forme

temperament-balanced = Équilibré
temperament-balanced-text = Sans excès, dans l'arène comme au dehors.
temperament-reckless = Téméraire
temperament-reckless-text = Presse sans relâche et abandonne très tard. Le public l'adore et sa renommée monte moitié plus vite, mais il meurt plus souvent.
temperament-showman = Cabotin
temperament-showman-text = Garde son coup le plus spectaculaire pour le public. Sa renommée et son moral montent et descendent moitié plus vite.
temperament-methodical = Méthodique
temperament-methodical-text = Se bat sans chercher à plaire au public. Sa renommée bouge lentement, et son moral ne varie que moitié moins.
temperament-survivor = Survivant
temperament-survivor-text = Abandonne tôt, meurt rarement et se blesse moitié moins : il dure. Mais chaque abandon est une défaite qui lui coûte de la renommée.
temperament-berserker = Enragé
temperament-berserker-text = Ne connaît pas la peur et s'acharne d'autant plus qu'il est blessé. Le public l'aime, mais il se blesse plus souvent et trahit volontiers ses alliés de mêlée.
temperament-proud = Orgueilleux
temperament-proud-text = Abandonne deux fois plus tard face à plus faible que lui et gagne vite en renommée. Son moral s'envole ou s'effondre deux fois plus vite au gré des combats.
trait-workaholic = bourreau de travail
trait-workaholic-text = Progresse moitié plus vite à l'entraînement, mais une semaine de repos lui pèse sur le moral.
trait-nonchalant = nonchalant
trait-nonchalant-text = Le repos lui remonte le moral. L'entraînement l'ennuie et le fatigue moitié plus.
trait-vain = vaniteux
trait-vain-text = Un grand colisée ou un combat pour le titre lui remonte le moral, quoi qu'il arrive. Un petit colisée le vexe.
trait-spiteful = rancunier
trait-spiteful-text = Se bat plus fort contre qui l'a battu, jusqu'à prendre sa revanche.
trait-superstitious = superstitieux
trait-superstitious-text = Se bat mieux sur le sol de sa première victoire. Changer ses armes lui pèse sur le moral.
trait-pack-leader = chef de meute
trait-pack-leader-text = Remonte chaque semaine le moral des autres combattants du club.
trait-grudges = Rancune contre { $names }
trait-lucky-floor = Sol fétiche : { $floor }
record = { $wins } V, { $losses } D, { $draws } N
record-wins = { $count } V
record-losses = { $count } D
record-draws = { $count } N

form = Forme
morale = moral
fame = renommée

## Blessures et maladies

location-head = Tête
location-body = Corps
location-arm = Bras { $side ->
        [left] gauche
       *[right] droit
    }
location-arm-dominant = { location-arm } (dominant)
location-leg = Jambe { $side ->
        [left] gauche
       *[right] droite
    }

weeks = { $n ->
        [1] 1 semaine
       *[other] { $n } semaines
    }

injury = { $location } : { $severity ->
        [light] légère
        [medium] moyenne
       *[severe] grave
    }, { $weeks }
injury-permanent = { $location } : séquelle définitive
injury-lost = { $location } : { $leg ->
        [true] perdue
       *[false] perdu
    }

illness = Maladie { $level ->
        [mild] faible
        [moderate] moyenne
       *[severe] sévère
    }, { $weeks }

health-malus = { $stat } -{ $percent } %
injury-effect = { $maluses }, { $permanent ->
        [true] à vie
       *[false] jusqu'à la guérison
    }.
    { wiki-calc-max-malus }
injury-no-effect = Sans effet sur les stats.
illness-effect = Toutes les stats -{ $malus } % jusqu'à la guérison, et une semaine de repos ne rend que { $rest } % de la forme habituelle.
illness-severe-effect = Combattre est déconseillé : cela peut prolonger la maladie.

cut-head = tête tranchée
cut-body = corps tranché
cut-arm = bras { $side ->
        [left] gauche
       *[right] droit
    } tranché
cut-leg = jambe { $side ->
        [left] gauche
       *[right] droite
    } tranchée

## Semaine

activity-rest = Repos
activity-train = Entraînement
activity-fight = Combat à { $place }
activity-title-fight = Combat pour le titre à { $place }
activity-challenge = Défi à { $place }
activity-melee = Mêlée à { $place }
activity-travel = Voyage { $continent }
duty-auto = Alterner combat et entraînement
duty-alternate = Alterner, combats à { $place }
duty-fight = Combattre chaque semaine à { $place }
duty-train = S'entraîner chaque semaine
duty-rest = Se reposer chaque semaine

week-injury = Blessure : { $injury }
week-after-effect-spared = Séquelle évitée par le médecin
week-healed = Guéri : { $location }
week-ill = Tombe malade : { $illness }
week-illness-healed = Maladie guérie
week-trait = Devient { $name }
week-revenge = Prend sa revanche sur { $name }
week-grudge = Garde rancune à { $name }
week-birthday = Un an de plus : { $age } ans
week-season-gains = Bilan de la saison : { $gains } progrès
week-stats = Stats : { $stats }
week-retires-maimed = Prend sa retraite : trop mutilé pour combattre
week-retires = Prend sa retraite à { $age } ans

date = Saison { $season }, semaine { $week }
date-in-sentence = saison { $season }, semaine { $week }
year = Anno { $year } ab Urbe condita
detailed = { $what } : { $details }

## Combats

result-beheaded = décapité
result-dead = mort au combat
result-severed = défaite, { $limb }
result-left-for-dead = laissé pour mort, survit grièvement blessé
result-knocked-out = défaite, étourdi sans se relever
result-won = victoire
result-lost = défaite
result-gave-up = abandon
result-unfinished = pas de vainqueur après { $minutes ->
        [1] une minute
       *[other] { $minutes } minutes
    }

against-duel = Contre un { $class }{ $stronger ->
        [true] , plus fort
       *[false] {""}
    }
against-melee = Mêlée à { $size }, { $place }{ $stronger ->
        [true] , plus forts
       *[false] {""}
    }
fight-against = { $against }{ $refused ->
        [armour] , sans armure
       *[none] {""}
    }
fight = { $against } : { $result }, renommée { $fame }

place = { $place ->
        [1] 1er
       *[other] { $place }e
    }

## Argent

money = Argent
flow-upkeep = entretien
flow-care = soins
flow-training = entraînement
flow-entry-fee = inscription
flow-win-prize = gains des victoires
flow-receipts = recettes
flow-champion-bonus = bonus champion
flow-purchase = achat
flow-sale = vente
flow-salary = salaires
flow-wage = gages
flow-win-bonus = primes de victoire
flow-construction = constructions
flow-parcel = parcelles
flow-maintenance = entretien du ludus
flow-travel = voyage

wealth = Club { $wealth }
wealth-poor = pauvre
wealth-modest = modeste
wealth-rich = riche

## Marché

move-observe = Observer { $fighter }
move-sign = Recruter { $fighter } : { $terms }
move-release = Libérer { $fighter }
move-list = Mettre en vente { $fighter }
move-unlist = Retirer { $fighter } de la vente
move-keep = Rendre { $fighter } invendable
move-unkeep = Rendre { $fighter } vendable
move-renew = Prolonger le contrat de { $fighter } : { $terms }
move-accept-offer = Vendre { $fighter } à { $club } pour { $price }
move-offer = Offrir { $price } pour { $fighter }

market-signed = Recrute { $fighter }
market-released = Libère { $fighter }
market-sold = Vend { $fighter } à { $club } pour { $price }
market-bought = Achète { $fighter } à { $club } pour { $price }
market-countered = { $club } demande { $price } pour { $fighter } (offre possible cette semaine)
market-club-refused = { $club } refuse l'offre pour { $fighter }
market-fighter-refused = { $fighter } refuse de rejoindre votre club
market-renewed = { $fighter } prolonge son contrat
market-renewal-refused = { $fighter } refuse de prolonger : moral trop bas
market-terms-refused = { $fighter } refuse vos conditions de prolongation et le prend mal
market-sign-refused = { $fighter } refuse vos conditions et reste libre
market-grudge-refused = { $fighter } n'a pas oublié son départ de votre club et refuse de signer
market-contract-ended = { $fighter } quitte le club en fin de contrat, libre
market-failed = Transfert { club-de }{ $fighter } impossible : pas de place, pas assez d'argent ou combattant parti

unsellable = Arrivé récemment : vendable à partir de la { $date }

## Personnel

role = { $role ->
        [trainer] entraîneur
        [doctor] médecin
       *[recruiter] recruteur
    }
role-title = { $role ->
        [trainer] Entraîneur
        [doctor] Médecin
       *[recruiter] Recruteur
    }

staff = Personnel : { $posts }
staff-none = Personnel : aucun
staff-post = { role } de niveau { $level }
staff-move-hire = Engager un { role } de niveau { $level }
staff-move-hire-gone = Engager un candidat parti
staff-move-dismiss = Renvoyer { $role ->
        [trainer] l'entraîneur
        [doctor] le médecin
       *[recruiter] le recruteur
    }
staff-news-hired = { role-title } de niveau { $level } engagé
staff-news-dismissed = { role-title } renvoyé

weeks-left = { $n ->
        [0] dernière semaine
        [1] dernière semaine
       *[other] encore { $n } semaines
    }

## Monde

continent-europe = Europe
continent-asia = Asie
continent-americas = Amériques
continent-africa = Afrique
continent-oceania = Océanie
continent-in-europe = en Europe
continent-in-asia = en Asie
continent-in-americas = dans les Amériques
continent-in-africa = en Afrique
continent-in-oceania = en Océanie

culture = culture : { $culture }

profile-cautious = prudent
profile-aggressive = agressif
profile-merchant = marchand
profile-mentor = formateur
profile-veteran = vétéran
profile-showman = spectaculaire

arena-sand = sable
arena-pillars = piliers
arena-narrow = couloir
element-sand = Sable
element-stone = Pierre
element-obsidian = Obsidienne
element-kelp = Varech
element-jade = Jade
arena-sand-effect = le sable ralentit tout le monde, les tireurs en profitent
arena-pillars-effect = les piliers arrêtent les tirs et barrent le passage
arena-narrow-effect = le corps à corps s'engage vite

challenger = { $fighter } à { $place }

headline-title-taken = { $variant ->
        [0] { $challenger } détrône { $champion } à { $place } !
        [1] Coup de tonnerre à { $place } : { $champion } tombe devant { $challenger }
       *[other] { $place } acclame son nouveau champion, { $challenger }, vainqueur de { $champion }
    }
headline-title-kept = { $variant ->
        [0] { $champion } garde son titre à { $place } face à { $challenger }
        [1] À { $place }, { $challenger } se brise sur { $champion }
       *[other] { $champion } règne toujours sur { $place } : { $challenger } repart battu
    }
headline-title-draw = À { $place }, ni vainqueur ni vaincu : { $champion } garde son titre face à { $challenger }
headline-title-stripped = { $former } déchu à { $place } faute d'avoir défendu son titre : { $heir }
headline-heir = la couronne revient à { $holder }
headline-heir-empty = le trône reste vide
headline-title-vacated = Le champion { $place ->
    [Arles] d'Arles
   *[other] de { $place }
} n'est plus : la couronne revient à { $holder }
headline-title-vacated-empty = Le champion { $place ->
    [Arles] d'Arles
   *[other] de { $place }
} n'est plus, son trône reste vide
byline-versus = { $champion } contre { $challenger }
byline-heir = Nouveau champion : { $holder }

headline-champion-bought = { $club } s'offre { $fighter }, champion { $place ->
    [Arles] d'Arles
   *[other] de { $place }
}, pour { $price }
headline-closed = Faillite : { $club } ferme ses portes, ses combattants partent au marché
headline-rivalry = { $club } se déclare votre rival : vos combats contre lui attireront les foules
headline-rivalry-ended = { $club } enterre la hache de guerre et met fin à sa rivalité avec vous
headline-specialty = { $club } reçoit le titre « { $specialty } » pour les trois bâtiments de son école
headline-founded = Un nouveau ludus ouvre ses portes : { $club } ({ $culture }), { $continent }

## Journal

paper-name = Acta Diurna
paper-issue = { $date }, { $year } · les nouvelles des arènes du monde
paper-first-issue = Les nouvelles des arènes du monde
paper-no-issue = Pas encore de numéro : il paraîtra à la fin de la première semaine.
paper-older = « Numéro précédent
paper-newer = Numéro suivant »
paper-latest = Dernier numéro
paper-club = Dans nos murs
paper-titles = Les combats pour le titre
paper-defended = Titres défendus
paper-world = Échos du monde

## Relations

standing-ally = allié
standing-friend = ami
standing-neutral = neutre
standing-tense = tendu
standing-rival = rival

relation-change = { $points } : { $why } ({ $date })
reason-killed = { $fighter } a tué { $rival }
reason-beaten = { $fighter } a battu { $rival }
reason-title-taken = { $fighter } lui a pris le titre { $place ->
    [Arles] d'Arles
   *[other] de { $place }
}
reason-sold = vous lui avez vendu { $fighter }
reason-bought = vous lui avez acheté { $fighter }
reason-pact-kept = { $fighter } a tenu son pacte avec { $rival } en mêlée
reason-betrayed = { $fighter } a trahi son pacte avec { $rival } en mêlée

## Commun

labelled = { $label } : { $text }
confirm = Confirmer
cancel = Annuler
back = Retour
next = Suivant
back-to-list = Retour à la liste
potential = Potentiel
personality-title = Personnalité
record-title = Bilan
estimated-value = Valeur estimée
estimated-value-of = Valeur estimée ≈ { $value }
estimate = ≈ { $value }
negotiate = Négocier
negotiate-from = Négocier · à partir de ≈ { $value }
not-ranked = non classé

## Écran du club

save-resumed = Partie reprise
save-saved = Partie sauvegardée
save-failed = Sauvegarde impossible : { $error }
save-loaded = Partie chargée
save-none = Aucune sauvegarde
save-unreadable = Sauvegarde illisible : { $error }
save-slot = Emplacement { $slot } : { $game }
save-slot-empty = vide
save-slot-unreadable = illisible
save-slot-game = { $club }, { $date }, club { $wealth } { $continent }

club-becomes = Le club devient { $wealth }

top-date = Saison { $season }, semaine { $week } : { $phase ->
        [competition] compétition
        [great-event] grand événement
       *[off-season] intersaison
    }
top-money = Argent : { $money }
view-menu = Menu
view-roster = Combattants
view-fights = Résumé des combats
view-paper = Acta Diurna
view-colosseums = Colisées
view-market = Marché
view-staff = Personnel
view-wiki = 📖
view-wiki-hint = Encyclopédie
view-go = Aller à…
wiki-classes = Classes
wiki-weapons = Armes
wiki-search = Rechercher
wiki-rules = Règles
wiki-history = Contexte historique
wiki-to-write = À écrire.
wiki-card = Fiche
wiki-spells = Capacités
wiki-configurations = Configurations
wiki-effect = Effet
wiki-defenses = Défenses
wiki-shield-effect = Défenses au contact et à distance à { $percent } % ; il ne pare pas.
wiki-loadout = { $weapon }, { $off_hand }
wiki-off-hand-free = main libre
wiki-off-hand-both-hands = à deux mains
wiki-off-hand-shield = bouclier
wiki-off-hand-weapon = seconde arme
wiki-auto-attack = Attaque de base
wiki-used-by = Portée par
wiki-user = { $class } ({ $loadout })
wiki-resource = { $max }, +{ $per_second }/s
wiki-melee = Mêlée
wiki-ranged = Distance
wiki-range = { $range }, { $metres } m
wiki-power = puissance { $percent } %
wiki-cooldown = recharge { $seconds } s
wiki-blunt = contondant
wiki-cutting = tranchant
wiki-piercing = perforant
wiki-neutral = neutre
wiki-blows = { $n } coups
wiki-mine = pose une mine
wiki-pulls = ramène vers soi une cible retenue
wiki-rushes = se rue au contact
wiki-held-damage = +{ $percent } % de dégâts sur une cible retenue
wiki-gathers = ramasse { $n } élém.
wiki-bleed = saignement { $percent } %
wiki-sure-hit = ne rate jamais
wiki-accuracy = précision { $percent } %
wiki-stun = étourdissement { $percent } %
wiki-over-obstacles = passe au-dessus des piliers
wiki-area = zone de { $metres } m
wiki-trap = piège caché : retient { $seconds } s, +{ $percent } % de dégâts subis
wiki-loadout-speed = Vitesse à { $percent } %
wiki-loadout-shots = Tirs : puissance à { $power } %, recharge à { $cooldown } %
wiki-colosseums = Colisées
wiki-arena = Arène
wiki-arena-floor = { $width } × { $height } m, marche à { $speed } % de la vitesse, { $pillars ->
        [0] sans pilier
        [1] 1 pilier
       *[other] { $pillars } piliers
    }
wiki-continent = Continent
wiki-element = Élément au sol
wiki-element-thrown = Lancé par { $spell } :
wiki-blinds = aveugle : -{ $percent } % de précision, { $seconds } s
wiki-hold = retient { $seconds } s
wiki-hold-damage = retient { $seconds } s, +{ $percent } % de dégâts subis
wiki-poison = poison : -{ $percent } % de PV par seconde, { $seconds } s
wiki-ignores-shield = ignore le bouclier
wiki-prestige = Prestige
wiki-residents = Classés à l'ouverture
wiki-entry-fee = Inscription
wiki-win-prize = Victoire
wiki-receipts = Recettes
wiki-receipts-value = { $base } + { $per_fame } × renommée
wiki-champion-bonus = Bonus champion
wiki-melee-prize = Mêlée d'ouverture
wiki-calcs = Calculs
calc-damage = Dégâts
calc-defense = Défense
calc-hit = Toucher
calc-stun = Étourdissement
calc-cut = Membres tranchés
calc-pierce = Dégâts perforants
calc-bleed = Saignement
calc-form = Forme et risque
calc-injury = Blessures
calc-illness = Maladies
wiki-formula = Formule
wiki-calc-damage-formula = Dégâts = attaque × 100 / (100 + défense), arrondis au supérieur, puis multipliés par la puissance de la capacité.
wiki-calc-damage-stats = Au contact, l'AC contre la DC ; à distance, l'AL contre la DL.
wiki-calc-damage-off-hand = Une seconde arme ramène l'AC à { $percent } %, sauf pour un ambidextre.
wiki-calc-defense-formula = Une défense D ne laisse passer que 100 / (100 + D) des dégâts : 100 de défense les divise par deux, 300 par quatre. Elle ne les annule jamais.
wiki-calc-defense-shield = Un bouclier porte la DC et la DL à { $percent } %.
wiki-calc-hit-formula = Chance de toucher = { $even } % × 2 × PRÉ / (PRÉ + VIT de la cible), entre { $min } % et { $max } %, puis multipliée par la précision de la capacité. À PRÉ égale à la VIT adverse, on touche à { $even } %.
wiki-calc-hit-location = Le coup tombe sur la tête, le corps, un bras ou une jambe, avec { $head } %, { $body } %, { $arm } % et { $leg } % de chance.
wiki-calc-stun-chance = Un coup qui ne met pas fin au combat étourdit avec { $blunt } % de chance s'il est contondant, { $cutting } % s'il est tranchant, par dixième des PV max qu'il enlève ; un coup perforant ou neutre, jamais. Chaque blessure à la tête augmente cette chance de { $head } %. Certaines capacités étourdissent plus ou moins que les autres : leur fiche donne alors la part de cette chance qu'elles gardent (« étourdissement 200 % » : deux fois plus souvent).
wiki-calc-stun-rise = L'étourdi reste à terre { $seconds } s, puis se relève avec { $timid } % de chance s'il est le plus timide, jusqu'à { $bold } % s'il est le plus audacieux, { $lost } points de moins par étourdissement après le premier. Sinon il est mis K.-O. et perd, vivant.
wiki-calc-cut = Un coup tranchant qui porte peut trancher la partie touchée. Un membre, si la cible combat encore, avec { $limb } % de chance par dixième des PV max qu'il enlève : elle sort vivante, mutilée à vie. La tête, avec { $head } % par dixième, ou { $fatal } % sur le coup qui la met à 0 PV : elle meurt. Le corps, jamais.
wiki-calc-pierce = Un coup perforant ignore { $ignored } % de la défense de la cible. S'il ne met pas fin au combat, il la paralyse avec { $chance } % de chance par dixième des PV max qu'il enlève : pendant { $seconds } s, elle ne peut ni agir ni bouger, mais reste exposée aux coups. Il n'étourdit pas et ne tranche rien.
wiki-calc-bleed = Un coup qui porte fait saigner la partie touchée avec la chance de saignement de la capacité, si elle ne saigne pas déjà : { $percent } % des PV max par seconde (au moins 1), pendant { $head } s à la tête, { $body } s au corps, { $arm } s à un bras, { $leg } s à une jambe. Les saignements s'additionnent et peuvent tuer.
wiki-calc-form-risk = Risque = base × (1 + { $k } × (1 - forme / 100)) : à forme 0, le risque de blessure ou de maladie est multiplié par { $max }.
wiki-calc-form-events = Forme, sur 100 : -{ $fight } par combat, -{ $title } par défense de titre, -{ $melee } par mêlée, -{ $training } par semaine d'entraînement, +{ $rest } par semaine de repos.
wiki-calc-injury-chance = { $percent } % de risque de blessure par combat en pleine forme, multiplié par le risque de la forme. Un combattant mis à 0 PV survit avec { $survival } % de chance, gravement blessé ; un combattant étourdi a { $stun } % de chance d'en garder une blessure grave à la tête.
wiki-calc-illness-chance = { $percent } % de risque de tomber malade par semaine en pleine forme, multiplié par le risque de la forme. Combattre avec une maladie sévère a { $chance } % de chance de la prolonger de { $min } à { $max } semaines.
wiki-calc-care = Les soins ne gardent que { $percent } % des semaines restantes, arrondis au supérieur, au moins une.
wiki-calc-max-malus = Toutes blessures cumulées, une stat ne perd pas plus de { $max } %.
wiki-severities = Gravités
wiki-levels = Niveaux
wiki-parts = Parties du corps
wiki-level = Niveau
wiki-part = Partie
wiki-chance = Chance
wiki-healing = Guérison
wiki-maluses = Part des malus
wiki-all-stats = Toutes les stats
wiki-rest = Repos
wiki-care = Soins
wiki-light = Légère
wiki-medium = Moyenne
wiki-severe = Grave
wiki-permanent = Séquelle
wiki-lost = Perdu
wiki-mild = Faible
wiki-moderate = Moyenne
wiki-severe-illness = Sévère
wiki-never = jamais
wiki-after-effect = à vie
wiki-weeks-range = { $min } à { $max } sem.
wiki-dominant-arm = Bras dominant
wiki-off-arm = Autre bras
wiki-leg = Jambe

menu-title = Menu général
menu-club = { $club } : { $wealth }, { $continent }
menu-alerts = Alertes
menu-active = { $active } / { $max } combattants en activité
menu-next-week = Semaine suivante
menu-next-week-hint = Jouer la semaine (Espace)
menu-same-plan = Même plan
menu-same-plan-hint = Reprendre le plan de la semaine dernière : même combat, entraînement, repos ou défi pour chacun (mêlées, titres et voyages exceptés)
menu-unpaid = ⚠ Caisse insuffisante : { $count ->
    [one] 1 combattant
   *[other] { $count } combattants
}
menu-unpaid-hint = La caisse ne suffira pas à payer toute la semaine prévue : ces combattants se reposeront ou ne seront pas soignés. Les gains des combats de la semaine ne sont pas comptés.
no-fighter-title = Aucun combattant
no-fighter-text = Votre ludus n'a plus aucun combattant en activité : la semaine ne peut pas être jouée. Rendez-vous au marché pour en recruter un.
no-fighter-market = Aller au marché
starter-title = Votre premier combattant
starter-text = Choisissez le premier gladiateur de votre ludus, un de chaque classe vous est proposé. Les autres retournent parmi les agents libres du marché.
starter-pick = Choisir
starter-sheet = Voir sa fiche complète
starter-back = Retour aux choix
menu-read-paper = Lire l'Acta Diurna
calendar-season = Saison { $season } · semaine { $week } sur { $weeks }
phase-name = { $phase ->
        [competition] Compétition
        [great-event] Grand événement
       *[off-season] Intersaison
    }
week-title = Semaine { $week }
menu-save = Sauvegarder
menu-load = Charger
menu-new-club = un club { $wealth }
menu-draw-name = Tirer un nom
menu-new-game-started = Nouvelle partie, { $club }, club { $wealth } { $continent }, graine { $seed }
confirm-new-game = Commencer une nouvelle partie avec { $club }, club { $wealth } { $continent } ? La partie en cours sera perdue si elle n'est pas sauvegardée.
confirm-load = Charger l'emplacement { $slot } ({ $game }) ? La partie en cours sera perdue si elle n'est pas sauvegardée.
confirm-overwrite = Écraser l'emplacement { $slot } ({ $game }) ?
confirm-older-autosaves = La sauvegarde automatique ne peut pas être lue ; jouer cette partie effacera peu à peu les précédentes, dont celle-ci : { $game }.
menu-language = Langue :

pending-market = Marché : { $what }
pending-staff = Personnel : { $what }
pending-ludus = { $school } : { $what }
pending-counter-offer = Marché : { $club } demande { $price } pour { $fighter }

blocker-title = Jouer la semaine quand même ?
blocker-hurt = { $fighter } est inscrit à un combat malgré sa blessure ou sa maladie
blocker-contract = Le contrat de { $fighter } finit cette semaine : il partira libre sans renouvellement
blocker-play = Jouer quand même

alert-debts = Dettes : { $money }
alert-injury = { $fighter } : blessure, { $injury }
alert-tired = { $fighter } : fatigué (forme { $form })
alert-unpaid = { $fighter } : pas assez d'argent pour sa semaine
alert-title-defense = { $fighter } : titre { $place ->
    [Arles] d'Arles
   *[other] de { $place }
} à défendre d'ici la { $week }
alert-title-forfeit = { $fighter } renonce au titre { $place ->
    [Arles] d'Arles
   *[other] de { $place }
} : il le perdra après la { $week }
alert-sale-offer = { $club } veut acheter { $fighter } pour { $price } (à accepter au marché cette semaine)
alert-built = Fin des travaux sur le terrain { $plot } : { $building }
alert-rival = { $club } est votre rival depuis la { $since } : recettes à { $receipts } %, renommée +{ $fame } par combat
alert-no-fighter = Plus aucun combattant : recrutez un free agent au marché

roster-fighter = Combattant
roster-age = Âge
roster-form = Forme
roster-morale = Moral
roster-fame = Renommée
roster-condition = État
roster-intro = La consigne d'un combattant vaut pour chaque semaine, jusqu'à nouvel ordre. Son nom ouvre sa fiche, où se choisit une exception pour cette semaine.
roster-orders = Consigne :
roster-orders-hint = Ce qu'il fait chaque semaine, sauf exception choisie dans sa fiche. Blessé ou fatigué, il se repose ; la mêlée d'ouverture et la défense d'un titre, sauf si vous y renoncez, passent avant.
roster-orders-all = Consigne pour tous…
roster-map = Carte du monde
view-map = Carte du monde
map-intro = Un combattant ne combat que sur le continent où il est ; y aller prend une semaine de voyage. Cliquez un colisée pour y envoyer vos combattants : plus il est grand, plus son prestige est haut, et le plus prestigieux de chaque continent est cerclé.
map-details = { $continent }, prestige { $prestige }, inscription { $fee }
map-fighter-week = { $continent } · { $activity }
map-travelling = { $fighter }, en route
map-close = Fermer
map-send = Envoyer
map-send-hint = Sa consigne devient de combattre ici. Sur un autre continent, il voyage d'abord une semaine (voyage { $travel }), puis y reste : il y combat, mais ne s'y entraîne pas et n'y est pas soigné.
roster-away = { $continent }
roster-away-hint = Il est sur un autre continent : il y combat, mais ne s'y entraîne pas et n'y est pas soigné.
roster-homebound = En route : { $continent }
roster-homebound-hint = Il vient de rejoindre le club, depuis un autre continent : il voyage cette semaine, comme une semaine de repos.
roster-exception = exception cette semaine
roster-exception-hint = Sa semaine ne suit pas sa consigne : elle a été choisie dans sa fiche.
roster-defend = Défendre le titre { $place ->
    [Arles] d'Arles
   *[other] de { $place }
} d'ici la { $week } ({ $left ->
        [0] cette semaine
        [one] encore { $left } semaine
       *[other] encore { $left } semaines
    })
roster-defend-hint = Coché, il défend le titre dans les deux dernières semaines, sauf s'il est blessé, malade ou fatigué. Décoché, il ne se présente pas et le titre passe au mieux classé. Un combat pour le titre peut aussi se choisir dans sa fiche.
roster-unpaid = faute d'argent
roster-unpaid-hint = La caisse ne suffira pas à payer sa semaine, une fois payés les salaires, les travaux et l'entretien des bâtiments, et les combattants avant lui dans la liste : il se reposera ou ne sera pas soigné. Les gains des combats ne sont pas comptés.
roster-age-years = { $age } ans
roster-fit = En forme
roster-fame-chip = Renommée { $fame }
roster-fame-hint = Ce que le public sait de lui : elle monte avec les victoires et le spectacle, et remplit les gradins.
roster-recent = Arrivé récemment
roster-loadout = { $loadout } · aisance { $ease } %
roster-ease-hint = L'équipement choisi pour la semaine et l'aisance du combattant avec lui, qui monte à chaque combat.
roster-former = Anciens combattants ({ $count })
roster-care = avec soins
roster-no-armour = sans armure

sheet-this-week = Cette semaine
sheet-make-orders = En faire sa consigne
sheet-make-orders-hint = Il refera la même chose chaque semaine, jusqu'à nouvel ordre.
sheet-career-over = Carrière terminée
sheet-history = Historique
sheet-no-history = Pas encore de semaine jouée.
sheet-record = { $period } { $wins } V · { $losses } D · { $draws } N
sheet-previous = Combattant précédent : { $fighter } (flèche gauche)
sheet-next = Combattant suivant : { $fighter } (flèche droite)
sheet-title = { $fighter }, { $age } ans
sheet-right-handed = droitier
sheet-left-handed = gaucher
sheet-ambidextrous = ambidextre
sheet-loadout = Configuration du combattant
origin-place = { $culture } ({ $continent })
sheet-condition = État
sheet-tie = Loyauté
sheet-tie-hint = Ce qu'il ressent pour le club, de -100 à +100 : il monte chaque semaine passée ici. Loyal, il hésite à partir ; libéré ou vendu, il en garde rancune et peut refuser de revenir.
sheet-career = Carrière
sheet-season = Saison
sheet-stats = Caractéristiques
sheet-ease-title = Aisance
sheet-health = Santé
sheet-healthy = En bonne santé
sheet-stat-hover = Entraîné { $trained }, en combat { $fighting }
    Barre pleine : le meilleur combattant en activité ({ $best })
ease-title = Aisance
sheet-retired-maimed = A pris sa retraite, trop mutilé
sheet-retired = A pris sa retraite
sheet-dead = Mort au combat
sheet-sold = Vendu
sheet-released = Libéré

summary-at = à { $place }
summary-time = { $seconds } s
summary-seed = Graine { $seed }
summary-money-chip = Argent { $money }
summary-fame-chip = Renommée { $fame }
summary-yours = Votre combattant
summary-opponent = { $them }
summary-damage-dealt = Dégâts infligés
summary-damage-taken = Dégâts reçus
summary-spells-cast = Capacités utilisées
summary-misses = Coups ratés
summary-stuns = Étourdissements
summary-hp-left = PV restants
summary-watch-again = Revoir le combat

week-kind-rest = Repos
week-kind-train = Entraîner
week-kind-fight = Combat
week-kind-melee = Mêlée
week-kind-travel = Voyage
plan-where = Où, frais d'inscription
plan-free = gratuit
plan-fee-hint = Frais d'inscription, payés sur l'argent du club.
plan-where-to = Vers où, prix du voyage
plan-travel-hint = Une semaine de voyage, qui repose comme une semaine de repos. Là-bas, il combat dans les colisées du continent, mais ne s'entraîne pas et n'est pas soigné, loin du ludus.
plan-homebound = Il vient de rejoindre le club : cette semaine, il voyage { $continent }, sans frais pour le club.
plan-opponent = Adversaire
plan-opponent-likely = Selon la cote : probablement { $name }, { $class }
plan-opponent-ranking = Selon la cote
plan-likely-others = { $others ->
    [one] Ou un autre à la même cote.
   *[other] Ou l'un des { $others } autres à la même cote.
}
plan-melee-opponents = En mêlée, tous contre tous : pas d'adversaire à choisir.
plan-orders = Consignes
plan-weapons = Armes :
plan-care = Soigner ({ $cost })
plan-care-unaffordable = Soigner ({ $cost }) : pas assez d'argent
plan-focus = Entraîner : { $stat }
plan-focus-all = toutes les stats
plan-no-armour = Sans armure
plan-no-armour-gain = renommée +{ $fame }
plan-no-armour-risk = défenses très réduites
plan-surrender = Abandon : { $choice }
plan-surrender-own = selon son tempérament ({ $percent } % de ses PV)
plan-surrender-at = à { $percent } % de ses PV
plan-surrender-never = jamais, jusqu'à la mort
plan-surrender-hint = Sa consigne pour chaque combat, jusqu'à nouvel ordre. Qui abandonne court vers la porte : on l'y frappe encore, mais on l'achève rarement. Qui tient plus longtemps risque davantage le coup fatal.
plan-fight-ill-advised = Combat déconseillé
plan-challenge-rival = { $name }, Elo { $elo }{ $grudge ->
        [true] , revanche à prendre
       *[false] {""}
    }{ $accepts ->
        [false] {" "}: refuse
       *[true] {""}
    }
plan-forecast = Effet prévu
plan-forecast-injury = Risque de blessure : { $percent } %
plan-forecast-injury-hint = À sa forme d'aujourd'hui, en plus des blessures du combat lui-même. Il monte quand la forme baisse.
plan-forecast-fee = Inscription :
plan-forecast-care = Soins : { $cost }

## Colisées et clubs rivaux

continent-colosseums = Colisées ({ $count })
continent-clubs = Clubs rivaux ({ $count })
colosseums-none = Aucun colisée de ce niveau sur ce continent pour l'instant
continent-home = { $continent } (chez vous)
clubs-culture = Culture
clubs-profile = Profil
clubs-wealth = Richesse
clubs-fighters = Combattants
clubs-relation = Relation
clubs-titles = Titres
champion-of = Champion { $place ->
    [Arles] d'Arles
   *[other] de { $place }
} : { $fighter }
standing-ranked = { $place }, Elo { $elo }
standing-champion = champion, { $standing }
prestige-all = Tous
prestige-major = Majeurs
prestige-t1 = T1
prestige-t2 = T2

rival-closed = Fermé, ruiné : { $date }
rival-description = Club { $profile } et { $wealth }, { $culture }, { $continent }, { $fighters ->
        [one] { $fighters } combattant en activité
       *[other] { $fighters } combattants en activité
    } (au plus { $max })
rival-relation = Relation avec { $club } : { $relation }
rival-history = Ce qui s'est passé entre vous
rival-gone = { $gone ->
        [one] 1 ancien combattant : retraité, mort, vendu ou libéré
       *[other] { $gone } anciens combattants : retraités, morts, vendus ou libérés
    }

colosseum-arena-chip = Arène : { $arena }
colosseum-prestige = Prestige { $prestige } / 5
colosseum-fee-chip = Inscription { $fee }
colosseum-fee-travel = Sur un autre continent que le vôtre : une semaine de voyage d'abord, { $travel } en plus.
colosseum-prize-chip = Victoire { $prize }
colosseum-bonus-chip = Bonus champion { $bonus }
colosseum-champion = Champion :
colosseum-no-champion = aucun
colosseum-defend-by = à défendre d'ici la { $deadline }
colosseum-title-since = Titre défendu ou pris à la { $since }
ranked-unnamed = n° { $number }
ranking-rank = Rang
ranking-club = Club
ranking-elo = Elo
ranking-no-club = sans club
recap-title = Classement Elo à { $place } après la semaine
recap-week = Semaine
recap-new = nouveau
colosseum-honours = Palmarès ({ $reigns } { $reigns ->
        [one] règne
       *[other] règnes
    })
reign = { $club }, de la { $from } à { $end ->
        [current] aujourd'hui
       *[other] la { $until }
    }, { $defenses ->
        [0] aucune défense
        [one] { $defenses } défense
       *[other] { $defenses } défenses
    }{ $end ->
        [beaten] , battu
        [stripped] , déchu faute de défense
        [died] , mort avec le titre
        [retired] , retiré avec le titre
        [vacated] , parti avec le titre
       *[current] {""}
    }
reign-for = pour { $club }
reign-no-club = sans club

## Marché (vue)

market-roster = Effectif { $active } / { $max } · { $free ->
        [0] aucune place libre
        [1] une place libre
       *[other] { $free } places libres
    }
market-count = { $count ->
        [one] { $count } combattant
       *[other] { $count } combattants
    }
market-count-of = sur { $total }
market-search = Rechercher
market-search-hint = Nom, club…
market-rules = Une observation et une offre par semaine ; le club rival répond à une offre en fin de semaine, puis le combattant. Un nom montre le combattant à droite.
market-no-move = aucune décision
market-pick = Cliquez un nom de la liste pour voir le combattant ici.
market-card-profile = { $class } · { $age } ans · renommée { $fame }
market-full-sheet = Fiche complète
market-seen = Vu
market-col-fame = Ren.
market-col-wage = Gages
market-col-value = Valeur
market-col-fighter = Combattant · club
market-seen-weeks = { $weeks } sem.
market-free-agent = Free agent · sans club
market-scouted = Ce que voit le recruteur
market-faced-with = face à
market-band-hint = Bande : fourchette estimée · trait clair : { $fighter }
market-temperament = Tempérament
market-offer-answer = Le club répond à une offre en fin de semaine.
market-actions = Décisions
market-this-week = Cette semaine
market-tab-free = Free agents
market-tab-rivals = Clubs rivaux
market-tab-yours = Vos combattants
market-sale-status = Vente
market-contract = Contrat
market-asked-wage = Gages demandés
wage = { $wage } / sem.
contract-until = { $wage } / sem.{ $bonus ->
        [0] {""}
       *[other] , prime de victoire { $bonus }
    } jusqu'à la saison { $season }
contract-last-season = { $wage } / sem.{ $bonus ->
        [0] {""}
       *[other] , prime de victoire { $bonus }
    }, dernière saison : part à l'intersaison sauf prolongation
terms = { $wage } / sem., prime de victoire { $bonus }, { $seasons ->
        [1] 1 saison
       *[other] { $seasons } saisons
    } de plus
terms-wage = Gages
terms-bonus = Prime
terms-seasons = Saisons
terms-hint = Gages par semaine, prime par duel gagné, saisons après celle-ci. Un combattant compte une part de la prime dans ses gages ; de bon moral, il accepte moins que ce qu'il demande.
contract-title = Contrat de { $fighter }
contract-profile = { $class }, { $age } ans, bilan { $record }, moral { $morale }
contract-asks = Il demande : { $terms }
contract-worth = Il compte { $worth } / sem., prime attendue comprise : environ { $season } par saison pour le club.
contract-mood = { $mood ->
        [signs] Il devrait signer.
        [hesitates] Il hésite : encore un effort.
        [unhappy] Son moral est trop bas : il ne prolongera à aucun prix.
       *[refuses] Il refusera ces conditions.
    }
contract-propose = Proposer
contract-withdraw = Retirer l'offre
renew = Prolonger ({ $wage } / sem.)
market-listed = En vente
market-counter-offer = { $club } demande { $price } pour { $fighter }
market-offer-this-price = Offrir ce prix
market-offer-for = Offre pour { $fighter } :
market-rival-refuses = { $club } est votre rival : il refuse de traiter avec vous
market-make-offer = Faire l'offre
market-free-agents = Gratuits à recruter ; ils combattent dans les colisées sans payer d'inscription.
filter-age = Âge
filter-to = à
filter-fame = Renommée min.
filter-wins = Victoires min.
filter-win-rate = Taux de victoires min.
filter-clear = Tout montrer
filter-class = Classe
filter-every-class = Toutes
filter-seen = Déjà observés
outside-club = Club : { $club }
compare-with = Comparer avec
compare-none = Personne
never-observed = Jamais observé
observed = Observé { $weeks }
observe = Observer
observe-again = Observer (déjà { $weeks } sem.)
sign = Recruter
sign-for = Recruter · { $wage }
unlist = Retirer de la vente
unkeep = Rendre vendable
keep = Invendable
list = Mettre en vente
accept-offer = Accepter { $club } : { $price }
refuse-offer = Refuser
release = Libérer

## Personnel (vue)

staff-intro = L'entraîneur rend l'entraînement plus profitable et moins fatigant, le médecin rend les soins plus efficaces et évite des séquelles, le recruteur montre mieux les combattants observés. Les candidats arrivent et partent du marché, chacun avec ses stats et son salaire, et les clubs rivaux y engagent aussi. Les salaires sont payés chaque semaine, même à crédit ; un changement compte dès la semaine qui se joue.
staff-candidates = Candidats
staff-tab-held = { $role } (niveau { $level })
staff-salary = Salaire { $salary } / sem.
staff-session = Séance { $session }
staff-session-hint = Prix de chaque séance d'entraînement
staff-progress = Progression +{ $progress } %
staff-form = Forme épargnée { $form }
staff-care-weeks = Convalescence { $kept } %
staff-care-weeks-hint = Part des semaines d'arrêt qui restent après les soins
staff-care-cost = Prix des soins { $cost } %
staff-spared = Séquelles évitées { $spared } %
staff-revealed = { $revealed ->
        [one] +{ $revealed } stat / sem.
       *[other] +{ $revealed } stats / sem.
    }
staff-ranges = Fourchettes { $width } %
staff-ranges-hint = Largeur des fourchettes de stats d'un combattant observé, par rapport à l'habituelle
staff-potential = { $potential ->
        [0] Potentiel non estimé
       *[other] Potentiel ± { $potential } %
    }
staff-personality = { $seen ->
        [true] Personnalité vue
       *[false] Personnalité cachée
    }
staff-ease = { $seen ->
        [true] Aisance vue
       *[false] Aisance cachée
    }
staff-nobody = Aucun
staff-no-candidate = Aucun candidat sur le marché
staff-level = Niveau { $level }
dismiss = Renvoyer
hire = Engager

## Écran de combat

controls = Contrôles
speed-slow = ×0,5
speed-normal = ×1
speed-fast = ×1,5
hold = Pause
step-decision = Décision suivante
skip-to-result = Passer au résultat
continue = Continuer
pause = Pause
resume = Reprendre
leave-fight = Quitter le combat
presentation = Présentation des combattants
presentation-fighter = Combattant
presentation-class = Classe
presentation-loadout = Configuration
presentation-elo = Elo
presentation-season = Saison
presentation-career = Carrière
presentation-armour = Armure
presentation-unranked = non classé
presentation-armoured = Avec armure
presentation-open = Présentation
timer = Chrono
mana = Mana
endurance = Endurance
elements = Éléments
spell-ready = prêt
spell-recharging = { $seconds } s
spell-too-dear = trop cher
spell-auto-attack = Attaque de base : seulement quand aucune autre capacité n'est payable ni utile
cost-mana = { $amount } mana
cost-endurance = { $amount } end.
cost-elements = { $amount } élém.
options = Options
options-graphics = Graphismes
options-audio = Audio
options-language = Langue
close = Fermer
bug-report = Signaler un bug
bug-report-hint = Rassemble le rapport de plantage, les trois dernières sauvegardes automatiques et vos réglages dans une archive à joindre au signalement.
bug-report-written = Archive créée : { $path }
bug-report-issues = Signaler le bug sur GitHub, l'archive jointe
bug-report-failed = Archive impossible : { $error }

fighter-number = combattant { $number }
result-time-up = Temps écoulé : personne ne remporte le combat.
result-winner = { $winner } remporte le combat.
result-opponent = { $name }, l'adversaire,
result-no-winner = Personne ne remporte le combat.
result-out = Hors du combat : { $ways }.
verdict-victory = Victoire !
verdict-defeat = Défaite
verdict-no-winner = Pas de vainqueur
out-dead = { $who } est tué.
out-gave-up = { $who } abandonne.
out-eliminated = { $who } est éliminé faute de coups.
out-knocked-out = { $who } est mis K.-O.
out-left-for-dead = { $who } tombe, laissé pour mort, mais survit.
out-beheaded = { $who } est décapité.
out-severed = { $who } a un membre tranché.
out-count-dead = { $count ->
        [one] 1 tué
       *[other] { $count } tués
    }
out-count-gave-up = { $count ->
        [one] 1 abandon
       *[other] { $count } abandons
    }
out-count-eliminated = { $count ->
        [one] 1 éliminé faute de coups
       *[other] { $count } éliminés faute de coups
    }
out-count-knocked-out = { $count } K.-O.
out-count-left-for-dead = { $count ->
        [one] 1 laissé pour mort
       *[other] { $count } laissés pour morts
    }
out-count-beheaded = { $count ->
        [one] 1 décapité
       *[other] { $count } décapités
    }
out-count-severed = { $count ->
        [one] 1 membre tranché
       *[other] { $count } membres tranchés
    }
feed = Déroulé
feed-hit = { $caster } : { $spell } sur { $target }, -{ $damage } PV
feed-hit-part = { $caster } : { $spell } sur { $target }, -{ $damage } PV ({ $part })
feed-caught = { $caster } : { $spell } sur { $target }, touché
feed-miss = { $caster } : { $spell } sur { $target }, raté
feed-blast = Une mine frappe { $target }, -{ $damage } PV
feed-trap = Un piège mord { $target }, -{ $damage } PV
feed-trapped = { $percent ->
        [0] { $who } est retenu.
       *[other] { $who } est pris au piège : +{ $percent } % de dégâts subis.
    }
feed-pulled = { $caster } ramène { $target } vers soi.
feed-rushed = { $caster } se rue sur { $target }.
feed-rush-stopped = { $caster } se rue sur { $target }, sans arriver jusque-là.
feed-freed = { $who } se dégage.
feed-poisoned = { $who } est empoisonné : -{ $percent } % de PV par seconde.
feed-paralysed = { $who } est paralysé.
feed-bleeding = { $who } saigne ({ $part }).
feed-blinded = { $who } est aveuglé : -{ $percent } % de précision.
feed-stunned = { $who } est étourdi.
feed-rise = { $who } se relève.
feed-flee = { $who } renonce et court vers la porte.
feed-severed = { $who } perd un membre ({ $part }).
feed-pact = { $a } et { $b } s'allient.
feed-betrayal = { $betrayer } trahit son allié.
feed-pact-ended = L'alliance entre { $a } et { $b } prend fin.
popup-damage = -{ $damage }
popup-miss = raté
popup-bleeding = saigne
popup-blinded = aveuglé
popup-trapped = piégé
popup-pulled = ramené
popup-poisoned = empoisonné
popup-paralysed = paralysé
popup-stunned = étourdi
popup-knocked-out = K.-O.
popup-gave-up = abandonne
popup-flee = fuit
popup-severed = tranché !
popup-beheaded = décapité !
state-stunned = Étourdi, { $seconds } s
state-bleeding = Saigne : { $part }, { $seconds } s
state-blinded = Aveuglé : -{ $percent } % de précision, { $seconds } s
state-trapped = { $percent ->
        [0] Retenu, { $seconds } s
       *[other] Pris au piège : +{ $percent } % de dégâts subis, { $seconds } s
    }
state-poisoned = Empoisonné : -{ $percent } % de PV par seconde, { $seconds } s
state-paralysed = Paralysé, { $seconds } s
state-stunned-hint = À terre : n'agit pas et ne peut pas être touché. S'il ne se relève pas, il est mis K.-O.
state-bleeding-hint = Cette partie du corps perd des PV chaque seconde, jusqu'à la fin du saignement.
state-blinded-hint = Ses attaques touchent moins souvent. Les pertes de précision s'additionnent.
state-trapped-hint = { $percent ->
        [0] Retenu : il ne peut ni agir ni bouger, mais reste exposé aux coups. Le premier coup qui lui ôte des PV le libère.
       *[other] Pris au piège : il ne peut ni agir ni bouger et subit { $percent } % de dégâts en plus. Le premier coup qui lui ôte des PV le libère.
    }
state-poisoned-hint = Perd une part de ses PV max chaque seconde, jusqu'à la fin du poison.
state-paralysed-hint = Ne peut ni agir ni bouger, mais reste exposé aux coups, qui ne le libèrent pas.
final-duel = Duel final
elimination-next = Élimination dans { $seconds } s : { $out ->
        [1] 1 combattant sort
       *[other] { $out } combattants sortent
    }
elimination-threshold = Pour rester, plus de { $threshold ->
        [one] { $threshold } dégât
       *[other] { $threshold } dégâts
    } depuis la dernière élimination
elimination-standing = { $fighter } : { $damage ->
        [one] { $damage } dégât
       *[other] { $damage } dégâts
    }, { $danger ->
        [true] éliminé si rien ne change
       *[false] à l'abri
    }

## Menu principal

title-continue = Continuer
title-autosave-unreadable = La dernière sauvegarde automatique est illisible ou absente.
title-continue-older = Reprendre la précédente
title-load = Charger une partie
title-new-game = Nouvelle partie
title-quit = Quitter
new-continent = Continent
new-culture = Culture
new-name = Nom du club
new-colour = Couleur du club
new-wealth = Commencer avec :
game = Partie
main-menu = Menu principal
fullscreen = Plein écran
entrance-option = Entrée des combattants avant le combat
fatal-blow-option = Coup fatal au ralenti dans un duel
replay = Reprise
interface-size = Taille de l'interface :
text-size = Taille du texte :
music = Musique
effects = Effets

## Données de conception

class-gladiateur = Gladiateur
class-maitre-terrain = Maître du terrain
class-chasseur = Chasseur
class-retiaire = Rétiaire
class-pugiliste = Pugiliste

weapon-sword = Épée
weapon-rune-dagger = Dague runique
weapon-bow = Arc
weapon-trident = Trident
weapon-cestus = Cestes
weapon-shield = Bouclier
loadout-sword-shield = Épée et bouclier
loadout-two-swords = Double épée
loadout-dagger-shield = Dague et bouclier
loadout-two-daggers = Double dague
loadout-heavy-bow = Arc lourd
loadout-light-bow = Arc léger
loadout-trident-net = Trident et filet
loadout-trident-dagger = Trident et dague
loadout-leaded-cestus = Cestes plombés
loadout-leather-cestus = Cestes de cuir

colosseum-arles = Arles
colosseum-rome = Rome
colosseum-merida = Mérida
colosseum-samarcande = Samarcande
colosseum-chang_an = Chang'an
colosseum-karakorum = Karakorum
colosseum-cahokia = Cahokia
colosseum-cuzco = Cuzco
colosseum-tenochtitlan = Tenochtitlan
colosseum-mbanza_kongo = Mbanza Kongo
colosseum-grand_zimbabwe = Grand Zimbabwe
colosseum-musumba = Musumba
colosseum-nan_madol = Nan Madol
colosseum-rapa_nui = Rapa Nui
colosseum-ngapuhi = Ngāpuhi

culture-rome = Rome
culture-grece = Grèce
culture-celtes = Celtes
culture-germains = Germains
culture-steppe = Steppe
culture-asie_est = Asie de l'Est
culture-inde = Inde
culture-asie_ouest = Asie de l'Ouest
culture-arabe = Monde arabe
culture-afrique = Tribus d'Afrique
culture-amerindiens = Tribus amérindiennes
culture-mesoamerique = Mésoamérique
culture-amerique_sud = Tribus d'Amérique du Sud
culture-oceanie = Tribus d'Océanie

school-ludus = Ludus
school-palestre = Palestre
school-dun = Dún
school-halle = Halle
school-ordu = Ordu
school-dojo = Dōjō
school-akhara = Akhara
school-zourkhaneh = Zourkhaneh
school-dar = Dar
school-kraal = Kraal
school-loge = Loge
school-calmecac = Calmecac
school-kancha = Kancha
school-whare = Whare

# « de » devant un nom de club ou de combattant, élidé devant une voyelle ou un h muet ($vowel).
club-de = { $vowel ->
        [true] d'
       *[false] {"de "}
    }
club-ludus = Ludus { $name }
club-familia = Familia { $name }
club-domus = Domus { $name }
club-palestre = Palestre { club-de }{ $name }
club-gymnase = Gymnase { club-de }{ $name }
club-clan = Clan { club-de }{ $name }
club-tribu = Tribu { club-de }{ $name }
club-halle = Halle { club-de }{ $name }
club-bande = Bande { club-de }{ $name }
club-ordu = Ordu { club-de }{ $name }
club-horde = Horde { club-de }{ $name }
club-dojo = Dōjō { $name }
club-maison_asie = Maison { $name }
club-ecole = École { $name }
club-akhara = Akhara { club-de }{ $name }
club-ashram = Ashram { club-de }{ $name }
club-zourkhaneh = Zourkhaneh { club-de }{ $name }
club-maison = Maison { club-de }{ $name }
club-dar = Dar { $name }
club-bayt = Bayt { $name }
club-kraal = Kraal { club-de }{ $name }
club-lignee = Lignée { club-de }{ $name }
club-loge = Loge { club-de }{ $name }
club-cercle = Cercle { club-de }{ $name }
club-maison_aigle = Maison de l'Aigle { club-de }{ $name }
club-maison_jaguar = Maison du Jaguar { club-de }{ $name }
club-calmecac = Calmecac { club-de }{ $name }
club-ayllu = Ayllu { club-de }{ $name }
club-whare = Whare { $name }
club-pa = Pā { club-de }{ $name }
club-numbered = { $club } { $number }

ludus-intro = Chaque terrain accueille un bâtiment, jusqu'à trois fois le même. Chaque exemplaire rapporte moins que le précédent : tout son effet, puis 60 %, puis 30 %. La construction est payée quand elle est décidée, l'entretien chaque semaine une fois le bâtiment debout.
ludus-entrance = Entrée
ludus-free-plot = Terrain libre
ludus-parcel = Parcelle voisine
ludus-copy-share = Exemplaire { $rank } · { $share } %
ludus-works = En construction
ludus-family-copies = { $family } · { $copies ->
    [one] { $copies } exemplaire
   *[other] { $copies } exemplaires
} sur { $most }
ludus-total = Effet de tous les exemplaires
ludus-next = Un exemplaire de plus : { $effect } au total ({ $share } % de l'effet).
ludus-most = { $most } exemplaires : le maximum.
ludus-works-left = Travaux : encore { $weeks } sem.
ludus-upkeep-week = Entretien : { $upkeep } / semaine
ludus-demolish = Démolir
ludus-cancel-build = Annuler la construction
ludus-demolish-note = Démolir libère le terrain ; la construction n'est pas remboursée.
ludus-catalog = Ce que rapporterait un exemplaire de plus.
ludus-terms = Prix { $price } · entretien { $upkeep } / sem. · travaux { $weeks } sem.
ludus-build = Bâtir
ludus-parcel-subtitle = Hors des terrains du club pour l'instant.
ludus-parcel-text = L'acheter ajoute un terrain libre et rend achetables ses voisines. Chaque parcelle achetée rend la suivante plus chère.
ludus-parcel-far = Pas encore voisine d'un terrain du club : achetez d'abord une parcelle qui la touche.
ludus-buy = Acheter ({ $price })
ludus-no-parcel = Plus de parcelle à acheter
ludus-cost = −{ $cost }
ludus-works-line = { $building } : construction, encore { $weeks } sem.
ludus-no-works = Aucuns travaux prévus
ludus-upkeep-total = Entretien des bâtiments
ludus-per-week = { $upkeep } / semaine
ludus-left = Argent après ces décisions : { $money }
ludus-move-build = Bâtir : { $building }, terrain { $plot }
ludus-move-demolish = Démolir le terrain { $plot }
ludus-move-parcel = Acheter une parcelle
ludus-specialties = Spécialités
ludus-specialty-at = { $specialty } à { $needed }

family-entrainement = Entraînement
family-soins = Soins
family-intendance = Intendance

specialty-ecole_renommee = École renommée
specialty-club_medecins = Club des médecins
specialty-club_bien_tenu = Club bien tenu

building-terrain_entrainement = Terrain d'entraînement
building-ecole_recrues = École des recrues
building-infirmerie = Infirmerie
building-bains = Bains
building-dortoirs = Dortoirs
building-grenier = Grenier
building-sanctuaire = Sanctuaire

building-terrain_entrainement-desc = La cour de sable où l'on s'entraîne : chaque séance rapporte plus.
building-ecole_recrues-desc = Des maîtres d'armes pour les jeunes : les combattants de moins de 23 ans progressent plus vite.
building-infirmerie-desc = Des lits et des instruments pour le médecin. Sans médecin, l'infirmerie ne sert à rien.
building-bains-desc = Bains chauds et massages : un combattant au repos retrouve plus de forme dans la semaine.
building-dortoirs-desc = Les quartiers des combattants : mieux logés, ils gardent le moral.
building-grenier-desc = Des réserves achetées en gros : nourrir les combattants coûte moins cher.
building-sanctuaire-desc = Un lieu de prière, où l'on se recueille avant les grands combats.

effect-training = Entraînement +{ $value } %
effect-youth = Progression des moins de 23 ans +{ $value } %
effect-healing = Convalescence −{ $value } points, avec un médecin
effect-rest = Forme au repos +{ $value } %
effect-morale = Moral +{ $value } / sem.
effect-upkeep = Entretien des combattants −{ $value } %
effect-big-fights = Moral avant les grands combats +{ $value }
