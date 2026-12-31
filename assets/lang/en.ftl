# The game's texts in English (Fluent: https://projectfluent.org).
# A variant picked by an English key ($role, $side, $stronger…) follows the code;
# {""} is an empty variant. fr.ftl is the reference: every key of it is here.

## Fighters

stat-hp = HP
stat-melee-attack = MA
stat-ranged-attack = RA
stat-accuracy = ACC
stat-speed = SPD
stat-melee-defense = MD
stat-ranged-defense = RD

fighter-name = { $name } ({ $class })
fighter-elo = { $name } · Elo { $elo }
fighter-unnamed = { $class } no. { $number }
fighter-numbered = { $name } { $number }
free-agent-name = { $name } ({ $class }, free agent)
free-agent-unnamed = Free agent no. { $number } ({ $class })
rival-fighter-name = { $name } ({ $class }, { $club })
rival-fighter-unnamed = { $class } no. { $number } ({ $club })
contender-yours = { $fighter } ({ $club })

condition-dead = dead
condition-retired = retired
condition-sold = sold
condition-released = released
condition-injured = injured
condition-ill = ill
condition-fit = fit

temperament-balanced = Balanced
temperament-balanced-text = Nothing in excess, in the arena or out of it.
temperament-reckless = Reckless
temperament-reckless-text = Presses on relentlessly and gives up very late. The crowd adores them and their fame rises half as fast again, but they die more often.
temperament-showman = Showman
temperament-showman-text = Saves their most spectacular blow for the crowd. Their fame and morale rise and fall half as fast again.
temperament-methodical = Methodical
temperament-methodical-text = Fights without trying to please the crowd. Their fame moves slowly, and their morale swings only half as much.
temperament-survivor = Survivor
temperament-survivor-text = Gives up early, rarely dies and gets hurt half as often: they last. But each surrender is a defeat that costs them fame.
temperament-berserker = Berserker
temperament-berserker-text = Knows no fear and fights all the harder for being wounded. The crowd loves them, but they get hurt more often and readily betray their melee allies.
temperament-proud = Proud
temperament-proud-text = Gives up twice as late against a weaker foe and quickly gains fame. Their morale soars or collapses twice as fast with each fight.
trait-workaholic = workaholic
trait-workaholic-text = Progresses half as fast again in training, but a week of rest weighs on their morale.
trait-nonchalant = nonchalant
trait-nonchalant-text = Rest lifts their morale. Training bores them and tires them half as much again.
trait-vain = vain
trait-vain-text = A great colosseum or a title fight lifts their morale, whatever happens. A small colosseum offends them.
trait-spiteful = spiteful
trait-spiteful-text = Fights harder against whoever beat them, until they take their revenge.
trait-superstitious = superstitious
trait-superstitious-text = Fights better on the floor of their first victory. Changing their weapons weighs on their morale.
trait-pack-leader = pack leader
trait-pack-leader-text = Lifts the morale of the club's other fighters every week.
trait-grudges = Grudge against { $names }
trait-lucky-floor = Lucky floor: { $floor }
record = { $wins } W, { $losses } L, { $draws } D
record-wins = { $count } W
record-losses = { $count } L
record-draws = { $count } D

form = Form
morale = morale
fame = fame

## Injuries and illnesses

location-head = Head
location-body = Body
location-arm = { $side ->
        [left] Left
       *[right] Right
    } arm
location-arm-dominant = { location-arm } (dominant)
location-leg = { $side ->
        [left] Left
       *[right] Right
    } leg

weeks = { $n ->
        [one] 1 week
       *[other] { $n } weeks
    }

injury = { $location }: { $severity ->
        [light] light
        [medium] moderate
       *[severe] severe
    }, { $weeks }
injury-permanent = { $location }: lasting damage
injury-lost = { $location }: lost

illness = { $level ->
        [mild] Mild
        [moderate] Moderate
       *[severe] Severe
    } illness, { $weeks }

health-malus = { $stat } -{ $percent }%
injury-effect = { $maluses }, { $permanent ->
        [true] for life
       *[false] until healed
    }.
    { wiki-calc-max-malus }
injury-no-effect = No effect on stats.
illness-effect = All stats -{ $malus }% until healed, and a week of rest restores only { $rest }% of the usual form.
illness-severe-effect = Fighting is not advised: it may prolong the illness.

cut-head = head severed
cut-body = body severed
cut-arm = { $side ->
        [left] left
       *[right] right
    } arm severed
cut-leg = { $side ->
        [left] left
       *[right] right
    } leg severed

## Week

activity-rest = Rest
activity-train = Training
activity-fight = Fight at { $place }
activity-title-fight = Title fight at { $place }
activity-challenge = Challenge at { $place }
activity-melee = Melee at { $place }
activity-travel = Travel, arriving { $continent }
duty-auto = Alternate fighting and training
duty-alternate = Alternate, fights at { $place }
duty-fight = Fight every week at { $place }
duty-train = Train every week
duty-rest = Rest every week

week-injury = Injury: { $injury }
week-after-effect-spared = Lasting damage avoided by the doctor
week-healed = Healed: { $location }
week-ill = Falls ill: { $illness }
week-illness-healed = Illness healed
week-trait = Becomes { $name }
week-revenge = Takes revenge on { $name }
week-grudge = Holds a grudge against { $name }
week-birthday = A year older: { $age } years old
week-season-gains = Season review: { $gains } gains
week-stats = Stats: { $stats }
week-retires-maimed = Retires: too maimed to fight
week-retires = Retires at { $age }

date = Season { $season }, week { $week }
date-in-sentence = season { $season }, week { $week }
year = Anno { $year } ab Urbe condita
detailed = { $what }: { $details }

## Fights

result-beheaded = beheaded
result-dead = died in the arena
result-severed = defeat, { $limb }
result-left-for-dead = left for dead, survives badly wounded
result-knocked-out = defeat, stunned and never got up
result-won = victory
result-lost = defeat
result-gave-up = surrender
result-unfinished = no winner after { $minutes ->
        [one] one minute
       *[other] { $minutes } minutes
    }

against-duel = Against a { $class }{ $stronger ->
        [true] , stronger
       *[false] {""}
    }
against-melee = Melee of { $size }, { $place }{ $stronger ->
        [true] , stronger
       *[false] {""}
    }
fight-against = { $against }{ $refused ->
        [armour] , without armour
       *[none] {""}
    }
fight = { $against }: { $result }, fame { $fame }

place = { $place ->
        [1] 1st
        [2] 2nd
        [3] 3rd
       *[other] { $place }th
    }

## Money

money = Money
flow-upkeep = upkeep
flow-care = care
flow-training = training
flow-entry-fee = entry fees
flow-win-prize = prize money
flow-receipts = gate receipts
flow-champion-bonus = champion's bonus
flow-purchase = purchases
flow-sale = sales
flow-salary = salaries
flow-wage = wages
flow-win-bonus = win bonuses
flow-construction = construction
flow-parcel = plots
flow-maintenance = ludus upkeep
flow-travel = travel

wealth = { $wealth } club
wealth-poor = poor
wealth-modest = modest
wealth-rich = wealthy

## Market

move-observe = Watch { $fighter }
move-sign = Sign { $fighter }: { $terms }
move-release = Release { $fighter }
move-list = Put { $fighter } up for sale
move-unlist = Take { $fighter } off the market
move-keep = Make { $fighter } unsellable
move-unkeep = Make { $fighter } sellable
move-renew = Extend { $fighter }'s contract: { $terms }
move-accept-offer = Sell { $fighter } to { $club } for { $price }
move-offer = Offer { $price } for { $fighter }

market-signed = Signs { $fighter }
market-released = Releases { $fighter }
market-sold = Sells { $fighter } to { $club } for { $price }
market-bought = Buys { $fighter } from { $club } for { $price }
market-countered = { $club } asks { $price } for { $fighter } (an offer is possible this week)
market-club-refused = { $club } turns down the offer for { $fighter }
market-fighter-refused = { $fighter } refuses to join your club
market-renewed = { $fighter } extends their contract
market-renewal-refused = { $fighter } refuses to extend: morale too low
market-terms-refused = { $fighter } refuses your renewal terms and takes it badly
market-sign-refused = { $fighter } refuses your terms and stays free
market-grudge-refused = { $fighter } has not forgotten leaving your club and refuses to sign
market-contract-ended = { $fighter } leaves the club at the end of their contract, free
market-failed = Transfer of { $fighter } impossible: no room, not enough money or fighter gone

unsellable = Arrived recently: sellable from { $date }

## Staff

role = { $role ->
        [trainer] trainer
        [doctor] doctor
       *[recruiter] recruiter
    }
role-title = { $role ->
        [trainer] Trainer
        [doctor] Doctor
       *[recruiter] Recruiter
    }

staff = Staff: { $posts }
staff-none = Staff: none
staff-post = level { $level } { role }
staff-move-hire = Hire a level { $level } { role }
staff-move-hire-gone = Hire a candidate who has left
staff-move-dismiss = Dismiss the { role }
staff-news-hired = Level { $level } { role } hired
staff-news-dismissed = { role-title } dismissed

weeks-left = { $n ->
        [0] last week
        [1] last week
       *[other] { $n } weeks left
    }

## World

continent-europe = Europe
continent-asia = Asia
continent-americas = The Americas
continent-africa = Africa
continent-oceania = Oceania
continent-in-europe = in Europe
continent-in-asia = in Asia
continent-in-americas = in the Americas
continent-in-africa = in Africa
continent-in-oceania = in Oceania

culture = culture: { $culture }

profile-cautious = cautious
profile-aggressive = aggressive
profile-merchant = merchant
profile-mentor = mentor
profile-veteran = veteran
profile-showman = showman

arena-sand = sand
arena-pillars = pillars
arena-narrow = corridor
element-sand = Sand
element-stone = Stone
element-obsidian = Obsidian
element-kelp = Kelp
element-jade = Jade
arena-sand-effect = the sand slows everyone down, archers profit
arena-pillars-effect = the pillars stop shots and block the way
arena-narrow-effect = close combat starts quickly

challenger = { $fighter } at { $place }

headline-title-taken = { $variant ->
        [0] { $challenger } dethrones { $champion } at { $place }!
        [1] Thunderbolt at { $place }: { $champion } falls to { $challenger }
       *[other] { $place } hails its new champion, { $challenger }, victor over { $champion }
    }
headline-title-kept = { $variant ->
        [0] { $champion } keeps the title at { $place } against { $challenger }
        [1] At { $place }, { $challenger } breaks on { $champion }
       *[other] { $champion } still rules { $place }: { $challenger } leaves beaten
    }
headline-title-draw = At { $place }, neither victor nor vanquished: { $champion } keeps the title against { $challenger }
headline-title-stripped = { $former } stripped of the title at { $place } for failing to defend it: { $heir }
headline-heir = the crown goes to { $holder }
headline-heir-empty = the throne stays empty
headline-title-vacated = The champion of { $place } is no more: the crown goes to { $holder }
headline-title-vacated-empty = The champion of { $place } is no more, the throne stays empty
byline-versus = { $champion } against { $challenger }
byline-heir = New champion: { $holder }

headline-champion-bought = { $club } buys { $fighter }, champion of { $place }, for { $price }
headline-closed = Bankrupt: { $club } closes its doors, its fighters go to the market
headline-rivalry = { $club } declares itself your rival: your fights against it will draw crowds
headline-rivalry-ended = { $club } buries the hatchet and ends its rivalry with you
headline-specialty = { $club } earns the title “{ $specialty }” for the three buildings of its school
headline-founded = A new ludus opens its doors: { $club } ({ $culture }), { $continent }

## Newspaper

paper-name = Acta Diurna
paper-issue = { $date }, { $year } · news from the world's arenas
paper-first-issue = News from the world's arenas
paper-no-issue = No issue yet: it comes out at the end of the first week.
paper-older = « Previous issue
paper-newer = Next issue »
paper-latest = Latest issue
paper-club = At home
paper-titles = Title fights
paper-defended = Titles defended
paper-world = World news

## Relations

standing-ally = ally
standing-friend = friend
standing-neutral = neutral
standing-tense = tense
standing-rival = rival

relation-change = { $points }: { $why } ({ $date })
reason-killed = { $fighter } killed { $rival }
reason-beaten = { $fighter } beat { $rival }
reason-title-taken = { $fighter } took their title of { $place }
reason-sold = you sold them { $fighter }
reason-bought = you bought { $fighter } from them
reason-pact-kept = { $fighter } kept their pact with { $rival } in a melee
reason-betrayed = { $fighter } betrayed their pact with { $rival } in a melee

## Common

labelled = { $label }: { $text }
confirm = Confirm
cancel = Cancel
back = Back
next = Next
back-to-list = Back to the list
potential = Potential
personality-title = Personality
record-title = Record
estimated-value = Estimated value
estimated-value-of = Estimated value ≈ { $value }
estimate = ≈ { $value }
negotiate = Negotiate
negotiate-from = Negotiate · from ≈ { $value }
not-ranked = unranked

## Club screen

save-resumed = Game resumed
save-saved = Game saved
save-failed = Could not save: { $error }
save-loaded = Game loaded
save-none = No save
save-unreadable = Unreadable save: { $error }
save-slot = Slot { $slot }: { $game }
save-slot-empty = empty
save-slot-unreadable = unreadable
save-slot-game = { $club }, { $date }, { $wealth } club { $continent }

club-becomes = The club becomes { $wealth }

top-date = Season { $season }, week { $week }: { $phase ->
        [competition] competition
        [great-event] great event
       *[off-season] off-season
    }
top-money = Money: { $money }
view-menu = Menu
view-roster = Fighters
view-fights = Fight summary
view-paper = Acta Diurna
view-colosseums = Colosseums
view-market = Market
view-staff = Staff
view-wiki = 📖
view-wiki-hint = Encyclopedia
view-go = Go to…
wiki-classes = Classes
wiki-weapons = Weapons
wiki-search = Search
wiki-rules = Rules
wiki-history = Historical background
wiki-to-write = To be written.
wiki-card = Card
wiki-spells = Abilities
wiki-configurations = Loadouts
wiki-effect = Effect
wiki-defenses = Defences
wiki-shield-effect = Melee and ranged defences at { $percent }%; it does not parry.
wiki-loadout = { $weapon }, { $off_hand }
wiki-off-hand-free = free hand
wiki-off-hand-both-hands = two-handed
wiki-off-hand-shield = shield
wiki-off-hand-weapon = second weapon
wiki-auto-attack = Basic attack
wiki-used-by = Wielded by
wiki-user = { $class } ({ $loadout })
wiki-resource = { $max }, +{ $per_second }/s
wiki-melee = Melee
wiki-ranged = Ranged
wiki-range = { $range }, { $metres } m
wiki-power = power { $percent }%
wiki-cooldown = cooldown { $seconds } s
wiki-blunt = blunt
wiki-cutting = cutting
wiki-piercing = piercing
wiki-neutral = neutral
wiki-blows = { $n } blows
wiki-mine = lays a mine
wiki-pulls = pulls a held target in
wiki-rushes = rushes into contact
wiki-held-damage = +{ $percent }% damage on a held target
wiki-gathers = gathers { $n } elem.
wiki-bleed = bleeding { $percent }%
wiki-sure-hit = never misses
wiki-accuracy = accuracy { $percent }%
wiki-stun = stun { $percent }%
wiki-over-obstacles = goes over pillars
wiki-area = { $metres } m area
wiki-trap = hidden trap: holds { $seconds } s, +{ $percent }% damage taken
wiki-loadout-speed = Speed at { $percent }%
wiki-loadout-shots = Shots: power at { $power }%, cooldown at { $cooldown }%
wiki-colosseums = Colosseums
wiki-arena = Arena
wiki-arena-floor = { $width } × { $height } m, walking at { $speed }% of speed, { $pillars ->
        [0] no pillars
        [1] 1 pillar
       *[other] { $pillars } pillars
    }
wiki-continent = Continent
wiki-element = Ground element
wiki-element-thrown = Thrown by { $spell }:
wiki-blinds = blinds: -{ $percent }% accuracy, { $seconds } s
wiki-hold = holds { $seconds } s
wiki-hold-damage = holds { $seconds } s, +{ $percent }% damage taken
wiki-poison = poison: -{ $percent }% HP per second, { $seconds } s
wiki-ignores-shield = ignores the shield
wiki-prestige = Prestige
wiki-residents = Ranked at opening
wiki-entry-fee = Entry fee
wiki-win-prize = Victory
wiki-receipts = Gate receipts
wiki-receipts-value = { $base } + { $per_fame } × fame
wiki-champion-bonus = Champion's bonus
wiki-melee-prize = Opening melee
wiki-calcs = Calculations
calc-damage = Damage
calc-defense = Defence
calc-hit = Hitting
calc-stun = Stun
calc-cut = Severed limbs
calc-pierce = Piercing damage
calc-bleed = Bleeding
calc-form = Form and risk
calc-injury = Injuries
calc-illness = Illnesses
wiki-formula = Formula
wiki-calc-damage-formula = Damage = attack × 100 / (100 + defence), rounded up, then multiplied by the ability's power.
wiki-calc-damage-stats = In melee, MA against MD; at range, RA against RD.
wiki-calc-damage-off-hand = A second weapon brings MA down to { $percent }%, except for an ambidextrous fighter.
wiki-calc-defense-formula = A defence D lets only 100 / (100 + D) of the damage through: 100 defence halves it, 300 quarters it. It never cancels it.
wiki-calc-defense-shield = A shield brings MD and RD to { $percent }%.
wiki-calc-hit-formula = Chance to hit = { $even }% × 2 × ACC / (ACC + target's SPD), between { $min }% and { $max }%, then multiplied by the ability's accuracy. With ACC equal to the opponent's SPD, you hit { $even }% of the time.
wiki-calc-hit-location = The blow lands on the head, body, an arm or a leg, with a { $head }%, { $body }%, { $arm }% and { $leg }% chance.
wiki-calc-stun-chance = A blow that does not end the fight stuns with a { $blunt }% chance if blunt, { $cutting }% if cutting, per tenth of max HP it takes; a piercing or neutral blow, never. Each head injury raises this chance by { $head }%. Some abilities stun more or less than others: their entry then gives the share of this chance they have (“stun 200%”: twice as often).
wiki-calc-stun-rise = The stunned fighter stays down { $seconds } s, then gets up with a { $timid }% chance if they are the most timid, up to { $bold }% if the boldest, { $lost } points less per stun after the first. Otherwise they are knocked out and lose, alive.
wiki-calc-cut = A cutting blow that lands may sever the part it hits. A limb, if the target is still fighting, with a { $limb }% chance per tenth of max HP it takes: they leave alive, maimed for life. The head, { $head }% per tenth, or { $fatal }% on the blow that brings it to 0 HP: they die. The body, never.
wiki-calc-pierce = A piercing blow ignores { $ignored }% of the target's defence. If it does not end the fight, it paralyses them with a { $chance }% chance per tenth of max HP it takes: for { $seconds } s, they can neither act nor move, but stay open to blows. It neither stuns nor severs.
wiki-calc-bleed = A blow that lands makes the part it hits bleed with the ability's bleeding chance, if it is not bleeding already: { $percent }% of max HP per second (at least 1), for { $head } s on the head, { $body } s on the body, { $arm } s on an arm, { $leg } s on a leg. Bleeds add up and can kill.
wiki-calc-form-risk = Risk = base × (1 + { $k } × (1 - form / 100)): at form 0, the risk of injury or illness is multiplied by { $max }.
wiki-calc-form-events = Form, out of 100: -{ $fight } per fight, -{ $title } per title defence, -{ $melee } per melee, -{ $training } per week of training, +{ $rest } per week of rest.
wiki-calc-injury-chance = { $percent }% risk of injury per fight at full form, multiplied by the form's risk. A fighter brought to 0 HP survives with a { $survival }% chance, badly wounded; a stunned fighter has a { $stun }% chance of keeping a severe head injury.
wiki-calc-illness-chance = { $percent }% risk of falling ill per week at full form, multiplied by the form's risk. Fighting with a severe illness has a { $chance }% chance of prolonging it by { $min } to { $max } weeks.
wiki-calc-care = Care keeps only { $percent }% of the weeks left, rounded up, at least one.
wiki-calc-max-malus = All injuries together, a stat loses no more than { $max }%.
wiki-severities = Severities
wiki-levels = Levels
wiki-parts = Body parts
wiki-level = Level
wiki-part = Part
wiki-chance = Chance
wiki-healing = Healing
wiki-maluses = Share of penalties
wiki-all-stats = All stats
wiki-rest = Rest
wiki-care = Care
wiki-light = Light
wiki-medium = Moderate
wiki-severe = Severe
wiki-permanent = Lasting
wiki-lost = Lost
wiki-mild = Mild
wiki-moderate = Moderate
wiki-severe-illness = Severe
wiki-never = never
wiki-after-effect = for life
wiki-weeks-range = { $min } to { $max } wk.
wiki-dominant-arm = Dominant arm
wiki-off-arm = Other arm
wiki-leg = Leg

menu-title = Main menu
menu-club = { $club }: { $wealth }, { $continent }
menu-alerts = Alerts
menu-active = { $active } / { $max } active fighters
menu-next-week = Next week
menu-next-week-hint = Play the week (Space)
menu-same-plan = Same plan
menu-same-plan-hint = Repeat last week's plan: same fight, training, rest or challenge for each fighter (melees, titles and travel excepted)
blocker-title = Play the week anyway?
blocker-hurt = { $fighter } is entered in a fight despite their injury or illness
blocker-contract = { $fighter }'s contract ends this week: they will leave free unless renewed
blocker-play = Play anyway
menu-unpaid = ⚠ Not enough money: { $count ->
    [one] 1 fighter
   *[other] { $count } fighters
}
menu-unpaid-hint = The coffers will not pay for the whole week planned: these fighters will rest or go untreated. The week's fight earnings are not counted.
no-fighter-title = No fighters
no-fighter-text = Your ludus has no active fighters left: the week cannot be played. Go to the market to sign one.
no-fighter-market = Go to the market
starter-title = Your first fighter
starter-text = Choose your ludus's first gladiator: one of each class is on offer. The others go back among the market's free agents.
starter-pick = Choose
starter-sheet = See their full card
starter-back = Back to the choice
menu-read-paper = Read the Acta Diurna
calendar-season = Season { $season } · week { $week } of { $weeks }
phase-name = { $phase ->
        [competition] Competition
        [great-event] Great event
       *[off-season] Off-season
    }
week-title = Week { $week }
menu-save = Save
menu-load = Load
menu-new-club = a { $wealth } club
menu-draw-name = Draw a name
menu-new-game-started = New game, { $club }, { $wealth } club { $continent }, seed { $seed }
confirm-new-game = Start a new game with { $club }, { $wealth } club { $continent }? The current game will be lost if it is not saved.
confirm-load = Load slot { $slot } ({ $game })? The current game will be lost if it is not saved.
confirm-overwrite = Overwrite slot { $slot } ({ $game })?
confirm-older-autosaves = The autosave cannot be read; playing this game will gradually erase the earlier ones, including this one: { $game }.
menu-language = Language:

pending-market = Market: { $what }
pending-staff = Staff: { $what }
pending-ludus = { $school }: { $what }
pending-counter-offer = Market: { $club } asks { $price } for { $fighter }

alert-debts = Debts: { $money }
alert-injury = { $fighter }: injury, { $injury }
alert-tired = { $fighter }: tired (form { $form })
alert-unpaid = { $fighter }: not enough money for their week
alert-title-defense = { $fighter }: title of { $place } to defend by { $week }
alert-title-forfeit = { $fighter } gives up the title of { $place }: they lose it after { $week }
alert-sale-offer = { $club } wants to buy { $fighter } for { $price } (accept at the market this week)
alert-built = Work done on plot { $plot }: { $building }
alert-rival = { $club } has been your rival since { $since }: receipts at { $receipts }%, fame +{ $fame } per fight
alert-no-fighter = No fighters left: sign a free agent at the market

roster-fighter = Fighter
roster-age = Age
roster-form = Form
roster-morale = Morale
roster-fame = Fame
roster-condition = Condition
roster-intro = A fighter's orders hold every week, until further notice. Their name opens their card, where an exception for this week can be chosen.
roster-orders = Orders:
roster-orders-hint = What they do each week, unless an exception is chosen on their card. Injured or tired, they rest; the opening melee and a title defence, unless you give it up, come first.
roster-orders-all = Orders for all…
roster-map = World map
view-map = World map
map-intro = A fighter only fights on the continent where they are; getting there takes a week of travel. Click a colosseum to send your fighters there: the bigger it is, the higher its prestige, and the most prestigious of each continent is circled.
map-details = { $continent }, prestige { $prestige }, entry fee { $fee }
map-fighter-week = { $continent } · { $activity }
map-travelling = { $fighter }, on the way
map-close = Close
map-send = Send
map-send-hint = Their orders become to fight here. On another continent, they first travel for a week (travel { $travel }), then stay: they fight there, but neither train nor get treated there.
roster-away = { $continent }
roster-away-hint = They are on another continent: they fight there, but neither train nor get treated there.
roster-homebound = On the way: { $continent }
roster-homebound-hint = They just joined the club from another continent: they travel this week, like a week of rest.
roster-exception = exception this week
roster-exception-hint = Their week does not follow their orders: it was chosen on their card.
roster-defend = Defend the title of { $place } by { $week } ({ $left ->
        [0] this week
        [one] { $left } week left
       *[other] { $left } weeks left
    })
roster-defend-hint = Checked, they defend the title in the last two weeks, unless injured, ill or tired. Unchecked, they do not show up and the title goes to the best ranked. A title fight can also be chosen on their card.
roster-unpaid = lack of money
roster-unpaid-hint = The coffers will not pay for their week, once salaries, works, building upkeep and the fighters before them in the list are paid: they will rest or go untreated. Fight earnings are not counted.
roster-age-years = { $age } years old
roster-fit = Fit
roster-fame-chip = Fame { $fame }
roster-fame-hint = What the crowd knows of them: it rises with victories and spectacle, and fills the stands.
roster-recent = Arrived recently
roster-loadout = { $loadout } · ease { $ease }%
roster-ease-hint = The equipment chosen for the week and the fighter's ease with it, which rises with each fight.
roster-former = Former fighters ({ $count })
roster-care = with care
roster-no-armour = without armour

sheet-this-week = This week
sheet-make-orders = Make it their orders
sheet-make-orders-hint = They will do the same each week, until further notice.
sheet-career-over = Career over
sheet-history = History
sheet-no-history = No week played yet.
sheet-record = { $period } { $wins } W · { $losses } L · { $draws } D
sheet-previous = Previous fighter: { $fighter } (left arrow)
sheet-next = Next fighter: { $fighter } (right arrow)
sheet-title = { $fighter }, { $age } years old
sheet-right-handed = right-handed
sheet-left-handed = left-handed
sheet-ambidextrous = ambidextrous
sheet-loadout = Fighter's loadout
origin-place = { $culture } ({ $continent })
sheet-condition = Condition
sheet-tie = Loyalty
sheet-tie-hint = What they feel for the club, from -100 to +100: it rises with each week spent here. Loyal, they hesitate to leave; released or sold, they hold a grudge and may refuse to come back.
sheet-career = Career
sheet-season = Season
sheet-stats = Attributes
sheet-ease-title = Ease
sheet-health = Health
sheet-healthy = In good health
sheet-stat-hover = Trained { $trained }, in combat { $fighting }
    Full bar: the best active fighter ({ $best })
ease-title = Ease
sheet-retired-maimed = Retired, too maimed
sheet-retired = Retired
sheet-dead = Died in the arena
sheet-sold = Sold
sheet-released = Released

summary-at = at { $place }
summary-time = { $seconds } s
summary-seed = Seed { $seed }
summary-money-chip = Money { $money }
summary-fame-chip = Fame { $fame }
summary-yours = Your fighter
summary-opponent = { $them }
summary-damage-dealt = Damage dealt
summary-damage-taken = Damage taken
summary-spells-cast = Abilities used
summary-misses = Misses
summary-stuns = Stuns
summary-hp-left = HP left
summary-watch-again = Watch again

week-kind-rest = Rest
week-kind-train = Train
week-kind-fight = Fight
week-kind-melee = Melee
week-kind-travel = Travel
plan-where = Where, entry fee
plan-free = free
plan-fee-hint = Entry fee, paid from the club's money.
plan-where-to = Where to, travel cost
plan-travel-hint = A week of travel, as restful as a week of rest. Over there, they fight in the continent's colosseums, but neither train nor get treated, far from the ludus.
plan-homebound = They just joined the club: this week, they travel, arriving { $continent }, at no cost to the club.
plan-opponent = Opponent
plan-opponent-likely = By rating: probably { $name }, { $class }
plan-opponent-ranking = By rating
plan-likely-others = { $others ->
    [one] Or another at the same rating.
   *[other] Or one of { $others } others at the same rating.
}
plan-melee-opponents = In a melee, everyone against everyone: no opponent to choose.
plan-orders = Orders
plan-weapons = Weapons:
plan-care = Treat ({ $cost })
plan-care-unaffordable = Treat ({ $cost }): not enough money
plan-focus = Train: { $stat }
plan-focus-all = all stats
plan-no-armour = Without armour
plan-no-armour-gain = fame +{ $fame }
plan-no-armour-risk = defences much reduced
plan-surrender = Surrender: { $choice }
plan-surrender-own = by temperament ({ $percent }% of their HP)
plan-surrender-at = at { $percent }% of their HP
plan-surrender-never = never, to the death
plan-surrender-hint = Their orders for every fight, until further notice. Whoever gives up runs for the gate: they may still be struck there, but are rarely finished off. Whoever holds on longer risks the fatal blow more.
plan-fight-ill-advised = Fight not advised
plan-challenge-rival = { $name }, Elo { $elo }{ $grudge ->
        [true] , revenge to take
       *[false] {""}
    }{ $accepts ->
        [false] : refuses
       *[true] {""}
    }
plan-forecast = Expected effect
plan-forecast-injury = Injury risk: { $percent }%
plan-forecast-injury-hint = At today's form, on top of the injuries of the fight itself. It rises as form drops.
plan-forecast-fee = Entry fee:
plan-forecast-care = Care: { $cost }

## Colosseums and rival clubs

continent-colosseums = Colosseums ({ $count })
continent-clubs = Rival clubs ({ $count })
colosseums-none = No colosseum of this level on this continent yet
continent-home = { $continent } (home)
clubs-culture = Culture
clubs-profile = Profile
clubs-wealth = Wealth
clubs-fighters = Fighters
clubs-relation = Relation
clubs-titles = Titles
champion-of = Champion of { $place }: { $fighter }
standing-ranked = { $place }, Elo { $elo }
standing-champion = champion, { $standing }
prestige-all = All
prestige-major = Major
prestige-t1 = T1
prestige-t2 = T2

rival-closed = Closed, ruined: { $date }
rival-description = { $profile } and { $wealth } club, { $culture }, { $continent }, { $fighters ->
        [one] { $fighters } active fighter
       *[other] { $fighters } active fighters
    } (at most { $max })
rival-relation = Relation with { $club }: { $relation }
rival-history = What happened between you
rival-gone = { $gone ->
        [one] 1 former fighter: retired, dead, sold or released
       *[other] { $gone } former fighters: retired, dead, sold or released
    }

colosseum-arena-chip = Arena: { $arena }
colosseum-prestige = Prestige { $prestige } / 5
colosseum-fee-chip = Entry fee { $fee }
colosseum-fee-travel = On another continent than yours: a week of travel first, { $travel } more.
colosseum-prize-chip = Victory { $prize }
colosseum-bonus-chip = Champion's bonus { $bonus }
colosseum-champion = Champion:
colosseum-no-champion = none
colosseum-defend-by = to defend by { $deadline }
colosseum-title-since = Title defended or taken in { $since }
ranked-unnamed = no. { $number }
ranking-rank = Rank
ranking-club = Club
ranking-elo = Elo
ranking-no-club = no club
recap-title = Elo ranking at { $place } after the week
recap-week = Week
recap-new = new
colosseum-honours = Roll of honour ({ $reigns } { $reigns ->
        [one] reign
       *[other] reigns
    })
reign = { $club }, from { $from } to { $end ->
        [current] today
       *[other] { $until }
    }, { $defenses ->
        [0] no defences
        [one] { $defenses } defence
       *[other] { $defenses } defences
    }{ $end ->
        [beaten] , beaten
        [stripped] , stripped for not defending
        [died] , died with the title
        [retired] , retired with the title
        [vacated] , left with the title
       *[current] {""}
    }
reign-for = for { $club }
reign-no-club = no club

## Market (view)

market-roster = Squad { $active } / { $max } · { $free ->
        [0] no free place
        [1] one free place
       *[other] { $free } free places
    }
market-count = { $count ->
        [one] { $count } fighter
       *[other] { $count } fighters
    }
market-count-of = of { $total }
market-search = Search
market-search-hint = Name, club…
market-rules = One observation and one offer per week; the rival club answers an offer at the end of the week, then the fighter. A name shows the fighter on the right.
market-no-move = no decision
market-pick = Click a name in the list to see the fighter here.
market-card-profile = { $class } · { $age } years old · fame { $fame }
market-full-sheet = Full card
market-seen = Seen
market-col-fame = Fame
market-col-wage = Wage
market-col-value = Value
market-col-fighter = Fighter · club
market-seen-weeks = { $weeks } wk.
market-free-agent = Free agent · no club
market-scouted = What the recruiter sees
market-faced-with = against
market-band-hint = Band: estimated range · light mark: { $fighter }
market-temperament = Temperament
market-offer-answer = The club answers an offer at the end of the week.
market-actions = Decisions
market-this-week = This week
market-tab-free = Free agents
market-tab-rivals = Rival clubs
market-tab-yours = Your fighters
market-sale-status = Sale
market-contract = Contract
market-asked-wage = Wage asked
wage = { $wage } / wk.
contract-until = { $wage } / wk.{ $bonus ->
        [0] {""}
       *[other] , win bonus { $bonus }
    } until season { $season }
contract-last-season = { $wage } / wk.{ $bonus ->
        [0] {""}
       *[other] , win bonus { $bonus }
    }, last season: leaves in the off-season unless extended
terms = { $wage } / wk., win bonus { $bonus }, { $seasons ->
        [1] 1 more season
       *[other] { $seasons } more seasons
    }
terms-wage = Wage
terms-bonus = Bonus
terms-seasons = Seasons
terms-hint = Wage per week, bonus per duel won, seasons after this one. A fighter counts part of the bonus in their wage; in good spirits, they accept less than they ask.
contract-title = { $fighter }'s contract
contract-profile = { $class }, { $age } years old, record { $record }, morale { $morale }
contract-asks = They ask: { $terms }
contract-worth = They count { $worth } / wk., expected bonus included: about { $season } per season for the club.
contract-mood = { $mood ->
        [signs] They should sign.
        [hesitates] They hesitate: a little more.
        [unhappy] Their morale is too low: they will not extend at any price.
       *[refuses] They will refuse these terms.
    }
contract-propose = Propose
contract-withdraw = Withdraw the offer
renew = Extend ({ $wage } / wk.)
market-listed = For sale
market-counter-offer = { $club } asks { $price } for { $fighter }
market-offer-this-price = Offer this price
market-offer-for = Offer for { $fighter }:
market-rival-refuses = { $club } is your rival: it refuses to deal with you
market-make-offer = Make the offer
market-free-agents = Free to sign; they fight in the colosseums without paying entry fees.
filter-age = Age
filter-to = to
filter-fame = Min. fame
filter-wins = Min. wins
filter-win-rate = Min. win rate
filter-clear = Show all
filter-class = Class
filter-every-class = All
filter-seen = Already observed
outside-club = Club: { $club }
compare-with = Compare with
compare-none = Nobody
never-observed = Never observed
observed = Observed { $weeks }
observe = Observe
observe-again = Observe (already { $weeks } wk.)
sign = Sign
sign-for = Sign · { $wage }
unlist = Take off sale
unkeep = Make sellable
keep = Unsellable
list = Put up for sale
accept-offer = Accept { $club }: { $price }
refuse-offer = Refuse
release = Release

## Staff (view)

staff-intro = The trainer makes training more profitable and less tiring, the doctor makes care more effective and avoids lasting damage, the recruiter shows observed fighters better. Candidates come and go on the market, each with their stats and salary, and rival clubs hire there too. Salaries are paid every week, even on credit; a change counts from the week being played.
staff-candidates = Candidates
staff-tab-held = { $role } (level { $level })
staff-salary = Salary { $salary } / wk.
staff-session = Session { $session }
staff-session-hint = Price of each training session
staff-progress = Progress +{ $progress }%
staff-form = Form spared { $form }
staff-care-weeks = Recovery { $kept }%
staff-care-weeks-hint = Share of the weeks off left after care
staff-care-cost = Care cost { $cost }%
staff-spared = Lasting damage avoided { $spared }%
staff-revealed = { $revealed ->
        [one] +{ $revealed } stat / wk.
       *[other] +{ $revealed } stats / wk.
    }
staff-ranges = Ranges { $width }%
staff-ranges-hint = Width of an observed fighter's stat ranges, compared to the usual
staff-potential = { $potential ->
        [0] Potential not estimated
       *[other] Potential ± { $potential }%
    }
staff-personality = { $seen ->
        [true] Personality seen
       *[false] Personality hidden
    }
staff-ease = { $seen ->
        [true] Ease seen
       *[false] Ease hidden
    }
staff-nobody = Nobody
staff-no-candidate = No candidate on the market
staff-level = Level { $level }
dismiss = Dismiss
hire = Hire

## Combat screen

controls = Controls
speed-slow = ×0.5
speed-normal = ×1
speed-fast = ×1.5
hold = Hold
step-decision = Next decision
skip-to-result = Skip to the result
continue = Continue
pause = Pause
resume = Resume
leave-fight = Leave the fight
presentation = Fighters' presentation
presentation-fighter = Fighter
presentation-class = Class
presentation-loadout = Loadout
presentation-elo = Elo
presentation-season = Season
presentation-career = Career
presentation-armour = Armour
presentation-unranked = unranked
presentation-armoured = With armour
presentation-open = Presentation
timer = Timer
mana = Mana
endurance = Endurance
elements = Elements
spell-ready = ready
spell-recharging = { $seconds } s
spell-too-dear = too costly
spell-auto-attack = Basic attack: only when no other ability is affordable or useful
cost-mana = { $amount } mana
cost-endurance = { $amount } end.
cost-elements = { $amount } elem.
options = Options
options-graphics = Graphics
options-audio = Audio
options-language = Language
close = Close
bug-report = Report a bug
bug-report-hint = Gathers the crash report, the last three autosaves and your settings in an archive to attach to the report.
bug-report-written = Archive created: { $path }
bug-report-issues = Report the bug on GitHub, with the archive attached
bug-report-failed = Could not create the archive: { $error }

fighter-number = fighter { $number }
result-time-up = Time is up: nobody wins the fight.
result-winner = { $winner } wins the fight.
result-opponent = { $name }, the opponent,
result-no-winner = Nobody wins the fight.
result-out = Out of the fight: { $ways }.
verdict-victory = Victory!
verdict-defeat = Defeat
verdict-no-winner = No winner
out-dead = { $who } is killed.
out-gave-up = { $who } gives up.
out-eliminated = { $who } is eliminated for lack of blows.
out-knocked-out = { $who } is knocked out.
out-left-for-dead = { $who } falls, left for dead, but survives.
out-beheaded = { $who } is beheaded.
out-severed = { $who } has a limb severed.
out-count-dead = { $count ->
        [one] 1 killed
       *[other] { $count } killed
    }
out-count-gave-up = { $count ->
        [one] 1 surrender
       *[other] { $count } surrenders
    }
out-count-eliminated = { $count ->
        [one] 1 eliminated for lack of blows
       *[other] { $count } eliminated for lack of blows
    }
out-count-knocked-out = { $count } KO
out-count-left-for-dead = { $count ->
        [one] 1 left for dead
       *[other] { $count } left for dead
    }
out-count-beheaded = { $count ->
        [one] 1 beheaded
       *[other] { $count } beheaded
    }
out-count-severed = { $count ->
        [one] 1 limb severed
       *[other] { $count } limbs severed
    }
feed = Play by play
feed-hit = { $caster }: { $spell } on { $target }, -{ $damage } HP
feed-hit-part = { $caster }: { $spell } on { $target }, -{ $damage } HP ({ $part })
feed-caught = { $caster }: { $spell } on { $target }, caught
feed-miss = { $caster }: { $spell } on { $target }, missed
feed-blast = A mine strikes { $target }, -{ $damage } HP
feed-trap = A trap bites { $target }, -{ $damage } HP
feed-trapped = { $percent ->
        [0] { $who } is held.
       *[other] { $who } is trapped: +{ $percent }% damage taken.
    }
feed-pulled = { $caster } pulls { $target } in.
feed-rushed = { $caster } rushes at { $target }.
feed-rush-stopped = { $caster } rushes at { $target } but falls short.
feed-freed = { $who } breaks free.
feed-poisoned = { $who } is poisoned: -{ $percent }% HP per second.
feed-paralysed = { $who } is paralysed.
feed-bleeding = { $who } bleeds ({ $part }).
feed-blinded = { $who } is blinded: -{ $percent }% accuracy.
feed-stunned = { $who } is stunned.
feed-rise = { $who } gets up.
feed-flee = { $who } gives up and runs for the gate.
feed-severed = { $who } loses a limb ({ $part }).
feed-pact = { $a } and { $b } become allies.
feed-betrayal = { $betrayer } betrays their ally.
feed-pact-ended = The alliance between { $a } and { $b } ends.
popup-damage = -{ $damage }
popup-miss = miss
popup-bleeding = bleeds
popup-blinded = blinded
popup-trapped = trapped
popup-pulled = pulled
popup-poisoned = poisoned
popup-paralysed = paralysed
popup-stunned = stunned
popup-knocked-out = KO
popup-gave-up = gives up
popup-flee = flees
popup-severed = severed!
popup-beheaded = beheaded!
state-stunned = Stunned, { $seconds } s
state-bleeding = Bleeding: { $part }, { $seconds } s
state-blinded = Blinded: -{ $percent }% accuracy, { $seconds } s
state-trapped = { $percent ->
        [0] Held, { $seconds } s
       *[other] Trapped: +{ $percent }% damage taken, { $seconds } s
    }
state-poisoned = Poisoned: -{ $percent }% HP per second, { $seconds } s
state-paralysed = Paralysed, { $seconds } s
state-stunned-hint = Down: does not act and cannot be hit. If they do not get up, they are knocked out.
state-bleeding-hint = This body part loses HP every second, until the bleeding ends.
state-blinded-hint = Their attacks hit less often. Accuracy losses add up.
state-trapped-hint = { $percent ->
        [0] Held: they can neither act nor move, but stay open to blows. The first blow that takes HP from them frees them.
       *[other] Trapped: they can neither act nor move and take { $percent }% more damage. The first blow that takes HP from them frees them.
    }
state-poisoned-hint = Loses a share of their max HP every second, until the poison ends.
state-paralysed-hint = Can neither act nor move, but stays open to blows, which do not free them.
final-duel = Final duel
elimination-next = Elimination in { $seconds } s: { $out ->
        [1] 1 fighter goes out
       *[other] { $out } fighters go out
    }
elimination-threshold = To stay, more than { $threshold ->
        [one] { $threshold } damage
       *[other] { $threshold } damage
    } since the last elimination
elimination-standing = { $fighter }: { $damage } damage, { $danger ->
        [true] eliminated if nothing changes
       *[false] safe
    }

## Main menu

title-continue = Continue
title-autosave-unreadable = The last autosave is unreadable or missing.
title-continue-older = Resume the previous one
title-load = Load a game
title-new-game = New game
title-quit = Quit
new-continent = Continent
new-culture = Culture
new-name = Club name
new-colour = Club colour
new-wealth = Start with:
game = Game
main-menu = Main menu
fullscreen = Full screen
entrance-option = Fighters' entrance before the fight
fatal-blow-option = Fatal blow in slow motion in a duel
replay = Replay
interface-size = Interface size:
text-size = Text size:
music = Music
effects = Effects

## Design data

class-gladiateur = Gladiator
class-maitre-terrain = Master of the Ground
class-chasseur = Hunter
class-retiaire = Retiarius
class-pugiliste = Pugilist

weapon-sword = Sword
weapon-rune-dagger = Rune dagger
weapon-bow = Bow
weapon-trident = Trident
weapon-cestus = Cestus
weapon-shield = Shield
loadout-sword-shield = Sword and shield
loadout-two-swords = Two swords
loadout-dagger-shield = Dagger and shield
loadout-two-daggers = Two daggers
loadout-heavy-bow = Heavy bow
loadout-light-bow = Light bow
loadout-trident-net = Trident and net
loadout-trident-dagger = Trident and dagger
loadout-leaded-cestus = Leaded cestus
loadout-leather-cestus = Leather cestus

colosseum-arles = Arles
colosseum-rome = Rome
colosseum-merida = Mérida
colosseum-samarcande = Samarkand
colosseum-chang_an = Chang'an
colosseum-karakorum = Karakorum
colosseum-cahokia = Cahokia
colosseum-cuzco = Cuzco
colosseum-tenochtitlan = Tenochtitlan
colosseum-mbanza_kongo = Mbanza Kongo
colosseum-grand_zimbabwe = Great Zimbabwe
colosseum-musumba = Musumba
colosseum-nan_madol = Nan Madol
colosseum-rapa_nui = Rapa Nui
colosseum-ngapuhi = Ngāpuhi

culture-rome = Rome
culture-grece = Greece
culture-celtes = Celts
culture-germains = Germanic peoples
culture-steppe = Steppe
culture-asie_est = East Asia
culture-inde = India
culture-asie_ouest = West Asia
culture-arabe = Arab world
culture-afrique = African tribes
culture-amerindiens = Native American tribes
culture-mesoamerique = Mesoamerica
culture-amerique_sud = South American tribes
culture-oceanie = Oceanian tribes

school-ludus = Ludus
school-palestre = Palaestra
school-dun = Dún
school-halle = Hall
school-ordu = Ordu
school-dojo = Dōjō
school-akhara = Akhara
school-zourkhaneh = Zurkhaneh
school-dar = Dar
school-kraal = Kraal
school-loge = Lodge
school-calmecac = Calmecac
school-kancha = Kancha
school-whare = Whare

# "of" before a club or fighter name: English needs no elision ($vowel is ignored).
club-de = {"of "}
club-ludus = Ludus { $name }
club-familia = Familia { $name }
club-domus = Domus { $name }
club-palestre = Palaestra { club-de }{ $name }
club-gymnase = Gymnasium { club-de }{ $name }
club-clan = Clan { club-de }{ $name }
club-tribu = Tribe { club-de }{ $name }
club-halle = Hall { club-de }{ $name }
club-bande = Band { club-de }{ $name }
club-ordu = Ordu { club-de }{ $name }
club-horde = Horde { club-de }{ $name }
club-dojo = Dōjō { $name }
club-maison_asie = House { $name }
club-ecole = School { $name }
club-akhara = Akhara { club-de }{ $name }
club-ashram = Ashram { club-de }{ $name }
club-zourkhaneh = Zurkhaneh { club-de }{ $name }
club-maison = House { club-de }{ $name }
club-dar = Dar { $name }
club-bayt = Bayt { $name }
club-kraal = Kraal { club-de }{ $name }
club-lignee = Lineage { club-de }{ $name }
club-loge = Lodge { club-de }{ $name }
club-cercle = Circle { club-de }{ $name }
club-maison_aigle = Eagle House { club-de }{ $name }
club-maison_jaguar = Jaguar House { club-de }{ $name }
club-calmecac = Calmecac { club-de }{ $name }
club-ayllu = Ayllu { club-de }{ $name }
club-whare = Whare { $name }
club-pa = Pā { club-de }{ $name }
club-numbered = { $club } { $number }

ludus-intro = Each plot holds one building, up to three of the same. Each copy yields less than the one before: its full effect, then 60%, then 30%. Construction is paid when decided, upkeep every week once the building stands.
ludus-entrance = Entrance
ludus-free-plot = Free plot
ludus-parcel = Neighbouring plot
ludus-copy-share = Copy { $rank } · { $share }%
ludus-works = Under construction
ludus-family-copies = { $family } · { $copies ->
    [one] { $copies } copy
   *[other] { $copies } copies
} of { $most }
ludus-total = Effect of all copies
ludus-next = One more copy: { $effect } in total ({ $share }% of the effect).
ludus-most = { $most } copies: the maximum.
ludus-works-left = Works: { $weeks } wk. left
ludus-upkeep-week = Upkeep: { $upkeep } / week
ludus-demolish = Demolish
ludus-cancel-build = Cancel the construction
ludus-demolish-note = Demolishing frees the plot; the construction is not refunded.
ludus-catalog = What one more copy would bring.
ludus-terms = Price { $price } · upkeep { $upkeep } / wk. · works { $weeks } wk.
ludus-build = Build
ludus-parcel-subtitle = Outside the club's land for now.
ludus-parcel-text = Buying it adds a free plot and makes its neighbours buyable. Each plot bought makes the next one dearer.
ludus-parcel-far = Not yet next to the club's land: first buy a plot that touches it.
ludus-buy = Buy ({ $price })
ludus-no-parcel = No more plots to buy
ludus-cost = −{ $cost }
ludus-works-line = { $building }: construction, { $weeks } wk. left
ludus-no-works = No works planned
ludus-upkeep-total = Building upkeep
ludus-per-week = { $upkeep } / week
ludus-left = Money after these decisions: { $money }
ludus-move-build = Build: { $building }, plot { $plot }
ludus-move-demolish = Demolish plot { $plot }
ludus-move-parcel = Buy a plot
ludus-specialties = Specialties
ludus-specialty-at = { $specialty } at { $needed }

family-entrainement = Training
family-soins = Care
family-intendance = Stewardship

specialty-ecole_renommee = Renowned school
specialty-club_medecins = Doctors' club
specialty-club_bien_tenu = Well-kept club

building-terrain_entrainement = Training ground
building-ecole_recrues = Recruits' school
building-infirmerie = Infirmary
building-bains = Baths
building-dortoirs = Dormitories
building-grenier = Granary
building-sanctuaire = Shrine

building-terrain_entrainement-desc = The sand yard where fighters train: each session brings more.
building-ecole_recrues-desc = Weapon masters for the young: fighters under 23 progress faster.
building-infirmerie-desc = Beds and instruments for the doctor. Without a doctor, the infirmary is useless.
building-bains-desc = Hot baths and massages: a resting fighter recovers more form in the week.
building-dortoirs-desc = The fighters' quarters: better housed, they keep their morale.
building-grenier-desc = Supplies bought in bulk: feeding the fighters costs less.
building-sanctuaire-desc = A place of prayer, to collect oneself before the great fights.

effect-training = Training +{ $value }%
effect-youth = Progress of under-23s +{ $value }%
effect-healing = Recovery −{ $value } points, with a doctor
effect-rest = Form at rest +{ $value }%
effect-morale = Morale +{ $value } / wk.
effect-upkeep = Fighters' upkeep −{ $value }%
effect-big-fights = Morale before great fights +{ $value }
