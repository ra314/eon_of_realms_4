# Age of Kings (DS) — all in-game text

Extracted from the user's own ROM by `scripts/dump_strings.py`. Two sources:

* **Part 1 — String bank** (`rom/data/6343aad3`, 3617 strings, Huffman-coded UTF-16 using the game's custom
  char set; tree = `rom/data/5bd5bf80`; hash→id table at arm9 0x0219054c). IDs are the in-game string ids
  (`Strings::Get` 0x020374ec). String keys are sdbm hashes; derived keys are the base hash continued with
  a suffix (`_s` short name, `_DESC` description, `_blurb`, `_snippet`), which is how names are linked to descriptions below.
* **Part 2 — History/encyclopedia text** (`rom/data/2564ffdd`, plain custom-encoded UTF-16, no Huffman).
  Titles and boundaries come from the Great Library menu `rom/data/2b46b81a` (title string id → text key) and the
  offset index `rom/data/29507a95` (text key → byte offset); see notes/formats.md. ### = category, #### = entry.

Characters outside ASCII: 0x5D=â, 0x5E=ä, 0x5F=è, 0x60=é, 0x61=ê. `{YES}`/`{NO}`/`{N}` are printf placeholders. Strings
that are placeholders (`[?\`, `(deleted)`, `delete me!`) are omitted.

## Part 1A — Names with linked descriptions (units, buildings, techs, heroes, AI personalities, snippets)

### (deleted)  (id 12)

### Attila  (id 14)
- **DESC** (id 15): Attila is aggressive and merciless. He loves a good battle and will go to great lengths to find one.

### Ave  (id 16)
- **DESC** (id 17): Ave has no particular strengths or weaknesses. He builds, researches, attacks, defends - and looks good doing it!

### Attila-easy  (id 18)
- **DESC** (id 19): Attila is aggressive and merciless. He loves a good battle and will go to great lengths to find one.

### Attila-med  (id 20)
- **DESC** (id 21): Attila is aggressive and merciless. He loves a good battle and will go to great lengths to find one.

### Attila-hard  (id 22)
- **DESC** (id 23): Attila is aggressive and merciless. He loves a good battle and will go to great lengths to find one.

### Ave-easy  (id 24)
- **DESC** (id 25): Ave has no particular strengths or weaknesses. He builds, researches, attacks, defends - and looks good doing it!

### Ave-med  (id 26)
- **DESC** (id 27): Ave has no particular strengths or weaknesses. He builds, researches, attacks, defends - and looks good doing it!

### Ave-hard  (id 28)
- **DESC** (id 29): Ave has no particular strengths or weaknesses. He builds, researches, attacks, defends - and looks good doing it!

### Newton  (id 30)
- **DESC** (id 31): Newton is enthralled by the light of scientific progress, and delights in seeing his units trained to the latest specifications.

### Newton-easy  (id 32)
- **DESC** (id 33): Newton is enthralled by the light of scientific progress, and delights in seeing his units trained to the latest specifications.

### Newton-med  (id 34)
- **DESC** (id 35): Newton is enthralled by the light of scientific progress, and delights in seeing his units trained to the latest specifications.

### Newton-hard  (id 36)
- **DESC** (id 37): Newton is enthralled by the light of scientific progress, and delights in seeing his units trained to the latest specifications.

### Turtle  (id 38)
- **DESC** (id 39): Turtle is a dangerous opponent. He's docile and defensive by nature, but not weak!

### Turtle-easy  (id 40)
- **DESC** (id 41): Turtle is a dangerous opponent. He's docile and defensive by nature, but not weak!

### Turtle-med  (id 42)
- **DESC** (id 43): Turtle is a dangerous opponent. He's docile and defensive by nature, but not weak!

### Turtle-hard  (id 44)
- **DESC** (id 45): Turtle is a dangerous opponent. He's docile and defensive by nature, but not weak!

### Agincourt  (id 50)
- **snippet** (id 51): Set Piece Battle! Play as either side in this lengendary battle of the Hundred Years' War. Best played as Britons (Player 1) against Franks (Player 2).

### Arabia  (id 52)
- **snippet** (id 53): The vast, arid lands of the Arab Kingdoms.

### King of the Mountain  (id 54)
- **snippet** (id 55): A resource-rich, mountainous island is the central link between several neighboring isles.

### Archipelago Large  (id 56)
- **snippet** (id 57): A massive complex of interconnected islands ranging from tiny to huge, and featuring a variety of terrain.

### Archipelago  (id 58)
- **snippet** (id 59): A tight gathering of many grassy islands linked by short bridges.

### Archipelago Small  (id 60)
- **snippet** (id 61): An intensely compact set of linked islands.

### Asia Major  (id 62)
- **snippet** (id 63): A colossal map representing all of Asia. Radically divergent terrains and wide open areas present a unique conquest challenge.

### Black Forest  (id 64)
- **snippet** (id 65): An immense forest with a spidery network of roads - the perfect place for an ambush!

### Bridge  (id 66)
- **snippet** (id 67): A single bridge provides the only link between two small lands.

### Bridges Large  (id 68)
- **snippet** (id 69): Enormous plots of land split by a massive body of water. Long bridges and a small network of islands provide the link.

### Bridges  (id 70)
- **snippet** (id 71): A wide waterway splits two forested grasslands. They are connected by long bridges placed on opposite edges.

### Britainnia  (id 72)
- **snippet** (id 73): The island empire of the Britons, stretching from Cornwall to Scotland.

### Canals  (id 74)
- **snippet** (id 75): Long stretches of interconnected rivers subdivide the grass and swamplands of this medium-sized map.

### Riverlands  (id 76)
- **snippet** (id 77): A landscape strewn with a myriad of wide, impassable rivers. The risk of entrapment is always present.

### Castles  (id 78)
- **snippet** (id 79): A staged-conquest map heavy on mountains and carved up by a dense road network. Custom-built for unbridled castle-building!

### Corner Kingdoms  (id 80)
- **snippet** (id 81): A large, unclaimed central landmass bordered by satellite island territories.

### Crossroads  (id 82)
- **snippet** (id 83): Twisting roadways zig and zag over and around mountain peaks, all colliding in a central junction in this medium-sized map.

### Skirmish - Desert  (id 84)
- **snippet** (id 85): Set Piece Battle! Face off against an opponent on this balanced desert engagement.

### Swamplands  (id 86)
- **snippet** (id 87): Fiercely contested roadways meander about this endless stretch of swampy wasteland.

### France  (id 88)
- **snippet** (id 89): The long-disputed plains, forests, and mountains of medieval France.

### Germania  (id 90)
- **snippet** (id 91): A medium-sized map of the German countryside from Bavaria to the North Atlantic.

### Hannibal's Crossing  (id 92)
- **snippet** (id 93): Player 1 must cross the Alps and pillage the Roman settlement. Player 2 must hold off the elephants! Play as Mongols (Player 1) versus Britons (Player 2), with Fog and Blackmap ON.

### Hastings  (id 94)
- **snippet** (id 95): Set Piece Battle! Play as Norman invaders or Anglo-Saxon defenders in this historical battle that shaped the course of England's history. Best played as Franks (Player 1) against Britons (Player 2).

### High Pass  (id 96)
- **snippet** (id 97): A small concentrated map with grassy fields and a coveted central path through a large dividing range of highlands.

### Khyber Pass  (id 98)
- **snippet** (id 99): Set Piece Battle! Fight to control this strategic route through the mountains of Afghanistan. Best played as Saracens (Player 1) against Mongols (Player 2).

### Moats  (id 100)
- **snippet** (id 101): Small, symmetrical grasslands are divided by a wide lake. Ideal locations abound for moated towns and castles.

### Nippon  (id 102)
- **snippet** (id 103): The narrow and mountainous Japanese isles.

### Oasis  (id 104)
- **snippet** (id 105): A fertile, green sanctuary lies in the center of this small desert wasteland.

### Outremer  (id 106)
- **snippet** (id 107): The Crusader Kingdoms, etched out of the turbulent, sand-swept Holy Lands.

### Skirmish - Plains  (id 108)
- **snippet** (id 109): Set Piece Battle! Face off against an opponent on this balanced open-field encounter.

### Ring  (id 110)
- **snippet** (id 111): A medium-sized ring-shaped island with varying terrain and a directional dilemma.

### Testbed - Saving  (id 112)
- **snippet** (id 113): [?\

### Scar  (id 114)
- **snippet** (id 115): A small map featuring a geography-dividing and resource-laden central mountain range.

### Mongol Steppes  (id 116)
- **snippet** (id 117): Long rivers divide the large, wide-open flatlands and deserts of medieval Mongolia.

### Twin Peaks  (id 118)
- **snippet** (id 119): A medium-sized map with a circular road system that cuts through a central band of mountains.

### Valley  (id 120)
- **snippet** (id 121): A small, fast-paced map featuring a vital central path as well as two very different side-routes.

### Testbed - AI Capture  (id 122)
- **snippet** (id 123): [?\

### Testbed - Heroes  (id 124)
- **snippet** (id 125): [?\

### Testbed - Siege  (id 126)
- **snippet** (id 127): [?\

### Testbed - Victory  (id 128)
- **snippet** (id 129): [?\

### Unit Testbed  (id 130)
- **snippet** (id 131): [?\

### Testbed - Victory  (id 132)
- **snippet** (id 133): [?\

### Aura of Invincibility  (id 2011)
- **DESC** (id 2013): Friendly units in sight gain +33% DEF

### Benefactor  (id 2014)
- **DESC** (id 2016): Adds 100g to the treasury

### Blinding Faith  (id 2017)
- **DESC** (id 2019): All enemies in Joan's sight suffer -25% DEF

### Weakened Resolve  (id 2020)
- **DESC** (id 2022): Adjacent and diagonal enemy units lose 25 Health

### Divine Purpose  (id 2023)
- **DESC** (id 2025): All friendly units gain 5 Health

### Firing Line  (id 2026)
- **DESC** (id 2028): RGD units in sight gain +1 Range

### Rain of Arrows  (id 2029)
- **DESC** (id 2031): Friendly RGD units in sight gain +33% ATT

### Inspiration  (id 2032)
- **DESC** (id 2034): Joan and adjacent units gain 20 Health

### Inspiring General  (id 2035)
- **DESC** (id 2037): Minamoto and adjacent units gain 15 Health

### Hit and Run  (id 2038)
- **DESC** (id 2040): Adjacent friendly units gain +2 Move and +25% ATT

### Minamoto's Guard  (id 2041)
- **DESC** (id 2043): Adjacent friendly units gain +33% ATT and DEF

### Mongol Terror  (id 2044)
- **DESC** (id 2046): Enemy units in sight suffer -25% DEF

### Nomadic Travel  (id 2047)
- **DESC** (id 2049): Adjacent and diagonal friendly units gain +5 Move

### Overwhelming Siege  (id 2050)
- **DESC** (id 2052): Friendly units in sight gain +33% ATT vs. buildings

### Patron of the Arts  (id 2053)
- **DESC** (id 2055): Today's research is discounted by -50f / -50g

### Pillage  (id 2056)
- **DESC** (id 2058): All friendly units gain +50% ATT vs. Mills, Mines, Farms

### Reckless and Fierce  (id 2059)
- **DESC** (id 2061): Adjacent and diagonal enemy units lose 20 Health

### Recruit for the Cause  (id 2062)
- **DESC** (id 2064): Today, units are trained at a discount of -20f / -20g

### Superb Leader  (id 2065)
- **DESC** (id 2067): Friendly units in sight gain +25% ATT

### Warrior Code  (id 2068)
- **DESC** (id 2070): Today, units are trained at a discount of -20f / -20g

### Age 1  (id 2301)
- **desc** (id 2302): Begin the game in the Dark Ages. This is the normal setting.

### Age 2  (id 2303)
- **desc** (id 2304): Begin the game in the Feudal Age. Players start with all technologies from the previous age.

### Age 3  (id 2306)
- **desc** (id 2307): Begin the game in the Castle Age. Players start with all technologies from the previous ages.

### Age 4  (id 2309)
- **desc** (id 2310): Begin the game in the Imperial Age. Players start with all technologies from the previous ages.

### Civilization Specials  (id 2329)
- **desc** (id 2330): Setting Civilization Specials ON means that each of the 5 civilizations has special advantages and disadvantages, including their unique units. Setting this option OFF means that all civilizations have exactly the same abilities, and only different in their appearance. Each civ gains access to all unique units!

### Combat Cinematics  (id 2334)
- **desc** (id 2335): Turning this option OFF will automatically skip all combat cinematics during play.

### Conquest  (id 2339)
- **desc** (id 2340): Win by destroying all enemy units, TCs, and Castles. Places are determined by order of player defeat.

### SFX  (id 2374)
- **desc** (id 2375): Turning this option OFF will mute all in-game sound effects.

### Blackmap  (id 2378)
- **desc** (id 2379): Setting Blackmap ON means that the entire map will start covered in darkness. Exploring to find choice resources and the lay of the land is an important task in early play!

### Random Events  (id 2387)
- **desc** (id 2388): Setting Random Events ON means that there is a chance every Day that an event may happen, such as a Bountiful Harvest or the dreaded Plague!

### Heroes  (id 2395)
- **desc** (id 2396): Setting Heroes ON means that each player begins the game with his civilization's hero unit. Setting this option OFF means that no heroes are used.

### Move Animations  (id 2427)
- **desc** (id 2428): Turning this option OFF will make units move instantly to their destinations instead of animating.

### Music  (id 2432)
- **desc** (id 2433): Turning this option OFF will mute all in-game music.

### Fog of War  (id 2498)
- **desc** (id 2499): Setting Fog of War ON means that areas outside of your units' Sight are shown dimmed. Enemies can remain hidden until you are close enough to see them. Beware of ambushes!

### Starting Age  (id 2504)
- **desc** (id 2505): Select the Age in which the game will begin.

### Stylus HUD  (id 2506)
- **desc** (id 2507): Turning this option OFF will remove the action icons from the bottom right part of the screen. Only suggested if you don't want to play with the stylus.

### 25 Days  (id 2514)
- **desc** (id 2515): Win by having the highest Total Score at the end of the Day limit. Other places (2nd, 3rd, 4th) are determined by total score at the end.

### 35 Days  (id 2516)
- **desc** (id 2517): Win by having the highest Total Score at the end of the Day limit. Other places (2nd, 3rd, 4th) are determined by total score at the end.

### 45 Days  (id 2518)
- **desc** (id 2519): Win by having the highest Total Score at the end of the Day limit. Other places (2nd, 3rd, 4th) are determined by total score at the end.

### Victory Condition  (id 2535)
- **desc** (id 2536): Choose from the available options to determine how the game is won.

### Wonder  (id 2543)
- **desc** (id 2544): Win by being the first to construct a wonder and have it stand for at least 15 Days. Other places (2nd, 3rd, 4th) are determined by Total Score at the end.

### Advanced Mining  (id 3046)
- **s** (id 3049): Adv. Mining
- **DESC** (id 3047): +15% to Mine income
- **blurb** (id 3048): New technology enabled the creation of better stone-cutting tools, and more efficient mechanisms for moving stone from quarries to building sites.

### Architecture  (id 3050)
- **DESC** (id 3051): +5% DEF for all buildings
- **blurb** (id 3052): The study of architecture allowed for more elaborate and efficient constructions without compromising structural integrity. It also helped in reinforcing fortifications.

### Arena  (id 3054)
- **DESC** (id 3055): Allows Champions
- **blurb** (id 3056): By sponsoring melee competitions, a kingdom could both entertain the populace and provide incentive for talented champions to earn a name for themselves.

### Atonement  (id 3058)
- **DESC** (id 3059): Improves Heal ability of Monks and Elite Monks
- **blurb** (id 3060): The concept of atonement, or reconciliation between a god and the common people, caused a reevaluation of beliefs in even the most faithful followers of other religions.

### Ballistics  (id 3062)
- **DESC** (id 3063): +25% ATT for Siege units with Range above 1
- **blurb** (id 3064): Ballistics, the study of projectiles in flight, led to improvements in the accuracy and velocity of missile weapons.

### Banking  (id 3066)
- **DESC** (id 3067): +5% gold income and improves Trade rate
- **blurb** (id 3068): As more lives became dependent on commerce, it was soon realized that profit could be made by lending money on the condition that it later be repaid with more than what was lent.

### Blast Furnace  (id 3070)
- **DESC** (id 3071): Age 4 INF and CAV units gain +25% ATT
- **blurb** (id 3072): Blasting air into furnaces when iron ore was being smelted raised the temperature and burned off more impurities. The resulting steel made for stronger and sharper weaponry.

### Block Printing  (id 3074)
- **s** (id 3077): Printing
- **DESC** (id 3075): Improves Convert ability of Monks and Elite Monks
- **blurb** (id 3076): Block printing made possible the printing press, which facilitated the wide dissemination and easy storage of information, including bibles and other important religious texts.

### Bodkin Arrow  (id 3078)
- **DESC** (id 3079): Age 3 Ranged units gain +25% ATT
- **blurb** (id 3080): The bodkin arrow had a straight, armor-piercing point that could penetrate helmets, breastplates, and greaves. It was gravely feared by armored knights.

### Bracers  (id 3082)
- **DESC** (id 3083): Age 4 Ranged units gain +25% ATT
- **blurb** (id 3084): An archer's stamina in combat was increased by wearing a bracer on the forward arm. This provided support for the wrist and protected against cuts inflicted from arrow fletchings.

### Cartography  (id 3087)
- **DESC** (id 3088): All units gain +1 Sight
- **blurb** (id 3089): As adventurers brought back tales of exotic riches from afar, Kings commissioned maps to be made in order to ensure the return to valuable lands.

### Castle Age  (id 3091)
- **DESC** (id 3092): [?\
- **blurb** (id 3093): DON'T NEED THIS STRING?

### Chain Barding Armor  (id 3095)
- **s** (id 3098): Chain Barding
- **DESC** (id 3096): Age 3 Cavalry units gain +25% DEF
- **blurb** (id 3097): Horses were sometimes fitted with chain mail armor. It was stronger than scale mail and afforded the flexibility and comfort the horse needed to be effective on the battlefield.

### Chain Mail Armor  (id 3099)
- **s** (id 3102): Chain Mail
- **DESC** (id 3100): Age 3 Infantry units gain +25% DEF
- **blurb** (id 3101): An improvement over scale mail, chain mail armor was made of small, linked chains that had greater structural integrity and was more flexible and comfortable to wear.

### Chemistry  (id 3103)
- **DESC** (id 3104): Allows Hand Cannoneers and Bombard Cannons
- **blurb** (id 3105): The most significant result of chemistry experiments was the European acquisition of gunpowder, which had been invented many centuries earlier by the Chinese.

### Coinage  (id 3107)
- **DESC** (id 3108): +10% to all gold income
- **blurb** (id 3109): Bartering large amounts of often unwieldy items quickly became tedious and difficult. This led to the exchange of tokens, or coins, which represented associated goods.

### Conscription  (id 3111)
- **DESC** (id 3112): Cost of Infantry units is reduced by -15f / -15g
- **blurb** (id 3113): Most kingdoms did not have standing armies. Conscription allowed a lord to put more men into military service, and for a longer period than normal.

### Crop Rotation  (id 3115)
- **DESC** (id 3116): +10% to food income
- **blurb** (id 3117): Each growing season, farmers alternated fields on which they would grow a crop while leaving the other empty. This kept soil fertile, yielding larger amounts of healthier produce.

### Dark Age  (id 3119)
- **DESC** (id 3120): [?\
- **blurb** (id 3121): DON'T NEED THIS STRING?

### Faith  (id 3123)
- **DESC** (id 3124): Monks and Elite Monks gain +25% DEF
- **blurb** (id 3125): The cohesiveness of a growing civilization could be endangered without a common ground of goals and beliefs. The power of faith kept a community's people loyal and reliable. 

### Fervor  (id 3127)
- **DESC** (id 3128): Improves Convert ability of Monks and Elite Monks
- **blurb** (id 3129): The religious fervor of a faith's strongest followers resulted in a high degree of commitment, great passion, and ferocity in battle.

### Feudal Age  (id 3131)
- **DESC** (id 3132): [?\
- **blurb** (id 3133): DON'T NEED THIS STRING?

### Flaming Arrows  (id 3135)
- **DESC** (id 3136): RGD units no longer suffer penalty vs. BLDGS
- **blurb** (id 3137): The addition of flaming pitch made arrows a significant threat to any building. Even castles and towers were endangered due to the use of wood for roofs, stairs, and flooring.

### Fletching  (id 3139)
- **DESC** (id 3140): Age 2 Ranged units gain +25% ATT
- **blurb** (id 3141): Fletching refers to the placing of feathers or other wind foils on an arrow's tail, which dramatically improves range and accuracy. 

### Forging  (id 3143)
- **DESC** (id 3144): Age 2 INF and CAV units gain +25% ATT
- **blurb** (id 3145): Heating an iron bar in a forge until it was red-hot made the material malleable, allowing an expert smith to hammer it into a high-quality tool or a sharp, sturdy weapon.

### Guilds  (id 3148)
- **DESC** (id 3149): +5% gold income and improves Trade rate
- **blurb** (id 3150): The creation of specialized trade guilds resulted in quality products and high standards of living for guild members.

### Hand Cart  (id 3152)
- **DESC** (id 3153): Cost of buildings is reduced by 10%
- **blurb** (id 3154): Hand carts (and simple animal-pulled wagons) were an improvement in land transport and boosted productivity. One man with a cart could carry the load of many men. 

### Leather Soles  (id 3156)
- **DESC** (id 3157): All Villagers gain +1 Move
- **blurb** (id 3158): An often overlooked factor in the advancement of civilization was footwear. Without durable shoes, a worker's feet were prone to injury, and productivity suffered.

### Heavy Plow  (id 3160)
- **DESC** (id 3161): +10% to food income
- **blurb** (id 3162): Following the horse collar was the innovation of the heavy plow. It could bite deep into vast tracks of dense, rich soil, thus increasing food production and population growth.

### Hoardings  (id 3164)
- **DESC** (id 3165): Improves Castle DEF by +35%
- **blurb** (id 3166): Hoardings were fortifications that extended out from the tops of castle walls. They protected defenders from enemy fire and made castles more difficult to capture.

### Horse Collar  (id 3168)
- **DESC** (id 3169): +10% to food income
- **blurb** (id 3170): The horse collar was an innovation that greatly increased the pulling power of horses. This reduced the time needed to plow land and led to more land being taken into cultivation.

### Husbandry  (id 3172)
- **DESC** (id 3173): Cost of Cavalry units is reduced by -15f / -15g
- **blurb** (id 3174): The specialized breeding and provision of horses resulted in war-capable mounts with greater speed and stamina.

### Illumination  (id 3176)
- **DESC** (id 3177): +50% to all gold income from relics
- **blurb** (id 3178): Grand cathedrals, glorious artwork, and powerful music let the less tangible facets of a religion be appreciated by potential followers.

### Imperial Age  (id 3180)
- **DESC** (id 3181): [?\
- **blurb** (id 3182): DON'T NEED THIS STRING?

### Iron Casting  (id 3184)
- **DESC** (id 3185): Age 3 INF and CAV units gain +25% ATT
- **blurb** (id 3186): Pouring molten iron into molds allowed the creation of complicated tools and weapons not easily made through hand forging.

### Leather Armor  (id 3189)
- **DESC** (id 3190): Age 3 Ranged units gain +25% DEF
- **blurb** (id 3191): Padded armor for light troops was improved with an outer layer of leather over the cloth padding. Leather was light, flexible and provided more protection than simple cloth.

### Loom  (id 3193)
- **DESC** (id 3194): All Villagers gain +25 DEF
- **blurb** (id 3195): The loom was used to make cloth from sheep's wool. Good woolen clothing could increase life expectancy in cooler northern climates.

### Masonry  (id 3197)
- **DESC** (id 3198): +5% DEF for all buildings
- **blurb** (id 3199): Masonry was a valued skill that allowed for the building of massive stone structures and monuments that could withstand attack and endure the weathering of time.

### Mech.'s Guild  (id 3201)
- **s** (id 3204): Mech. Guild
- **DESC** (id 3202): Cost of Siege units is reduced by -15f / -15g
- **blurb** (id 3203): The knowledge required to construct siege engines was very specialized. A Mechanicians Guild let engineers share ideas and techniques, resulting in higher efficiency.

### Merchant Network  (id 3205)
- **s** (id 3208): Merchants
- **DESC** (id 3206): Cost of all mercenaries is reduced by -25g
- **blurb** (id 3207): By organizing, coordinating, and standardizing the practices of trade, a kingdom could ensure more stable prices and consistent access to important goods.

### Murder Holes  (id 3210)
- **DESC** (id 3211): Improves Tower DEF by +25%
- **blurb** (id 3212): Murder holes allowed castle and wall defenders to shoot or drop stones, boiling water, or burning sand directly down onto attackers.

### Padded Armor  (id 3214)
- **DESC** (id 3215): Age 2 Ranged units gain +25% DEF
- **blurb** (id 3216): By wearing simple padded cloth over the torso, an archer could maintain flexibility of arm movement and preserve firing ability while having some protection in combat.

### Plate Barding Armor  (id 3218)
- **s** (id 3221): Plate Barding
- **DESC** (id 3219): Age 4 Cavalry units gain +25% DEF
- **blurb** (id 3220): Horses fitted with large sheets of hammered steel benefited from the best defense obtainable on the battlefield.

### Plate Mail Armor  (id 3222)
- **s** (id 3225): Plate Mail
- **DESC** (id 3223): Age 4 Infantry units gain +25% DEF
- **blurb** (id 3224): Plate mail armor provided the best defense possible against missiles and hand weapons, relying on large steel plates worn over shirts and trousers of mail.

### Redemption  (id 3226)
- **DESC** (id 3227): Improves Heal ability of Monks and Elite Monks
- **blurb** (id 3228): Religions that were forgiving gained greater numbers of followers as more and more people sought redemption in times of desperation.

### Ring Archer Armor  (id 3230)
- **s** (id 3233): Ring Armor
- **DESC** (id 3231): Age 4 Ranged units gain +25% DEF
- **blurb** (id 3232): Ring armor provided a good balance of protection and flexibility. It became valuable as archers and crossbowmen were placed in more tactically aggressive roles.

### Sanctity  (id 3234)
- **DESC** (id 3235): Monks and Elite Monks gain +25% DEF
- **blurb** (id 3236): The great holy men of the Middle Ages sought sanctity (the holiness of life and character) through obedience to sacred texts, vows of poverty, and respect for all living things.

### Sappers  (id 3238)
- **DESC** (id 3239): All INF units improve to +50% ATT vs. buildings
- **blurb** (id 3240): Sappers were critical to have when besieging fortifications. They dug trenches to bring weapons up close, and also undermined thick walls to cause their collapse.

### Scale Barding Armor  (id 3243)
- **s** (id 3246): Scale Barding
- **DESC** (id 3244): Age 2 Cavalry units gain +25% DEF
- **blurb** (id 3245): Horses were given some protection in battle by fitting them with scale barding armor which was made of scales overlapping each other in a cascade. 

### Scale Mail Armor  (id 3247)
- **s** (id 3250): Scale Mail
- **DESC** (id 3248): Age 2 Infantry units gain +25% DEF
- **blurb** (id 3249): An improvement over leather, scale mail armor consisted of overlapping metal scales that provided some flexibility and partial protection from both projectile and melee weaponry.

### Shaft Mining  (id 3251)
- **DESC** (id 3252): +15% to Mine income
- **blurb** (id 3253): When resources ran scarce above ground, shaft mining was developed for going deep underground using lifts, pumps for air and water, and fortifications to prevent cave-ins.

### Siege Engineers  (id 3255)
- **s** (id 3258): Siege Eng.
- **DESC** (id 3256): Allows Imperial Age Siege units to be trained
- **blurb** (id 3257): Siege weapons were marvels of their age yet complicated to operate. Siege engineers were men who specialized in the designing, building, and the operating of such weapons.

### Spies  (id 3259)
- **DESC** (id 3260): All enemy Town Complexes are now sighted
- **blurb** (id 3261): Prudent civilizations actively enlisted spies to monitor enemy activity. Spies gave early warning of enemy attackers and also searched for weaknesses in enemy defenses.

### Squires  (id 3263)
- **DESC** (id 3264): Allows Paladins
- **blurb** (id 3265): Squires cared for a knight's equipment, dressed him for combat, and accompanied him into battle. This support ensured maximum fighting effectiveness.

### Archery Tournaments  (id 3267)
- **s** (id 3270): Tournaments
- **DESC** (id 3268): Cost of all Ranged units is reduced by -15f / -15g
- **blurb** (id 3269): By offering rewards for commoners who developed their archery skills, tournaments ensured a kingdom's reliable crop of skilled bowmen.

### Town Patrol  (id 3271)
- **DESC** (id 3272): Improves TC DEF by +20% and Sight by +2
- **blurb** (id 3273):  Town patrols ranged far out to the crossing points or passes where enemies might appear. Patrols meant earlier warnings and more time for preparation against attack.

### Town Scouts  (id 3275)
- **DESC** (id 3276): Town Centers gain +4 Sight
- **blurb** (id 3277): The loosest of community defenses, organized scouts helped ensure time to prepare defenses in the face of nearby danger.

### Town Watch  (id 3279)
- **DESC** (id 3280): Improves TC DEF by +20% and Sight by +2
- **blurb** (id 3281): Communities that developed a town watch benefited from regular surveillance of the countryside. If danger was reported, they had time to prepare whatever defenses they could.

### Tracking  (id 3283)
- **DESC** (id 3284): All Infantry units gain +2 Sight
- **blurb** (id 3285): As the Dark Ages passed, military techniques improved. By tracking enemies from a distance, the new armies were less susceptible to surprise and ambush.

### Trading  (id 3287)
- **DESC** (id 3288): Improves Trade rate
- **blurb** (id 3289): Trading opened the road for distribution of goods across great distances. A skilled trader was proficient in obtaining desirable goods for less than their true value.

### Treadmill Crane  (id 3291)
- **s** (id 3294): Tread. Crane
- **DESC** (id 3292): Cost of buildings is reduced by 10%
- **blurb** (id 3293): The treadmill crane used a circular treadmill upon which men walked. This motion was converted by gears, providing the power to wind ropes around a drum and pull up heavy loads.

### Weapon- smiths  (id 3295)
- **s** (id 3298): Weaponsmiths
- **DESC** (id 3296): Militia gain +25% ATT
- **blurb** (id 3297): Tradesmen who devoted a majority of their time to crafting weapons produced better swords and axes than those produced by less specialized smiths.

### Wheel- barrow  (id 3299)
- **s** (id 3302): Wheelbarrow
- **DESC** (id 3300): Cost of buildings is reduced by 10%
- **blurb** (id 3301): The simple wheelbarrow, or one-wheeled hand cart, was an important productivity improvement at a time when most people worked with their hands in an agricultural community. 

## Part 1B — Every string, by id

0. You are ready to advance to the Castle Age!
1. You are ready to advance to the Dark Age!
2. You are ready to advance to the Feudal Age!
3. You are ready to advance to the Imperial Age!
4. Research Now?
5. This counts as your research for the Day.
6. You have advanced to the Feudal Age!
7. "Tribes emerged from the Dark Ages and began to claw back lost ground."
8. You have advanced to the Castle Age!
9. "Castles enabled a kingdom to both defend itself and to project power...a lot of power."
10. You have advanced to the Imperial Age!
11. "The rise of great kings and their quest for empire brought about the final hour of the Middle Ages."
14. Attila
15. Attila is aggressive and merciless. He loves a good battle and will go to great lengths to find one.
16. Ave
17. Ave has no particular strengths or weaknesses. He builds, researches, attacks, defends - and looks good doing it!
18. Attila-easy
19. Attila is aggressive and merciless. He loves a good battle and will go to great lengths to find one.
20. Attila-med
21. Attila is aggressive and merciless. He loves a good battle and will go to great lengths to find one.
22. Attila-hard
23. Attila is aggressive and merciless. He loves a good battle and will go to great lengths to find one.
24. Ave-easy
25. Ave has no particular strengths or weaknesses. He builds, researches, attacks, defends - and looks good doing it!
26. Ave-med
27. Ave has no particular strengths or weaknesses. He builds, researches, attacks, defends - and looks good doing it!
28. Ave-hard
29. Ave has no particular strengths or weaknesses. He builds, researches, attacks, defends - and looks good doing it!
30. Newton
31. Newton is enthralled by the light of scientific progress, and delights in seeing his units trained to the latest specifications.
32. Newton-easy
33. Newton is enthralled by the light of scientific progress, and delights in seeing his units trained to the latest specifications.
34. Newton-med
35. Newton is enthralled by the light of scientific progress, and delights in seeing his units trained to the latest specifications.
36. Newton-hard
37. Newton is enthralled by the light of scientific progress, and delights in seeing his units trained to the latest specifications.
38. Turtle
39. Turtle is a dangerous opponent. He's docile and defensive by nature, but not weak!
40. Turtle-easy
41. Turtle is a dangerous opponent. He's docile and defensive by nature, but not weak!
42. Turtle-med
43. Turtle is a dangerous opponent. He's docile and defensive by nature, but not weak!
44. Turtle-hard
45. Turtle is a dangerous opponent. He's docile and defensive by nature, but not weak!
46. TEST Level
47. E3 Multiplayer Demo
48. E3 Single Player Demo
49. Combat DEMO Map
50. Agincourt
51. Set Piece Battle! Play as either side in this lengendary battle of the Hundred Years' War. Best played as Britons (Player 1) against Franks (Player 2).
52. Arabia
53. The vast, arid lands of the Arab Kingdoms.
54. King of the Mountain
55. A resource-rich, mountainous island is the central link between several neighboring isles.
56. Archipelago Large
57. A massive complex of interconnected islands ranging from tiny to huge, and featuring a variety of terrain.
58. Archipelago
59. A tight gathering of many grassy islands linked by short bridges.
60. Archipelago Small
61. An intensely compact set of linked islands.
62. Asia Major
63. A colossal map representing all of Asia. Radically divergent terrains and wide open areas present a unique conquest challenge.
64. Black Forest
65. An immense forest with a spidery network of roads - the perfect place for an ambush!
66. Bridge
67. A single bridge provides the only link between two small lands.
68. Bridges Large
69. Enormous plots of land split by a massive body of water. Long bridges and a small network of islands provide the link.
70. Bridges
71. A wide waterway splits two forested grasslands. They are connected by long bridges placed on opposite edges.
72. Britainnia
73. The island empire of the Britons, stretching from Cornwall to Scotland.
74. Canals
75. Long stretches of interconnected rivers subdivide the grass and swamplands of this medium-sized map.
76. Riverlands
77. A landscape strewn with a myriad of wide, impassable rivers. The risk of entrapment is always present.
78. Castles
79. A staged-conquest map heavy on mountains and carved up by a dense road network. Custom-built for unbridled castle-building!
80. Corner Kingdoms
81. A large, unclaimed central landmass bordered by satellite island territories.
82. Crossroads
83. Twisting roadways zig and zag over and around mountain peaks, all colliding in a central junction in this medium-sized map.
84. Skirmish - Desert
85. Set Piece Battle! Face off against an opponent on this balanced desert engagement.
86. Swamplands
87. Fiercely contested roadways meander about this endless stretch of swampy wasteland.
88. France
89. The long-disputed plains, forests, and mountains of medieval France.
90. Germania
91. A medium-sized map of the German countryside from Bavaria to the North Atlantic.
92. Hannibal's Crossing
93. Player 1 must cross the Alps and pillage the Roman settlement. Player 2 must hold off the elephants! Play as Mongols (Player 1) versus Britons (Player 2), with Fog and Blackmap ON.
94. Hastings
95. Set Piece Battle! Play as Norman invaders or Anglo-Saxon defenders in this historical battle that shaped the course of England's history. Best played as Franks (Player 1) against Britons (Player 2).
96. High Pass
97. A small concentrated map with grassy fields and a coveted central path through a large dividing range of highlands.
98. Khyber Pass
99. Set Piece Battle! Fight to control this strategic route through the mountains of Afghanistan. Best played as Saracens (Player 1) against Mongols (Player 2).
100. Moats
101. Small, symmetrical grasslands are divided by a wide lake. Ideal locations abound for moated towns and castles.
102. Nippon
103. The narrow and mountainous Japanese isles.
104. Oasis
105. A fertile, green sanctuary lies in the center of this small desert wasteland.
106. Outremer
107. The Crusader Kingdoms, etched out of the turbulent, sand-swept Holy Lands.
108. Skirmish - Plains
109. Set Piece Battle! Face off against an opponent on this balanced open-field encounter.
110. Ring
111. A medium-sized ring-shaped island with varying terrain and a directional dilemma.
112. Testbed - Saving
114. Scar
115. A small map featuring a geography-dividing and resource-laden central mountain range.
116. Mongol Steppes
117. Long rivers divide the large, wide-open flatlands and deserts of medieval Mongolia.
118. Twin Peaks
119. A medium-sized map with a circular road system that cuts through a central band of mountains.
120. Valley
121. A small, fast-paced map featuring a vital central path as well as two very different side-routes.
122. Testbed - AI Capture
124. Testbed - Heroes
126. Testbed - Siege
128. Testbed - Victory
130. Unit Testbed
132. Testbed - Victory
134. Income
135. Specials:
136. Technologies
137. Techs/Age:
138. Type:
139. Units/Age:
140. Units Available
141. Town Upgrade
142. Town Upgrade
143. Town Upgrade
144. Free Standing
145. Town Upgrade
146. Mill Upgrade
147. Town Upgrade
148. Free Standing
149. Free Standing
150. Town Upgrade
151. Town Upgrade
152. Town Corner
153. Free Standing
154. Town Upgrade
155. Free Standing
156. Trains Ranged units
157. Trains Infantry units
159. Trains Civ-unique unit
160. Trains Monks
161. Build next to Mills
162. Trains Mercenaries
163. Build on wheat resource
164. Build on gold resource
165. Trains Siege units
166. Trains Cavalry units
167. +DEF to adjacent buildings
168. Trains Villagers; Trades
174. Trains Trebuchet
175. Collects income w/relic
177. Improves Trade Rate
178. Allows adjacent Farms
183. Allows town upgrades
186. 0/0/1/1
187. 1/1/1/1
188. 0/5/5/5
189. 0/0/0/3
190. 0/0/3/4
191. None
192. 0/3/2/1
193. 0/1/1/1
194. 0/1/1/0
195. 0/0/1/0
196. 0/0/1/1
197. None
198. 3/2/2/0
199. 0/0/2/5
200. None
201. 0/2/4/5
202. 1/2/2/3
203. None
204. 0/0/2/3
205. 0/0/1/1
206. None
207. *Mercenaries
208. None
209. None
210. 0/0/3/3
211. 1/2/3/4
212. None
213. 1/1/1/1
214. None
215. None
216. VERY HARD
217. TUTORIAL
218. EASY
219. MEDIUM
220. HARD
221. The Tatars
222. Uniting the Tribes
223. Supreme Ruler
224. Empire Expansion
225. Japan Invasion
226. Escort to Chinon
227. Sword of the Saint
228. From Peasant to General
229. Breakthrough to Orleans
230. Lifting the Siege of Orleans
231. Crowning of King Charles
232. DEMO--Alpha--DEMO
233. Battle of the River Crossings
234. Taira Conquest
235. The Battle of Ichi no Tani
236. Yashima
237. Mongol Invasion
238. All in the Family, Part1
239. All in the Family, Part2
240. Cyprus
241. The Siege of Acre
242. The Battle of Arsuf
243. The Taking of Jerusalem
244. Rising to Power, Part 1
245. Rising to Power, Part 2
246. Reynald's Raiders
247. The Horns of Hattin
248. Reclaiming Jerusalem
249. The Battle of Arsuf
250. Attacking this building is not advised, my lord.
251. This building will more than leave its mark on us, my lord.
252. Attacking this structure is a waste of our blood and effort, my lord.
253. We will tear it down with our bare hands, if need be!
254. We will rend timbers and tear down stone, my lord!
255. No foundation will long resist our efforts, my lord!
256. No building is a match for our strong backs and tireless will!
257. No building can long withstand our might!
258. Let our crash resound in the very stones of these cowards' dens!
259. We will do our best to dismantle this building, my liege.
260. This building will not escape undamaged, my lord.
261. The conditions are not ideal, but our machines will leave a mark.
262. We lack not heart to attack, my lord, but they are strong.
263. We will fight if you ask it, my lord, but we cannot win this battle.
264. Perhaps this is not the best time for battle, my lord.
265. I wish not to say it, my lord, but we will lose this fight.
266. We will sell our lives dearly, my lord.
267. I cannot counsel in favor of this attack, my lord.
268. The men are hesitant to throw their lives away, my lord.
269. Our army will suffer needlessly, my lord.
270. Our mounts shy, my lord. They can sense defeat.
271. The machines will not be effective here, my lord.
272. They are too many for our missiles to stop, my lord.
273. They are strong, my lord, but we will fight bravely.
274. Our skilled aim cannot stop the enemy tide, my lord.
275. These villagers do not belong in battle, my lord.
276. Our holy-men are not meant for clash-of-arms, my liege.
277. We will inflict what we can, my lord.
278. Even our trained shots may do little, my lord.
279. The tide may turn against us, my lord.
280. They are peasants only, my lord. Don't count on their valor.
281. This enemy is to be respected, my liege.
282. Discretion is the better part of valor, my lord.
283. They have the edge on us, my general.
284. My lord, we will crush them!
285. They will pay a heavy price, my lord.
286. We will give better than we shall take, my liege.
287. They should fear us!
288. I doubt they can withstand our charge, my lord!
289. We will ride them down like grasses underfoot!
290. We will trample them, my lord. Charge!
291. Our missiles will rain upon them like doom!
292. Let us cover them in a shower of our missiles!
293. Our shots will find a mark, my lord!
294. Every shot will fly true, my lord!
295. They cannot stop our wrath, my lord!  Attack!
296. The gears will creak and we will wreak havoc, my lord!
297. Our machinery will blast the enemy!
298. They will fall before us, my lord. Glory for England!
299. They are weak like the newborn lamb. Forward for their judgement!
300. None can withstand the Mongol tide. Attack!
301. For the Maid of Orleans, charge!
302. They waver like reeds in the morning breeze. Attack with honor!
303. My lord, they will suffer greatly!
304. Victory is assured, my lord.
305. They are helpless at our feet, my lord!
306. We will crash against them like an unstoppable tide!
307. We are wolves and they are sheep. Let it begin!
308. We will cut them down like ripe wheat, my liege!
309. They will not escape our fury, my lord!
310. It will be a pitched battle, my lord. Victory is uncertain.
311. I hazard not a guess as to the victor, my lord.
312. With luck and providence, victory will be ours my lord.
313. Let us charge and make what we will, my lord!
314. Our mounts do not fear an even battle.
315. Our thundering charge may break them, but I am not sure.
316. Let fly our missiles and come what may.
317. Our shots will leave a mark, my lord, but how much I cannot say.
318. Our machinery will make a valiant attempt, my lord.
319. The conditions are not ideal, but our machines will leave a mark.
320. It will be a worthy battle, my lord!
321. Only the fates will decide the victor, my lord!
322. We may take, my lord, but we will also give.
323. It will be a battle of which legends are made, my lord!
324. We are mighty, my lord, but so are they.
325. Fortune favors the bold, my lord!
326. With careful planning we may prevail.
327. We will trade blows with them, my lord.
328. INCOME BONUS: Mining; DISCOUNTS: Archery Range, Church, Crossbow, Arbalest, Longsword, 2-Handed, Champion; PREMIUMS: Camel, Horse Archer, Onager, Bombard
329. INCOME BONUS: Farming; DISCOUNTS: Stable, Castle, Knight, Cavalier, Paladin, Monk; PREMIUMS: Camel, Horse Archer, Scorpion
330. INCOME BONUS: Farming; DISCOUNTS: Mills, Mines, Spearmen, Pikemen, Crossbow, Arbalest, Hand Cannoneer; PREMIUMS: Camel, Knight, Cavalier, Paladin
331. BONUS: Research discount; DISCOUNTS: Stable, Blacksmith, Scout Cav, Light Cav, Horse Archer; PREMIUMS: Knight, Cavalier, Paladin, Crossbow, Arbalest, Hand Cannoneer
332. INCOME BONUS: Mining; DISCOUNTS: Stable, Market, Horse Archer, Onager, Bombard, Light Cavalry; PREMIUMS: Knight, Cavalier, Paladin, Longsword, 2-Handed, Champion
333.  !"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[<FFF>\]^_abcdefghijklmnopqrstuvwxyz<5A><FFE><5B><5C>ê
334. Age Up
335. Attack
336. Build
337. Cancel
338. Capture Relic
339. Reached Castle cap!
340. :
341. ,
342. Convert
343. .
344. Demolish
345. 0123456789
346. Donate Relic
347. Done
348. Drop Relic
349. Finish Building
350. /
351. Guard
352. Heal
353. Return Hero
354. 0123456789ABCDEF
355. Hire
356. -
357. (
358. A
359. abcdefghijklmnopqrstuvwxyz
360. Merge Units
361. Move
362. x
363. Licensed by Nintendo
364. No
365. You don't have enough EP to purchase this item!
366. OK
367. Paused by
368. %
369. STRING MISSING!
370. Not enough food or gold!
371. Powers
372. Reached Unit Cap!
373. Repair
374. !"#$
375. Rest
376. )
378. Reached TC Cap!
379. Too close to another TC!
380. Yes = "{YES}s", No = "{NO}s". I've told you {N}d times.
381. Trade
382. Train
383. Undo Move
384. ABCDEFGHIJKLMNOPQRSTUVWXYZ
385. You may not build a second Wonder!
386. Yes
387. We have the dogs outnumbered and outclassed! Let them attack, or starve!
388. The filthy swine have cut us off! We must attack, or rot here in the mud.
389. The Kerait tribe, who fly the orange flag to the north...
390. My Lord, you have torn through the enemy with the speed of the wind itself! Word of this deed will strike fear into the very hearts of those who oppose you.
391. The people have built three Town Centers! They are blessed by your wise and prosperous reign.
392. Your great fortress shall train the most fearless of warriors, my Khan! 
393. The Kerait town is about to fall!
397. The Kerait are suffering, we must uphold our oath!
398. The Kerait have been wiped out. None are left who trust your leadership.
399. The mightiest of men has fallen. His legacy had only begun!
400. The Tatars are scattered, their chiefs banished. This victory gives both tribes cause to celebrate!
401. Togrul Khan of the Kerait swears not to let our tribe fall, if you will do the same for his.
402. ...have agreed to join us in our war against the Tatars who fly the red flag...
403. ...and whose encampments flank us to the northwest...
404. ...and southeast.
405. One way or another, the inferior Chieftains of this region must submit to your rule. Be it by sword or persuasion...
406. My lord, you are even mightier than when we began this campaign!
407. My warriors, they are trying to crush my will! Protect me from their corruption!
408. You may be powerful, Temuchin, but our tribe will never bow to your laws!
409. Warriors! Protect me!
410. I must return to my people and tell them of their powerful new lord.
411. My tribesmen will know your name, and your might.
412. I will bring the message of our unity back to my kin.
413. We shall bow low when you pass, oh mighty one!
414. All shall fall who oppose the might of Temuchin!
415. I cannot deny your strength. My warriors are yours to command.
416. A dead enemy poses no challenges.
417. I see yours is the only way. Our might shall be added to yours.
418. Your power is great, Temuchin! The Mongol tribes are united under your supreme rule!
419. Your courage is matched only by your diplomacy, my chief! You are praised by the people for your mercy.
420. These monks offer you a great blessing in return for your enduring protection, my master. Your enlightenment inspires all who serve you.
421. You have bent the knee of the surrounding tribes!
422. Temuchin, my chief, the tribes still war with each other and ignore your rule. Unite them under a sign of your great courage and wisdom. Build a Wonder so that all will recognize the powerful Mongol kingdom.
423. Great chief, the people doubt your rule even in the face of this great achievement! They come to demolish it! Let us demonstrate the power that will soon rule the world.
424. The people are broken, my Khan. They are ready to accept your supreme authority unconditionally. All hail Genghis Khan!
425. Chief, we cannot split our resources between waging a war and building a Wonder.
426. The enemy is wavering, my Khan! They shall soon submit themselves and accept defeat.
427. Splendid planning, my chief! With four mines, our economy will know no equal!
428. Your might has inspired the workers to build your Great Tent with unparalleled speed!
429. Our cunning spies and scouts have successfully mapped this entire territory!
430. We will crush our enemies now that we know where they sleep!
431. My Khan, spies report great wealth in the wooded northwestern realms, and in the arid southern lands of the desert kings. Your might must not be contained! Reach out with your armies and seize these treasure-filled lands for yourself!
432. You are far from your territories, Genghis Khan. Word of your barbarous looting is not taken lightly by this kingdom. Leave now or we shall drive you from our lands.
433. These lands will not be despoiled by your Mongol rabble, Genghis Khan. Your defeat will be swift and merciless.
434. My Khan, the world is yours! Your empire stretches to the very ends of the earth. All men praise your name!
435. You have unearthed all that these lands' ruins have to offer, my Khan!
436. My Khan, their great temple lies near. By your command we shall lay it to waste, and add this rich isle of barbarians to your mighty empire.
440. The Japanese warriors fight like demons! And the rest of the Mongol fleet has been lost in a typhoon! We must focus our remaining forces on destroying that temple.
441. Their towns are laid to waste and their citizens are exterminated per your commands, oh Great Khan. Their armies will soon fall as well.
442. The Mongol swarm is upon us! For the Honor of the Emperor, protect the Temple!
443. The Temple has fallen, as has the will of these people to stand against your awesome force. Another land lies in the palm of the great Genghis Khan.
444. Your mighty fist has crushed their precious Castle! Their Samurai scramble for shelter!
445. Your armies are following by ship. We should soon see their masts on the horizon.
446. My shameful defeat will not be in vain. I will ensure that the Shogun hears of these atrocities!
448. Over these mountains lie riches and fertile fields. We must break the defenders and then the land will be ours!
449. Our scouts report news that can only be fairy-tale - war elephants scaling the Alps! Nevertheless, it can only be wise to prepare some token defenses...
450. The fiendish Normans are invading! We must stop them. Call the men to arms!
451. Let us take these lands, which are rightfully ours! Attack!
452. Joan, I am Sir Jean de Metz, a humble Paladin at your service.
453. May the heavens grant me the strength to defend you through any ordeals you may face.
454. Now, let us find the enemy and show them how the Franks do battle! Forward!
455. We must finish the enemy before continuing on, my lady. They cannot be allowed to escape!
456. Victory is ours! Now on to Chinon Castle!
457. I must warn you - the road to Chinon Castle is swarming with English spies and bandits.
458. We must be careful to pick the safest route we can.
459. The journey through the forests will be longer, but we may encounter less enemies.
460. If we do meet resistance, your guard shall lay down their lives to defend you, my lady.
461. Joan, you have the heart of a warrior! The Dauphin will be amazed to hear of your heroics.
462. Joan, these trials have proven you to be truly faithful. But our situation is beyond bleak.
463. I am assigned to escort you to Chinon, and will act as your advisor along the way.
464. If you can improve our footing in this war you shall certainly have the ear of the Dauphin.
465. You have led us safely through this wilderness. Surely your path is divinely lit.
466. Our savior has perished! Her divine message of hope is now lost.
467. Joan, I am Sir Jean de Metz. I am assigned to be your escort.
468. The Dauphin awaits our arrival at Chinon Castle, to the south.
469. The road to Chinon begins just beyond this forest we are in.
470. We should make our way out of the forest and onto the road to speed our travel.
471. Do you want me to explain Moving for you?
472. Very well, move to the road now.
473. In war one must follow orders, dear girl. Now move to the road.
474. I will scout the road ahead. You shall follow my lead.
475. Are you hearing voices again Joan? Listen to mine telling you to move to the road.
476. Why haven't we moved? Please stop wasting time and move to the road.
477. Do you need me to explain Moving for you again?
478. You ride well for a peasant.
479. Then let us rest. Select END DAY from the Empire Menu now.
480. A well deserved rest and we were lucky to suffer no attacks!
481. In fact, our watch observed no enemy activity at all.
482. Our journey may be easier than feared.
483. And if we stick to the road, we'll be to Chinon in three days' time.
484. Still, I should tell you about the various terrain we'll be traveling through.
485. Well then, follow me Joan!
486. Do you want me to explain Terrain for you?
487. Enough then. Let us continue to the castle.
488. You can study the terrain as we march if it pleases you.
489. Let us not tarry here. On to Chinon!
490. Your unit needs to rest. Select END DAY.
491. A band of English Militia crept out of the woods while we rested!
492. They're blocking the path to Chinon, but do not worry.
493. I can tell from their Unit Info that they are no match for me and my men.
494. Do you want me to explain Unit Info for you?
495. It was my aim to keep you far from danger, but we seem to have no choice.
496. Joan, Burgundian thugs have been spotted ahead, but fortune smiles upon us...
497. I suggest we attack the fiend.
498. Do you want me to explain Combat?
499. Then let us charge the enemy, Joan!
500. My men's swords have been sheathed for too long!
501. Why are you not attacking?
502. You cannot hide from the enemy forever Joan! We should attack at once!
503. Joan, you have the heart of a warrior!
504. The Dauphin will be shocked to hear of your heroics in battle.
505. Still, you would be wise not to risk yourself in battle too often.
506. Your mission will fail if you fall.
507. ...this company of soldiers were on their way to the court of the Dauphin.
508. By defeating that militia, you've achieved a Bonus Goal!
509. Would you like me to explain Goals for you?
510. Our primary Goal is to make it to Chinon Castle.
511. We should be able to make it there shortly, but let's rest for now.
512. Do you need me to explain Combat again?
513. Go to the castle Joan.
514. We've made it to Chinon, Joan! I will inform the Dauphin of our arrival at once!
515. Indeed I've heard much of this girl and her prophesied destiny...
516. but she must be tested before I place my trust in a child.
517. Choose END DAY, and while you're in the Empire Menu try checking your GOALS.
518. I've explained who you are and they wish to fight the vandals under your inspired command.
519. Why have you lead us so far from the road, Joan? We must make our way to Chinon.
520. This is not the road to Chinon, Joan.
521. What are we looking for in this wilderness, Joan? The Dauphin is waiting.
522. The only thing worse than 100 years of war is 100 years of aimless wandering!
523. We're within attack range, yet you do not attack?
524. Now the enemy may land the first blow!
525. A beginner's mistake. Please learn from it. Now slay the villain!
526. You've moved within the enemy's attack Range. Now the enemy may land the first blow!
527. Oh, are you hurt, Joan? Perhaps a warrior's life is too harsh for a village girl like you...
528. Mon dieu! I don't recall it ever taking me this long to get to Chinon!
529. These men are here to protect you my lady, use their services wisely.
530. He'll be delighted that our travels went so well.
533. I shall be pleased to join you as the leader of your personal guard.
534. Orléans is suffering greatly!
535. Your savior, the Maid of Orléans, has been delivered unto you! Let all rejoice!
536. We should retrieve the Trade Cart from Blois before we journey any further.
537. The English stole this relic from the Church in Orléans.
538. Our Monk colleagues should see that it is returned safely
539. Relics can only be handled by Monks, and ours have perished.
540. Those supplies were the only hope for fair Orléans.
541. Blois is under attack!
542. Blois was destroyed? How did this occur?
543. Orléans is near! Get the Trade Cart inside the walls quickly!
544. A band of hunting Archers has emerged from the forest!
545. We must retrieve supplies from Blois and deliver them to Orléans.
546. They're sworn to fight the English; their bows are at your command, my lady.
547. And they wish to share their detailed knowledge of these lands. The blackness is lifted!
548. Joan, the Dauphin has entrusted me with your military training.
549. First you will learn to use Infantry. Do you want me to explain Infantry for you?
550. We've spotted an English Scout team to the west!
551. Use these units to fight them off. Do not let them attack the Castle!
552. I would recommend you attack the Light Cavalry with your Pikemen...
553. and the Men-at-Arms with your Longswordsmen...
554. but you will have to decide for yourself.
555. They await your orders, Joan.
556. The way will be perilous, but with your divine inspiration we shall prevail!
557. You're wasting the Dauphin's time, Joan. Attack now or return to your farm.
558. You've taken too long! The Dauphin will not waste any more of his forces on you, dear girl.
559. The Castle has been attacked! You must be a false savior!
560. Excellent work, Joan! You've used your units well!
561. Well done, Joan. The enemy is defeated.
562. It was a difficult battle, but the enemy is finally defeated.
563. Your units have been defeated, Joan. The Dauphin has lost his faith in you.
564. We'll let these Infantry rest in the castle while I train you to use Cavalry.
565. Would you like me to explain Cavalry for you?
566. Very well, the Dauphin has provided you with a group of well-trained Knights.
567. Supplies for our besieged countrymen are prepared. Let us deliver this cart to Orléans.
568. You are to use them to dispatch a band of English spies spotted in the eastern swamps.
569. I warn you that the swamplands are treacherous and impassable for Cavalry.
570. Wait until the enemy has left the swamp, and then attack them on the plains...
571. ...where you can take advantage of this unit's special "Plains Charge"...
572. ...which gives a bonus to your Attack Strength when you initiate the attack.
573. Again, it is your decision, Joan.
574. You are doing very well, Joan. Everyone is impressed.
575. These units have ranged attacks. Would you like me to explain Ranged units for you?
576. These men are the best Ranged soldiers in Chinon.
577. Use them to defeat the enemy by the lake.
578. The Cart has very low Attack Strength. We must protect it with our lives, or fair Orléans is lost.
579. Beware! This enemy is also a Ranged unit!
580. If you attack from within their Range they will be able to counter-attack!
581. And their "Skirmish" ability gives them first strike against units with a Range of 1.
582. I suggest you attack with your Archers from the mountains to boost their Attack Range...
583. Then move you own Skirmishers in to finish the job!
584. But stay away from forests and swamps. They will reduce your Attack Range by 1.
585. Move out, Joan.
586. Splendid Joan! You're a natural!
587. The boldness of our enemy disgusts me!
588. The English have invaded our countryside and built a Mill to supply their invading armies.
589. These Monks wish to pledge their services to the savior of France.
590. Your final duty here shall be to destroy their Mill...
591. ...and crush the Villagers so they may build no more!
592. You will be using Siege units to complete this mission.
593. Would you like me to explain Siege units for you?
594. Be aware that these Battering Rams may only attack buildings...
595. and these Scorpions can only attack units...
596. Also, Scorpions cannot attack and move on the same day. They are slow to reload.
597. One more thing - Siege machines cannot travel over mountains or swamps...
598. unless there is a road.
599. I would recommend you position your Scorpions within attack range...
600. They are not fighters, but their blessings can Heal wounds or Convert foe to friend.
601. ...then attack the Villagers on the next Day...
602. After you've cleared the building, you can move in your Rams to knock it down.
603. Well, go to it!
604. The Dauphin is elated with your progress. You've made me very proud.
605. You've still much to learn, but I am satisfied with your training. The Dauphin is pleased.
606. You have a remarkable gift, my dear child.
607. I have heard you are requesting to travel south, to the Church of Saint Catherine.
608. You seek a sword there, placed for you by divine hands.
609. I will grant your wish. You shall be accompanied by my finest soldiers
610. May the heavens protect you on your quest.
611. With these supplies, hope is restored to the fair city of Orléans. 
612. I do not understand what is so special about this sword, Joan...
613. ...but I believe getting it may be more difficult than you think.
614. Your command?
615. The Church is under attack! We must defend it!
616. The Church has fallen! The sword is lost!
617. We've found the sword, but we must still defeat the remaining enemies, Joan!
618. I hope this sword will lead you to many victories, dear Joan...
619. ...and it will be my honor to fight at your side and protect you from harm.
620. The church has fallen! You are nothing more than a peasant girl after all. Go home!
621. We've cut down the enemy. No longer will the invaders despoil the lands here.
622. Citizens of Orléans, your prayers have been answered!
623. Now to find your sword.
624. Remember that high terrain, like these mountains, will boost your attack Range...
625. What wickedness! Their Battering Ram is headed for the Church!
626. Use their CAPTURE RELIC command to collect the relic.
627. The safe return of this relic will lift the broken spirits of the citizens of Orléans.
628. We've lost the relic!
629. Blessed Orléans lies in ruin! The English are too powerful! We are doomed.
630. Destroying their Rams is sure to slow down the English siege!
631. Orléans may be battered, but her will to fight is restored. Thanks to you, Joan!
632. I must retreat and regroup if I hope to stand against this willful...peasant
633. It's a miracle Joan! The English fortifications fell to rubble before your holy valor!
634. Orléans is saved!
635. The Bastille des Tourelles has been rebuilt and is now under your command, my lady.
636. The armies to the south are too powerful. We should not risk crossing the river yet...
637. We may stand a chance against it. I trust your judgment Joan.
638. We should stay away from the south bank! Powerful enemy forces lurk nearby!
639. Olivet Castle has been rebuilt and is now under your command My Lady.
640. The English army has destroyed the Bastille St. Loup.
641. The English army has destroyed the Bastille des Tourelles.
642. The city and her armies are yours to command.
643. The English army has destroyed Olivet Castle.
644. The English have sacked our fair Orléans. All hope is lost.
645. Orléans must be protected!
646. Joan, why aren't you training units? Do you need me to explain Training again?
647. ...but the northern Castle is only lightly defended...
648. Our treasury is swiftly diminishing! Yet there may still be hope...
649. Can I explain Capturing Farms for you, Joan?
650. The English are so focused on their siege, their Mills will be undefended.
651. We've captured our first farms! But we'll need more to take on those castles.
652. Great, Joan! Now we can feed the units we need to smash the English fortresses...
653. The French have brought their Maid to defend them?
654. How could we be running out of wheat? Blast that girl!
655. It doesn't matter anyway, more forces have arrived. Now launch the attack!
656. There may be time to take the northern Castle before their armies are upon us!
657. The English army surrounds us, as do their fortresses...
658. ...the Bastille St Loup...
659. ...the Bastille des Tourelles...
660. ...and Olivet Castle.
661. It seems insurmountable Joan. I pray we have the courage to defend the city.
662. We may not have captured all of the Farms, but these Mills will feed new troops...
663. ...and our enemy will soon begin to starve!
664. They wish to increase the humiliation of their defeat?
665. More troops are approaching, Joan!
666. We need to train Villagers and capture those Farms before we run out of wheat!
667. So be it. This time I am prepared. Our castles are in no danger.
668. Hold the southern bridges and continue our siege on Orléans.
669. Another castle destroyed by this child? The King will have my head if this continues!
670. Men, we must not fear the French witch! Renew your attack! This city shall be ours!
671. Who has set this curse upon me?
672. The English general, Lord Talbot, is building a town to the north.
673. All the English forts are cleared from these lands. The citizens here can live freely!
674. Our aim is to capture their town, not to devastate it!
675. If any more town buildings fall, there won't enough left to capture, Joan.
676. The town is decimated... What a waste.
677. You haven't built your Town Center yet. Do you need me to explain Town Centers again?
678. You still aren't earning income. Do you need me to explain Income again?
679. Why haven't you built any Town Buildings? Do you need my to go over Town Buildings again?
680. I notice you haven't researched yet. Do you need me to explain Researching again?
681. Joan, you haven't aged up. Do you need me to explain Aging Up again?
682. Men, it was a hard battle to win this post, but we can rest here until aid arrives.
683. We should capture their town for ourselves before his full forces come to secure it!
684. Then we will march on Chinon, where their Dauphin hides in cowardice!
685. Our agents report that English forces have been dispatched and march to meet with Talbot!
686. We should make haste to build our army and take the town before they arrive!
687. Agents report that the English reinforcements draw near! Build your forces quickly, Joan!
688. General, our agents spotted the advancing English army less than 10 days away!
689. Agents report that the English reinforcements are less than a week's march away!
690. The English reinforcements are nearly upon us!
691. Since your victory at Orléans, the people have found new hope that we will win this war.
692. The English are running scared, and our allies roam these lands.
693. The Fog of War is lifted!
694. Joan, we're not yet ready to head into the battle that awaits us across this bridge.
695. I will guard this bridge until we are ready to cross onto the battlefield...
696. Joan, our town is destroyed and we haven't enough funds to build another. All is lost.
697. We've built on every resource in this area! The Britons will be left starving!
698. They've taken the Bastille des Tourelles? Unbelievable!
699. They've taken Olivet Castle? Unbelievable!
701. Let's build an army that can stand against the enemy first!
702. The English reinforcements have arrived! I fear defeat looms over us!
703. Our Town Centers have all fallen, as have our Villagers. This battle cannot be won.
704. Their Town Center has fallen! Now Joan, let us capture the town quickly!
705. Bested by a child general?! Lord, what cruel jest is this? I will return to punish her later.
706. The town is ours!
707. The enemy has abandoned this town of Reims, but not without harm. The Great Cathedral of Reims is the holy site where our kings are crowned, and the English villains have burned it to ashes! The Dauphin will be approaching from the south prepared for his coronation. We must quickly rebuild this Wonder if he is to be crowned here! Also, there is a sacred Relic that is missing - it is the vessel which holds the holy oil used for the coronation. It must be found and returned to the town's Church before the ceremony can take place! Hurry! But watch out for any remaining English forces that may be lurking in the darkness.
708. We have no church to house the sacred relic!
709. The sacred vessel is lost? Then the ceremony cannot proceed, and this journey has been in vain.
710. We must take this relic back to the Church in Reims before the ceremony begins! Make haste!
711. The Cathedral is rebuilt already? The fervor shown by these pious Frenchmen illustrates the passion you have brought back to the people of France, Joan.
712. The Heavens have blessed the people of France this day. Joan, your courage and piety lit the way in our darkest hour. As your king, I shall raise an army to drive the foul English from our lands and restore the glory of this great Kingdom.
713. Do you want me to explain Wonders again?
714. Before we can build the wonder, we'll need to Age Up and gather a lot of food and gold!
715. We've really got our work cut out for us!
716. I knew my faithful servant would not allow harm to befall me. Thank you, Joan.
717. Joan! Protect the Dauphin!
718. We must finish the Cathedral quickly! The Dauphin cannot risk travel unless the Wonder is built!
719. The French are rebuilding their cathedral? Why do the worms continue to struggle so?
720. Capture the witch and her would-be King, and burn the blasted cathedral!
721. Gah! What force gives you...such strength?
725. The Dauphin is on his way, but there can be no ceremony without our holy relic! We must return it to the Church before he arrives!
726. Terrible news! Because of our slow progress, the Dauphin was forced to surrender himself to the British!
727. Joan, my noble servant, I fear these roads are infested with English villains. I pray you are given the strength to bear me to my destiny.
728. We must make sure the Dauphin is not harmed!
729. The Dauphin has fallen, and with him all the hopes of France.
730. Our Savior is lost, our fate sealed.
731. The Cathedral reduced to rubble? The English are too powerful. We shall never be free of their tyranny.
732. Our beloved Maid has perished! Her divine message of hope is now lost. 
733. Zealous armies are trying to invade our lands! We must stop them at this pass!
734. We will control this pass! And the thunder of our marching will be heard far and wide!
735. Master, Yoshinaka's men have taken up defensive positions...
736. Yoritomo will be satisfied to hear of this.
737. ...blocking both bridges.
738. A decisive victory, master! Yoshinaka is defeated and we hold all the bridges as well.
739. Yoshinaka has fallen. Victory is ours!
740. Hold those bridges, men! Do not let this treacherous mob weaken our clan!
741. Yoritomo was a fool to place his forces in the hands of an unskilled general.
742. We have ridded our clan of these disloyal parasites... All but one.
743. With your wise leadership, we tore through his armies with the speed of a hunting tiger!
744. Our great general has died! There are none that can match his fearlessness and honor.
745. The Minamoto clan is stronger to be rid of this traitor.
746. We must break through their fortifications before we can get to Yoshinaka himself!
747. This betrayal shall cost you your lives.
748. Taira settlements pollute these lands and provide our enemy with a steady stream of goods and manpower. Let us leave no Taira village standing!
749. Only a great shogun deserves such treasured relics. Yoritomo will be pleased to have these in his palace.
750. Their island fortress is dashed upon the rocks! It will pester us no longer!
751. The Taira are cleared from these lands! Only our honorable clan remains to rule here.
752. Let us leave no Taira village standing!
753. ...and provide our enemy with a steady stream of goods and manpower.
754. Master, to the north lies the Taira stronghold of Ichi No Tani. The Taira are well warned of our approach...the road and castle will be heavily defended. Let us not allow haste to cloud our judgment.
755. The Hermit has fallen! The scum have no honor!
756. Ha, what a mess! The surviving Taira worms can sweep up this rubble. Onward!
757. This land is purged of the Taira stench, master. Come, let us depart this wasteland. To Yashima!
759. Scouts have discovered a winding path around the main road.
760. It may lead to our fortune...or our demise.
761. Master, the Taira are summoning all of their defenses to the castle. It must fall quickly!
762. The Taira are completely scattered! Their castle is defenseless!
763. Careful, master. Losing any of these Siege units will make it all the more difficult to bring down the Castle.
764. Scouts have discovered another path...
765. And Master, there are tales of an old hermit who dwells in these hills. Legend says he has holy power, and no love for the Taira... Bah! Rumors only, my Master. Pay them no heed and don't let it distract you from our objective.
766. It seems the tales were true after all, Master. This old hermit is indeed a powerful monk! He says he is annoyed at the Taira, and finds your quest to be an honorable one. Perhaps his smooth voice will convince some of the Taira to side with us!
767. Antoku, the Taira Emperor, sits in his palace in the city of Yashima to the east. We shall raze their capital and depose their emperor! The Minamoto clan shall rule this land!
768. While we build up our strength, we must defend the bridge against their last gasp of aggression!
769. Antoku, my son, my Emperor, escape with your life! Do not let them catch you!
770. ...
771. The Emperor's trying to escape! Don't let the Taira brat board his ship!
772. We weren't swift enough. Antoku has escaped in his ship. We can only hope our navy catches up with him.
773. The Taira clan has fallen, but our royal bloodline will live on to bring vengeance upon the house of Minamoto!
774. An emperor cannot allow himself to be imprisoned. With my dying breath I curse the house of Minamoto.
775. Master, the Emperor has thrown himself into the ocean! He has drowned!
776. ANTOKU?! NO!!!!!!!!
777. Master, the great Mongol horde is approaching by ship as feared...
778. They are most certainly envious of the glory our great temple has brought to this land. Command us, master!
779. No enemy may threaten our temple or our people!
780. I've ignored this insolent little island for too long. That temple is an abomination, burn it to the ground and take this land for your Khan!
781. Master, another ship approaches! The horde is as endless as the waves of the sea. This Mongol tsunami will surely lay our lands to waste!
782. Their temple still stands? How can such an insignificant tribe hold against my might? We must destroy their temple and break these people!
783. Where is the rest of my fleet? Lost to the raging sea? Spirits conspire against me...I must retreat from this haunted land. For now...
784. Our temple is destroyed. Your people have fallen to despair. You cannot protect them.
785. Kublai Khan has escaped. We must live with the fear of further invasions by the Mongol menace.
786. The world was mine... How can this be my end?
787. The greatness of this new temple shines in the face of your adversaries.
788. Do you want me to repeat that?
789. My Lord, the rebel armies, who wave the blue flag, are organizing in the southwest...
790. The King is observing these events with a keen eye. Let us not disappoint him.
791. ...and southeast...
792. Sire, one of the enemy casualties is your own brother, Henry the Younger - he was leading the rebel revolt! This troubling news displeases your father. He is in mourning, and is withdrawing his support from the campaign. We are forced to finish this on our own.
793. King Henry's forces have been crushed sire!
794. King Henry's men are impressed with your military cunning. They shall relay these triumphs in the court of your father.
795. Sire, one of the enemy casualties is your own brother, Henry the Younger - he was leading the rebel revolt! This troubling news displeases your father.
796. The Lionheart lies dead! Curse this day!
797. The rebel armies are suppressed, sire. Peace is returned to your lands.
798. ...and your father's troops, in purple, are stationed to the northeast.
799. They have sworn to aid us in suppressing the rebellion.
800. Your father's forces are invading these lands, sire. Can we stand against the King of England's might?
801. Sire, this advance scout brings news. King Phillip of France has agreed to supply your army with troops! A detachment of cavalry, light infantry, and archers are marching from the east and shall arrive in due course.
802. More troops from King Phillip! They say the siege weapons are proving more difficult to transport than they expected. A group of soldiers and holy men have remained behind to guard them on the journey, but their exact arrival is uncertain.
803. At last! The French forces have arrived, my lord. However, King Phillip regrets that he can spare no more.
804. This wonder brings elation to your people My King, and further exposes the stubborn cowardice of your father's hostilities.
805. Sire, the French troops have arrived! They say King Philip's knights are close behind, leading more troops with siege weapons.
806. Henry's mistake has cost him dearly. His armies cannot stand against your superior cunning. His throne shall soon be yours!
807. Your foothold is now firm in these lands, my lord. With strong support from here, your people are prepared to march onward.
808. You should leave my island while you still can, dear King.
809. Our villagers were slain before they could build our camp on this island.
810. Fortunately, more were in the ship. But we must not lose these - they are the last!
811. Without a Town Center, we cannot prevail here. I suggest we return to England.
815. My Lord, please be merciful! My kingdom is lost, spare me my life!
816. His fortress is demolished, sire! It will burden you no longer.
817. These relics will make a nice addition to your treasury, my lord.
818. The villain Isaac claims rule of the island and its pitiable inhabitants.
819. He has imprisoned Crusaders and filched the Saladin Tithe for himself!
820. Your conduct is appalling and your aggressive presence will not be tolerated.
821. My King, we've arrived in the Holy Land.
822. Our aim is to capture the city, not obliterate it. We need to calm our men's destructive fury.
823. Acre is yours, my Liege. The Saracen forces scatter like rats! 
824. Allied forces have failed in their siege on the port city of Acre.
825. The Crusader army is weakened by disease, and Saladin is able to supply the city at his leisure. I pray your company shall reinvigorate the Crusader resolve.
826. Saladin managed to slip away, sire. But by your sword, I swear his time will come!
827. We've destroyed their gold supply! Their treasury will drain to nothing!
828. Three cheers for the King! The Crusader spirit is boistered by the efficiency of your command!
829. More barbarians from the West? Their wish to die in our land shall be fulfilled.
830. I don't feel the need to enter this battle myself, but I'll call for extra forces. Just in case.
831. More Templars reporting, Sire!
832. Here come the Saracen reinforcements!
833. More Saracens approaching!
837. My Liege, a Templar army is approaching. Their strength shall be added to your own, and they report that more forces are on the way.
838. My liege, illness has ravaged our allied forces. No more reinforcements can be called. These zealous Templars are the last we can count on.
839. Acre is ready to be taken, my King. Your builders are at work on the Town Center now. We must make certain their work is not disturbed.
840. Do not let this small achievement deceive you, King. I urge you to return from whence you came. Our lands hold only death for invaders.
841. There is not enough of Acre left to fight for, and we have no men well enough to rebuild it.
842. Our builders have been slain. We cannot lay claim to the city without our flag flying from the Town Center.
843. The King of England? I must gather my army. Our task is not quite finished.
844. A small group of Saracen raiders is threatening our supply carts, sire!
845. My advantage is lost! The English King is a crafty devil. I must call for more forces!
846. Our carts are loaded down and cannot move swiftly.
847. Tsk. They are foolish to stir a hornet's nest. Shall we run down the vile raiders, or hold ranks?
848. Our Scorpions have all survived the onslaught! They are each worth one-hundred men. What an added bonus to our victory!
849. Our armies cannot last without supplies. We must protect the Trade Carts!
850. If we lose another Trade Cart, the Crusade is doomed!
851. This grievous loss of life must end, and this foreign King is a true warrior. Retreat and regroup, men! Do not be too proud to accept temporary defeat. We shall drive out these invaders another day...
852. The enemy has been routed, my lord. Our cause is saved!
853. Our army's provisions are laid to waste! We must retreat if we are to survive.
854. You fight well, dear King. Today is not my day, but I shall see you again on the battlefield, I am sure.
855. Not a single crumb was lost, my liege! I propose a feast to celebrate this momentous victory!
856. These aren't just lone scouts...a huge army is emerging from the woods! It's an ambush, led by Saladin himself! What shall we do, my lord?
857. Finally! Our crusade is nearly finished. The men are weary, but anxious to attack! Jerusalem lies in the hills to the west. Take care to be precise in your attacks, my liege. If too many buildings fall, the city will be of no value.
858. Jerusalem is ours! My lord, we've taken the city and ransacked the treasury! The Saracen armies are obliterated, and the Crusader Kingdoms are saved thanks to your profound wisdom and heroic might.
859. I see dust clouds on the horizon...could the Saracens be making a last grasp for the city?
860. We've taken the Holy City, my lord, but can we hold it? Only when none are left opposing you will this city truly be safe!
861. The weary Crusader armies are returning to their homes.
862. Still, many forces conspire against us...
863. Unchecked devastation has led to the ruin of the Holy City of Jerusalem. This is the worst failure of all!
864. Saladin rules from the northern citadel. We will have to tear open its walls to get to him.
865. We strike on your order, my King.
866. To the east lies the Saracen Dome of the Rock, which desecrates this city. We shall destroy it if you order, and cleanse the city of false idols.
867. Truly this will be a tremendous battle, my King. I doubt not your strength, nor your cunning. But my army's thirst for victory is far greater than you imagine. We shall defend our lands to the bitter end.
868. Beware the forces from Jaffa... 
869. ...and Ascalon. Saladin's influences are strong there. They will die to protect him.
870. Saladin has slipped away!
871. Great King! The Saracen armies are obliterated, and the city of Jerusalem is saved thanks to your profound wisdom and heroic might.
872. Jaffa is ours!
873. Ascalon is under your commmand, Sire.
874. Both Jaffa and Ascalon are now Crusader cities! 
875. We've lost Jaffa!
876. We must hold the city, men! Do not leave your posts! 
877. Holy warriors from Ascalon will surely lend us their aid.
878. Take care to be precise in your attacks, my liege. If too many buildings fall, the city will be of no value.
879. Ascalon is under attack! They need our help!
880. The Saracens have taken Ascalon, Sire.
881. They've abandoned our outposts and farms, looting all they could on their way.
889. Let us capture this town quickly, lest the enemy reclaim it!
900. Their Dome has collapsed! This land belongs to us once again!
903. Their keeps have fallen!
904. This Wonder is a monument to your greatness. All of England has cause to rejoice this day.
905. My keep is under attack, and the tide of the battle is turning against me! I must retreat.
906. You have bested me once again, dear King. This defeat would surely sting more if it had not come from such a worthy opponent. But beware the wrath of my people, for they will not hesitate to strike back.
907. To win people to our side, we must collect relics to show our inspiration. They are all over this golden land, my lord!
908. The city of Alexandria to the north is aware of our plans, my vizier. I fear that they do not understand our plight, and wish to hoard any relics for themselves!
909. We are in Damietta's lands, my brother...and they do not tolerate those who would take their holy treasures.
910. Bilbeis has fallen! You are truly mighty, my brother.
911. Good work, my brother! Now return this relic to one of the Mosques so that we may display it to the public.
912. This relic is proof of our strength and wisdom, my brother!
913. My brother, we have achieved a level of development that can only strengthen our claim to power.
914. The destruction of one of our sacred Mosques has made our task impossible! Woe to us this day!
915. Send Monks to pick them up, and then deliver them to the four Mosques (Churches) on the west side of the river.
916. It may be easier said than done, though, my brother. It will require force. We will need to build up some resources and train some..."persuasive" units.
917. Our biggest threat is the city of Bilbeis, to the east. You might consider squashing them along the way, if the Winds allow it.
918. An impressive treasure, my vizier!
919. Another jeweled prize for our empire, my lord.
920. The people will look upon this with awe, my vizier!
921. The treasures all belong to us, my lord! The people have taken notice, and your star grows bright!
922. And you have done it in amazingly short time, great Saladin!
923. The mighty Nur ad-Din is a formidable adversary, my brother. His home is in Damascus, far to the northeast. We must smash it, and him as well!
924. Even further east is a town, Bastra, which is pledged to Nur ad-Din's cause. It may cause us grief as well - Bastra does not see our claim as righteous! Whether we battle them fiercely is up to you, my brother.
927. Our scouts tell us that Nur ad-Din also holds a castle to the east of here. Beware his raiders!
928. Now we will have Nur ad-Din's attention, my brother. Let him quake with fear!
929. A resounding victory, my vizier! We have sent a clear message to Nur ad-Din that his time is over. Yours has just begun!
930. My vizier - stunning news! Nur ad-Din has succumbed to sickness! The defenders' resolve is weakened. Press the attack and conquer Damascus once and for all!
931. Damascus is ours, my brother! You are now an Emperor!
932. The city is ours, my brother, and you've done it lightning-fast! You are now an Emperor!
933. Astounding, my brother! All of the relics are now in our hands.
934. Bastra has fallen to your might, my vizier! They have paid the price for not supporting us.
935. Great Saladin, the villainous Reynald de Châtillon waits to prey upon our pilgrim caravans! We must protect the Trade Carts from harm.
936. My lord, there is a new caravan leaving from Medina. It is headed for Bilbeis.
937. My lord, there is a new caravan leaving from Mecca. It is headed for Medina.
938. My lord, there is a new caravan leaving from Mecca. It is headed for Damascus.
939. My lord, there is a new caravan leaving from Mecca. It is headed for Bilbeis.
940. The pilgrims rejoice at your able protection, my lord! They swear eternal allegiance if you will but guide them.
941. My vizier, the caravan has arrived safely.
942. Another caravan safe from Reynald's clutches!
943. Reynald's raiders have sacked a caravan! We cannot afford to lose many more or the people will not believe in our power to protect them!
944. Reynald has struck again, O Saladin. We must stop his bloodthirsty madness!
945. Curse Reynald! The people now fear him more than you, my lord. We have failed!
946. Once again, our pilgrims are traveling safely. The coward Reynald is no match for your cunning! He now hides with King Guy in Jerusalem.
947. Our pilgrims are once again traveling safely. The coward Reynald has stopped his raids and has retreated to hiding to lick his wounds!
948. ...Medina...
949. ...Damascus...
950. ...and Bilbeis.
951. Pilgrimage to what Holy Land? This dirt? These rocks? They now belong to me!
952. Wretched swine! I pray that my wounds heal quickly so I may return to finish you off.
953. Yes! I have returned to cleanse this land with your blood!
954. Our brothers in Damascus have gathered an army of the faithful to help fight the villain Reynald.
955. More Templar raiders!
956. The caravans are traveling between our fair cities of Mecca...
957. Do not let our pilgrims be robbed by Reynald!
958. All trespassers forfeit their lives! Go forth, my knights, and show no mercy!
959. The fiend's castle is reduced to rubble, great Saladin! It corrupts these hills no longer.
960. The Pilgrims are grateful for the safety you provide, and wish to donate to the cause.
961. The villain Reynald has escaped to his ship!
962. Let's help these pilgrims get to Mecca!
963. Let's help these pilgrims get to Medina!
964. Let's help these pilgrims get to Damascus!
965. Let's help these pilgrims get to Bilbeis!
966. The unfortunate pilgrims have starved from such a long journey! We must guide them better next time.
968. My lord, there is a new caravan leaving from Damascus. It is headed for Mecca.
979. My lord, there is a new caravan leaving from Damascus, It is headed for Medina.
980. My lord, there is a new caravan leaving from Bilbeis. It is headed for Mecca.
981. My lord, there is a new caravan leaving from Bilbeis. It is headed for Medina.
982. My lord, there is a new caravan leaving from Medina. It is headed for Damascus.
983. My lord, there is a new caravan leaving from Medina. It is headed for Mecca.
984. Great Saladin, the Crusader army is tired and vulnerable. They are at our mercy.
985. Your shaggy ponies are no match for my destrier. You will hear from me again...in steel and blood!
986. Blast! The monk has escaped with their precious relic. No matter, we must press the attack!
987. Their supply cart has escaped, Great Saladin. We must redouble our focus and destroy their army!
988. They also have a supply cart, almost empty of water...
989. ...and their monk carries a precious relic! 
990. It would be fortunate if we can capture those as well. But above all, smash their army into tatters!
991. Some of your Royal Guard have given their lives. I hope it has not been in vain.
995. Our scouts tell us the evil Reynald is among them. Do not let him escape!
997. We have captured the mongrel Reynald de Châtillon. He awaits your...mercy...after the battle.
998. Mighty Saladin, we have taken a great prize...one of their most beloved relics! Look now how their resolve wavers!
999. Oh wise general, their supply cart is ours. Their throats will never again know the cool relief of water. See, they falter!
1000. The snake Reynald has escaped! We have failed our charge!
1001. They are annihilated, my great Saladin. This day will be remembered for all time!
1003. Ha ha, you mongrels! Enjoy your victory while you can. It won't last! I will crush you...later.
1004. My wise king, let us take back our city after these 88 years! But please, let us not damage it beyond repair in the doing. The people want it back whole.
1005. Down falls their headquarters. Rejoice! The Holy City is ours once again!
1006. Our riders also tell us that the Knightly Orders are sending reinforcements to aid Jerusalem. The battle of our Age is upon us!
1007. We must not allow these villages to continue to survive, my liege. They will only aid in Jerusalem's defense.
1010. And we've done it with the speed of the cheetah!
1011. My brother - scouts have spotted Templars! Beware their zealous warrior ways.
1012. Three Templar lords, my vizier. May this tide of bloodthirsty knights cease!
1013. Our speed is not legendary, my king, but we may still yet prevail. Take Jerusalem!
1015. We must mount this offensive from our precious Ascalon, in the south...
1019. ...and Jaffa, in the north.
1020. All of the East roads lead to Jerusalem. Beware...Crusader scouts have already spotted us, and we can expect heavy resistance from the towns along the way.
1021. We will need siege weaponry, my lord. It should be our first priority to build up our resources and construct an assault force.
1022. We've caused much collateral damage, my lord. Much more, and the city will be ruined!
1023. We've destroyed the very city we love! Oh grievous day is this...our cause is lost.
1024. Our speed in dismantling these villages will make the cowards in Jerusalem tremble!
1025. We've torn down these Castles, grotesque symbols of the Crusaders that they are. Well done, my vizier!
1026. The Crusaders march southward along the coast, my General. They are led by King Rik, the Lion. He is a dangerous, worthy foe!
1027. Surely the zealous Templars...
1028. This battle is dragging on too long, my brother. Would we could have struck and faded faster. No matter...we must still see the carts destroyed!
1029. We have captured the mighty King Rik! None can stand against you!
1030. His victory at Acre shows that he is an enemy to be respected.
1031. Alas, we stand little chance in open battle.
1032. Arab scouts! This could be a trap. Pikes...move forward to dispatch them. The rest of you, hold formation!
1033. I said, HOLD!
1034. ...are eager to attack us!
1035. The bloodthirsty Templars have fallen for their trap! The rest of you, hold ranks and protect the carts!
1036. We have broken all of the Templar zealots, my brother. What unexpected fortune!
1037. Our scouts have sized up their impressive force...
1038. And we have done it with lightning speed!
1041. We have landed a solid blow, my brother! But we must destroy more supplies.
1042. If we can just destroy one more cart, they will never be able to continue to Jerusalem!
1043. We have done it, my vizier! They will be crippled by their lack of supplies!
1044. But if we can destroy their supply carts, then they will be forced to surrender!
1045. A solid blend of foot, crossbowmen, and heavy cavalry...
1046. ...arranged in a strong column.
1047. We must make use of our best asset - our speed. Perhaps we can lure them away from the carts. 
1048. Oh miserable day! Saladin the Great has fallen!
1049. These Monks will be a great asset to your army, Joan...
1050. ...but not Pikemen and Longswordsmen.
1051. Units must be adjacent before they can Merge.
1055. When you confirm, the first unit will move into the second's space...
1056. ...and their health will be combined.
1057. No unit can have more than 100% health, so only Merge units with major damage.
1058. A newly merged unit must wait a Day before taking action...
1059. ...but it will be much more effective in battle!
1060. but each group seems to have suffered from enemy attacks, and neither is at full Health.
1061. Do you want me to repeat that?
1062. You can easily Merge two damaged units into one strong one...
1063. ...as long as they are the same kind of unit, like two Monks, or two Pikemen...
1064. But not Monks and Archers, or Pikemen and Longswordsmen.
1065. The MERGE option will appear when damaged units are adjacent to one another.
1066. Their Healths will be added together and the new unit will be grey until the next day.
1067. No unit can have more than 100 health, so only Merge units with major damage.
1068. In their weakened state they would easily be destroyed if attacked.
1069. We should Merge these two weak Monk units into one stronger unit.
1070. Would you like me to explain Merging to you?
1071. During battle you may find you have many units with diminished Health.
1072. Damaged units are less effective in battle, and resting takes a long time.
1073. You can Merge two damaged units into one stronger one...
1074. ...as long as they are the same kind of unit, like two Monks, or two Pikemen...
1075. These Crossbowmen of Blois will aid in the escort. Command them as you wish.
1076. Their crossbows take time to operate, hence they cannot attack after moving.
1077. Now you're ready to begin training military units.
1078. It costs both food and gold to train a unit. Some units cost more than others.
1079. If you don't have enough of a resource, the option to Train a unit will be greyed out.
1080. Training might also become unavailable if you have already met your Unit Cap...
1081. ...which is the maximum amount of units you are able to command.
1082. The Unit Cap is displayed on the training window...
1083. ...as well as in the Empire Review screen. I'll tell you more about the Empire Review later.
1084. The Unit Cap changes depending on your income. I'll explain income later.
1085. Right now we have no income, just our treasury...
1086. ...which you can see in the HUD Bar at the top of this screen.
1087. When the treasury runs out, all we have left are prayers.
1088. Shall I explain Training for you?
1089. If you are still under your Unit Cap, and you have enough of both resources...
1090. ...simply choose the unit you wish to train from the list.
1091. The unit will appear on the building, but will be unusable and at half Health for one Day while forming.
1092. I see you've already begun Training military units. Nevertheless...
1093. Why aren't you Training units? Do you need me to explain Training again?
1094. You can train both military and non-military units at various Town Buildings.
1095. For instance, Cavalry units are trained at the Stables...
1096. ...and Villagers are trained at the Town Center.
1097. To train a unit, first select the building (it must be unoccupied), then select TRAIN.
1098. It costs both food and gold to Train a unit. Some units cost more than others.
1099. You can train both military and non-military units at the various town buildings.
1100. When you've reached your Unit Cap, you won't be able to Train until the cap rises.
1101. The Unit Cap changes based upon your income for most missions, or is hard-set for others.
1102. Different buildings train different types of units.
1103. For instance, Cavalry units are trained at the Stables.
1104. And Villagers are trained at the Town Center.
1105. Check each building to find out what units can be trained there.
1106. To train a unit, first select the building (it must be unoccupied), then select TRAIN.
1107. You will see a list of units that can be trained there. You'll also see the cost.
1108. Orléans has a Siege Workshop!
1109. And some, like Onagers...
1110. ...can attack both.
1111. Some have Ranged attacks, some don't.
1112. The time required to maintain the machines prevents many of them from attacking after moving...
1113. ...and some Siege machines are not able to defend themselves from attackers.
1114. Learn to use them, and Siege units will make short work of your enemy and his strongholds.
1115. Do you want me to repeat that?
1116. Siege units will be vital if you truly hope to attack the enemy Castles.
1117. Would you like me to explain Siege units for you?
1118. Siege units can be trained at the Siege Workshop, and come in all types.
1119. These powerful machines are specially constructed to cause major damage to their target.
1120. Some, like Scorpions...
1121. ...can only attack other units.
1122. Some, like Battering Rams...
1123. ...can only attack buildings.
1124. Orléans also has a Market!
1125. And if you need a large and varied army quickly, Hiring Mercenaries can't be beat.
1126. Do you want me to repeat that?
1127. Well then, The English are on their way. You'd best begin building your army!
1128. Orléans has a Market. Mercenaries could help smash the sieging English forces!
1129. Shall I explain Mercenaries for you?
1130. Mercenaries are warriors for hire that congregate in the Market.
1131. Select HIRE from the Market to see a list of available Mercenaries and their cost.
1132. Some Mercenaries are quite special. But all mercenaries cost more than training an equivalent unit. They fight for gold, after all!
1133. Perhaps some Mercenaries can help smash the sieging English forces.
1134. Shall I explain Mercenaries for you?
1135. Mercenaries are warriors for hire.
1136. They come from all over the world and congregate in the Market.
1137. To hire a Mercenary select the Market, then select HIRE.
1138. A list of available Mercenaries and their resource cost will appear.
1139. Mercenaries cost slightly more than Training an equivalent unit.
1140. But you can often find fighters with unique skills unavailable elsewhere.
1141. The invaders are upon us! Let's get some men in those Towers!
1142. ...without them, your town is completely exposed to attack.
1143. Do you want me to repeat that?
1144. Would you like me to explain Towers for you?
1145. Towers are defensive structures built on any of the four diagonal spaces of a town complex.
1146. They don't produce anything...
1147. ...but they adjacent buildings a significant defensive boost.
1148. Units in a Tower gain a Defense Bonus as well, like in other buildings.
1149. <DELETE ME>
1150. <DELETE ME>
1151. Overall, Towers are a great boon to have when you are defending your town...
1152. This building has been damaged!
1153. Villagers can also Demolish unwanted buildings in a similar way.
1154. You will recoup some of the building costs when you demolish a building, but not much.
1155. Do you want me to repeat that?
1156. Choose REPAIR from the Villagers' command menu when on a damaged building.
1157. The Repairs will take a Day to complete...
1158. ...and will cost an appropriate fraction of a new building.
1159. Villagers can also Demolish unwanted buildings in a similar way.
1160. You will recoup some of the building costs when you demolish a building, but not much.
1161. We should be sure to Repair it before it is completely destroyed.
1162. Would you like me to explain Repairing to you?
1163. When income producing buildings take damage, their income is reduced accordingly. To keep everything producing the best, make sure to keep your buildings repaired!
1164. When it falls to 0, the building is destroyed.
1165. To Repair a building, move a Villager onto the damaged building...
1166. and choose REPAIR from the Villager's command menu.
1167. The Repairs will take a Day to complete...
1168. ...and will cost an appropriate fraction of an entirely new building.
1169. We can rest our injured units here in Blois, but let us not tarry long, for Orléans' sake!
1170. ...and it will continue to gain Health.
1171. Would you like me to explain Resting for you?
1172. Hurt units can recover a small amount of Health each Day by resting on a friendly building.
1173. Delete me
1174. Delete me
1175. You can continue Resting a unit until it is completely healed.
1176. Do you want me to repeat that?
1177. Injured units recover a small amount of Health each Day by Resting on a friendly building.
1178. Resting will automatically occur. You just have to place your unit on the building...
1179. We've found the English fortress! It must be destroyed! 
1180. First, vanquish the occupying forces, then raze the Castle itself.
1181. The Castle has fallen! The enemy's grasp on our land is crumbling, thanks to you Joan!
1182. Each section of this massive structure gives a Defensive Bonus for occupying units.
1183. Gives a Defensive Bonus for occupying units...
1184. Castles depend on a town for support, so you can only have as many Castles as you currently have Town Centers.
1185. A well-defended Castle can hold against the strongest of armies!
1186. We'll need all your cunning if we wish to defeat the southern castles.
1187. The knaves were hoarding ill-gotten treasures. They have been added to your treasury.
1188. We've uncovered maps detailing the English fortress and troop locations as well!
1189. Orléans will only be safe when we've purged the country of these enemy hives!
1190. They've taken the Bastille St. Loup? Unbelievable!
1191. I see this French girl has come to test me, but her luck cannot last.
1192. Begin the siege in full! Level the city if you must, and bring me their heretic commander.
1193. Joan, we've reconstructed the Castle, now we will be able to Train units here.
1194. Castles are amazing buildings and can produce unique units for your army.
1195. Joan, the first thing you should know is what you need to accomplish.
1196. Bonus Goals aren't required to complete the mission...
1197. ...but you will get a worthy reward of Empire Points if you do achieve them. 
1198. As you can see, one of the Goals for this mission requires you to stay alive.
1200. If you fall in battle, this Goal will no longer be achievable and you'll fail the mission.
1201. Now, all you have to do is locate Chinon Castle and get there safely.
1202. Do you want me to repeat that?
1203. Select GOALS from the Empire Menu.
1204. Achieved Goals will be shown with checkmarks.
1205. It is necessary to achieve all Normal Goals to win.
1206. Do you want me to explain the Mission Goals for you?
1207. Bonus Goals are marked with a star and are not required to complete the mission...
1208. but you will get a worthy reward of Empire Points if you do achieve them. 
1209. You can use Empire Points to purchase Bonus Items for the game.
1210. The Mission Goals and Bonus Goals are found in the Empire Menu.
1211. You can access the Empire Menu by pressing the X Button...
1212. ...or by clicking the Empire Menu icon with the stylus. Then choose GOALS.
1213. There are two types of goals: Normal Goals and Bonus Goals.
1214. The Bonus Goals are marked with a star.
1215. The mission will be considered a success once all Normal Goals have been achieved.
1216. Achieved Goals will be shown with checkmarks.
1217. ...but first you'll need to raise an army capable of defeating the English veteran general.
1218. ...in fact, building on a space reduces the movement cost of the space, just like a road does.
1219. But you can't build a Town Center in a space where the Town Buildings...
1220. ...would interfere with those of another town.
1221. There's also a Town Center cap that you can't exceed, even if you have enough resources.
1222. You'll find the current Town Center cap...
1223. ...on the Empire Review screen.
1224. It takes Villagers a full day to complete the building...
1225. ...during which it is quite vulnerable to attacks.
1226. If your Town Center falls, any connected town buildings will become inoperable...
1227. ...and the enemy could capture the town.
1228. The first step in building is to construct a new Town Center.
1229. Also, if you have no Town Centers, you won't be able to collect income from mills and mines.
1230. The Town Center is the heart of your city. From here you can train more Villagers...
1231. ...expand your town...
1232. ...Trade your resources...
1233. ...and advance through the Ages.
1234. Proper placement and protection of your Town Center is vital to successfully waging war.
1235. Do you want me to repeat that?
1236. Around here would be a great spot for a Town Center.
1237. These Villagers are ready for your command.
1238. Excellent choice!
1239. Do you want me to explain building a Town Center for you?
1240. Villagers will build your entire town, starting with a Town Center.
1241. You must have adequate resources in your treasury before you can build anything.
1242. Like all town buildings, Town Centers can be built on plains, hills, forest or desert...
1243. ...but not where they could interfere with another town.
1244. When you've chosen a spot, select BUILD from the Villager command menu.
1245. It takes Villagers a full Day to complete the building...
1246. ...during which it is quite vulnerable to attacks.
1247. If you have no Town Centers, you won't be able to collect income from Mills and Mines.
1248. The Town Center is the heart of your city. From here you can Train more Villagers...
1249. ...Trade your resources...
1250. A town begins when a Villager builds a Town Center.
1251. ...and advance through the Ages.
1252. Placement and protection of your Town Center are vital to successfully waging war.
1253. You must have adequate resources in your treasury before you can build anything.
1254. With enough food and gold, your villagers can select a spot to start building a Town Center.
1255. Select the Villagers and choose BUILD from their command menu to bring up build options.
1256. Like all town buildings, Town Centers can be built on the plains, hills, forest or desert.
1257. It doesn't matter if there's a road or not...
1258. Now you've started a town and are ready to collect income!
1259. ...or into the hills or mountains to search for gold.
1260. If they find a source of wheat, your Villagers can build a Mill.
1261. If they find a vein of gold they can build a Mine.
1262. The Mill will collect wheat every Day and add it to your treasury.
1263. The Mine collects gold every Day to add to you treasury.
1264. You can increase your yield of wheat by building Farms on the plains adjacent to your Mill.
1265. The individual Farms don't produce as much wheat as the Mill...
1266. ...but as a group they can make a big difference!
1267. Always remember that it requires resources to build Farms, Mills and Mines...
1268. ...so don't let your treasury run dry before you've managed to build enough Mines and Mills.
1269. Without a source of income, your treasury won't grow.
1270. Do you want me to repeat that?
1271. Here's a field of ripe wheat...
1272. ...and here's a rich vein of gold...
1273. Villagers should be sent out to make use of these available assets.
1274. You can only collect income if you have a Town Center!
1275. Resources, such as wheat, which is found in the plains...
1276. ...and gold, which is found in the mountains and hills...
1277. ...need to be harvested, then used to buy units, technologies, and buildings.
1278. Your Villagers can build a Mill if they find wheat, in order to produce food. They can also build a Mine if they find gold.
1279. Increase your yield of food by building Farms on the plains adjacent to your Mill.
1280. Would you like me to explain Earning Income for you?
1281. Always remember that it requires resources to build Farms, Mills, and Mines...
1282. ...so don't let your treasury run dry before you've built one of each! Town Centers also produce a small amount of food and gold, but Mills, Farms, and Mines are far better.
1283. Wars cost dearly, in terms of wealth as well as lives.
1284. They require a steady income of resources to raise armies capable of crushing your opponent.
1285. Resources, such as wheat...
1286. ...and gold...
1287. Can be harvested from the battlefield itself.
1288. Send your Villagers into the plains to search for wheat...
1289. Once you're earning income, you should begin building your town.
1290. ...while some open a wealth of new technologies, like the Blacksmith.
1291. Check the Building Info screen to see how many units can be Trained at a building...
1292. ...or how many technologies the building opens.
1293. In fact, all Town Upgrade buildings open new technologies...
1294. ...but many Upgrade buildings are only available after you've advanced through the Ages.
1295. In the Dark Age, the only Upgrade buildings available are the Barracks and Stables.
1296. The more you build and research, the faster you'll advance Ages.
1297. Do you want me to repeat that?
1298. So, you've decided to build a Town Upgrade building before finding a source of income?
1299. It's not the order I would suggest, but since you've built it already...
1300. Would you like me to explain Town Buildings for you?
1301. Villagers build your town around the Town Center.
1302. Your town can consist of Towers and Town Upgrade Buildings.
1303. Towers are Feudal Age defensive structures, built on the four corners of a town.
1304. Villagers build Town Upgrade Buildings in the spaces adjacent to the Town Center...
1305. Some are places where units are Trained, like the Barracks...
1306. ...while some open a wealth of new technologies, like the Blacksmith.
1307. Check the Building Info screen to see what type of units can be trained at a building...
1308. ...or how many different technologies the building opens.
1309. In this age your Villagers can build Barracks or Stables...
1310. ...and then you can begin Training military units!
1311. Villagers build your town around the Town Center.
1312. The Town built around your Town Center can consist of Towers and Town Upgrade buildings
1313. Towers I've explained before...
1314. ...they're the defensive structures that can be built on the four corners of a town.
1315. Town Upgrade buildings are constructed in the spaces adjacent to the Town Center...
1316. ...and they can serve a variety of functions.
1317. Some are places where units are Trained, like the Barracks...
1318. Well, You've built several types of buildings and opened up technologies to Research...
1319. You can Research a topic from your current Age or from previous Ages...
1320. ...but only if you have the corresponding building that opens that topic...
1321. ...and the resources necessary to Research that particular topic.
1322. Each building you build comes with its own set of topics...
1323. ...so the more building types you have, the more topics there will be to Research.
1324. Some are more expensive than others, but all require a full Day to complete the Research.
1325. Unit stats that are benefited by completed techs display as green in the Unit Info Screen.
1326. Researching is one of the keys to advancing through the Ages...
1327. ...but no Research can be conducted on the same Day as advancing an Age.
1328. A wise general can use technology to win a war, rather than just brute strength.
1329. may I explain Researching to you?
1330. Do you want me to repeat that?
1331. Technologies can help us fight better...
1332. ...defend ourselves more successfully...
1333. ...and gather resources and build more efficiently.
1334. Every Day you are given the choice to Research one new topic, for a cost, of course.
1335. To choose a technology, select RESEARCH from the Empire Menu.
1336. You can research a topic from your current Age, or previous Ages...
1337. ...but only if you have the corresponding building that opens that topic...
1338. ...and the resources necessary to purchase the topic.
1339. Research is completed at the start of your very next Day.
1340. Ah! I've see you started Researching!
1341. Unit stats that are benefited by completed Techs display as green in the Unit Info screen.
1342. New technologies will help us fight better...
1343. ...defend ourselves more successfully...
1344. ...and gather resources and build more efficiently.
1345. Every Day, you are given the choice to Research one new topic.
1346. To choose a research topic, select RESEARCH from the Empire Menu.
1347. The topics are divided by Age.
1348. You are nearly ready to Age Up. Just continue Researching and building your treasury.
1349. All your existing units will be upgraded to fit with the current Age.
1350. You'll even notice your buildings change their appearance.
1351. If you elect not to Age Up when first prompted, you can still choose to Age Up later...
1352. ...by selecting AGE UP from the Town Center menu.
1353. Do you want me to repeat that?
1354. The Age you are in affects the degree of sophistication available to you...
1355. ...in terms of techs, units, and buildings.
1356. Once you've reached the required number of current-Age technologies needed for advancement...
1357. you'll be given the option to Age Up, at a princely sum!
1358. You won't be able to Research on the same day as you Age Up.
1359. Do you want me to explain Aging Up for you?
1360. When you Age Up, you will gain access to new units, buildings, and techs, and your existing units will be upgraded if they have an upgrade path.
1361. If you elect not to Age Up or cannot afford to, you can still choose to later...
1362. ...by selecting AGE UP from the Town Center menu.
1363. The Age you are in represents the degree of sophistication available to you...
1364. ...in terms of techs, troops and buildings.
1365. Once you have met an advanced Age's requirements, such as number of technologies researched...
1366. DELETE ME
1367. You'll be given the option to Age Up, at a cost.
1368. If you choose to Age Up, you'll gain access to all new units, buildings, and technologies...
1369. ...though you won't be able to Research on the same day as you Age Up.
1370. Joan, I've checked the Empire Review, and I believe you're ready to begin the attack.
1371. ...and Town Centers.
1372. And it keeps track of your total units, while breaking them down into Villagers and Military categories.
1373. Whenever you need to quickly judge your progress, just check the Empire Review.
1374. Do you need me to repeat that?
1375. Well then, it is imperative that we attack Beaugency at once!
1376. The enemy has become aware of our location, and their reinforcements will soon arrive!
1377. Men, we've found the French are raising an army to march upon us! But do not fear...
1378. They are weak, and our forces arrive soon. Let's drive the Franks back into the woods!
1379. The Empire Review is a very useful and quick overview of your empire's status.
1380. You'll find it in the Empire Menu.
1381. Would you like me to explain the Empire Review for you first?
1382. The Empire Review breaks down your income for you...
1383. ...and informs you of the current caps on units and Town Centers.
1384. It also breaks down your total units into Villagers and military categories.
1385. I shall join your personal guard once again.
1386. The Empire Review is a very useful and quick overview of your Empire's status.
1387. You'll find it in the Empire Menu.
1388. Besides reminding you of the Day...
1389. ...and what Age you are in...
1390. ...the Empire Review breaks down your income for you...
1391. ...so you know exactly where your resources are coming from.
1392. It also informs you of the current caps on units...
1393. The enemy town lies near!
1394. Any enemy troops still occupying the town must be defeated...
1395. ...before the occupied buildings can begin producing new units.
1396. You can also Capture farms with a similar technique...
1397. ...destroy the Mill in the center of a group of Farms...
1398. ...then build your Mill in its place.
1399. The remaining Farms will then be in your control.
1400. Capturing towns and Farms can very quickly give you the advantage in war.
1401. Do you need me to repeat that?
1402. The seat of control over a town is the Town Center.
1403. If it is destroyed, a white flag will mark its place...
1404. We must drive out the English and capture this town for our people.
1405. ...and any remaining town buildings can be captured simply by building your Town Center there.
1406. Any units on Captured buildings will be lost. Beware of the enemy capturing your towns!
1407. Capturing Farms is much the same as capturing a town.
1408. Destroying the central Mill will render the farms unusable.
1409. All you must do is build a new Mill in the center to claim them. Enemy units on the Farms will be disbanded!
1410. Do you need me to explain Capturing for you?
1411. It is far better to control a town, rather than to destroy it.
1412. The seat of control over a town is the Town Center...
1413. ...if it is destroyed, any remaining town buildings become nonfunctional.
1414. All a general must do to control the town is build her new Town Center...
1415. ...in the middle of the un-owned town.
1416. The town becomes captured, and control of all buildings is transferred to the new owner.
1417. Building a Wonder like the Cathedral is an immense undertaking.
1418. DELETE ME
1419. Once built, people from all over will come to pay tribute...
1420. ...and gaze in awe at it's greatness.
1421. The income generated from tributes will be added to you treasury...
1422. ...which will certainly be drained after constructing the Wonder.
1423. Still, a Wonder is built for the prestige of a kingdom and its people...
1424. ...and is worth any cost.
1425. Like Castles, Wonders are enormous structures, four times the size of normal building.
1426. You'll need Imperial Age building skills for a project of this scale...
1427. ...and a king's ransom to fund the development.
1428. May I explain Wonders to you, Joan?
1429. Once built, people from all over will come to pay tribute in the way of food and gold.
1430. Still, a Wonder is truly built for the prestige of a kingdom and its people...
1431. Wonders are awe-inspiring structures that require feats of engineering...
1432. ...and a vast stockpile of resources to construct.
1433. The building skills necessary for a project of this scale aren't available until Age 4.
1434. Even after reaching the Imperial Age, you'll need a king's ransom to fund the development.
1435. Like Castles, Wonders are enormous structures, four times the size of normal building.
1436. Unlike Castles, though, Wonders cannot be built on mountains.
1437. DELETE ME
1438. It's the sacred relic!
1439. ...and Monks carrying relics convey a holy aura to all around...
1440. ...making their Conversion attempts much harder for the enemy to resist.
1441. So you see now why relics are so important to us.
1442. Relics are precious artifacts that only Monks are permitted to handle.
1443. Send your Monks to Capture the relic and bring it to the Church...
1444. ...where they can Donate the relic for all to worship...
1445. Church attendees will even give an extra tithe (gold) to Churches that house relics.
1446. The English cowards must have lost it in this swamp as they fled!
1447. I can explain Relics to you, if you like?
1448. Relics are precious religious artifacts that only Monks are permitted to handle.
1449. If you find one, send your Monks to pick it up...
1450. ...then use their "Capture Relic" command.
1451. Relics should be delivered to the Church using your Monk's "Donate Relic" command...
1452. ...where they can be housed for all to worship.
1453. Attendees will give an extra tithe (gold) each Day to Churches that house relics...
1454. To get to Chinon, we'll have to move there, of course!
1455. Sometimes you will want to undo a move. Just press the B Button after moving...
1456. or select UNDO MOVE on the menu to return the unit to where it was.
1457. You'll notice that you can move father over certain terrain types than others.
1458. For example, roads are great for moving fast. I'll explain Terrain in more detail later.
1459. Once a unit's moved, you have two choices:
1460. Perform an action with that unit, such as ATTACK....
1461. Or just go on to command a different unit. 
1462. I'll explain unit actions later.
1463. You'll notice that once you've given your unit its commands, it will grey out...
1464. and you won't be able to select it again until the next Day.
1465. Do you want me to explain Moving for you?
1466. After all of your units are grey, you'll need to end the Day.
1467. Select END DAY from the Empire Menu. Remember, you get there by pressing the X Button...
1468. ...or by tapping the Empire Menu icon on the screen.
1469. Your forces will rest up and be ready for action the next Day!
1470. Before you get to move again, though, your enemies will make their fiendish moves!
1471. Well, let's camp here for the Day. Tomorrow we'll continue on to Chinon.
1472. Do you want me to repeat the instructions on Moving?
1473. All right, the road to Chinon starts on the other side of this bridge.
1474. You ride well for a peasant.
1475. Would you like me to repeat that?
1476. First, select a unit by positioning the cursor over the unit and pressing the A Button...
1477. Follow me Joan!
1478. Select END DAY from the Empire Menu now.
1479. Now that we're rested we can continue on.
1480. If you need to end your Day, please do so without fear. I won't be far from your side.
1481. Please pay attention to the top screen for visual examples of the ideas I explain.
1482. First, select your unit by highlighting it and pressing the A Button...
1483. ...or just tap the unit with the stylus. Selecting a unit will display its Movement Range.
1484. Use the +Control Pad to indicate a destination space within range...
1485. Confirm your destination with the A Button.
1486. If you are using a stylus, just tap the destination space.
1487. ...or just tap the unit with the stylus. Selecting a unit will display its Movement Range.
1488. Select UNDO MOVE on the command menu to return the unit to where it was.
1489. Select DONE to complete your move.
1490. Your unit is now grey, indicating it cannot be used any more this Day.
1491. You will need to rest your unit for the Day before it can act again.
1492. END DAY is one of the options found in the Empire Menu.
1493. To open the Empire Menu, press the X Button, or tap the icon with the stylus.
1494. Select your unit, then choose a space within the Move Range to move there.
1495. If you change your mind, choose UNDO MOVE on the unit command menu.
1496. Select DONE to complete your move.
1497. You will need to rest your unit before it can act again, by choosing END DAY.
1498. Use the +Control Pad to indicate a destination space within range.
1499. You'll see an arrow grow as you do.
1500. The arrow shows the best path to reach where you're going.
1501. Confirm your destination with the A Button, and the unit will move there!
1502. You can also tap destinations with the stylus instead of using the +Control Pad.
1503. There you are, Joan! Did you have trouble finding your way through the darkness?
1504. ...but it still hides units and Buildings.
1505. Be careful when moving into Blackmap or Fog of War. You never know what you'll find.
1506. Dense forests and swamps, as well as high mountains, are difficult to see into...
1507. ...but moving a unit onto a hill or mountain gives them a bird's eye view...
1508. ...because of a bonus to its Sight Points!
1509. Do you want me to repeat that?
1510. This land is shrouded by mystery. Enemies may abound in the darkness beyond our vision!
1511. Do you want me to explain Blackmap, Fog of War, and Sight Ranges for you?
1512. The terrain beyond our sight is hidden by a darkness called "Blackmap."
1513. Your unit can move into Blackmap, and the map will be revealed once your unit is DONE. But you could be surprised by what you find there...
1514. It's called "Blackmap". Would you like me to explain it for you?
1515. You'll also find that areas previously covered by Blackmap will be concealed by a haze.
1516. This haze is called "Fog of War". It is the limit of your Sight Range, and enemies can hide behind it.
1517. Try to maneuver your units onto high ground to increase their Sight Range.
1518. The darkness that engulfs much of the surrounding land hides both Terrain...
1519. ...and enemy units or Buildings. It gets pushed back as friendly units move near it.
1520. Each unit has a Sight Range, which determines how far out it can see.
1521. When units move and push back the Blackmap...
1522. ...areas that were previously clear will often become dimmed, not by Blackmap...
1523. ...but by "Fog of War."
1524. Fog of War shows Terrain and resources...
1525. The horses are anxious to move on. But first, may I explain Terrain for you?
1526. For example, placing Archers on hills will give a bonus to their attack Range...
1527. ...as well as a Defensive Bonus if they are attacked.
1528. <blank>
1529. Find information about the different Terrains by positioning the cursor over an empty space...
1530. ...and looking in the top screen at the Terrain Info display.
1531. Do you want me to repeat that?
1532. ...and try surveying the Terrain in this area during your journey.
1533. I will ride ahead while you camp here. Tomorrow you should follow my trail.
1534. Move your cursor onto a space to get info on the Terrain.
1535. If there is a Unit or Building on the space, you can use the L Button...
1536. The various Terrain types will greatly affect how you use your units.
1537. ...or tap the Info Screen Toggle Icon to toggle to the top screen until you get to Terrain Info.
1538. The Terrain Info displays all the information about that terrain type.
1539. There's a Move Cost...
1540. ...Sight Cost...
1541. ...Defense Bonus...
1542. ...Range Bonus...
1543. ...Sight Bonus...
1544. ...Buildings Allowed...
1545. ...and Specials.
1546. Road spaces retain the qualities of the base terrain, but only cost 1 Move Point.
1547. Terrain has a Movement Cost...
1548. Understanding Terrain advantages and disadvantages is a great asset in battle.
1549. You can toggle between Terrain and Unit Info by using the Info Screen Toggle.
1550. ...and Sight Cost...
1551. ...and affects your attack Range...
1552. ...and gives a bonus to your Defense Strength...
1553. ...and also determines Build options.
1554. If you become an experienced general, you may learn to use Terrain to your advantage...
1555. ...whether in attack, defense, or town construction.
1557. I take into account any Terrain or Building bonuses the defenders may benefit from...
1558. ...as well as any Technology bonuses that may apply...
1559. ...also any unit Special Abilities that will affect the battle.
1560. After studying my advice, you can confirm the attack by pressing the A Button...
1561. ...or tapping the target again. At this point, the battle will take place!
1562. Battle always occurs on the defending unit's Terrain.
1563. The attackers land the first blow, coming from the left side of the screen...
1564. and then the defenders counterattack from the right.
1567. Would you like me to explain attacking and Combat to you?
1568. A unit's attack Range is shown by a bulls-eye icon.
1569. Most units have a Range of 1, but some have as much as 3.
1570. A 3 means that enemies can be attacked from up to 3 spaces away!
1571. There is a distinct advantage to this - a unit may only counterattack as far as its Range.
1572. So, if Archers attack Longswordsmen from 2 or 3 spaces away...
1573. ...the Longswordsmen cannot counterattack!
1574. If the Longswordsmen are adjacent to the Archers, though, a counterattack will take place.
1575. So, unless the defenders aren't able to attack because of Range...
1576. ...or the attackers completely defeat the defenders immediately...
1577. There will be a counterattack...
1578. Most units can only attack enemies that are directly adjacent to them. Diagonals don't count.
1579. ...and both attackers and defenders will take damage during a battle.
1580. This is reflected in the units' Health scores.
1581. All units start at 100 Health. If they reach 0, they are defeated and vanish from the map.
1582. If you, Joan, ever reach 0 Health, your mission and quest will be over!
1583. Many battles don't result in either unit being completely defeated.
1584. But even if you don't reduce an enemy to 0, it can still be a great victory because...
1585. ...units do damage based upon their Health. So if you reduce an enemy to low health...
1586. ...it will make them useless and weak!
1587. Do you want me to repeat that?
1588. Excellent work, Joan! The enemy was pulverized!
1589. So, the first step in attacking is to move your unit to be next to an enemy.
1590. Do you notice their Health drop to 0?
1591. Well then, let's get moving!
1592. Joan, stay back! Burgundian thugs have been spotted ahead...
1593. I alone cannot protect you, but fortune smiles upon us...
1594. After you move, any valid enemy targets will be shown with red outlines.
1595. To attack the enemy, move the cursor onto it using the +Control Pad.
1596. You can also tap a target with the stylus.
1597. Once you've indicated a target, you'll see your Combat Advisor on the top screen. 
1598. As your advisor I'll try to provide you with good counsel on how the battle may turn out.
1599. Before you send these soldiers into battle, perhaps I should explain Units for you?
1600. ...Special Abilities...
1601. Their advantage in battle is to use their extended attack Range...
1602. ...to fire upon distant foes and avoid counterattacks from non-Ranged units! 
1603. Siege units are complex machines of tremendous power...
1604. ...requiring advanced Technology to build.
1605. They are usually tailor-made with a single devastating task in mind.
1606. Men flee in terror, and Castles raise white flags...
1607. ...when they hear the creaking wheels of Siege machines.
1608. ...Unit Type...
1609. ...Counter-Unit bonuses...
1610. ...and of course Health, which I've already explained to you.
1611. There are four main unit types to be found:
1612. Infantry units, like these Longswordsmen...
1613. ...are well-rounded foot soldiers with a strong attack, good defense, and average move range.
1614. With an Attack Range of 1, they can only ever attack adjacent enemies.
1615. They are quite effective against buildings and Siege machines...
1616. ...they get counter-unit bonuses against each.
1617. Each unit in the game is defined by a number of abilities.
1618. Pikemen and Spearmen are infantry that carry long pole-arms instead of swords.
1619. They cause less damage than their swordsmen counterparts in general...
1620. ...due to their lower Attack Strength. But they are a great defense against charging Cavalry.
1621. Ranged units, like these Archers, can attack from afar.
1622. They're good overall against other units, but are ineffective against buildings.
1623. One thing about Ranged units you should remember...
1624. ...high terrain, like mountains and hills, can increase their Range.
1628. All of the information you need is shown in the Unit Info display screen.
1629. Cavalry units are powerful attackers. Their swiftness can carry them great distances...
1630. ...and they have excellent counter-unit bonuses against Infantry and Ranged units...
1631. ...though they make little impact on the walls of buildings.
1632. Horse Cavalry units gain a bonus when attacking enemies on the open plains...
1633. ...and I hear rumors of beasts, called "Camels", which gain a similar bonus over desert.
1634. There are two more unit types you should know about - Siege units and Heroes.
1635. Siege units I will explain to you later, but regarding heroes - that's you, my lady!
1636. Heroes are quite powerful, and perhaps one day you'll be a mighty general.
1637. For now, though, you'd best rely on us to protect you.
1638. If you pass this mission, you'll gain your Hero Powers!
1639. This shows up on the top screen whenever you have the cursor over a unit.
1640. Until then, just try to stay safe.
1641. Do you want me to repeat that?
1642. I can tell you of the other unit types when you've gotten some battle experience.
1643. Until then, the enemy draws near and these men await your commands!
1644. Hmm... That didn't go very well, but I still have faith in you Joan.
1645. ...and fortunately so do these fine soldiers...
1646. ...who just happened to also be on their way to Chinon.
1647. They await your command.
1648. The Archers are ready for your commands, Joan.
1649. Good work, Joan! Let's move on!
1650. There is Movement Points...
1651. These noble Knights report that there are dangerous foes ahead, my lady.
1652. I've informed them of your successes in battle thus far, and they are thoroughly impressed.
1653. They would be honored to receive your commands to deal with the fiends.
1654. Knights are a type of Cavalry unit. Can I explain Cavalry units for you?
1655. You'll make a great general, Joan!
1656. More Burgundians spotted, Joan!
1657. But these fine French Archers have agreed to dispatch them, under your command.
1658. Archers have a Ranged attack. Can I explain Ranged units for you?
1659. ...Attack Strength...
1660. Cursor onto a unit to display Unit Info on the top screen.
1661. You'll find the unit's Health...
1662. ...Move Points...
1663. ...Attack Strength...
1664. ...Defense Strength...
1665. ...Defense Strength...
1666. ...Sight Points...
1667. ...Attack Range...
1668. ...Unit Type and Attack Bonuses...
1669. ...and Special Abilities or restrictions, if they have any.
1670. To attack the enemy, move your unit next to theirs. Diagonals don't count.
1671. Choose ATTACK from the command menu to highlight viable targets in red. You will default to a target, which will pulse red. Use the +Control Pad or the stylus to change from the default target.
1672. In the top screen I will give you combat advice on your current target.
1673. Your attacking unit appears in the left window, and the defender in the right.
1674. A green arrow indicates who has the advantage.
1675. ...Sight Points...
1676. A red arrow shows who will take more damage.
1677. Press the A Button or tap the unit to confirm the attack.
1678. During battle, attacking units always charge from the left, defending units from the right.
1679. Attackers have the advantage of landing the first blows, unless the defender has a Special Ability that changes the order.
1680. If your unit is damaged, you will see a health bar appear above it on the map.
1681. To start the battle, confirm which enemy you wish to attack.
1682. These armored soldiers are your most basic attack unit.
1683. They have a bonus to attack buildings and Siege machines...
1684. ...but on foot they cannot travel far before tiring, hence their low Move points.
1685. Joan, you ride a horse, but your personal guard are all on foot...
1686. ...Attack Range...
1687. ...which is why you are considered an Infantry unit, and have the same bonuses as one.
1688. These soldiers are members of the Dauphin's guard. They will obey your command.
1689. They are both Infantry units, but these Pikemen have a Special Ability.
1690. Their long pole-arms act as "Anti-Cavalry" to stop horses in their tracks by giving them a strength bonus and a first strike ability versus all Cavalry.
1691. Cavalry are powerful mounted units that can sweep in and decimate entire armies.
1692. They have a large Move rating...
1693. ...and a bonus to attack Infantry and Ranged units...
1694. ...but they prove ineffective against Buildings.
1695. Ranged units often have lower Attack and Defense values than Infantry or Cavalry...
1696. ...and they barely scratch Buildings.
1697. Our goals for this mission involve two separate locations, on a large map.
1698. swamp is brown, hills are light grey, mountains are dark grey.
1699. Units are shown as square dots...
1700. ...Buildings are diamonds...
1701. ...and resources, which I'll explain another time, are triangles.
1702. Each opponent's units and buildings have their own color, so you can tell them apart.
1703. If you ever feel lost, just check your Mini-Map!
1704. Do you want me to repeat that?
1705. Select your Mini-Map from the HUD Bar to see an overview of the area you are in.
1706. The Mini-Map breaks the map down into a grid. Each Terrain is represented by a color.
1707. Units, buildings and resources are shown as squares, diamonds, and triangles.
1708. It's a good thing we can check our Mini-Map to get a quick overview of the entire map.
1709. Each opponent's units and buildings have their own color, so you can tell them apart.
1710. Do you want me to explain the Mini-Map for you?
1711. You can pull up the Mini-Map with the Y Button...
1712. ...or by clicking the Mini-Map icon in the HUD bar with the stylus.
1713. You can scroll around the Mini-Map and main map simultaneously...
1714. ...and you can keep moving units and attacking even with the Mini-Map up.
1715. It breaks the map down into a small simple grid, with each Terrain represented by a color...
1716. Water is blue, desert is yellow, plains are light green, forests are dark green...
1717. This mission would be hopeless if we didn't have you leading us, Joan. 
1728. Your Hero Powers are now activated and can greatly affect the outcome of battle...
1730. Your powers don't cost you anything, so use them whenever you can. However, they do prevent you from attacking that Day.
1731. All Heroes have such Powers, but every Hero has a different set.
1732. Study yours well so you will recognize the best opportunities for certain Powers.
1733. Should I repeat that?
1734. The enemy is already all around us!
1735. This might be a good opportunity for you to try your "Blinding Faith" power, Joan.
1736. Each day you can choose a new Hero Power to use from the Hero's command menu.
1737. Some Powers have situational Conditions to use them, or only affect certain targets.
1738. Your Blinding Faith Power will lower the Defense of enemies in your Sight range.
1739. ...or prosperity of your people.
1740. But your Divine Purpose Power will heal every one of your units a bit.
1741. ...can only be used when you are positioned on a Church or Wonder.
1742. Can I explain Hero Powers for you?
1743. Now that your Hero Powers are active, you'll need to know what they do and how to use them.
1744. You'll find a list of powers in your command menu.
1748. Can I tell you about Monks and their abilities?
1749. ...and swear allegiance to your command.
1750. Conversion attempts have a Range, like the range of Archers' attacks...
1751. ...but are more effective on adjacent units.
1752. Some units are more difficult to Convert than others, and some...
1753. ...such as Heroes and enemy Monks, can never be Converted.
1754. A converted unit cannot be used in battle right away, but must wait a Day before acting.
1755. Monks can only make one Convert attempt or Heal one unit per Day...
1756. ...so use them wisely, and keep them out of harm's way!
1757. Do you need me to repeat that?
1758. Monks are weak, but invaluable units to have supporting your army.
1759. Monks are not great fighters, but they are invaluable units to have supporting your army.
1760. They can use their HEAL command to return Health to injured units...
1761. ...or turn enemy units to your side with their CONVERT command.
1762. Conversion attempts have a Range, like the range of Archers' attacks...
1763. ...but are more effective on adjacent units. Still, they are always a gamble.
1764. Some units are more difficult to Convert than others, and some...
1765. ...such as Heroes and enemy Monks, can never be Converted.
1766. Monks can only make one Convert attempt or Heal one unit per Day...
1767. ...so use them wisely, and keep them out of harm's way!
1768. Their studies of medicines allow them to quickly Heal the most terrible war wounds.
1769. A monk heals a friendly unit in the same way a military unit attacks an enemy...
1770. ...just position the monk adjacent to the unit you wish to Heal...
1771. And choose HEAL from the monk's command menu.
1772. Another worthy skill the Monks possess is the persuasive power to Convert enemy units.
1773. During a conversion attempt, the monks will proclaim the rightness of your divine path...
1774. ...and, if there is goodness in their hearts, the enemy will abandon their wicked alliances...
1775. Farms
1776. Military
1777. Mills
1778. Mines
1779. per Day
1780. Relics
1781. Villagers
1782. TC+Wonder
1783. 1st Place
1784. You have been defeated! Do not shut off until game is complete.
1785. Empire Points Earned
1786. Game Placing
1787. has been defeated!
1788. has left the game!
1789. You have been defeated! Do not shut off until game is complete.
1790. {NO}s has been defeated!
1791. You gain a free villager at each Town Center!
1792. Birth Boom
1793. Today's food income is increased by 50%!
1794. Bountiful Harvest
1795. Today's food income is decreased by 50%!
1796. Drought
1797. Today's gold income is decreased by 50%!
1798. Fools Gold
1799. Today's gold income is increased by 50%!
1800. Gold Rush
1801. A good omen passed through the night sky. All of your units gain +5% ATT and DEF for this Day!
1802. Good Omen
1803. Thanks to happy villagers, today's food and gold incomes are both increased by 25%.
1804. Happy Serfs
1805. Your advisors warn you of ill portents, and the men worry. Your units suffer -5% ATT and DEF for this Day.
1806. Ill Omen
1807. The plague ravages your lands! Every unit suffers -5 Health.
1808. Plague
1809. Your villagers are unhappy. Today's food and gold incomes are both decreased by 25%.
1810. Rebel Serfs
1811. Northern Tatars
1812. N. Tatars
1813. Kerait
1814. Kerait
1815. Southern Tatars
1816. S. Tatars
1817. Sometime in the middle of the 12th century, a babe was born on the shores of Lake Baikal. He came out of the womb clutching a blood clot in his hand - some prophesied that it was a symbol of the might he would achieve in life. The babe's name was Temuchin, and a broad destiny lay before him.
1818. Temuchin grew to manhood in the hard hills of Mongolia, where he learned all the skills of his people: horseback riding, archery, and a willingness to endure the harsh climate and brutal living conditions.
1819. Tough though nature was, the incessant warfare between rival tribes was worse. Temuchin's own father was slain during a raid, and Temuchin had to take control of his family while only an adolescent. This bred into him a hardness and a yearning to survive at all costs.
1820. The young chief rode the ebb and flow of tribal warfare, quick to seize opportunity when it came. When the Tatar tribe angered him, Temuchin allied with Togrul Khan (chieftain of the Keraits) and made his first grasp for power...
1821. Allying with the Kerait tribe, Temuchin (Genghis Khan) must defeat the rival Tatars.
1822. The Tatars were the first to feel the iron fist of Temuchin. They would not be the last.
1823. Conquering them was but the first step for him on a road paved with ambition.
1824. Mongol Tribes
1825. Tribes
1826. His defeat of the Tatars only whetted Temuchin's appetite for expansion. Ironically, he would come to be called a Tatar himself, by confusion. Europeans eventually corrupted it to "Tartar", in a reference to the flames of Tartarus (hell).
1827. With momentum on his side, Temuchin decided that a bold, aggressive will to power was his best option. If he could subjugate the surrounding tribes, then he could ride that momentum into a future of his own making.
1828. With luck, the other chieftains would see his gathering power and submit of their own right. If not, there was always Temuchin's preferred method: force.
1829. Continuing his bid for power, Temuchin must unite...or defeat...the surrounding tribes.
1830. By uniting the nearby tribes, Temuchin had already done what most thought impossible. But his ambitions were greater than his surroundings, and being the token Khan (chief) of a handful of peoples would not sate his enormous hunger for power.
1831. His quest was only beginning.
1832. Merkits
1833. Merkits
1834. Uighurs
1835. Uighurs
1836. Buryats
1837. Buryats
1838. His victories had already marked Temuchin as a fierce warrior, a ruthless leader, and a brazen expansionist. But even great chieftains were as common as blades of grass in a land where the fortunes of a tribe could climb or plummet overnight.
1839. There was only one way to cement his authority and raise himself above those that had come before him: hold council and declare himself Supreme Ruler - "Genghis Khan". His rivals would not suffer this lightly.
1840. But Temuchin would break them of their resistance...
1841. Temuchin must build his Great Tent and proclaim himself Genghis Khan (Supreme Ruler).
1842. For the first time, the nomadic tribes of Mongolia and the surrounding lands were united under one Khan. He was the supreme ruler, the "Oceanic Chieftain." No longer Temuchin, he was Genghis Khan.
1843. And he was not finished with the world.
1844. Khwarazm Shah
1845. K. Shah
1846. Prince of Kiev
1847. Kiev
1848. Genghis Khan was a living paradox: a single chief that had united not only the tribes of Mongolia, but those of the bordering lands as well. The resulting power meant that his only limits were his own desires.
1849. After waging some incursions against the Chinese to the East, Genghis turned his lusty eye westward. He had heard rumors of opulent Islamic desert palaces and also rich hoards in the frozen wastes of Eastern Europe.
1850. A lesser man would have chosen one target and expanded cautiously.
1851. But Genghis Khan was not a lesser man. The world was within his grasp, and he was not one to idly let fate slip by...
1852. Genghis Khan must wage the largest conquest that the world has ever known.
1853. None had been able to stop the Mongol Tide. Genghis Khan's genius military organization combined with the nomadic way of his people had enabled him to cover more ground than thought possible. His armies were better trained, better led, and inspired terror wherever they went.
1854. In only a few years, Genghis Khan expanded his empire to mammoth proportions. He conquered the strong-walled cities of Transoxiana, raided Muslim Northern India, and even defeated the Princes of Russia and the Kipchak Turks.
1855. But in 1223, Genghis halted his westward expansion and decided to return to Mongolia and focus his efforts once again to the East.
1856. Japanese
1857. Japanese
1858. With nearly all of Asia and even parts of Europe under his domination, Genghis Khan turned his glance towards a chain of large, nearby islands that were quite rich in wealth: Japan.
1859. Having conquered the best that the world could put in his way, the Great Khan had no reason to believe that Japan would be any different. The Japanese would fight, but they would fall - as had all of the others.
1860. But Japan was not to be taken lightly; its culture was one of heroic warriors, personal honor, and martial arts. They would not fold at the first sign of danger.
1861. Genghis Khan must attempt an invasion of rich, fertile Japan.
1862. The victory at Hakura was a bellwether for the remaining conquest of Japan. It would fall...it was only a matter of time.
1863. And after Japan, what next?
1864. The world was his oyster, and Genghis Khan's ambition had no signs of dimming...
1865. [--- EPILOGUE ---\
1866. The true invasion of Japan happened after Genghis' time. It was led by his grandson, Kublai Khan. The invasion failed, as did a second attempt. The Japanese were saved by a timely typhoon - the kamikaze or "divine wind" - which tore through the Mongol fleet and left only broken timbers and an army too weak to press an attack.
1867. The Great Khan himself, Temuchin, died in 1227 from wounds he suffered in a fall during a hunting expedition.
1868. The Mongol Empire expanded considerably after his death, conquering all of China. But before long, the inevitable fractioning of the great Khanate began.
1869. Had Genghis lived longer, the Mongols may have reached ever farther frontiers; subduing western Europe is not outside the realm of possibility. For if one thing was shown during his life, it was that none could stand against the Mongol Tide while Genghis Khan was at the lead.
1870. Genghis Khan is a name which once made the Earth tremble. In the early part of the 13th century, he led the greatest conquest ever known, conquering nearly all of Asia.
1871. Achieve the Imperial Age by the end of Day 18
1872. Destroy Acre by the end of Day 15
1873. Win before the Imperial Age
1874. Keep both Mamelukes alive
1875. Build 8 Mines
1876. Build 20 Farms
1877. Build 3 Town Centers
1878. Build Mongol Wonder
1879. Build a Wonder
1880. Build Wonder in Jerusalem
1881. Build a Castle
1882. Build a second Wonder
1883. Build the Great Cathedral (Wonder)
1884. Build Wonder by the end of Day 12
1885. Build Wonder by the end of Day 30
1886. Build 4 Mines
1887. Capture Jerusalem by the end of Day 30
1888. Donate 4 relics to your named Mosques
1889. Capture all 3 relics
1890. Capture all relics
1891. Capture Ascalon
1892. Capture Earl Talbot's camp (town)
1893. Capture All Cyprus Towns
1894. Depose Emperor Antoku
1895. Capture the wheat resources
1896. Capture Jaffa and Ascalon
1897. Destroy Acre Town Center
1898. Capture Jerusalem's 3 Town Centers
1899. Claim all resources on the map (wheat and gold)
1900. Convert all Chieftains
1901. The Dauphin is never attacked
1902. Defeat all enemy units
1903. Defeat all Taira units
1904. Defeat any enemies encountered
1905. Rout Earl Talbot
1906. Defeat Isaac Of Cyprus
1907. Defeat King Richard
1908. Defeat the Mongol invaders
1909. Defeat or convert all Chieftains
1910. Defeat Saladin
1911. Defeat Saracen raiders
1912. Defeat Yoshinaka
1913. Defend British Wonder
1914. Defeat all Saracens
1915. Defend Orléans from the English
1916. Defend Wonder
1917. Destroy all 3 Castles by the end of Day 20
1918. Destroy all enemy Town Centers
1919. Destroy all Rebel Town Centers
1920. Destroy all Tatar Town Centers
1921. Destroy the town of Bilbeis
1922. Destroy 3 Trade Carts
1923. Destroy the enemy Castle
1924. Destroy Cyprus Castle
1925. Destroy the Damascus Town Center
1926. Destroy all enemy Mills and Farms
1927. Destroy the English Castles
1928. Destroy the island Castle
1929. Destroy Fukuoka Castle
1930. Destroy Ichi No Tani Castle
1931. Destroy Jerusalem TC
1932. Destroy both Jerusalem Citadels
1933. Destroy Ramla and Lachish TCs by Day 25
1934. Destroy Town Centers and Villagers
1935. Destroy Jerusalem Citadels
1936. Destroy all Saracen Mines
1937. Destroy the enemy Battering Rams
1938. Destroy Kerak Castle
1939. Destroy Enemy Town Center before reinforcements arrive
1940. Destroy the Dome of the Rock
1941. Destroy Japanese Temple
1942. Destroy Yashima Town Center
1943. Acre may not be destroyed
1944. Keep 3 Monks alive
1945. Henry's Town must survive
1946. Cathedral cannot be destroyed
1947. Trade Cart must survive
1948. Allow at least 5 Jerusalem Town Buildings to survive
1949. Reach Chinon Castle safely
1950. Joan must reach Orléans
1951. Escort the Dauphin to the Cathedral (Wonder)
1952. Expand to 4 Town Centers
1953. Explore enemy territory
1954. Explore entire map by the end of Day 30
1955. Find Joan's sword by the end of Day 10
1956. Find the Old Hermit Monk
1957. Find the Hunting Party
1958. Find and explore all ruins
1959. Fortify the region with 8 Towers
1960. Genghis Khan must not die
1961. Win with greater than 9 units
1962. Hold all bridges at victory
1963. Do not destroy Jerusalem
1964. Joan must not die
1965. Joan must not be injured
1966. Keep all Scorpions intact
1967. Kill all enemy military units
1968. Defeat the English Earl Talbot
1969. Defeat Kublai Khan
1970. Defeat the enemy Monk
1971. Defeat Reynald
1972. Destroy the Trade Cart
1973. Let no villager die
1974. Make Jean de Metz proud by doing well during training
1975. Minamoto may not die
1976. Build only 1 Town Center
1977. Less than 3 caravans destroyed
1978. No caravans destroyed
1979. Less than 2 caravan destroyed
1980. Less than 3 Trade Carts destroyed
1981. Be the first to reach the Imperial Age
1982. Recover a relic
1983. Find relic by the end of Day 9
1984. Collect Trade Cart in Blois
1985. Retrieve Joan's sword from the Church
1986. Retrieve the Lost Relic
1987. Return the relic to Reims Church
1988. Richard must not die
1989. Rout Earl Talbot
1990. Rout Saladin
1991. Keep all Siege units intact
1992. Seize all relics
1993. Defeat all four Knights Templar
1994. Trade Cart must reach Orléans
1995. The Dauphin must not die
1996. Kerait tribe must survive
1997. Temple Wonder may not be destroyed
1998. Win by the end of Day 4
1999. Win before the Imperial Age
2000. Defeat Takezaki
2001. Win by the end of Day 25
2002. Win by the end of Day 12
2003. Win by the end of Day 30
2004. Win by the end of Day 26
2005. Win by the end of Day 34
2006. Win by the end of Day 35
2007. Win by the end of Day 8
2008. No Trade Carts destroyed
2009. No friendly units lost
2010. Destroy Bastra Town Center
2011. Aura of Invincibility
2012. Friendly units are within Saladin's sight
2013. Friendly units in sight gain +33% DEF
2014. Benefactor
2015. Saladin is on a Town Center
2016. Adds 100g to the treasury
2017. Blinding Faith
2018. Enemy units are within Joan's sight
2019. All enemies in Joan's sight suffer -25% DEF
2020. Weakened Resolve
2021. Enemy units are adjacent or diagonal to Joan
2022. Adjacent and diagonal enemy units lose 25 Health
2023. Divine Purpose
2024. None
2025. All friendly units gain 5 Health
2026. Firing Line
2027. Friendly RGD units are within Richard's sight
2028. RGD units in sight gain +1 Range
2029. Rain of Arrows
2030. Friendly RGD units are within Saladin's sight
2031. Friendly RGD units in sight gain +33% ATT
2032. Inspiration
2033. None
2034. Joan and adjacent units gain 20 Health
2035. Inspiring General
2036. None
2037. Minamoto and adjacent units gain 15 Health
2038. Hit and Run
2039. Friendly units are adjacent to Saladin
2040. Adjacent friendly units gain +2 Move and +25% ATT
2041. Minamoto's Guard
2042. Friendly units are adjacent to Minamoto
2043. Adjacent friendly units gain +33% ATT and DEF
2044. Mongol Terror
2045. Enemy units are within Genghis' sight
2046. Enemy units in sight suffer -25% DEF
2047. Nomadic Travel
2048. Friendly units are adjacent or diagonal to Genghis
2049. Adjacent and diagonal friendly units gain +5 Move
2050. Overwhelming Siege
2051. Friendly units are within Genghis' sight
2052. Friendly units in sight gain +33% ATT vs. buildings
2053. Patron of the Arts
2054. Genghis is on a Town Center
2055. Today's research is discounted by -50f / -50g
2056. Pillage
2057. None
2058. All friendly units gain +50% ATT vs. Mills, Mines, Farms
2059. Reckless and Fierce
2060. Enemy units are adjacent or diagonal to Richard
2061. Adjacent and diagonal enemy units lose 20 Health
2062. Recruit for the Cause
2063. Richard is on a Town Center
2064. Today, units are trained at a discount of -20f / -20g
2065. Superb Leader
2066. Friendly units are within Richard's sight
2067. Friendly units in sight gain +25% ATT
2068. Warrior Code
2069. Minamoto is on a Town Center
2070. Today, units are trained at a discount of -20f / -20g
2071. English
2072. English
2073. In the year 1412, England and France were locked in a decades-long, bitter war. The war was over lands in France, and the English held the clear upper hand because of stunning victories at the battles of Crécy, Poitiers, and Agincourt.
2074. But in that fortuitous year, a savior for France was born in the most unlikely of places: the peasant village of Domrémy. The babe was called Jeanne, or Joan, and in her future lay a destiny of battle and fire.
2075. Joan grew to adolescence under the constant threat of attack by the English and their allies, the Burgundians. Her child eyes watched the hopes and futures of France dim by the year.
2076. But Joan was not an ordinary girl. As she grew, she began hearing voices. The voices identified themselves as Saint Catherine, Saint Margaret, and the Archangel Michael. They asked her to lead an army to save France.
2077. Joan went to nearby Vaucouleurs, and petitioned its lord, Robert, to send her to the prince Charles VII, the Dauphin, in Chinon. Robert laughed at Joan, a silly teenage girl with wild things in her head.
2078. But Joan would not be deterred. After some months, Robert agreed to send her to Chinon with an escort, if for no other reason than to be rid of her. She would go on her way, and he could forget about her.
2079. Joan must travel to Chinon and convince the Dauphin (prince) that she was sent by God to lead him to victory.
2080. When Joan arrived in Chinon, tales of her wild story preceded her. The Dauphin tried to fool her by hiding in a crowd, but Joan picked him out easily. The court attendees were stunned, and began to wonder. Prophecy had foretold of a savior for France, and they were certainly in need of one.
2081. But a peasant girl? 
2082. Heedless of the doubters, Joan pressed her case on the Dauphin. She even revealed to him a sign of her inspiration, which swayed him to her cause. He began to believe in the most unusual girl.
2083. English
2084. English
2085. The Dauphin was starting to believe in Joan, a most unlikely ally. He offered her training in the art of warfare. Though she said her training came from High Above, Joan was not too proud or foolish to accept some terrestrial instruction. She must learn about war before she could wage war.
2086. Joan was also presented with arms and armor. The armor she accepted; the sword she refused. There was another sword waiting for her, she said...buried beneath the church of St. Catherine.
2087. Joan must learn to command soldiers, and she must retrieve a divine sword hidden by the saints.
2088. Finding a mysterious sword only added to Joan's fast-growing legend. To complement her wargear, she commissioned a special banner to be made. Decorated with the fleur-de-lis, it would travel everywhere with her. Enemies would come to fear it, and allies would come to love it.
2089. Joan had already won the confidence of the Dauphin, but she still had doubters. To some, she had done little but travel through some backwoods and find an old blade. How could she possibly save France?
2090. English
2091. English
2092. Joan's urgent voices told her that she must lift the English siege of Orléans. The Dauphin, while eager for it to be done, was still a bit hesitant. First, he decided to give Joan command of a small force, and send her to investigate reports of English raiders nearby.
2093. Joan hesitated, worried that any time lost could mean the fall of Orléans. But then she relented. If she must take one more small step before a great leap, so be it...
2094. Joan must capture the enemy camp, and drive the English out.
2095. Joan's rout of Talbot's Camp was impressive and unexpected. She used the momentum to press the Dauphin. She must be sent to Orléans!
2096. And so she would...
2097. English
2098. English
2099. With the Dauphin Charles now firmly convinced of her authenticity, Joan implored him to send her to relieve the besieged city of Orléans. It lay many miles to the northeast, and was currently encircled by English forces. Should it fall, Joan knew that the Dauphin's cause would be lost.
2100. The first step to saving Orléans was to bring the defending garrison some much-needed food and supplies. She would get them from Blois, a town along the way.
2101. Joan must bring supplies to the besieged city of Orléans.
2102. Arriving in Orléans, Joan was greeted by a throng of citizens chanting her nickname, "La Pucelle! La Pucelle!"
2103. She brought them food, but more importantly she brought them hope. The Maid of Orléans, as Joan would come to be called, would deliver them from the clutches of the ruthless English - or so they hoped.
2104. For if Joan the Maid could not rescue Orléans, then there was none who would.
2105. English
2106. English
2107. Joan's presence lifted the spirits of the starving people of Orléans. But the English still surrounded them, and the enemy soldiers were far from fearful of a teenage peasant girl.
2108. Joan knew her purpose, though. The Saints had told her that she must lift the Siege of Orléans, and that is exactly what she intended to do.
2109. The city was surrounded by many enemy fortifications. There were too many to assault all at once, but if she could surprise them and defeat a few, then it would give her a chance to conquer the rest.
2110. Joan did not savor bloodshed, so she sent a messenger to entreat with the English and ask them to retreat. 
2111. The letter Joan sent was direct. "You men of England who have no right to this Kingdom of France," it said. "Leave your fortresses and go back to your own country; or I will produce a clash of arms to be eternally remembered."
2112. The messenger was captured and threatened with burning. The English mocked Joan and called her a harlot. But their taunting only fueled Joan's conviction. The English would fall.
2113. Joan must begin to lift the Siege of Orléans by defeating the English castles on the north and south shores of the river Loire.
2114. The Siege of Orléans was lifted. From the jaws of defeat, the French cause had seized a stunning victory! And although wounded in the shoulder by an arrow, Joan returned to the field to claim victory.
2115. The Maid of Orléans had shown that the English were not invincible, and her men believed that she spoke with the authority of Heaven.
2116. Even the English began to agree. The defeated English commander, Lord Talbot, referred to Joan in a letter: "A great mischief, sent, it seems to me, by the hand of God."
2117. Joan's mischief was not finished.
2118. English
2119. English
2120. Dauphin Charles
2121. Dauphin
2122. Some counseled that Joan move immediately to take the capital Paris, and perhaps end the war completely. But Joan was firm: her instructions were to see the Dauphin crowned King of France. All else must wait.
2123. Reims was the site of a great Cathedral; ceremony demanded that it was there that the Dauphin must be crowned. But with Reims in English hands, Joan prepared for another battle.
2124. The Maid's reputation was strong, though. As she neared Reims, the English fled and abandoned the city. Perhaps the Dauphin would be crowned without a fight.
2125. Perhaps...
2126. Joan must safely escort the Dauphin to Reims, and then see him crowned in the Cathedral.
2127. King Charles VII was crowned on July 16, 1429. "The Maid was always at the King's side, holding his standard in her hand."
2128. When it was done, Joan told Charles: "Gentle King, now has God's pleasure been accomplished." If indeed it was, then Joan of Arc was the instrument.
2129. [--- EPILOGUE ---\
2130. Joan would go on to fight battles in the name of King Charles, and attempt to win final victory for France. But fate would not have it so - she was captured at Compiègne in May 1430, and placed on trial for witchcraft and heresy.
2131. Despite showing more wit than her accusers, Joan's verdict was predetermined. She was convicted on all counts and put to death at the age of 19 by burning at the stake.
2132. Joan's legacy was far from over, though. Her original vision of a victorious France came true 20 years later, and the Hundred Years' War ended at last. For her part, she was retried posthumously and found innocent. Then, 500 years later, she was declared a Saint.
2133. Joan of Arc was an enigma in her time: a teenage peasant girl who led armies of fighting men, an inspired religious figure in a time of religious inspiration. Her short life brought victory and despair, and her story reverberates even today.
2134. In the Hundred Years' War, a savior for France emerged in the unlikely form of a peasant girl: Joan of Arc. Her life was short, but she remains today as one of history's most galvanizing figures.
2135. Advanced Mining
2136. Ages
2137. Arbalesters
2138. Archers
2139. Archery Range
2140. Architecture
2141. Arena
2142. Medieval Armies: Organization
2143. Medieval Armies: Overview
2144. Medieval Armies: Strategy
2145. Medieval Armies: Tactics
2146. Atonement
2147. Ballistics
2148. Banking
2149. Barracks
2150. Berserkers
2151. Blacksmith
2152. Blast Furnace
2153. Block Printing
2154. Bodkin Arrow
2155. Bombard Cannons
2156. Bracers
2157. Britons
2158. Buildings
2159. Camels
2160. Cartography
2161. Castle
2162. Castle Age
2163. Castle Defense
2164. Castle Evolution
2165. Castles: Overview
2166. Castle Siege
2167. Cavaliers
2168. Chain Barding Armor
2169. Chain Mail Armor
2170. Champions
2171. Chemistry
2172. Chinese Chu Ko Nu
2173. Church
2174. Civilizations
2175. Coinage
2176. Conscription
2177. Crop Rotation
2178. Crossbowmen
2179. The Crusades
2180. Dark Age
2181. Faith
2182. Farms
2183. Fervor
2184. Feudal Age
2185. Feudalism: The Contract
2186. Feudalism: Decline
2187. Feudalism: Knights
2188. Feudalism: The Manor
2189. Feudalism: Overview
2190. Flaming Arrows
2191. Fletching
2192. Forging
2193. Franks
2194. Genghis Khan
2195. The Genpei War
2196. Great Conquests
2197. Guilds
2198. Hand Cannoneers
2199. Hand Cart
2200. Hard Leather Soles
2201. Heroes
2202. Hoardings
2203. Horse Archers
2204. Horse Collar
2205. The Hundred Years War
2206. Husbandry
2207. Heavy Camels
2208. Heavy Horse Archers
2209. Heavy Plow
2210. Illumination
2211. Imperial Age
2212. Iron Casting
2213. Turkish Janissaries
2214. Japanese
2215. Joan of Arc
2216. Knights
2217. Knights Templar
2218. Leather Archer Armor
2219. Light Cavalry
2220. Longbowmen
2221. Longswordsmen
2222. Loom
2223. Mamelukes
2224. Mangudai
2225. Market
2226. Masonry
2227. Mechanician's Guild
2228. Men-at-Arms
2229. Merchant Network
2230. Militia
2231. Mill
2232. Minamoto Yoshitsune
2233. Mine
2234. Miscellaneous
2235. The Mongol Expansion
2236. Mongols
2237. Monks
2238. Murder Holes
2239. Onagers
2240. Padded Archer Armor
2241. Paladins
2242. Pikemen
2243. Plate Barding Armor
2244. Plate Mail Armor
2245. Rams
2246. Redemption
2247. Richard I (the Lionhearted)
2248. Ring Archer Armor
2249. Saladin
2250. Samurai
2251. Sanctity
2252. Sappers
2253. Saracens
2254. Scale Barding Armor
2255. Scale Mail Armor
2256. Scorpions
2257. Scout Cavalry
2258. Shaft Mining
2259. Siege Engineers
2260. Siege Rams
2261. Siege Workshop
2262. Skirmishers
2263. Spearmen
2264. Spies
2265. Squires
2266. Stables
2267. Technologies
2268. Throwing Axemen
2269. Archery Tournaments
2270. Tower
2271. Town Center
2272. Town Patrol
2273. Town Scouts
2274. Town Watch
2275. Tracking
2276. Trading
2277. Treadmill Crane
2278. Trebuchets
2279. Two Handed Swordsmen
2280. Units
2281. University
2282. Villagers
2283. Persian War Elephants
2284. Medieval Warfare: Overview
2285. Medieval Weapons: Cavalry
2286. Medieval Weapons: Gunpowder
2287. Medieval Weapons: Hand
2288. Medieval Weapons: Missile
2289. Medieval Weapons: Overview
2290. Weaponsmiths
2291. Wheelbarrow
2292. Celtic Woad Raiders
2293. Wonder
2294. Host
2295. Join
2296. # of Players
2297. Wireless Game Search
2298. 2 Players
2299. 3 Players
2300. 4 Players
2301. Age 1
2302. Begin the game in the Dark Ages. This is the normal setting.
2303. Age 2
2304. Begin the game in the Feudal Age. Players start with all technologies from the previous age.
2305. Feudal Age Requirements
2306. Age 3
2307. Begin the game in the Castle Age. Players start with all technologies from the previous ages.
2308. Castle Age Requirements
2309. Age 4
2310. Begin the game in the Imperial Age. Players start with all technologies from the previous ages.
2311. Imperial Age Requirements
2312. Ages
2313. Back
2314. Begin
2315. Buy this item?
2316. Bonus Items
2317. Bonus Items Shop
2318. Britons
2319. Buildings Built
2320. Buy
2321. Campaign
2322. Campaign Progress
2323. {NO}s {N}d:
2324. Cancel
2325. Edit Profile
2326. Select Civilization
2327. Choose Insignia
2328. Select the Civilization for each player. Multiple players may use the same Civilization.
2329. Civilization Specials
2330. Setting Civilization Specials ON means that each of the 5 civilizations has special advantages and disadvantages, including their unique units. Setting this option OFF means that all civilizations have exactly the same abilities, and only different in their appearance. Each civ gains access to all unique units!
2331. Civilizations
2332. Select a color for the Empire. No two Empires may share the same color.
2333. Combat Advisor
2334. Combat Cinematics
2335. Turning this option OFF will automatically skip all combat cinematics during play.
2336. Combat Results
2337. Condition
2338. Conquest
2339. Conquest
2340. Win by destroying all enemy units, TCs, and Castles. Places are determined by order of player defeat.
2341. Continue
2342. Continue Mission in Progress
2343. Continue?
2344. Continue Scenario
2345. Continuing {N}s.
2346. Continuing the saved Mission...
2347. Your save data has been corrupted. Clearing profile now...
2348. Cost
2349. Create New Profile
2350. Credits
2351. DEFEATED!
2352. Day
2353. DAY
2354. Days:
2355. Defeat...
2356. Delete
2357. Erase All Data
2358. Erase All Data?
2359. Demolish this building?
2360. Demolish entire town?
2361. Economy
2362. Effect
2363. Empire of
2364. Empire of:
2365. Empire Points Available:
2366. Empire Points Earned:
2367. Empire Review
2368. Empire of the {NO}s
2369. Empire Statistics
2370. End Day
2371. End Day?
2372. Enter Player Name
2373. Exploration
2374. SFX
2375. Turning this option OFF will mute all in-game sound effects.
2376. You have captured the enemy Farms. They now produce for your empire!
2377. You have reclaimed these Farms. They are back to full production.
2378. Blackmap
2379. Setting Blackmap ON means that the entire map will start covered in darkness. Exploring to find choice resources and the lay of the land is an important task in early play!
2380. Franks
2381. GENGHIS
2382. Game
2383. Game {NO}d
2384. Game Options
2385. Genghis Khan
2386. Genghis Khan
2387. Random Events
2388. Setting Random Events ON means that there is a chance every Day that an event may happen, such as a Bountiful Harvest or the dreaded Plague!
2389. Go to Research
2390. Goals
2391. Goals Completed
2392. Return Hero (750f / 750g)
2393. Return Hero (1000f / 1000g)
2394. Human
2395. Heroes
2396. Setting Heroes ON means that each player begins the game with his civilization's hero unit. Setting this option OFF means that no heroes are used.
2397. Host Wireless Game
2398. Hot Seat Game
2399. Item
2400. JOAN
2401. Japanese
2402. Joan of Arc (Tutorial)
2403. Joan of Arc
2404. Join {NO}s
2405. Join Wireless Game
2406. Just Quit
2407. Library
2408. The Great Library
2409. Load
2410. Loading...
2411. MINAMOTO
2412. Map
2413. Select a map to wage your struggle for Empire on. Only maps that fit the current number of players will be shown.
2414. Are you sure you want to Merge?
2415. You will lose combined Health in excess of 100. Still Merge?
2416. Military
2417. Military Units
2418. Mills/Farms
2419. Minamoto Yoshitsune
2420. Minamoto
2421. Mines
2422. Minutes Logged:
2423. Mission
2424. Mission {NO}d
2425. Missions
2426. Mongols
2427. Move Animations
2428. Turning this option OFF will make units move instantly to their destinations instead of animating.
2429. Multiplayer
2430. Multiplayer Scenario
2431. Multiplayer Scenario Setup
2432. Music
2433. Turning this option OFF will mute all in-game music.
2434. Next Pg.
2435. None
2436. New
2437. Starting a new Hotseat game will clear your saved Empire Map.
2438. Starting a new Empire Map will clear your saved Hotseat game.
2439. New Scenario
2440. Next
2441. You don't have enough food!
2442. You don't have enough gold!
2443. Not Found
2444. # of
2445. Number of Players
2446. Off
2447. On
2448. ON
2449. Options
2450. Enter the Options Menu to select additional game settings, like Starting Age, Blackmap, and Heroes.
2451. Other
2452. Prev Pg.
2453. Player
2454. Player 1
2455. Player 2
2456. Player 3
2457. Player 4
2458. Choose between a Human or AI player. (You may only choose a Human player if you are in Hotseat mode.) AI players come in different personalities and difficulty levels - view the drop down choices to see your options!
2459. Join {NO}d
2460. Player {NO}d
2461. Players
2462. Press A Button to select
2463. Production
2464. Quit
2465. Quit to Menu
2466. RICHARD
2467. Rank:
2468. Rating:
2469. Could not read data. Turn off the power and reinsert the DS Card.
2470. You have not yet selected a technology to Research.
2471. Research Reminder
2472. Research Tree
2473. Research
2474. Retry Mission
2475. Richard the Lionhearted
2476. King Richard
2477. SALADIN
2478. Saladin
2479. Saladin
2480. Save
2481. Save and Quit
2482. Do you want to save before you quit?
2483. Finished Saving
2484. Save Error!
2485. Save Game
2486. Saving - please do not turn off!
2487. Saving User Profile. Please do not turn power off.
2488. Scenario Setup
2489. Score
2490. Scoring
2491. Select
2492. Select a Campaign to view your progress and rating per Mission:
2493. Select Campaign
2494. Select Mission
2495. ({NO}s)
2496. Saracens
2497. Setup Options
2498. Fog of War
2499. Setting Fog of War ON means that areas outside of your units' Sight are shown dimmed. Enemies can remain hidden until you are close enough to see them. Beware of ambushes!
2500. Empire Map
2501. Single Player
2502. Single Player Scenario
2503. Start new Campaign Mission
2504. Starting Age
2505. Select the Age in which the game will begin.
2506. Stylus HUD
2507. Turning this option OFF will remove the action icons from the bottom right part of the screen. Only suggested if you don't want to play with the stylus.
2508. Summary
2509. Team
2510. Choose the team for each player. Leave each player on their own team if you want it to be "every Empire for itself!"
2511. Technologies
2512. Technologies Researched
2513. Technology
2514. 25 Days
2515. Win by having the highest Total Score at the end of the Day limit. Other places (2nd, 3rd, 4th) are determined by total score at the end.
2516. 35 Days
2517. Win by having the highest Total Score at the end of the Day limit. Other places (2nd, 3rd, 4th) are determined by total score at the end.
2518. 45 Days
2519. Win by having the highest Total Score at the end of the Day limit. Other places (2nd, 3rd, 4th) are determined by total score at the end.
2520. Total
2521. Town Buildings
2522. You have captured the enemy town. The buildings are now yours!
2523. Town Centers
2524. You have reclaimed your town. All buildings are active again.
2525. Day
2526. Type
2527. {NO}s ({N}df {YES}dg)
2528. Units
2529. Units Produced
2530. User Profile
2531. User Profiles
2532. VICTORIOUS!
2533. VS
2534. Victory!
2535. Victory Condition
2536. Choose from the available options to determine how the game is won.
2537. View Profile
2538. Villagers
2539. Waiting For Connection...
2540. This will erase your progress in the current saved mission.
2541. This will erase your progress in the current saved game.
2542. Wireless Game Search
2543. Wonder
2544. Win by being the first to construct a wonder and have it stand for at least 15 Days. Other places (2nd, 3rd, 4th) are determined by Total Score at the end.
2545. Could not write data. Turn off the power and reinsert the DS Card.
2546. Current
2547. Required
2548. Would you like to cancel researching this topic?
2549. Would you like to change your research to this topic?
2550. Yoshinaka
2551. Yoshinaka
2552. For many years, a long and bitter rivalry was waged between the clans Minamoto and Taira. The islands of Japan were not large enough to contain both of their ambitions.
2553. In 1159-1160, the Taira had grown strong and won a decisive victory during the Heiji Uprising. The head of the Minamoto clan, Yoshitomo, was slain, along with his two eldest sons. But the younger heirs, Yoritomo and Yoshitsune, were allowed to live in an unexpected show of mercy. They were sent away, to be raised by surrogates in distant prefectures.
2554. The half-brothers grew and matured, and in 1180 were tearfully reunited for the first time. Then in 1183, a distant cousin, Minamoto Yoshinaka, led a surprising revolt against the ruling Taira. He was successful, and captured Kyoto for himself.
2555. But Yoritomo believed it was he who was the rightful heir. He asked his brother Yoshitsune to aid him in toppling their ambitious cousin.
2556. Before the Minamoto clan can contest for the undisputed rulership of Japan, they must first settle their own internal squabbles.
2557. Only two short weeks after declaring himself "shogun", or military ruler, the upstart Yoshinaka lay in the ground. His defeat marked Yoshitsune's first great victory.
2558. It would not be his last.
2559. The Taira
2560. The Taira
2561. Although the Taira had been driven from Kyoto, they were far from defeated. As long as the child-emperor Antoku lived, they would always have claim to the throne.
2562. Yoritomo knew that he must pursue the Taira to their mountain stronghold of Ichi no Tani and defeat them once and for all. The first step was to clear the way by conquering the small Taira villages and outposts along the way. 
2563. To accomplish this, Yoritomo placed his trusted Yoshitsune in control of an army, and turned him loose. Yoshitsune had already proven his valor and leadership once. Here was a second chance.
2564. With the Minamoto clan united, Yoshitsune can press the campaign against the Taira clan.
2565. Yoshitsune's string of victories pressed the front westward and weakened the Taira. The way was now open to Ichi no Tani, the Taira stronghold.
2566. But could Yoshitsune continue to succeed against a powerful, proud clan?
2567. The Taira
2568. The Taira
2569. Their defeats at the hand of Minamoto Yoshitsune forced the Taira to hole-up in their mighty castle of Ichi no Tani, nestled in the mountains. Their backs against the wall, they would fight fiercely and bitterly, like cornered animals.
2570. Yoshitsune prepared for the assault. He had known nothing but victory thus far, but he was wise enough to know that the past was no assurance of the future.
2571. A direct attack, while simple, would be the most risky. Perhaps there was another way?
2572. Yoshitsune must find a way to capture the Taira mountain stronghold of Ichi no Tani.
2573. The capture of Ichi no Tani was the stuff of legend. Yoshitsune, with a bare minimum of men, had taken the fortress in a precise blend of strategy and boldness only possessed by truly gifted generals.
2574. Despite the victory, though, the Taira emperor had escaped. He fled west to the Taira home of Yashima, a village on the north coast of Shikoku. The Clan War was not over.
2575. The Taira
2576. The Taira
2577. Emperor's Army
2578. Emperor
2579. The Taira had retreated again, this time to their headquarters of Yashima. They were teetering on the brink of destruction. Strangely, Yoritomo did not allow Yoshitsune to immediately press the assault.
2580. A rift widened between the brothers. Yoshitsune counseled immediate attack, but Yoritomo would hear none of it. He even went so far as to transfer leadership of the army to Noriyori, another Minamoto.
2581. A full year passed, during which time the ambitions of power further corrupted the brothers' relationship. But the reconciling force was Noriyori - he made no progress against the Taira.
2582. Yoritomo finally realized that there was only one way to finalize his victory. He gave the command back to Yoshitsune. The showdown against the Taira had come.
2583. Yoshitsune must defeat the Taira clan for good.
2584. As elusive as a magician, the Taira Emperor had evaded capture many times. But his amazing escapes were at an end. The remaining Taira fled to boats on the Inland Sea, and at Dan no Ura, a great sea battle was fought.
2585. Although outnumbered, the Taira fought hard, as they were experienced in naval tactics. At the last, they were betrayed by one of their own generals, and were ultimately defeated.
2586. The Taira clan's bid for control of Japan was at an end.
2587. Yoritomo was conferred the title of Shogun, the first of the Kamakura Shogunate line, which would last for nearly 150 years. He owed a debt of gratitude to his mighty general and brother, Yoshitsune, without whom the victories would never have been earned.
2588. Kublai Khan
2589. K. Khan
2590. In 1281, a new threat came to Japan. The Mongols, led by Kublai Khan, had their eyes on Japan, one of the only nearby places that had not yet been conquered.
2591. Like harbingers of doom, the Mongol sails appeared on the horizon off of the Bay of Hakata. The nomads came with fire and arrow, and no culture had yet withstood their wrath.
2592. If anyone could stop them, it was Minamoto Yoshitsune.
2593. Yoshitsune must organize a defense against the rampaging Mongol hordes intent on conquering Japan.
2594. Yoshitsune's stalwart defense bought the Japanese time. And like the hand of fate, that earned time had brought a "divine wind" to destroy the Mongol ships at anchor. The invasion was ruined.
2595. The Japanese would remain sovereign, and would not collapse before the rampaging Mongols.
2596. [--- EPILOGUE ---\
2597. In truth, the Mongol invasion of Japan was well after Yoshitsune's lifetime. But his genius military spirit lived on and may well have had an effect in Japan's defense.
2598. Yoshitsune's own story took a tragic turn after the defeat of the Taira in the Genpei War. The rift with his brother, the shogun Yoritomo, never healed but instead grew worse. Eventually Yoritomo saw Yoshitsune as a threat, and ordered his death.
2599. Yoshitsune escaped to the far corners of Japan, but was eventually found. He committed seppuku to prevent disgrace. He is remembered as an unequaled general, and a peerless legend.
2600. Some tales, though, say that Yoshitsune escaped his pursuers. He emerged a time later on the Asian mainland, and went on to earn many more victories under a different, but well-known name: Genghis Khan.
2601. Minamoto Yoshitsune was the military genius behind the rise of the first shogunate. His story is filled with close escapes, daring exploits, betrayals, and the stuff of legend.
2602. Communication Error
2603. Reconnecting
2604. 1
2605. 2
2606. 3
2607. 4
2608. Frankish Rebels
2609. Rebels
2610. King Henry
2611. Henry
2612. Frankish Rebels
2613. Rebels
2614. In 1157, Eleanor of Aquitaine gave birth to the third legitimate son of King Henry II of England. He was a lively, strapping boy, who grew quickly into a large frame. He was well-educated, capable even of writing inspired poetry. But his nature was far from gentle: with armor and sword he was a force to be reckoned with. His name was Richard I.
2615. Although born in Oxford, England, Richard was raised in Aquitaine, France - a land filled with territorial disputes and thinly-veiled ambitions. Only the bold could prosper.
2616. Despite his youth, Richard was already a player in the politics of the land. In 1183, there was a major revolt in Gascony, one of Richard's territories.
2617. Fearing that the fighting might cause the eventual destruction of his kingdom, King Henry II (Richard's father) threw in his support with Richard in hopes of quickly stopping things before they got worse...
2618. Raised into a land of intrigue and territorial conquest, Richard must fight against his ambitious brothers to keep hold of his lands.
2619. Henry the Younger's death in 1183 momentarily calmed the bickering within Richard's family. It also set Richard in line to be the primary heir, which was much to his liking.
2620. But in the turbulent chaos of medieval England and France, things very rarely remained peaceful for long...
2621. King Henry
2622. Henry
2623. For a while, things remained relatively calm amongst the royal heirs of England. But in 1188, King Henry II decided to make Prince John, Richard's younger brother, the heir to Aquitaine.
2624. Aquitaine was most precious to Richard - it was the land of his raising and also the domain of his mother, whom Henry had imprisoned for her role in aiding Henry the Younger in one of his revolts. Richard would not suffer Aquitaine's loss. He was forced into action.
2625. Richard's friend, King Phillip II of France, offered his aid. Together they would stand against King Henry.
2626. When his father threatens to disinherit him, Richard must ally with King Phillip of France to seize England's crown for himself.
2627. Richard's revolt was successful, and the struggle for succession was over. Richard was formally named as King Henry's heir to both England and Aquitaine. As an added bonus, Richard's mother Eleanor was freed from her imprisonment.
2628. As for King Henry, he was a broken man, a victim of the ambitions bred into his own children. He retreated into exile in Chinon, and died later that year.
2629. Richard would eventually come to regret his actions against his own father, but first there were other matters to attend to. From the far Crusader Kingdoms in the Holy Land came grievous news...
2630. King Isaac
2631. Isaac
2632. Army of Cyprus
2633. Cyprus
2634. Ill-tidings came out of Outremer: a mighty general named Saladin had united the kingdoms of Syria and Egypt and led them to overwhelming victory against the Crusaders in the Battle of Hattin. Worse, Saladin had gone on to reclaim many of the Crusader cities, including the most holy Jerusalem!
2635. Richard was one of the first nobles to take the cross. Through the "Saladin Tithe", the citizens of Europe donated funds for the coming Crusade. Richard left in 1190, with a fleet of ships bound for the Holy Land.
2636. Storms at sea wreaked havoc on the fleet, wrecking half of his ships upon the shores of Cyprus, an island in the Mediterranean. One of the beached ships contained Richard's treasury, which was promptly seized by King Isaac, the ruler of the island.
2637. Richard arrived on Cyprus and demanded the return of his gold, which Isaac flatly refused. The King of England then resorted to a path he was much more comfortable with. Force.
2638. On his way to the Holy Land, Richard must rescue some of his treasury and men that were captured by King Isaac of Cyprus.
2639. In a strange twist of events, Richard simultaneously reclaimed his treasury and found himself the ruler of the island of Cyprus. It would prove to become a very valuable staging area for supplying the Crusader States both then and in years to come.
2640. For his part, King Isaac regretted his actions against the mighty King Richard, and begged not to be chained in irons. Richard, in an apparent show of mercy, agreed to Isaac's request.
2641. He chained him in silver shackles instead.
2642. Saracens
2643. Saracens
2644. Richard made landfall in the Holy Land in June of 1191. He found himself outside the great city of Acre, which was once again in Muslim hands after Saladin's conquests.
2645. What was left of the Crusader Army, demolished so at the Battle of Hattin, had been laying siege to Acre for some time. It lacked enough force to capture the city, though, or even to stop Saladin from resupplying it at his convenience! But the arrival of the fresh new Crusaders from England and France changed everything.
2646. Although suffering from an intense fever, Richard immediately assumed command of the besieging army. The Lion was now loose in Outremer!
2647. After finally arriving in the Holy Land, Richard lays siege the city of Acre.
2648. The fall of Acre marked an important point in the turbulent Holy Land. For years, the Crusaders had suffered nothing but defeat, watching their Kingdom erode under Saladin's unstoppable tide. But that was before the arrival of King Richard. The Lion of England brought victory with his very first footfall on the desert sands.
2649. If anyone could stand against the elusive and invulnerable Saladin, it was King Richard.
2650. Saracens
2651. Saracens
2652. After the fall of Acre, the Crusading forces began bickering amongst themselves instead of uniting under the galvanizing victory. King Phillip II of France promptly left for home, his eyes on some of Richard's lands. Although they had been fast friends once, their relationship had soured.
2653. Frustrated by the inaction, Richard took matters into his own hands, gathering his army and marching south along the coast. Before Jerusalem could be recaptured, other cities needed captured in order to provide a supply line.
2654. Accustomed to his previous victories, Saladin seized the opportunity to break the will of this new army. He chose a thick wood outside of the small village of Arsuf as the perfect spot to launch a devastating ambush.
2655. A clash of the titans was brewing: two talented generals squaring off on the field of battle.
2656. With Acre recaptured, Richard moves south towards Jerusalem. Outside of the village of Arsuf, he finds himself face to face with the invincible Saladin.
2657. It was amazing - the invincible Saladin was proven to be human, after all. Heavy Cavalry had previously proven to be a burden in the hot deserts, but Richard showed they still had some worth.
2658. Despite the crushing defeat, Saladin gained a genuine respect for King Richard. He saw him as a rival, but even more as an equal. Saladin offered Richard a new horse to replace a wounded one, and also offered Richard the services of the talented Saracen physicians.
2659. Richard and Saladin's mutual respect would not stop them from opposing each other, and the Lion's time in the Holy Land was not yet at an end...
2660. Army of Ascalon
2661. Ascalon
2662. Saladin
2663. Saladin
2664. With his decisive victory at Arsuf, Richard had thrown Saladin back upon his heels. The Saracen general would no longer risk open field battle against the King of England.
2665. So Richard took the opportunity to recapture some of the Crusader cities that were in Saladin's hands. This provided the Crusaders with a protected rearguard, and also established a supply line for an attack on Jerusalem.
2666. At last, Richard advanced inland, fighting Saladin's forces in small skirmishes. Before long, the Crusaders crested a hill and saw the gleaming towers and massive walls of Jerusalem before them.
2667. Richard had but to stretch out his hand to take this most glorious of prizes...
2668. Having defeated Saladin, the way is open for Richard to reclaim the ultimate goal of the Crusade: Jerusalem.
2669. Before Richard's coming, the Crusader States were on the brink of destruction. Their army was in tatters, Jerusalem lost, and any hope of defeating the mighty Saladin was but a fleeting dream on the wind.
2670. After Richard, their fortunes had wholly reversed. His capture of Jerusalem would mark him as one of the most courageous, talented generals the world has ever known.
2671. [--- EPILOGUE ---\
2672. In history, King Richard never recaptured Jerusalem. Although defeated at Arsuf, Saladin remained strong, and resorted to thwarting the Crusaders in many ways outside of outright battle: he poisoned wells, demolished fortifications, and gathered his forces with patience.
2673. Richard was boisterous and impulsive by nature, but he was also wise enough to know that even if he could take Jerusalem, it could never be held against Saladin's vast forces.
2674. For this reason, Richard never saw the spires of Jerusalem. He approached within 12 miles, but refused to look upon the city until such time as he could expect to retake it. That time would never come. Before long, Richard would return to Europe - rumors had reached him that his brother, Prince John, was causing problems back home. Despite his intentions, Richard never returned to the Holy Land.
2675. Nonetheless, Richard's 3rd Crusade was an enormous success: Saladin was thwarted, and the kingdom of Outremer was saved from destruction for another 100 years. For his victories, Richard is remembered to this day as an imposing general, a fierce combatant, and the only man who could stand up to the brilliant Saladin.
2676. Richard the Lionhearted looms large as one of England's greatest heroes. Fearless in battle and a peerless general, Richard is best known for his victories during the 3rd Crusade.
2677. A fierce band of ruffians have spotted you ransacking their hideout!
2678. Enemy Bandits
2679. You have happened upon some stored foodstuffs!
2680. Stored Food
2681. You find trinkets and decorations that sparkle with value!
2682. Hidden Gold
2683. You have found a holy relic!
2684. A Holy Treasure
2685. You have uncovered lost technology!
2686. Wisdom of the Ancients
2687. A band of mercenaries have pledged themselves to your cause!
2688. Your unit is never seen or heard from again...
2689. Unit Lost!
2690. A Loyal Follower
2691. Bilbeis
2692. Bilbeis
2693. Damietta
2694. Damietta
2695. Alexandria
2696. Alexand.
2697. In 1169, the great ruler of Damascus, Nur ad-Din, dispatched an army led by his agent Shirkuh to save Egypt from the bold aggression of the Crusader States.
2698. Although the Crusaders' plans were safely thwarted, Shirkuh took over Egypt with an iron hand and a greedy gleam in his eye. His enthusiasm was not long for the world, though - Shirkuh passed away only two months after coming to power. He was succeeded in the role of vizier by his nephew Salah al Din - Saladin.
2699. Saladin had distinguished himself as a capable leader during the Egyptian campaigns, but when he assumed the mantle of vizier, there were few that believed he would last. Egypt had suffered many changes of rule over recent years, as competing caliphates had ebbed and flowed almost with the tide.
2700. In order to establish his authority, Saladin would first have to command the respect of the Egyptians over which he supposedly ruled...
2701. Saladin must strengthen his rule over Egypt by gathering relics and subduing resistance.
2702. Saladin's leadership firmly established his control of Egypt. Although the land was ruled in name by the Abbasid Caliph of Baghdad, he was a figurehead merely, and it was Saladin who truly held the power.
2703. This fact did not sit lightly on the shoulders of Saladin's sovereign lord, Nur ad-Din of Syria. It was only a matter of time until the ambitions of the two strong men were bound to intersect.
2704. Nur ad-Din
2705. Nur ad-Din
2706. Bastra
2707. Bastra
2708. When Nur ad-Din first sent Saladin and Shirkuh south to defend Egypt, it had been with an eye to unite the Islamic kingdoms of Egypt and Syria into one incredible force. With Saladin now firmly entrenched in the desired role, Nur ad-Din's plans were in theory complete.
2709. But Nur ad-Din was jealous and wary of Saladin's growing power. And Saladin, for his part, had no intention of being Nur ad-Din's puppet.
2710. Storm clouds were gathering. A clash between Egypt and Syria was unavoidable.
2711. Before Saladin can unite all of the Islamic forces, he must first defeat the Syrian empire of his mentor-turned-rival: Nur ad-Din.
2712. After Nur ad-Din's death, Saladin's unification of the Islamic peoples was complete. He now controlled an empire stretching from the sands of Egypt to the looming walls of Damascus. The only thing separating the arms of his empire was the Kingdom of Outremer - the Crusader states - nestled right in the middle.
2713. Would Saladin's newfound power be enough to challenge the Crusaders? And what of the City of Jerusalem, the ultimate prize?
2714. Reynald's Raiders
2715. Raiders
2716. Pilgrims
2717. Pilgrims
2718. Although Saladin greatly desired to crush the Crusader Kingdoms, he was a wise man above all else. He needed time to gather his power and prepare for a war.
2719. In 1180, he made a truce with Baldwin IV, the Leper King of Jerusalem. The treaty allowed for safe passage of Muslim pilgrims to the holy lands of Mecca and Medina. In return, Saladin let the Crusader States lie unthreatened.
2720. But one ruffian knight, Reynald de Châtillon, had a fierce hatred for the Saracens and would hold with no treaty. In 1181, his ambitions and hatred got the best of him and he attacked rich Arabic caravans on their way to pilgrimage.
2721. Saladin must defend pilgrim caravans against the villainous Reynald of Châtillon and his raiders.
2722. Reynald's Raiders were beaten back before they could cause much more damage. Reynald himself, however, escaped. Saladin vowed to one day exact his revenge upon the man.
2723. The wait was not long...
2724. Crusader Army
2725. Crusaders
2726. The Leper King of Jerusalem died in 1185, and was succeeded by Baldwin V, a mere child. Saladin struck a new peace treaty with the ruling regent, and for four years there would be no war. Saladin was pleased and patient to assemble his forces.
2727. But only a year later, the child King died, and new power struggles erupted in Jerusalem. Amidst this chaos, the villain Reynald of Châtillon chose a most inopportune time to further his aggressions: he attacked another Muslim caravan.
2728. Enough was enough. Saladin considered the peace treaty broken, and mobilized for war.
2729. The Crusaders gathered a mighty army, and in their haste to defeat the Saracens, they made the mistake of forcing a long march through the desert at midday. They quickly found themselves low on water and desperate. It was at that moment that Saladin attacked.
2730. Saladin must defeat the mighty Crusader army in an all-out battle upon the Horns of Hattin.
2731. The lack of water combined with Saladin's superb leadership proved the Crusaders' undoing. They suffered a terrible defeat at the Horns of Hattin - one that would resonate all the way back to Europe and launch the 3rd Crusade.
2732. As an added bonus, Saladin had within his grasp the very foe he despised most: Reynald of Châtillon. Saladin's vow of revenge was fulfilled with one swing of a scimitar.
2733. With the Crusader army annihilated, Saladin was at long last able to turn his attention towards his ultimate goal: the reclaiming of Jerusalem.
2734. Jerusalem
2735. Jerusalem
2736. Outer Villages
2737. Villages
2738. After the Battle of Hattin, there was little fight left in the Crusader States. Saladin quickly captured cities and fortresses up and down the coast: Acre, Mirabel, Jaffa, and more.
2739. By August, 1187, the only Crusader-held bastions in the South were Gaza, Tyre, Jerusalem, and some castles in the Transjordan.
2740. The time was right. After 88 years of Crusader rule, it was time to reclaim Jerusalem.
2741. Saladin must recapture the city of Jerusalem, held for 88 years under Crusader rule.
2742. Saladin took Jerusalem on October 2, 1187. After nearly a century of Crusader rule, the city was again in Muslim hands. Saladin was much more merciful with Jerusalem's inhabitants than the Crusaders had been 88 years earlier. Most citizens were allowed to leave with their possessions and health intact - albeit for a price.
2743. With this stunning capture, Saladin assured himself of a revered place in history. He had done what was thought impossible: unite the Islamic cultures in the Middle East and lead them to victory against the Crusaders.
2744. For a short time, Saladin's Empire stood victorious and unchallenged. But a power was stirring in Europe that would soon put even the mighty Saladin to the test.
2745. King Richard
2746. Richard
2747. The Battle of Hattin and the fall of Jerusalem sent shock waves back into Europe. The Crusader States were within a hair's breadth of being swept into dust. In fervor and desperation, money and forces were gathered to launch what would become known as the 3rd Crusade.
2748. At the Crusade's helm rode none other than King Richard I of England. Richard was a fierce warrior, a skilled general, and a charismatic leader of men. He even had a nickname: "the Lionhearted." Richard proved his mettle when, shortly after arriving in the Holy Land, he helped recapture the city of Acre even while he was himself struggling with sickness.
2749. Saladin knew that this King must be dealt with strongly, before he might go on to threaten more cities - especially the most-precious Jerusalem.
2750. When Richard decided to march his army southward along the coast towards Jaffa, Saladin chose a thick wood just outside of the town of Arsuf to launch an ambush...
2751. Outside of the village of Arsuf, Saladin must defeat an army led by the imposing Richard the Lionhearted of England.
2752. By defeating the stout Richard the Lionhearted, Saladin once again ensured his unchallenged power in the Middle East.
2753. For a time he stood victorious, powerful, legendary. A hero among men.
2754. Saladin the Great.
2755. [--- EPILOGUE ---\
2756. The real Battle of Arsuf was, in actuality, a stunning victory for King Richard. It was the first time Saladin was directly defeated in battle, and it dismissed his myth of invulnerability. 
2757. But it would not dispel Saladin's power completely - he and King Richard would find themselves at a military impasse. Strangely, they shared enormous respect for each other, and worked to construct a peace treaty. After this, Richard returned home to Europe to look after his own kingdom.
2758. For a brief time, Saladin continued to rule his united Islamic empire. But his death in the spring of 1193 brought with it the splintering of much of what he had worked hard to build. Because of this splintering, the Crusader States would survive for another hundred years.
2759. Saladin is remembered to this day as a peerless general, a generous donor, and a man of enormous wit and wisdom.
2760. Saladin was one of the greatest heroes of the Islamic world. Renowned for his generalship, compassion, and wisdom, he is best known for recapturing Jerusalem from the Crusaders.
2761. 1st
2762. 2nd
2763. 3rd
2764. 4th
2765. Advisor
2766. Courtier
2767. Economy
2768. ECON.
2769. Emperor
2770. Exploration
2771. EXPL.
2772. General
2773. King
2774. Knave
2775. Military
2776. MIL.
2777. Noble
2778. Page
2779. Peasant
2780. Reigns Supreme!
2781. Shogun
2782. Sultan
2783. Technology
2784. TECH.
2785. Total
2786. TOTAL
2787. Vizier
2788. Antoku:
2789. Benkei:
2790. Dauphin Charles:
2791. Earl Talbot:
2792. Antoku's Mother:
2793. King Isaac of Cyprus:
2794. Jean de Metz:
2795. Jelme:
2796. Kublai Khan:
2797. Marshal:
2798. Mongol Chieftain:
2799. Prince of Kiev:
2800. Reynald de Châtillon:
2801. Richard the Lionhearted:
2802. Saif ad Din:
2803. Saladin:
2804. Khwarazm Shah:
2805. Takezaki:
2806. Togrul Khan:
2807. Minamoto Yoshinaka:
2808. Units Only
2809. Anti-personnel!
2810. Buildings Only
2811. Build
2812. Desert Charge
2813. Desert Charge!
2814. Causes Fear
2815. Cause Fear!
2816. Anti-Cavalry
2817. Anti-cavalry!
2818. Convert
2819. Elite Killer
2820. Min Range 2
2821. Fire then Move
2822. First Strike
2823. First Strike!
2824. Frenzy
2825. Frenzy!
2826. Heal
2827. Hero Powers
2828. Plains Charge
2829. Plains Charge!
2830. Improved Convert
2831. Improved Heal
2832. No Counter
2833. No Counterattack!
2834. No Move & Attack
2835. Rapid Fire
2836. Rapid Fire!
2837. Scares Horses
2838. Scares Horses!
2839. Scout
2840. Seasoned Veteran
2841. Skirmish
2842. Skirmish!
2843. Volley
2844. Volley!
2845. Woodsman
2846. Woodsman!
2847. Zeal
2848. Zeal!
2849. Could not read the data. Turn off the power and reinsert the DS Card.
2850. Acre
2851. Alexandria
2852. Arsuf
2853. Arsuf Castle
2854. Ascalon
2855. Bastille St Loup
2856. Bastille des Tourelles
2857. Bastra
2858. Bayonne
2859. Beaugency
2860. Bilbeis
2861. Blois
2862. Bordeaux
2863. York
2864. Chichester
2865. Bath
2866. Hereford
2867. Norwich
2868. Sandwich
2869. Thetford
2870. Dunwich
2871. Exeter
2872. London
2873. Dover
2874. Lincoln
2875. Hay-on-Wye
2876. Chepstow
2877. Nottingham
2878. Stamford
2879. Leicester
2880. Oxford
2881. Hastings
2882. Kent
2883. Canterbury
2884. Cairo
2885. Chinon Castle
2886. Holy Church of Reims
2887. Church of St Catherine
2888. Damascus
2889. Damietta
2890. Dazaifu
2891. Dome of the Rock
2892. East Orléans
2893. Famagusta
2894. Vaucouleurs
2895. Bayeux
2896. Normandy
2897. Maine
2898. Rouen
2899. Bouvines
2900. Blois
2901. Orleans
2902. Meung
2903. Beaugency
2904. Reims
2905. Greux
2906. Bordeaux
2907. Soyaux
2908. Bayonne
2909. Toulouse
2910. Limoges
2911. Tours
2912. Rochefort
2913. Neufchateau
2914. Maxey
2915. Domremy
2916. Bruges
2917. Gascony
2918. Clermont
2919. Anjou
2920. Fukuoka Castle
2921. Hakata
2922. Ichi No Tani Castle
2923. Ikuta No Mori
2924. Taira Island Fortress
2925. Citadel North
2926. Citadel South
2927. Jaffa
2928. Esashi
2929. Osaka
2930. Sakai
2931. Hiraoka
2932. Komatsu
2933. Yamaguchi
2934. Hososhima
2935. Weifu
2936. Kagoshima
2937. Satsuma
2938. Mikusuyami
2939. Ashikaga
2940. Ikuta No Mori
2941. Yashima
2942. Dazaifu
2943. Hakata
2944. Tsukahara
2945. Echigo
2946. Edo
2947. Kanazawa
2948. Kamakura
2949. Ise
2950. Kumano
2951. Jerusalem
2952. Jerusalem II
2953. Jerusalem III
2954. Jerusalem Christian Quarter
2955. Jerusalem Citadel
2956. Jerusalem Jewish Quarter
2957. Jerusalem Muslim Quarter
2958. Lachish
2959. Limassol
2960. Limoges
2961. Mecca
2962. Medina
2963. Meung
2964. Mikusuyami
2965. Karakorum
2966. Khalka
2967. Oirat
2968. Uygur
2969. Mongol
2970. Naiman
2971. Merkit
2972. Baikal
2973. Buryat
2974. Kereyit
2975. Ongut
2976. Tatar
2977. Tayyichi'ut
2978. Nicosia
2979. Olivet Castle
2980. Orléans
2981. Poiters
2982. Polis
2983. Ramla
2984. Reims
2985. Kerak Castle
2986. Rochefort
2987. North Mosque
2988. East Mosque
2989. South Mosque
2990. West Mosque
2991. Haifa
2992. Samosata
2993. Tarsus
2994. Caesarea
2995. Cairo
2996. Damascus
2997. Alexandria
2998. Damietta
2999. Bilbeis
3000. Mecca
3001. Medina
3002. Tiberias
3003. Jaffa
3004. Ascalon
3005. Arsuf
3006. Aleppo
3007. Edessa
3008. Mosul
3009. Raqqa
3010. Hama
3011. Lattakia
3012. Tyre
3013. Soyaux
3014. Temple of Nara
3015. Toulouse
3016. Tours
3017. West Orléans
3018. Yashima
3019. Yashima Palace
3020. britishcastle01
3021. frankorussiantowncenter01
3022. frenchcastle01
3023. frenchcastle02
3024. frenchcastle03
3025. frenchcastle04
3026. japanesetowncenter01
3027. japanesetowncenter02
3028. japanesetowncenter03
3029. japanesetowncenter04
3030. keraittowncenter01
3031. mongoltowncenter01
3032. mongoltowncenter02
3033. mongoltowncenter03
3034. mongoltowncenter04
3035. mongoltowncenter05
3036. mongoltowncenter06
3037. mongoltowncenter07
3038. mongoltowncenter08
3039. mongoltowncenter09
3040. rivalmongoltowncenter01
3041. rivalmongoltowncenter02
3042. rivalmongoltowncenter03
3043. saracentowncenter01
3044. tatartowncenter01
3045. tatartowncenter02
3046. Advanced Mining
3047. +15% to Mine income
3048. New technology enabled the creation of better stone-cutting tools, and more efficient mechanisms for moving stone from quarries to building sites.
3049. Adv. Mining
3050. Architecture
3051. +5% DEF for all buildings
3052. The study of architecture allowed for more elaborate and efficient constructions without compromising structural integrity. It also helped in reinforcing fortifications.
3053. Architecture
3054. Arena
3055. Allows Champions
3056. By sponsoring melee competitions, a kingdom could both entertain the populace and provide incentive for talented champions to earn a name for themselves.
3057. Arena
3058. Atonement
3059. Improves Heal ability of Monks and Elite Monks
3060. The concept of atonement, or reconciliation between a god and the common people, caused a reevaluation of beliefs in even the most faithful followers of other religions.
3061. Atonement
3062. Ballistics
3063. +25% ATT for Siege units with Range above 1
3064. Ballistics, the study of projectiles in flight, led to improvements in the accuracy and velocity of missile weapons.
3065. Ballistics
3066. Banking
3067. +5% gold income and improves Trade rate
3068. As more lives became dependent on commerce, it was soon realized that profit could be made by lending money on the condition that it later be repaid with more than what was lent.
3069. Banking
3070. Blast Furnace
3071. Age 4 INF and CAV units gain +25% ATT
3072. Blasting air into furnaces when iron ore was being smelted raised the temperature and burned off more impurities. The resulting steel made for stronger and sharper weaponry.
3073. Blast Furnace
3074. Block Printing
3075. Improves Convert ability of Monks and Elite Monks
3076. Block printing made possible the printing press, which facilitated the wide dissemination and easy storage of information, including bibles and other important religious texts.
3077. Printing
3078. Bodkin Arrow
3079. Age 3 Ranged units gain +25% ATT
3080. The bodkin arrow had a straight, armor-piercing point that could penetrate helmets, breastplates, and greaves. It was gravely feared by armored knights.
3081. Bodkin Arrow
3082. Bracers
3083. Age 4 Ranged units gain +25% ATT
3084. An archer's stamina in combat was increased by wearing a bracer on the forward arm. This provided support for the wrist and protected against cuts inflicted from arrow fletchings.
3085. Bracers
3086. British Tech
3087. Cartography
3088. All units gain +1 Sight
3089. As adventurers brought back tales of exotic riches from afar, Kings commissioned maps to be made in order to ensure the return to valuable lands.
3090. Cartography
3091. Castle Age
3093. DON'T NEED THIS STRING?
3094. Castle Age
3095. Chain Barding Armor
3096. Age 3 Cavalry units gain +25% DEF
3097. Horses were sometimes fitted with chain mail armor. It was stronger than scale mail and afforded the flexibility and comfort the horse needed to be effective on the battlefield.
3098. Chain Barding
3099. Chain Mail Armor
3100. Age 3 Infantry units gain +25% DEF
3101. An improvement over scale mail, chain mail armor was made of small, linked chains that had greater structural integrity and was more flexible and comfortable to wear.
3102. Chain Mail
3103. Chemistry
3104. Allows Hand Cannoneers and Bombard Cannons
3105. The most significant result of chemistry experiments was the European acquisition of gunpowder, which had been invented many centuries earlier by the Chinese.
3106. Chemistry
3107. Coinage
3108. +10% to all gold income
3109. Bartering large amounts of often unwieldy items quickly became tedious and difficult. This led to the exchange of tokens, or coins, which represented associated goods.
3110. Coinage
3111. Conscription
3112. Cost of Infantry units is reduced by -15f / -15g
3113. Most kingdoms did not have standing armies. Conscription allowed a lord to put more men into military service, and for a longer period than normal.
3114. Conscription
3115. Crop Rotation
3116. +10% to food income
3117. Each growing season, farmers alternated fields on which they would grow a crop while leaving the other empty. This kept soil fertile, yielding larger amounts of healthier produce.
3118. Crop Rotation
3119. Dark Age
3121. DON'T NEED THIS STRING?
3122. Dark Age
3123. Faith
3124. Monks and Elite Monks gain +25% DEF
3125. The cohesiveness of a growing civilization could be endangered without a common ground of goals and beliefs. The power of faith kept a community's people loyal and reliable. 
3126. Faith
3127. Fervor
3128. Improves Convert ability of Monks and Elite Monks
3129. The religious fervor of a faith's strongest followers resulted in a high degree of commitment, great passion, and ferocity in battle.
3130. Fervor
3131. Feudal Age
3133. DON'T NEED THIS STRING?
3134. Feudal Age
3135. Flaming Arrows
3136. RGD units no longer suffer penalty vs. BLDGS
3137. The addition of flaming pitch made arrows a significant threat to any building. Even castles and towers were endangered due to the use of wood for roofs, stairs, and flooring.
3138. Flaming Arrows
3139. Fletching
3140. Age 2 Ranged units gain +25% ATT
3141. Fletching refers to the placing of feathers or other wind foils on an arrow's tail, which dramatically improves range and accuracy. 
3142. Fletching
3143. Forging
3144. Age 2 INF and CAV units gain +25% ATT
3145. Heating an iron bar in a forge until it was red-hot made the material malleable, allowing an expert smith to hammer it into a high-quality tool or a sharp, sturdy weapon.
3146. Forging
3147. Frank Tech
3148. Guilds
3149. +5% gold income and improves Trade rate
3150. The creation of specialized trade guilds resulted in quality products and high standards of living for guild members.
3151. Guilds
3152. Hand Cart
3153. Cost of buildings is reduced by 10%
3154. Hand carts (and simple animal-pulled wagons) were an improvement in land transport and boosted productivity. One man with a cart could carry the load of many men. 
3155. Hand Cart
3156. Leather Soles
3157. All Villagers gain +1 Move
3158. An often overlooked factor in the advancement of civilization was footwear. Without durable shoes, a worker's feet were prone to injury, and productivity suffered.
3159. Leather Soles
3160. Heavy Plow
3161. +10% to food income
3162. Following the horse collar was the innovation of the heavy plow. It could bite deep into vast tracks of dense, rich soil, thus increasing food production and population growth.
3163. Heavy Plow
3164. Hoardings
3165. Improves Castle DEF by +35%
3166. Hoardings were fortifications that extended out from the tops of castle walls. They protected defenders from enemy fire and made castles more difficult to capture.
3167. Hoardings
3168. Horse Collar
3169. +10% to food income
3170. The horse collar was an innovation that greatly increased the pulling power of horses. This reduced the time needed to plow land and led to more land being taken into cultivation.
3171. Horse Collar
3172. Husbandry
3173. Cost of Cavalry units is reduced by -15f / -15g
3174. The specialized breeding and provision of horses resulted in war-capable mounts with greater speed and stamina.
3175. Husbandry
3176. Illumination
3177. +50% to all gold income from relics
3178. Grand cathedrals, glorious artwork, and powerful music let the less tangible facets of a religion be appreciated by potential followers.
3179. Illumination
3180. Imperial Age
3182. DON'T NEED THIS STRING?
3183. Imperial Age
3184. Iron Casting
3185. Age 3 INF and CAV units gain +25% ATT
3186. Pouring molten iron into molds allowed the creation of complicated tools and weapons not easily made through hand forging.
3187. Iron Casting
3188. Japanese Tech
3189. Leather Armor
3190. Age 3 Ranged units gain +25% DEF
3191. Padded armor for light troops was improved with an outer layer of leather over the cloth padding. Leather was light, flexible and provided more protection than simple cloth.
3192. Leather Armor
3193. Loom
3194. All Villagers gain +25 DEF
3195. The loom was used to make cloth from sheep's wool. Good woolen clothing could increase life expectancy in cooler northern climates.
3196. Loom
3197. Masonry
3198. +5% DEF for all buildings
3199. Masonry was a valued skill that allowed for the building of massive stone structures and monuments that could withstand attack and endure the weathering of time.
3200. Masonry
3201. Mech.'s Guild
3202. Cost of Siege units is reduced by -15f / -15g
3203. The knowledge required to construct siege engines was very specialized. A Mechanicians Guild let engineers share ideas and techniques, resulting in higher efficiency.
3204. Mech. Guild
3205. Merchant Network
3206. Cost of all mercenaries is reduced by -25g
3207. By organizing, coordinating, and standardizing the practices of trade, a kingdom could ensure more stable prices and consistent access to important goods.
3208. Merchants
3209. Mongol Tech
3210. Murder Holes
3211. Improves Tower DEF by +25%
3212. Murder holes allowed castle and wall defenders to shoot or drop stones, boiling water, or burning sand directly down onto attackers.
3213. Murder Holes
3214. Padded Armor
3215. Age 2 Ranged units gain +25% DEF
3216. By wearing simple padded cloth over the torso, an archer could maintain flexibility of arm movement and preserve firing ability while having some protection in combat.
3217. Padded Armor
3218. Plate Barding Armor
3219. Age 4 Cavalry units gain +25% DEF
3220. Horses fitted with large sheets of hammered steel benefited from the best defense obtainable on the battlefield.
3221. Plate Barding
3222. Plate Mail Armor
3223. Age 4 Infantry units gain +25% DEF
3224. Plate mail armor provided the best defense possible against missiles and hand weapons, relying on large steel plates worn over shirts and trousers of mail.
3225. Plate Mail
3226. Redemption
3227. Improves Heal ability of Monks and Elite Monks
3228. Religions that were forgiving gained greater numbers of followers as more and more people sought redemption in times of desperation.
3229. Redemption
3230. Ring Archer Armor
3231. Age 4 Ranged units gain +25% DEF
3232. Ring armor provided a good balance of protection and flexibility. It became valuable as archers and crossbowmen were placed in more tactically aggressive roles.
3233. Ring Armor
3234. Sanctity
3235. Monks and Elite Monks gain +25% DEF
3236. The great holy men of the Middle Ages sought sanctity (the holiness of life and character) through obedience to sacred texts, vows of poverty, and respect for all living things.
3237. Sanctity
3238. Sappers
3239. All INF units improve to +50% ATT vs. buildings
3240. Sappers were critical to have when besieging fortifications. They dug trenches to bring weapons up close, and also undermined thick walls to cause their collapse.
3241. Sappers
3242. Saracen Tech
3243. Scale Barding Armor
3244. Age 2 Cavalry units gain +25% DEF
3245. Horses were given some protection in battle by fitting them with scale barding armor which was made of scales overlapping each other in a cascade. 
3246. Scale Barding
3247. Scale Mail Armor
3248. Age 2 Infantry units gain +25% DEF
3249. An improvement over leather, scale mail armor consisted of overlapping metal scales that provided some flexibility and partial protection from both projectile and melee weaponry.
3250. Scale Mail
3251. Shaft Mining
3252. +15% to Mine income
3253. When resources ran scarce above ground, shaft mining was developed for going deep underground using lifts, pumps for air and water, and fortifications to prevent cave-ins.
3254. Shaft Mining
3255. Siege Engineers
3256. Allows Imperial Age Siege units to be trained
3257. Siege weapons were marvels of their age yet complicated to operate. Siege engineers were men who specialized in the designing, building, and the operating of such weapons.
3258. Siege Eng.
3259. Spies
3260. All enemy Town Complexes are now sighted
3261. Prudent civilizations actively enlisted spies to monitor enemy activity. Spies gave early warning of enemy attackers and also searched for weaknesses in enemy defenses.
3262. Spies
3263. Squires
3264. Allows Paladins
3265. Squires cared for a knight's equipment, dressed him for combat, and accompanied him into battle. This support ensured maximum fighting effectiveness.
3266. Squires
3267. Archery Tournaments
3268. Cost of all Ranged units is reduced by -15f / -15g
3269. By offering rewards for commoners who developed their archery skills, tournaments ensured a kingdom's reliable crop of skilled bowmen.
3270. Tournaments
3271. Town Patrol
3272. Improves TC DEF by +20% and Sight by +2
3273.  Town patrols ranged far out to the crossing points or passes where enemies might appear. Patrols meant earlier warnings and more time for preparation against attack.
3274. Town Patrol
3275. Town Scouts
3276. Town Centers gain +4 Sight
3277. The loosest of community defenses, organized scouts helped ensure time to prepare defenses in the face of nearby danger.
3278. Town Scouts
3279. Town Watch
3280. Improves TC DEF by +20% and Sight by +2
3281. Communities that developed a town watch benefited from regular surveillance of the countryside. If danger was reported, they had time to prepare whatever defenses they could.
3282. Town Watch
3283. Tracking
3284. All Infantry units gain +2 Sight
3285. As the Dark Ages passed, military techniques improved. By tracking enemies from a distance, the new armies were less susceptible to surprise and ambush.
3286. Tracking
3287. Trading
3288. Improves Trade rate
3289. Trading opened the road for distribution of goods across great distances. A skilled trader was proficient in obtaining desirable goods for less than their true value.
3290. Trading
3291. Treadmill Crane
3292. Cost of buildings is reduced by 10%
3293. The treadmill crane used a circular treadmill upon which men walked. This motion was converted by gears, providing the power to wind ropes around a drum and pull up heavy loads.
3294. Tread. Crane
3295. Weapon- smiths
3296. Militia gain +25% ATT
3297. Tradesmen who devoted a majority of their time to crafting weapons produced better swords and axes than those produced by less specialized smiths.
3298. Weaponsmiths
3299. Wheel- barrow
3300. Cost of buildings is reduced by 10%
3301. The simple wheelbarrow, or one-wheeled hand cart, was an important productivity improvement at a time when most people worked with their hands in an agricultural community. 
3302. Wheelbarrow
3303. Research complete!
3304. None
3305. None
3306. Town buildings
3307. None
3308. Town buildings
3309. Town buildings
3310. Mines only
3311. Castles
3312. Mines only
3313. None
3314. Towns, castles, farms
3315. Mills only
3316. None
3317. OLD STRING!!!
3318. Towns
3319. Towns
3320. Castles
3321. Towns, castles, farms
3322. None
3323. DELETE ME
3324. Buildings Allowed
3325. None
3326. None
3327. Camels have bonus to attack on desert
3328. Siege units may not cross
3329. None
3330. None
3331. Siege units may not enter unless road
3332. Impassable by all units
3333. Horses have bonus to attack on plains
3334. Impassable by all units
3335. OLD STRING!!!
3336. Camels have bonus to attack on desert
3337. None
3338. Siege units may not enter unless road
3339. Horses have bonus to attack on plains
3340. Siege and Cavalry units may not enter
3341. Specials
3342. Unknown Terrain!
3343. Bridge
3344. Chasm
3345. Desert
3346. Ford
3347. Forest
3348. Hills
3349. Mountains
3350. Ocean
3351. Plains
3352. River
3353. Road
3354. Desert Road
3355. Hills Road
3356. Mountain Road
3357. Plains Road
3358. Swamp
3359. Arbalests
3360. Arbalests
3361. Archers
3362. Archers
3363. Archery Range
3364. Archery Range
3365. Barracks
3366. Barracks
3367. Battering Rams
3368. Battering Rams
3369. Viking Berserkers
3370. Berserkers
3371. Blacksmith
3372. Blacksmith
3373. Bombard Cannons
3374. Bombard Cannons
3375. Bertrande de Poulengy
3376. Bertrande
3377. The Dauphin Charles
3378. The Dauphin
3379. Earl Talbot
3380. Earl Talbot
3381. Emperor Antoku
3382. Emperor's Guard
3383. Isaac of Cyprus
3384. Isaac of Cyprus
3385. Jean de Metz
3386. Jean de Metz
3387. Kublai Khan
3388. Kublai Khan
3389. Mongol Chieftain
3390. Mongol Chief
3391. Reynald de Châtillon
3392. Reynald
3393. Ship
3394. Ship
3395. Takezaki
3396. Takezaki
3397. Togrul Khan
3398. Togrul Khan
3399. Trade Cart
3400. Trade Cart
3401. Minamoto Yoshinaka
3402. Yoshinaka
3403. Camels
3404. Camels
3405. Castle
3406. Castle
3407. Cavaliers
3408. Cavaliers
3409. Celtic Woad Raiders
3410. Woad Raiders
3411. Champions
3412. Champions
3413. Chinese Chu Ko Nu
3414. Chu Ko Nu
3415. Church
3416. Church
3417. Crossbowmen
3418. Crossbowmen
3419. Elite Archers
3420. Elite Archers
3421. Elite Berserkers
3422. E. Berserkers
3423. Elite Chu Ko Nu
3424. E. Chu Ko Nu
3425. Elite Janissaries
3426. E. Janissaries
3427. Elite Knights Templar
3428. Elite Templars
3429. Elite Light Cavalry
3430. E. Light Cav.
3431. Elite Longbowmen
3432. Elite Longbowmen
3433. Elite Mamelukes
3434. Elite Mamelukes
3435. Elite Mangudai
3436. Elite Mangudai
3437. Elite Monks
3438. Elite Monks
3439. Elite Pikemen
3440. Elite Pikemen
3441. Elite Samurai
3442. Elite Samurai
3443. Elite Skirmishers
3444. E. Skirmishers
3445. Elite Throwing Axemen
3446. Elite Axemen
3447. Elite War Elephants
3448. Elite Elephants
3449. Elite Woad Raiders
3450. E. Woad Raiders
3451. Expert Skirmishers
3452. Expert Skirm.
3453. Farm
3454. Farm
3455. Genghis Khan
3456. Genghis Khan
3457. Genghis Khan
3458. Genghis Khan
3459. Genghis Khan
3460. Genghis Khan
3461. Genghis Khan
3462. Genghis Khan
3463. Genghis Khan
3464. Genghis Khan
3465. Hand Cannoneers
3466. Hand Cannoneers
3467. Heavy Camels
3468. Heavy Camels
3469. Hvy Horse Archers
3470. H. Horse Archers
3471. Heavy Scorpions
3472. Heavy Scorpions
3473. Horse Archers
3474. Horse Archers
3475. Joan of Arc
3476. Joan of Arc
3477. Joan of Arc
3478. Joan of Arc
3479. Joan of Arc
3480. Joan of Arc
3481. Joan of Arc
3482. Joan of Arc
3483. Joan of Arc
3484. Joan of Arc
3485. Joan of Arc
3486. Joan of Arc
3487. Knights
3488. Knights Templar
3489. Knights Templar
3490. Knights
3491. Light Cavalry
3492. Light Cavalry
3493. Longbowmen
3494. Longbowmen
3495. Longswordsmen
3496. Longswordsmen
3497. Mamelukes
3498. Mamelukes
3499. Men-at-Arms
3500. Men-at-Arms
3501. Mangudai
3502. Mangudai
3503. Market
3504. Market
3505. Militia
3506. Militia
3507. Mill
3508. Mill
3509. Minamoto Yoshitsune
3510. Minamoto Yoshitsune
3511. Minamoto
3512. Minamoto Yoshitsune
3513. Minamoto
3514. Minamoto Yoshitsune
3515. Minamoto
3516. Minamoto Yoshitsune
3517. Minamoto
3518. Minamoto
3519. Mine
3520. Mine
3521. Monks
3522. Monks
3523. Onagers
3524. Onagers
3525. Paladins
3526. Paladins
3527. Persian War Elephants
3528. War Elephants
3529. Pikemen
3530. Pikemen
3531. Richard the Lionhearted
3532. Richard the Lionhearted
3533. King Richard
3534. Richard the Lionhearted
3535. King Richard
3536. Richard the Lionhearted
3537. King Richard
3538. Richard the Lionhearted
3539. King Richard
3540. King Richard
3541. Saladin
3542. Saladin
3543. Saladin
3544. Saladin
3545. Saladin
3546. Saladin
3547. Saladin
3548. Saladin
3549. Saladin
3550. Saladin
3551. Samurai
3552. Samurai
3553. Scorpions
3554. Scorpions
3555. Scout Cavalry
3556. Scout Cavalry
3557. Siege Rams
3558. Siege Rams
3559. Siege Workshop
3560. Siege Workshop
3561. Skirmishers
3562. Skirmishers
3563. Spearmen
3564. Spearmen
3565. Stable
3566. Stable
3567. Throwing Axemen
3568. Throwing Axemen
3569. Tower
3570. Tower
3571. Town Center
3572. Town Center
3573. Trebuchets
3574. Trebuchets
3575. Turkish Janissaries
3576. Janissaries
3577. Two Handed Swordsmen
3578. 2-Handed Swords
3579. Dark Ram
3580. Dark Ram
3581. Dopple- händers
3582. Dopplehänders
3583. Genoese Crossbowmen
3584. G. Crossbowmen
3585. Knights of the Round
3586. Knights Round
3587. Mons Meg
3588. Mons Meg
3589. Swiss Pikemen
3590. Swiss Pikemen
3591. War Wolf
3592. War Wolf
3593. Welsh Bowmen
3594. Welsh Bowmen
3595. University
3596. University
3597. Villagers
3598. Villagers
3599. Wonder
3600. Wonder
3601. Bonus vs. Building
3602. Bonus vs. Infantry
3603. Bonus vs. Ranged
3604. Bonus vs. Siege
3605. Battles Entered
3606. Buildings Destroyed
3607. DamageDone
3608. Special Abilities:
3609. Days in Service
3610. Units Killed
3611. Boat (non-combat)
3612. Cavalry
3613. Infantry
3614. Ranged
3615. Siege
3616. Unit Type:

## Part 2 — History / encyclopedia text (2564ffdd), in Great Library menu order

### Civilizations  (id 2174; text 1102e230 @0x1c60)

In the days between the Dark Ages and the rise of the European Medieval Renaissance, there were many cultures that ebbed and flowed over Asia, Africa, and Europe. Of those who warred and struggled for survival and dominance, below are some of the most noteworthy.

#### Britons  (id 2157; text bf9516a7 @0x4c65a)

Following the withdrawal of the Roman legions to Gaul (modern France) around 400 A.D., the British Isles fell into a very dark period of several centuries from which almost no written records survive. The Romano-British culture that had existed under 400 years of Roman rule disappeared under relentless invasion and migration by barbarians. Celts came over from Ireland (a tribe called the Scotti gave their name to the northern part of the main island, Scotland). Saxons and Angles came from Germany, Frisians from modern Holland, and Jutes from modern Denmark. By 600, the Angles and Saxons controlled most of modern England. By 800, only modern Wales, Scotland, and West Cornwall remained in largely Celtic hands.

The new inhabitants were called Anglo-Saxons (from the Angles and Saxons). The Angles gave their name to the new culture (England from Angle-land), and the Germanic language they brought with them, English, replaced the native Celtic and previously imported Latin. Despite further invasions and even a complete military conquest at a later date, the southern and eastern parts of the largest British Isle have been called England (and its people and language English) ever since.

In 865 the relative peace of England was shattered by a new invasion. Danish Vikings who had been raiding France and Germany formed a great army and turned their attention on the English. Within 10 years, most of the Anglo-Saxon kingdoms had fallen or surrendered. Only the West Saxons (modern Wessex) held out under Alfred, the only English ruler to be called "the Great."

England was divided among the Vikings, the West Saxons, and a few other English kingdoms for nearly 200 years. The Viking half was called the Danelaw ("under Danish law"). The Vikings collected a large payment, called the Danegeld ("the Dane's gold"), to be peaceful. The Danes became Christians and gradually became more settled. In time the English turned on the Danes, and in 954 the last Viking king of York was killed. England was united for the first time under an English king from Wessex.

In 1066 the Witan ("king's council") offered the crown to Harold, son of the Earl of Wessex. Two others claimed the throne: Harald Hardrada (meaning "the hard ruler"), King of Norway, and Duke William of Normandy. The Norwegian landed first, near York, but was defeated by Harold at the battle of Stamford Bridge. Immediately after the victory, Harold force-marched his army south to meet William at Hastings. The battle seesawed back and forth all day, but near dusk Harold was mortally wounded by an arrow in the eye. Over the next two years, William, now "the Conqueror," solidified his conquest of England.

During the remainder of the Middle Ages, the successors of William largely exhausted themselves and their country in a series of confrontations and wars attempting to expand or defend land holdings in France. The Hundred Years War between England and France was an on-and-off conflict that stretched from 1337 to 1453. It was triggered by an English king's claim to the throne of France, thanks to family intermarriages. The war was also fought over control of the lucrative wool trade and French support for Scotland's independence. The early part of the war featured a string of improbable, yet complete, English victories, thanks usually to English longbowmen mowing down hordes of ornately armored French knights from long range.

The English could not bring the war to closure, however, and the French rallied. Inspired by Joan of Arc, a peasant girl who professed divine guidance, the French fought back, ending the war with the capture of Bordeaux in 1453. The English were left holding only Calais on the mainland (and not for long).

#### Franks  (id 2193; text 6e40bdd3 @0x2c62e)

The Franks were one of the Germanic barbarian tribes known to the Romans. In the early part of the fifth century, they began expanding south from their homeland along the Rhine River into Roman-controlled Gaul (modern France). Unlike other Germanic tribes, however, they did not move out of their homelands but, rather, added to them. Clovis, a Frankish chieftan, defeated the last Roman armies in Gaul and united the Franks by 509, becoming the ruler of much of western Europe. During the next 1000 years, this Frankish kingdom gradually became the modern nation of France.

The kingdom of Clovis was divided after his death among his four sons, according to custom. This led to several centuries of civil warfare and struggle between successive claimants to the throne. By the end of the seventh century, the Merovingian kings (descendants of Clovis) were rulers in name only. In the early eighth century, Charles Martel became mayor of the palace, the ruler behind the throne. He converted the Franks into a cavalry force and fought so well that his enemies gave him the name of Charles the Hammer. In 732 the Frankish cavalry defeated Muslim invaders moving north from Spain at the Battle of Poitiers, stopping forever the advance of Islam from the southwest.

Charles Martel's son, Pepin, was made king of the Franks by the pope in return for helping to defend Italy from the Lombards. Pepin founded the dynasty of the Carolingians, and the greatest of these rulers was Charles the Great, or Charlemagne, who ruled from 768 to 814. He expanded the Frankish kingdom into an empire and was responsible for a rebirth of culture and learning in the West. Charlemagne's empire was divided among his grandsons and thereafter coalesced into two major parts. The western part became the kingdom of France. Later kings gradually lost political control of France, however. Central authority broke down under the pressure of civil wars, border clashes, and Viking raids. Money and soldiers could be raised only by making concessions to landholders. Fiefs became hereditary and fief holders became feudal lords over their own vassals. By the tenth century, France had been broken into feudal domains that acted as independent states.

In 987 the French nobility elected Hugh Capet their king, mainly because his fief centered on Paris was weak and he was thought to pose no threat. He founded the Capetian line of kings, who worked slowly for two centuries regaining the power by making royal roads safe, adding land to their domain, encouraging trade, and granting royal charters for new towns and fiefs in vacant lands. By allying themselves with the church, the Capetians took a strong moral position and benefited from the church's cultural, political, and social influence. Royal administrators were made loyal to the king and more efficient by eliminating the inheritance of government offices.

Beginning with Philip II in 1180, three superior rulers established France as one of the most important nations in Europe. They improved the working of the government, encouraged a booming trade, collected fees efficiently, and strengthened their position atop the feudal hierarchy. Although a national assembly called the Estates General was established, it held no real power and was successfully ignored.

From 1337 to 1453 France and England fought the long conflict called the Hundred Years War to decide ownership of lands in France that had been inherited by English kings. The eventual French victory confirmed the king as the most powerful political force in France.

#### Saracens  (id 2253; text 61e99316 @0x21b8e)

The name Saracen applied originally to nomadic desert peoples from the area stretching from modern Syria to Saudi Arabia. In broader usage the name applied to all Arabs of the Middle Ages. These desert nomads erupted suddenly in the seventh century and established a far-reaching empire within a century and a half. Their conquest was fueled by faith and high morale. Following the teachings of the prophet Mohammed, their intent was to change the religious and political landscape of the entire planet.

By 613 the prophet Mohammed was preaching a new religion he called Islam. Largely ignored in his home city of Mecca, he withdrew to Medina, built up a strong following there, and returned to attack and capture Mecca. Following his death in 632, his teachings were collected to form the Koran, the Islamic holy book. In 634 his followers began their jihad, or holy war. Within five years they had overrun Egypt, Palestine, and Syria. Their tolerance of Jews and Christians eased their conquest because these people had been suffering some persecution under the Byzantines.

In the next 60 years, both North Africa to the west and Persia to the east fell to Islam. In the early eighth century, Saracens from Tangiers invaded the Iberian Peninsula and conquered the Visigoth kingdom established there after the fall of Rome. In Asia they took Asia Minor from the Byzantines and attempted to capture Constantinople with a combined attack from land and sea. The great walls of the city frustrated the land attack and the Saracen fleet was defeated at sea. In the west, Charles Martel of the Franks stopped a Saracen invasion of modern France in 732 at Poitiers.

Frustrated in the west, the forces of Islam turned east. By 750 they had conquered to the Indus River and north over India into Central Asia to the borders of China.

In 656 the Muslim world fell into civil war between two factions, the Sunnites and the Shiites. They differed on several points, including who should be caliph and interpretation of the Koran. The result of the 60-year war was that the Islamic state broke into pieces, some governed by Sunnites (the Iberian Peninsula) and others by Shiites (Egypt and modern Iraq). The new Islamic states acted independently, thereafter.

Muslim Spain developed into one of the great states of Europe during the early Middle Ages. Muslims, Jews, and Christians lived together in relative harmony, and a rich culture rose out of these multiple influences. There was a flowering of the arts, architecture, and learning. By 1000, however, Muslim Spain had divided into warring factions. This civil war facilitated the slow reconquest of the peninsula (the Reconquista) by the emerging states of Castile and Aragon, completed finally in 1492.

Asia Minor and the Middle East were conquered by Muslim Turks in the early eleventh century. In response to a call for aid from the Byzantines, a series of Crusades was launched from Europe to regain Palestine from the Turks. The independent Muslim states in the area lost Palestine and the Eastern Mediterranean coast to the First Crusade. In the last part of the twelfth century, the great Saracen leader Saladin succeeded in uniting Egypt, Syria, and smaller states, and he retook Jerusalem.

The Muslim states remained independent long after the Middle Ages and eventually developed into the modern Arab nations of the Middle East and North Africa. They went into economic decline, however, when the European nations opened trade routes of their own to Asia in the fifteenth and sixteenth centuries.

#### Mongols  (id 2236; text a7ab7349 @0x4070e)

The Mongols (1206 to 1405)

The Mongols were nomads from the steppes of Central Asia. They were fierce warriors who fought each other over pasturelands and raided developed civilizations to the east and south. At the beginning of the thirteenth century, the Mongol clans united and began a campaign of foreign conquest. Following in the hoofprints of the Huns, their predecessors by a thousand years, they carved out one of the largest empires the world has yet seen.

The Mongols inhabited the plains south of Lake Baikal in modern Mongolia. At its maximum, their empire stretched from Korea, across Asia, and into European Russia to the Baltic Sea coast. They held most of Asia Minor, modern Iraq, modern Iran, Afghanistan, Pakistan, Tibet, parts of India, parts of Burma, all of China, and parts of Vietnam.

The Mongol clans were united by Temuchin, called Genghis Khan ("mighty ruler"), in the early thirteenth century. His ambition was to rule all lands between the oceans (Pacific and Atlantic) and he nearly did so. Beginning with only an estimated 25,000 warriors, he added strength by subjugating other nomads and attacked northern China in 1211. He took Beijing in 1215 after a campaign that may have cost 30 million Chinese lives. The Mongols then turned west, capturing the great trading city Bukhara on the Silk Road in 1220. The city was burned to the ground and the inhabitants murdered.

Following Genghis Khan's death in 1227, his son Ogedei completed the conquest of northern China and advanced into Europe. He destroyed Kiev in 1240 and advanced into Hungary. When Ogedei died on campaign in 1241, the entire army fell back to settle the question of succession. Europe was spared as Mongol rulers concentrated their efforts against the Middle East and southern China. Hulagu, a grandson of Genghis, exterminated the Muslim "Assassins" and then took the Muslim capital of Baghdad in 1258. Most of the city's 100,000 inhabitants were murdered. In 1260 a Muslim army of Egyptian Mamelukes (warrior slaves of high status) defeated the Mongols in present-day Israel, ending the Mongol threat to Islam and its holy cities.

Kublai Khan, another grandson of Genghis, completed the conquest of China in 1279, establishing the Yuan dynasty. Attempted invasions of Japan were thrown back with heavy loss in 1274 and 1281. In 1294 Kublai Khan died in China, and Mongol power began to decline in Asia and elsewhere. In 1368 the Yuan dynasty in China was overthrown in favor of the Ming.

In the 1370's a Turkish-Mongol warrior claiming descent from Genghis Khan fought his way to leadership of the Mongol states of Central Asia and set out to restore the Mongol Empire. His name was Timur Leng (Timur, "the Lame," or Tamerlane to Europeans and the Prince of Destruction to Asians). With another army of 100,000 or so horsemen, he swept into Russia and Persia, fighting mainly other Muslims. In 1398 he sacked Delhi, murdering 100,000 inhabitants. He rushed west defeating an Egyptian Mameluke army in Syria. In 1402 he defeated a large Ottoman Turk army near modern Ankara. On the verge of destroying the Ottoman Empire, he turned again suddenly. He died in 1405 while marching for China. He preferred capturing wealth and engaged in wholesale slaughter, without pausing to install stable governments in his wake. Because of this, the huge realm inherited by his sons fell apart quickly after his death.

#### Japanese  (id 2214; text 79c18a43 @0x2f5a0)

The Japanese (500 to 1340)

Located 100 miles off the mainland of Asia, at its closest point, Japan was a land of mystery at the edge of civilization. Isolated at first by geography and later by choice, the Japanese developed a distinctive culture that drew very little from the outside world. At the beginning of what were the Middle Ages in Europe, the advanced culture of Japan was centered at the north end of the Inland Sea on the main island of Honshu. Across the Hakone Mountains to the east lay the Kanto, an alluvial plain that was the single largest rice-growing area on the islands. To the north and east of the Kanto was the frontier, beyond which lived aboriginal Japanese who had occupied the islands since Neolithic times.

Some believe that by the fifth century AD the Yamato court had become largely ceremonial. Independent clans, known as "uji", held the real power behind the throne. Clan leaders formed a sort of aristocracy and vied with each other for effective control of land and the throne.

In 536 the Soga clan became predominant and produced the first great historical statesman, Prince Shotoku, who instituted reforms that laid the foundation of Japanese culture for generations to come. In 645, power shifted from the Soga clan to the Fujiwara clan. The Fujiwara presided over most of the Heian period (794 to 1185). The new leadership imposed the Taika Reform of 645, which attempted to redistribute the rice-growing land, establish a tax on agricultural production, and divide the country into provinces. Too much of the country remained outside imperial influence and control, however. Real power shifted to great families that rose to prominence in the rice-growing lands. Conflict among these families led to civil war and the rise of the warrior class.

Similar to the experience of medieval western Europe, the breakdown of central authority in Japan, the rise of powerful local nobles, and conflict with barbarians at the frontier combined to create a culture dominated by a warrior elite. These warriors became known as Samurai, ("those who serve"), who were roughly equivalent to the European knight. A military government replaced the nobility as the power behind the throne at the end of the twelfth century. The head of the military government was the Shogun.

Samurai lived by a code of the warrior, something like the European code of chivalry. The foundation of the warrior code was loyalty to the lord. The warrior expected leadership and protection. In return he obeyed his lord's commands without question and stood ready to die on his lord's behalf. A Samurai placed great emphasis on his ancestry and strove to carry on family traditions. He behaved so as to earn praise. He was to be firm and show no cowardice. Warriors went into battle expecting and looking to die. It was felt that a warrior hoping to live would fight poorly.

The Kamakura period (1185 to 1333) was named after a region of Japan dominated by a new ruling clan that took power after civil war. The Mongols attempted to invade Japan twice, in 1274 and 1281, but were repulsed both times. A fortuitous storm caused great loss to the second Mongol invasion fleet.

### Heroes  (id 2201; text 3f0497fa @0x13852)

Great heroes were forged out of times of great struggle and dire need, shouldering the burdens of their people and carrying them to greater glory.

#### Richard I (the Lionhearted)  (id 2247; text 8df7b865 @0x37158)

Richard I, born in 1157, was the third legitimate son of Henry II, King of England. His mother was Eleanor of Aquitane. Although born in Oxford, Richard was raised in his mother's native France. In fact, French was his first language, and he even composed poetry in it. Poetry, though, was not Richard's destiny. 

Magnificent and strong, Richard became skilled and experienced in battle at a young age. As might be expected in a powerful family filled with ambitious sons, Richard was involved in numerous rebellions and succession wars - first fighting with his brothers against his father, then fighting with his father against his brothers, and then against his father yet again. He eventually deposed his father, Richard having been angered when his younger brother, Prince John, had been given control of Richard's beloved Aquitane. When the dust cleared, in 1189 Richard was crowned King of England, Duke of Normandy, and Count of Anjou.

Richard was not one to rest idly. He took the cross, and in 1190 set out on Crusade with Phillip II of France, a close friend. Richard nearly bankrupted England in the process, financing his venture through the "Saladin tithe", a collection spurred from the terrible news that Saladin had crushed the Crusaders at the Battle of Hattin, and had taken Jerusalem back.

Along the way to the Holy Land, Richard's ships were wrecked upon the coast of Cyprus, and Richard wasted no time putting down King Isaac (who refused to return Richard's treasure ship). After Cyprus, Richard made landfall at Acre and was largely responsible for lifting the Muslim siege there, despite the fact that he was gravely ill and had to direct actions from the comfort of his tent.

After Acre, the Crusader contingent splintered; Phillip II left for home after a falling out. Richard feared Phillip would scheme against him and perhaps take some of his lands, but nevertheless elected to remain on Crusade.

Richard marched south along the coast, winning several victories along the way. The biggest was his surprising defeat of the "invincible" Saladin, which came at the Battle of Arsuf. Such was Richard's command prowess that Saladin never again risked battle against the man he respected as a worthy peer.

Despite his string of successes, Richard fell short in his ultimate quest to retake Jerusalem. His strategic mind knew that even if he could storm the city, he could never hold it long term because there weren't enough Crusaders. Only 12 miles away, Richard turned his back and began the trip home, from which came rumors of his younger brother John plotting to steal his kingdom.

Richard would go on to have other adventures, including a lengthy stay as a ransomed hostage in Germany. He never ceased fighting, personally taking part in many more battles throughout his life. He was ultimately felled in 1199 by an infected crossbow wound in the shoulder. His bravery, and recklessness, led to his nickname "the Lionhearted."

#### Joan of Arc  (id 2215; text 1e204d04 @0xaaec)

In 1412, a peasant girl named Jehanne d'Arc was born in the small village of Domrémy, France. She led a normal childhood for the region, and applied herself vigorously in the worship of her Catholic faith.

Around her teenage years, Joan began hearing voices. She claimed they identified themselves as St. Catherine, St. Margaret, and Michael the Archangel. The voices told Joan to fight against the invading English and to escort the French Dauphin, or Prince, for coronation at the great cathedral in Reims.

At that time, France was embroiled in war and bloodshed. The Hundred Years war raged, and the English were in control of much coastal territory. To make matters worse, France itself was divided between two factions: the Burgundians (who allied themselves with the English), and the Armagnacs (who claimed that the Dauphin Charles VII was the rightful King of France).

Joan pleaded with a local noble to send her to the aid of the Dauphin. After she refused again and again to back down, the noble sent her on her way, perhaps glad to be rid of her. Joan reached Chinon, the Dauphin's castle, and proceeded to pick the disguised Dauphin out of a crowd. She then shared some private information with him that convinced him (temporarily) of her authenticity.

Whatever her inspiration, Joan arrived at a time when the Dauphin's cause was all but lost. She demanded that she be given a horse, armor, troops, and sent on her way. The city of Orleans was under desperate siege by the English, and if it fell, so would control of the vital Loire river.

Joan had a special banner made, and then marched quickly to Orleans. The city was indeed on the verge of collapse, and her arrival instantly adored her to the citizens. She was the living version of a prophesied girl, the Maid of Loire, who would come to rescue them in their hour of need.

Joan commanded and inspired her limited troops to break the siege, getting wounded in the process but ultimately taking the imposing Bastille des Tourelles, a nearly impenetrable tower held by the English. Joan had delivered the Dauphin's cause, and would forever after be known as the Maid of Orleans.

She continued to lead her forces to victory, and successfully saw Charles VII crowned King of France in 1429. "Gentle King," she said, "now has God's pleasure been accomplished."

Her victories were nearing an end, however. Newly crowned, Charles saw no pressing need to empower Joan with the troops she needed to take back the rest of France from the Burgundians and the English. She waged a failed siege of Paris, and then was captured by the enemy at Compiègne in May of 1430.

She found herself at the center of intrigue beyond her control: the English wanted her dead and the scorned Bishop Pierre Cauchon wanted her tried for heresy. After a long, critically unfair trial during which she defended herself wisely and wittily, Joan was burned at the stake in 1431. Twenty years later, her vision of a liberated France came true, with the defeat of the English and the end of the Hundred Years War.

Her condemnation was eventually rescinded, and Joan was sainted in the 20th century. She remains to this day a controversial, but galvanizing figure.

#### Saladin  (id 2249; text d1d06b14 @0x53b64)

Salah ad-Din, better known to the world as Saladin, was birthed into the maelstrom of intrigue and conflict that is the Middle East. At the time of his youth, Jerusalem and the majority of the Holy Land was under Crusader rule, having been captured successfully during the First Crusade. The new Kingdom of Jerusalem was also known as "Outremer" (foreign land).

Although the Crusaders in Outremer were vastly outnumbered by nearby Muslim tribes and settlements, such as Egypt and Syria. The Crusaders were able to maintain dominance, though, because the Muslims were fractured and spent as much time and effort opposing each other as they did the Europeans.

As a young commander in the army, Saladin was in the service of his uncle, the General Shirkuh of Syria. The mighty ruler of Syria, Nur ad-Din, ordered Shirkuh to Egypt in order to reinforce it against a threatened Crusader attack. They succeeded in their mission, and Shirkuh promptly had the ruler of Egypt assassinated before claiming the title of Vizier for himself. His newfound power was short-lived, though - Shirkuh died a scant two months later. The title of Vizier passed to his nephew, Saladin.

Saladin, acting as Nur ad-Din's vassal, deposed the ruling caliph of Egypt and placed the country under rule from the Sunni Abbasids in Baghdad. In theory, Syria and Egypt were now part of one great Muslim empire...and the Kingdom of Outremer lay right between the two points of power.

In reality, though, tensions were high between Saladin and Nur ad-Din. A reckoning between the two was unavoidable. Saladin marched on Damascus, the capital of Syria. But before the two men ever met in clash of arms, Nur ad-Din passed away, presumably of peaceful causes. Saladin occupied Syria, married Nur ad-Din's widow, and diplomatically wriggled his way into position as Nur ad-Din's true successor. The Muslim Empire was now for real.

Saladin planned to use the power of the united Muslims to retake Jerusalem from the invaders. But he was content to bide his time, gathering his strength, and dealing effectively and peacefully with Baldwin IV, the Leper King of Jerusalem. When Baldwin died in 1185, though, the peacefulness was nearly at an end. Saladin was willing to continue the truce, but the bold actions of one Reynald de Chatillon changed it all. 

Reynald had previously threatened the peace by attacking caravans of Muslim pilgrims bound for Mecca. At the time, Baldwin had been able to smooth things over. But when Reynald again attacked a Muslim caravan (this one including Saladin's own sister), there was no Baldwin to assuage Saladin's wrath. The time had come - the Muslims mobilized for war.

The headstrong Crusaders foolishly engaged Saladin after marching for a day in the scorching July heat. Tired and out of water, they were annihilated at the Horns of Hattin. In addition to winning the day, Saladin also captured both Reynald and a holy relic. Reynald was executed by Saladin's own hand.

With that single battle, Saladin essentially took command of the Holy Land. It was only a matter of time until he retook Jerusalem. And he did. After 88 years of Crusader rule, the city was once again in the hands of Muslims.

Saladin continued to dominate the area until the arrival of Richard the Lionhearted, who led the 3rd Crusade. Saladin suffered a defeat at the Battle of Arsuf, which finally dispelled the myth that he was invincible. Regardless, the great Muslim ruler had already earned himself a permanent and respected place in history.

#### Genghis Khan  (id 2194; text c178a289 @0x4e376)

The largest and most successful conquest ever waged by man was led not by an enthroned king born of long bloodlines and wealth, but instead by a roaming nomad. Temuchin, as he was first called, was born somewhere between 1155 and 1167, the son of a minor chief of the Borjigin clan located in present-day Mongolia. As legend tells it, Temuchin came out of the womb clutching a blood clot, a sign of future power and greatness. His history was already written in blood, as his father had named him after a rival Tatar that had been slain.

Temuchin grew up, subject to the harsh climate and rough living conditions typical of the Mongol tribes. When his father was killed, Temuchin, the oldest son, took control of the family. He was involved in numerous raids and skirmishes against rival tribes. One even involved having to steal his wife, Borte, back after she had been captured. In addition to showing bravery and resourcefulness, Temuchin earned an early reputation for ruthlessness, when he slew his half-brother out of ambition or spite. His mother berated him deservingly, saying "Except for your shadows, you have no companions."

Temuchin's ambition was indeed large, but he knew that ambition without strategy was useless. He wisely allied himself with another powerful chief, Togrul Khan, leader of the Keraits. Temuchin and Togrul combined to defeat the rival Tatars, and then pressed hostilities upon the Naimans. During one battle, Temuchin was gravely wounded in the neck. His loyal companion, Jelme, sucked out the clotted blood to save him.

As is unavoidable when two limitless ambitions collide, Temuchin and Togrul Khan eventually reached their break. Temuchin was driven into the hills, only to regroup and come back to defeat his former ally. Togrul Khan personally escaped and hid out, but was slain by a man who didn't recognize him. After that, Temuchin was accepted wholesale as the single leader of the most powerful Mongol tribes. He quickly finished crushing the Naimans, and then his victory was momentarily complete.

Somewhere around this time, Temuchin adopted a new title: Genghis Khan, or "Oceanic Chief."  Supreme ruler. Never before had all of the Mongol tribes been united under one chief, because never before had one chief been strong enough. Genghis Khan was.

Not content to control the Mongol region, Genghis Khan turned his eyes eastward towards China. He launched raids, but was stymied by the fortified cities that he encountered. As a result, he instead began looking westward. His steady conquest brought him into the Muslim heartland. The Mongols waged a great offensive against the Khwarazm Shah of Transoxania (modern Afghanistan and surrounding region). Despite suffering a defeat at the hands of one Jalal al Din, the Mongols covered Asia like a shadow. They even expanded into Christian Georgia and Muslim North India. The Prince of Kiev was defeated and smothered to death by carpets, an honorable method of execution in Mongol eyes.

During the winter of 1222, Genghis Khan returned to Mongolia after years of conquest - not to retire, but rather to plan his next endeavors. He began an offensive against China again, this time with much more experience in the science of sieging cities. Then, in a freak hunting accident, Genghis Khan fell and suffered mortal injuries. He died days later, leader of an empire more vast than anything ever seen before or since.

His progeny would continue to expand and manage the Mongol empire after his death, including following through on expansion into China. But, as all empires do, it ultimately fractured and began subsiding during and after the reign of Genghis Khan's grandson, Kublai Khan.

#### Minamoto Yoshitsune  (id 2232; text be5c1b9e @0x4a430)

Minamoto Yoshitsune's story is one of valor, daring, and betrayal.

Yoshitune was born into clan war in the year 1159. His Minamoto clan, called the "Genji", was engaged in a fierce rivalry with the Taira clan, known as the "Heiji."  During this Heji Uprising, the Taira threw down the Minamoto clan, slaying Yoshitsune's father, along with two of the young boy's older brothers. For some reason, Yoshitsune and his older brother Yoritomo - both heirs to the clan - were spared. They were scattered to live with foster parents in distant provinces, and perhaps forgotten.

There is little reliable information recorded about Yoshitsune's childhood, but a host of legends exist. There are tales of great swordsmanship, love, and friendship. At some point, Yoshitsune bested a warrior monk named Benkei. The monk would go on to be Yoshitsune's lifelong friend.

Around 1180, Yoshitsune reunited with his brother Yoritomo. The Minamoto clan was gathering in strength, preparing to rebel against the ruling Taira. One Minamoto cousin, Yoshinaka, opened the hostilities in 1184 and defeated the Taira in a battle before racing Kyoto to try to claim leadership for himself.

Yoritomo, the rightful heir, would have none of it - he sent his brother Yoshitsune to command an army against Yoshinaka. Yoshitsune was wildly successful, deposing the upstart clansman and distinguishing himself valorously in the process. A scant month later, Yoshitsune moved against the Taira, defeating them at the Battle of Ichi-no-Tani, and again demonstrating exceptional heroism.

With all the momentum on their side, the Minamoto campaign stalled, however. The brothers Yoshitsune and Yoritomo bickered; Yoshitsune wanted to attack forthwith, while Yoritomo commanded him to stand down, instead placing Noriyori in command of the Minamoto forces. 

Only after a year's worth of stalemate did Yoritomo give Yoshitsune command again. The capable general wasted no time and immediately pressed the attack against the Taira, taking their headquarters in February, 1185, and forcing the deposed child Emperor Antoku to flee by boat.

Finally, at the sea battle of Dan no Ura, the Taira were ultimately defeated. Although they outnumbered the Minamoto ships, the Taira were betrayed by a vital ally. Yoritomo crowned himself the supreme military ruler, or shogun, of Japan.

The story didn't end happily, though. Yoritomo and Yoshitsune had a falling out, which ultimately led to Yoritomo issuing a death warrant for his younger brother and general, to which he owed his victories. Yoshitsune fled and for a time evaded capture. But in May, 1189, Yoshitsune was at last cornered. He committed seppuku. (Other accounts say he was betrayed and slain by Fujiwara no Yasuhira.)

The tragic tale of Yoshitsune, Yoritomo, and the Minamoto and Taira clans is told in the the well-known Japanese works, "The Tale of the Heike" and "Gikeiki."

### Units  (id 2280; text 778eb63d @0x2f28c)

From Peasant to Battering Ram, a civilization was only as powerful as its workers and armies.

#### Militia  (id 2230; text fa495c01 @0x61060)

Local peasants and workers called up for military duty in times of emergency made up the militia. These temporary soldiers were usually equipped with second-rate weapons and armor. They returned to their normal occupations when the emergency had passed. Levies of militia were often used as second-line troops when great lords assembled their vassals for a campaign. The  militia was available for less demanding fighting and other tasks in support of the main army. England's Harold Godwinson stood his ground in 1066 at Hastings with only his vassals. If he had fallen back and called up the Anglo-Saxon militia, known as the furd, some historians believe he would not have lost his kingdom to William the Conqueror. For much of the Dark Ages there were only small professional armies in the West. Militia led by strong leaders and their few retainers carried on much of the Dark Age fighting.

#### Men-at-Arms  (id 2228; text 592bfbe8 @0x1dc98)

Men who had received weapons training and wore armor of some sort in battle were referred to as men-at-arms. By definition, all knights were men-at-arms, but not all men-at-arms were knights. The class of men-at-arms also included professional fighting men of no nobility called sergeants and knights in training called squires. The armies of feudal lords were divided into two distinct groups, the men-at-arms of all classes and the peasant militia. The trained fighting men provided the principal fighting power of the army. Men-at-arms on foot fought with swords. This was an effective weapon and helped distinguish the men-at-arms from soldiers of lower social standing like spearmen, skirmishers, and missile troops. Men-at-arms wore armor, usually from head to toe, and were highly trained. They were especially effective against spearmen if they could close under the spear points. They fought beside dismounted knights under certain conditions, such as castle assaults. During the Hundred Years War, the English often fought dismounted because the French knights usually outnumbered them by a large margin. On the open battlefield, a man-at-arms was at a great disadvantage against a mounted knight. Knights kept a body of men-at-arms on retainer to help maintain local order within the local fief and to accompany the knight when called up for military service.

#### Longswordsmen  (id 2221; text 803c9d72 @0x31f3e)

The weapon of choice for noble warriors was the long sword. Being skilled with a sword was a social distinction because good swords were expensive and difficult to make. Men-at-arms of lower classes trained with shorter swords and less expensive weapons. Long swords were reserved for the nobility. The ceremony of becoming a knight involved being dubbed with a long sword by the new knight's lord.

#### Two Handed Swordsmen  (id 2279; text 2b890c94 @0xfb88)

As armor improved, so did weapons. The two-handed sword was an innovation that allowed a man to swing with the power of both arms, not just one. This was a long and heavy sword, and it required a strong and well trained man. The two-handed swordsman was a formidable adversary in hand-to-hand combat. Two-handed swordsmen used no shield and relied on the power of their attack to overcome an opponent's shield and armor. Although he struck fewer times, each swing had the potential of being a mortal blow, regardless of the armor and weapons of the defender.

#### Champions  (id 2170; text ee410bb8 @0x5e868)

Among the best swordsmen there were a few who, through their renown on the battlefield and in tournaments, achieved the status of champion. Such men became war leaders and rose in social standing thanks to abilities so highly regarded at the time. Lords kept champions on retainer for status and because staged fights between elite warriors were used on occasion to resolve disputes. Having a great champion in your pay or as a vassal was the Middle Age equivalent to having a good lawyer. Champions were professional warriors who might also be members of the nobility. A successful champion might gain a noble title through tournament victory, battle honors, or marriage. A minor knight in England named John Marshal was so successful in tournaments that he rose to become a high-ranking noble of great wealth thanks to prizes and successive marriages to admiring women of means.

#### Spearmen  (id 2263; text 8bfa516f @0x36a5c)

The medium infantry of medieval armies were often spearmen wearing half-armor, usually a helmet and armor on the upper body. As the Middle Ages advanced, the role of the spearman became more important. Armies learned to employ large formations of spearmen as a counter to heavy cavalry attacks because horses would not charge home against a bristling wall of spear points. Spearmen were most effective when emulating the ancient Greek phalanx, a dense box of men that could extend several spear points in a chosen direction. As towns grew in importance toward the end of the period, they fielded large contingents of trained spearmen. These were very effective in battle for the cost of their equipment and training. Spearmen were originally deployed in a defensive posture, but the best of the spearman armies, such as the Swiss, Scots, and Flemish, learned to maneuver and take the offensive.

#### Pikemen  (id 2242; text 7b4c1811 @0x31730)

The success of spearmen against cavalry led to innovation in the equipment and tactics they used. Pikemen were an innovation of towns and communities that did not have the resources to field large armies of heavy cavalry. Pikes were cheap and could be quite effective with training. One important change was the lengthening of the weapon shaft. Where the spear had been 6 to 8 feet long, the pike had a shaft up to 18 feet long. The longer weapon meant that more spear points could be extended beyond the bodies of the men in the front rank. Pikemen combined with crossbowmen or hand cannoneers to make a useful combined arms unit. The pikemen prevented cavalry from overrunning the group, while the missile troops caused casualties to the enemy at range. Working together, this combination dominated battlefields at the end of the age. As firearms improved after the Middle Ages, the pikeman component became less necessary. The bayonet made the pike component obsolete and allowed the musketeer to defend himself against cavalry.

#### Samurai  (id 2250; text bf21f012 @0x4c054)

When knights were coming into dominance as lords and warriors in Europe, a similar social and military change was taking place simultaneously in Japan. A weak central government and a scramble for control of land gave rise in Japan to a local military ruling class called the samurai. These men of noble birth trained continuously in the military arts, as well as various cultural arts. They put great emphasis on honor and tradition, as did European knights with the code of chivalry. Samurai fought with a variety of weapons, including the bow and their unique curved swords made of the strongest steel. They sought out high-ranking enemies on the battlefield for personal duels and were trained to seek death in battle to increase their aggression and avoid hesitancy.

#### Throwing Axemen  (id 2268; text 23f02919 @0xe8ea)

The Franks took their name from the axe that was their preferred weapon in ancient times. They continued to use the axe into the Dark Ages and their warriors were especially noted for their ability to throw this axe in battle. The axe was well balanced and could be hurled a good distance by a strong man. Franks carried several axes into battle, holding on to one for hand-to-hand combat. As they advanced they could pick up axes thrown previously to replenish their supply of missiles. Throwing axemen were especially good against light troops wearing little armor. Carrying axes was also useful for dismantling fortifications.

#### Celtic Woad Raiders  (id 2292; text 12ff3d2a @0x2384)

Woad is a plant found in the British Isles from which a blue pigment can be extracted. Celtic warriors painted themselves with this pigment prior to battle to look more fearsome and unnerve their enemies. Celtic warriors had been raiding more developed areas of Britain and Europe since ancient times. The Scots, for example, were originally Irish raiders who took lands from the Picts in north Britain that became Scotland. When the English sought to conquer the Celts inhabiting Ireland, Wales, and Scotland during the Middle Ages, the Celts were at a great disadvantage against the English mounted knights. The Celts often turned to guerrilla tactics, raiding English settlements and withdrawing before English armies. Raiders painted with woad devastated the borderlands. A renowned woad raider was William Wallace of Scotland who rampaged through Northern England for a decade.

#### Berserkers  (id 2150; text 0d20a5be @0xdc2)

Late in the eighth century Viking sea raiders from Scandinavia appeared suddenly in Northern Europe. They raided and plundered coastal communities for the next 150 years. Most of the progress made by Charlemagne in uniting Northern Europe and beginning a rebirth of civilization was erased by the turmoil they caused. The Vikings were known for their great seamanship and ferocity in battle. Witnesses claimed that Viking warriors would occasionally go "berserk" and attack with nearly inhuman zeal, oblivious to all danger. Such behavior was terrifying to behold and very difficult to withstand. The ability to go mad with battle lust was a powerful attribute during a period of widespread superstition.

#### Archers  (id 2138; text 1ea58b1e @0xc3fa)

The bow remained an important military weapon after the fall of Rome, although less so in areas of Europe covered by dense forests. Archers could fight from a distance, from behind walls or other cover, and from ambush. They were usually not decisive in battle on the attack because they could not physically take ground from the enemy like infantry could. They acted mainly as defensive troops and as light troops that disrupted enemy formations prior to the decisive moment when the armies clashed hand-to-hand. If barrages of arrows could cause casualties and drain the fighting spirit of the enemy prior to the clash, friendly troops had a better chance of breaking the will of the enemy and being victorious. Archers were also very useful when both defending and attacking a castle.

#### Crossbowmen  (id 2178; text 75b50a7a @0x2eb06)

The crossbow was a missile weapon consisting of a bow on its side attached to the end of a wood stock. The stock was held against the shoulder like a modern rifle and a trigger fired the weapon. The crossbow had been invented in ancient China but was not used widely in Europe until the Middle Ages. It fired short quarrels, stones, or metal balls rather than arrows. It was a powerful weapon but limited to a shorter range than the best bows. It was simple to use, relatively cheap to make, and deadly. A peasant with only a few hours of crossbow practice could easily kill an elite knight encased in armor worth a fortune who had trained for war throughout his life. The knights in Europe at one point attempted to get the Church to ban the weapon. Richard the Lionhearted, King of England, died from a crossbow quarrel wound received during a siege.

#### Arbalesters  (id 2137; text 6088792a @0x21a9a)

The arbalest was an advanced crossbow made of steel. The greater tensile strength of steel gave the weapon greater power.

#### Skirmishers  (id 2262; text 585346c2 @0x1d2d6)

Many armies of the Middle Ages used lightly armored skirmishers in support of the main fighting force of armored fighting men. They could be difficult to control and of little value on the battlefield, but some armies used them effectively. Skirmishers were deployed in front of the main battle line and engaged the enemy with bows, slings, and javelins. The intent was to disrupt the enemy force and cause casualties before the main battle lines clashed. The skirmishers would retire to the side of the main battle and harass the enemy as practical. They could also be useful in pursuit of a beaten enemy because they could move more quickly than men wearing armor. If caught in battle against men-at-arms, however, they could not stand and routed quickly.

#### Horse Archers  (id 2203; text a02dc13c @0x3e5cc)

Archers mounted on horses originated in ancient times on the great plains of Asia and continued to make up the bulk of the armies from this region throughout the Middle Ages. The Mongol armies that conquered most of Asia, the Middle East, and much of Europe were predominately cavalry archers. For the time they were a unique combination of firepower and speed. They could cross almost any kind of terrain quickly, strike unexpectedly, and withdraw if necessary before heavy cavalry or infantry units could react. The Mongols especially mastered the tactics of hitting, running, and ambushing, avoiding hand-to-hand fighting until the enemy was completely demoralized. Cavalry archers were most effective on open ground with plenty of maneuvering room. They were least effective against fortified positions that could not be starved out and required a hand-to-hand assault.

#### Heavy Horse Archers  (id 2208; text 36c0eae8 @0x121c2)

Cavalry archers could be a devastating force when skilled and properly used, but they were as susceptible to archery fire as their enemies. One innovation intended to make them less vulnerable was to equip them with helmets and chest armor. This created the heavy cavalry archer, which was less nimble than its unarmored counterparts but able to engage in combat while taking fewer casualties. The Byzantines made extensive use of heavy cavalry archers in the engagements with horsemen from Persia and great plains to their north.

#### Hand Cannoneers  (id 2198; text 201abadc @0xd086)

Following the development of cannons, small hand-operated gunpowder weapons began appearing in Europe in the fourteenth century. These early firearms were small iron tubes mounted on a wooden stock. They were inaccurate and slow to load. In the early fifteenth century the hand cannon was made smaller, the stock was redesigned so it could be held against the chest, and a mechanism was added for inserting the slow-burning match into the chamber. This weapon was effective only in volleys at close range. In the middle of the fifteenth century the first recognizably modern firearm, the arquebus, was developed. This employed a wheel lock to bring the slow match in contact with a powder pan connected by a tube to the chamber. Lead and cast iron balls fired from the arquebus were lethal. Firearms of the Middle Ages had an inferior range and rate of fire in comparison to the best bows and crossbows. Firearms improved gradually, however, and became more and more popular, despite their high cost. They became status symbols. Important lords engaged in an arms race, attempting to field more firearms of more modern design than their competitors.

#### Longbowmen  (id 2220; text c726b43a @0x51958)

The longbow was very tall, 5 or 6 feet long, and crafted from a single piece of wood, commonly yew. It fired 3-foot-long arrows at a great range and, in the hands of an expert, could be extremely accurate. Edward I (Longshanks) of England grasped the value of this weapon and the English thereafter employed large contingents of longbowmen in their Middle Age armies. All sports other than archery were banned on Sundays in Britain to ensure that archers practiced. The long bow was used effectively in long-range barrages against massed troops, firing thin pointed arrows called bodkins that could pierce armor. Arrows were fired simultaneously by thousands of archers and aimed at a distant area rather than a specific target. Enemy troops within the area were forced to receive the barrage with no cover but their armor and shields. The barrage caused casualties and reduced enemy morale. The most famous examples of this tactic were the great English victories at Crécy, Poitiers, and Agincourt during the Hundred Years War. French knights recalled with horror the awful sound of thousands of arrows in flight and the sky turning dark from their shafts.

#### Mangudai  (id 2224; text 1347b856 @0x2a68)

The Mongols were united by Genghis Khan, who took them off on a campaign of conquest that reached from the Pacific to the Mediterranean to Central Europe. The Mongols were superb horsemen and each warrior kept a stable of ponies so that fresh mounts were always available. The strength of the Mongol armies was the horse archer firing a composite bow from the saddle. The best of these archers, called the mangudai, used great tactics to catch enemies at a disadvantage. They used feints and traps to wear out enemy cavalry and shoot it to pieces. Slower troops could be shot to pieces at range with little risk. Enemy armies were exhausted and shattered without ever coming to grips with the elusive mangudai. The main weakness of the Mongol army was that only great leaders could keep it together. When the great Khan or later leaders died, the army dissolved into factions bickering for primacy.

#### Turkish Janissaries  (id 2213; text 22c004c2 @0xe1fe)

Some of the best units in the Turkish armies were the janissaries. These men were slaves captured as children and raised under Islam to be fanatical warriors. They wore distinctive white headgear and marched into battle accompanied by music. They fought on foot with a variety of weapons, including early firearms when these weapons reached the Middle East. The military was their entire life and they took great pride in their ability. They led the successful assault into Constantinople and the unsuccessful Turkish attacks against Malta and Vienna.

#### Chinese Chu Ko Nu  (id 2172; text b12c85c1 @0x42efe)

The crossbow was invented in China in ancient times and the chu ko nu was an improved crossbow invented there during European Middle Ages. The chu ko nu was something like a semi-automatic crossbow. It was fitted with a magazine of bolts. When the operator pulled back the bowstring, a new bolt was automatically loaded. When the bowstring reached its limit, the weapon fired automatically. The operator pulled back as quickly as he could to maintain a rapid fire. The weaknesses of the weapon were a short range and weaker power compared to larger single-shot crossbows.

#### Scout Cavalry  (id 2257; text 55d28997 @0x1b87a)

The importance of fast horse units for scouting had been learned in ancient times and carried forward into the Middle Ages. Even Middle Age armies built around heavy knights maintained a force of lightly armored scout cavalry to act as the eyes of an army on the march. Scout cavalry employed horses bred for stamina and speed. They would range far in advance and to the flanks of an army to gather information about enemy movements. Scout cavalry were less useful in battle because the men wore little armor and light weapons. They were very useful, however, once an enemy was defeated and routing. Then scout cavalry were effective in running down fleeing survivors and capturing equipment, wagons, and prisoners.

#### Light Cavalry  (id 2219; text d690e5cf @0x56302)

As Middle Age armies grew larger and campaigned farther afield, the importance of scouting grew. Many civilizations developed light cavalry, an improvement on scout cavalry, for this role. Light cavalry were better trained and better equipped for fighting. In battle they could be used to harass or charge enemy infantry or support their own knights in a charge. Light cavalry wore only partial armor and a shield and fought most commonly with a spear. Civilizations that could not afford extensive armor for warriors, such as barbarian groups from the East, put large contingents of light cavalry into the field.

#### Knights  (id 2216; text 8e20ef74 @0x3887e)

The knight was a heavily armored and mounted warrior who had achieved certain minimums in training and position in Middle Age society. When made a knight, the warrior was often given land to support his military expenses in return for a pledge to serve his lord on campaign for so many weeks each year. By parceling out land in this manner, a high lord controlled a hierarchy of soldiers that could be called upon when needed. Knights spent most of their time fighting or training for fighting. They practiced war in tournaments, competing for prizes and honors. Because few others could afford the equipment and training for war, knights dominated Middle Age battlefields for centuries. The evolution of new tactics featuring pikemen, longbowmen, crossbowmen, and primitive handguns brought the dominance of heavy cavalry to an end.

#### Cavaliers  (id 2167; text eb9c1b0e @0x5e474)

There was a hierarchy among knights based on feudal rank and fighting prowess. A lowly knight might achieve great social standing through battlefield commendation, tournament victory, or marriage. Elite knights were made members of important orders, like the Order of the Garter or of the Golden Fleece. Such elite men were known as chevaliers or cavaliers. The first cavaliers were selected for their political power and fighting prowess. As the centuries passed, the orders became more of a social elite.

#### Paladins  (id 2241; text 24294522 @0xedd4)

The ultimate fighting knights were paladins, the cream of the cavalier class. Paladins were champions for their lords and their orders of knighthood. These men were of the highest social class and elite warriors. They often made up the personal bodyguard of a great king and were sworn to protect his life with their own.

#### Camels  (id 2159; text d2ed88af @0x556f2)

The camel was a useful mount for warriors in desert regions of the world because it could move quickly across sand and could go long periods without water. In addition, horses shied away from the presence of camels. The Saracens made good use of camels during the Crusades; camel riders appeared out of the desert to raid Crusader outposts and caravans and then escaped back into terrain that horses could not cross.

#### Heavy Camels  (id 2207; text dc707203 @0x56be8)

The heavy camel was an especially experienced warrior and camel rider who wore some armor. They were used by desert civilizations of the Middle East who fought against archers from the Byzantine Empire and horse archers raiding down from the steppes of Asia.

#### Mamelukes  (id 2223; text 2d05cc52 @0x11106)

The mamelukes were slaves trained as warriors by various Arab leaders, partially because early believers in Islam would not fight each other. Slave warriors got around this ban. The mamelukes were well trained and highly motivated. A mameluke army from Egypt won a rare victory against the Mongols in Syria, turning these barbarian horsemen back from the Nile and North Africa. In time the mamelukes rose up against their Arab rulers and took control themselves. When Napoleon invaded Egypt in the eighteenth century, he defeated a mameluke army at the Battle of the Pyramids.

#### Persian War Elephants  (id 2283; text f29c00f9 @0x5fb54)

The last civilization in the Middle East to employ war elephants was Persia, who got their elephants from India. The war elephant was a powerful complement to an army, especially against troops with no experience against them. They were very difficult to kill, but remained difficult to control also. If they could be directed into an enemy formation, the enemy troops almost always fell back in disarray.

#### Knights Templar  (id 2217; text 0386073e @0x0)

Perhaps the best known of the monastic military orders formed during the Crusades, the Knights Templar, or "Knights of the Temple", take their name from the Temple of Solomon in Jerusalem. Because most Crusaders returned to Europe shortly after battling, the monastic orders were founded to bolster the garrisoned strength of Outremer, the Crusader Kingdom, and thereby make it less vulnerable to Muslim attack. The Knights Templar answered directly to the Pope, and were empowered by the same to engage in local tithing as well as money-lending. The majority of the order, however, was fully trained heavy cavalry, and the presence of the Templars was felt at numerous battles throughout the Crusades, including Richard I's victory at Arsuf, and the diametrically-opposed crushing Crusader defeat at Hattin. The Templars would later go on to suffer heretical accusations and scandal beginning in the 14th century.  The Templars were identified by their white tabards marked with a large, crimson cross.

#### Scorpions  (id 2256; text 15bb6456 @0x5692)

The scorpion represents a light artillery weapon that fired large arrow-like bolts, small stones, or iron balls. These weapons came in a variety of sizes and looked like large crossbows. Scorpions might be mounted on tripods or more substantial wooden frames. They were used primarily in siege attacks but could also be deployed in a set position on a battlefield. They were useful against massed enemy troops, especially cavalry, and against fortifications.

#### Rams  (id 2245; text 8b7dfce7 @0x36510)

The most direct way to attack a stone wall or other stone fortification was to knock it down with a battering ram. The typical ram was a stout log mounted on wheels or suspended from a frame so it could swing forward and backward. The frame was brought up to the wall or gate to be battered and then men heaving in unison repeatedly slammed the ram head into the target. The battering ram frame required a roof of some sort to protect the crew from above. This was often covered with wet animal hides to retard fire. Given enough time, any obstruction could be knocked down, opening a breach for assault. Rams were simple and effective weapons for breaking into fortifications.

#### Siege Rams  (id 2260; text 36aea039 @0x11fc8)

The ultimate battering ram was the siege ram. This was a large engine that was heavily protected and designed to hit with a powerful force. Siege rams were often prefabricated weapons that were hauled to the site of the siege and assembled on the spot.

#### Onagers  (id 2239; text c5ed826f @0x516ea)

The onager was an improvement of the mangonel (an ancient catapult used to throw stones and other missiles); it was larger, more powerful, and hurled a heavier payload for greater distance. The siege onager was the largest upgrade of the onager line of weapons. It had the longest range and did the most damage.

#### Bombard Cannons  (id 2155; text 4065e95f @0x13f80)

Gunpowder reached Europe from China by the thirteenth century and primitive cannons appeared first in the fourteenth century. Bombard cannons were large, ponderous, and dangerous to fire because the guns tended to break and because gunpowder was of uneven quality. They were used mainly in sieges where the time was available to set them up and fire them at a fixed target. By the fifteenth century, bombard cannons firing stone or iron shot were making castles obsolete. Cannons could bring down vertical stone walls quickly by firing shot at high velocity directly into the lower wall sections. Giant bombard cannons manned by European mercenaries were instrumental in the Turkish attack that finally captured Constantinople in 1453.

#### Trebuchets  (id 2278; text 99232817 @0x3cfcc)

The most powerful of the Middle Age non-gunpowder siege engines was the trebuchet. This was a large catapult-like weapon with a long throwing arm and missile bag suspended by ropes. When released the arm swung up and the bag was brought up and forward. Centrifugal force acting on the suspended bag increased the range and height achieved by the released missile. Stones fired by the Trebuchet plunged down on their target and did great damage to the tops and roofs of walls, towers, and other structures. Trebuchets were expensive and complicated machines, requiring specialists to build and operate. They could only be moved in parts and required assembly before use. Edward I of England refused the surrender of Stirling Castle in Scotland on one occasion so that he could watch his most recently acquired Trebuchet in action.

#### Villagers  (id 2282; text fd17e93b @0x6175e)

The great percentage of people in the Middle Ages were peasants, serfs, and lowly villagers who gathered the food and did most of the work. They supported a relatively small class of religious leaders and nobleman who controlled the wealth and power of the community. The life of the peasant and serf was hard but improved as feudalism gave way to social systems that allowed the workers to retain more of their produce. Many peasants moved into the middle class of the growing cities. Those who remained on the farms saw their production and wealth increase thanks to specialization and many technological improvements in agriculture.

#### Monks  (id 2237; text 891fda42 @0x3602a)

Religion was a powerful force during the Middle Ages, whether it was Roman Catholicism of the West, Islam in the Middle East, or Buddhism in Asia. The missionaries and teachers of religion were mainly monks, men who took vows of poverty and who dedicated their lives to spreading their message. Middle Age conflicts often derived from religious differences and were led or supported by contingents of monks on each side. The Crusades, for example, were multiple attempts by European Christians to wrest control of the Holy Land from the hands of Islamic Arabs. Large numbers of monks accompanied the Christian crusading armies.

### Buildings  (id 2158; text ce9ee1ed @0x53a9a)

From Archery Range to Wonder, buildings helped to determine the power and influence of civilizations.

#### Town Center  (id 2271; text ea0ad7b0 @0x5dd66)

All villages and towns had an administrative center that was the seat of governmental power and leadership. During the Dark Ages this might have been the local leader's home. Later it might have been the town hall or local lord's manor house. The town center was often the place where important supplies were stored, especially food surpluses. The destruction of the town center usually meant the loss of the town's governmental infrastructure. If this could not be restored, the town or village ceased to function.

#### Mine  (id 2233; text a6cd6565 @0x40280)

Mining continued throughout the Middle Ages, especially for iron, salt, copper, tin, gold, coal, and silver. The invention of gunpowder greatly increased demand for sulfur and saltpeter. By 500 AD, valuable surface deposits were rare and mines had to be driven into the earth. The desire to improve mining productivity and safety led to many important technology improvements. Early tramways for pulling ore carts out of mines foreshadowed railroads of the future. The demand for more powerful mine shaft pumps to pull out water and push in fresh air eventually led to steam engines.

#### Mill  (id 2231; text a6cb64ee @0x3fc90)

One of the early industrial enterprises of the Middle Ages was the grinding Mill. Handed down from antiquity, this technology greatly sped the otherwise backbreaking process of grinding wheat and other grains into flour. Mills used water, wind, and animal power to turn the grinding stone. Grain was converted into flour and the mill owner kept a percentage of the flour as compensation. Mills might be owned by a local lord, a monastery, or a local entrepreneur. The profits of mills led to conflict and competition, and the right to grind grain for a community had to be paid for and defended. Millers could become modestly wealthy. They became part of the rising middle class of merchants and craftsmen that grew in importance as the Middle Ages progressed.

#### Barracks  (id 2149; text b262533b @0x434d6)

Barracks were used to make and store weapons as well as train soldiers. During the late Middle Ages, the barracks was incorporated within a castle complex. It became also the part of the castle where professional soldiers lived, ready to help defend the castle or maintain order in the surrounding countryside.

#### Farms  (id 2182; text 2444154b @0xf056)

The technology of farming was carried forward into the Middle Ages and improved. Northern European soils were often rich glacial deposits hidden under dense forests. Over the course of the Middle Ages, much of this land was cleared and converted into farms. Key technology improvements in farming were the improved horse harness, the heavy plow, and crop rotation. The new horse harness did not choke the animal and increased pulling power. The heavy plow could cut into the dense soils. Farms in Europe were largely communal affairs where each family received the produce of several rows in the field. The production of some rows went directly to the local lord as his rent.

#### Archery Range  (id 2139; text 1883f562 @0x81b4)

Missile weapons like the bow carried over into the Middle Ages from ancient times in most areas of the world. Northern Europe was an exception for many centuries because the dense forests of the region nullified the range advantage of bows. Throwing weapons like axes, javelins, and knives were more popular there. As the forests were cleared, use of the bow spread. Training with missile weapons took place at the archery range. The training of bowmen was especially favored in England, where every town had an archery range and competitions were held each week to encourage practice. From its large pool of archers, England could easily recruit several thousand expert longbowmen for armies going to France. As crossbows and early firearms came into use, men were trained to operate these weapons at a modified archery range.

#### Stables  (id 2266; text be66d986 @0x4bae2)

As the Middle Ages continued, the rise in importance of mounted warriors created demand for large numbers of horses, which were bred and maintained at the stable. A variety of horses were bred, including horses for long-distance travel, fast horses for quick movement, and the heavy charger. Scout and light cavalry units needed quick horses with lots of stamina. Heavy chargers of great strength were required to carry fully armored knights into a charge. Mounted warriors trained at the stable as well, learning the skills of fighting from horseback with spear, lance, sword, flail, mace, and hammer. In other parts of the world, camels and elephants were bred and maintained for mounted combat.

#### Blacksmith  (id 2151; text c3f7a876 @0x5129c)

Iron-working technology had been learned by the barbarian tribes of Europe prior to the fall of Rome and was carried forward into the Dark Ages. Iron working was done at the blacksmith, named partially for the black iron worked there and for the black soot that covered the workers each day. At the blacksmith iron was forged and hammered into tools, weapons, shields, and armor. The ability to make superior weapons and armor became a highly prized and well-rewarded skill. Blacksmiths, armorers, and weapon makers moved into the rising middle class.

#### Market  (id 2225; text 9c38c42e @0x3dd84)

As the Dark Ages gave way to better economic conditions, the exchange of produce and craft goods increased. Towns of all sizes set aside an area for a market where farmers and tradesmen could set up stalls for selling their merchandise. One or more days each week were designated market days and became the social highlight of the typical workweek. The market was also a place for the exchange of ideas, entertainment (bards, acrobats, musicians), and the spreading of news.

#### Tower  (id 2270; text 68fefd57 @0x2b4aa)

The defensive tower continued to evolve during the Middle Ages by getting stronger, taller, and better designed for fighting defense. Whereas some earlier watch towers had been square, guard towers were usually round to eliminate a sharp corner that could be knocked off. Fighting positions at the top of a guard tower were improved to protect defenders. Hoardings extended out from the top, allowing defenders to reach the bottom of the guard tower with missiles. Entrances to guard towers were made more elaborate and more easily defendable.

#### Siege Workshop  (id 2261; text f311672b @0x5fe7e)

The construction of castles and fortified towns created demand for artillery engines that could knock down walls and open the fortification to assault by troops. Without such artillery weapons, the taking of a castle required a long and costly siege that eventually starved the defenders into surrender. The ability to lay siege was constrained by the length of the campaigning season, the cost of providing supplies to a besieging army, the losses from disease in camp, and weather. Battering rams, trebuchets, and other siege engines were used to break into the fortification quickly and decide the issue. Siege engines were built at a siege workshop.

#### Church  (id 2173; text 28f86ef9 @0xf59c)

Monasteries were closed religious communities to which particularly devout priests, scholars, and believers withdrew for a life of prayer, study, and service. Monastic life was embraced by several religions, including Christianity and Buddhism. Residents of monasteries became known as monks. In parts of Dark Age Europe, monasteries were the only remaining centers of learning. Irish monks, for example, were instrumental in preserving much ancient knowledge and spreading it back into Europe as the Dark Ages waned. Over time monasteries grew rich in donated land. They became very important local institutions as a source of educated men who could serve as administrators. They also provided health care and emergency relief from their stockpiles of food.

#### Castle  (id 2161; text f17955aa @0x5f52e)

The first castles appeared in Europe in the ninth century as an improvement of the local lord's stronghold. Castles were tactically defensive but strategically offensive. Because they were so difficult to capture if adequately defended, they provided a secure base from which a mobile force of warriors could extend political control. A local lord installed himself inside with a professional force of fighting men to serve him. Castles spread across Europe in the tenth and eleventh centuries in response to weak central authority and barbarian raids from the north and east. Kings spent the rest of the Middle Ages trying to take back control of castles raised by local lords. The development of dependable mobile heavy artillery in the fifteenth century finally made castles obsolete.

#### University  (id 2281; text df8b0ec0 @0x5771a)

During the bleakest days of the Dark Ages, learning was all but extinguished in much of Europe. A scattering of priests and monks in isolated monasteries carried forward the ability to read and write and kept books alive by copying old manuscripts. Charlemagne attempted to reverse this trend by creating a school to train men who could help him control his empire, but

this experiment largely disappeared under a new wave of barbarian invasions from the north and east. The first centers of higher learning were associated with great cathedral towns such as Cambridge, Oxford, Padua, and Paris. Future priests and church leaders received training in Latin, the Bible, Christian philosophy, and other Christian writings. Medicine, science, and mathematics did not enter the curricula until much later. Graduates of these first universities led the Church and provided a pool of educated men who served generations of European kings as advisors and administrators.

#### Wonder  (id 2293; text 7354132d @0x2e6b6)

One distinguishing cultural characteristic of the great Middle Age civilizations was architecture. Buildings in Japan, Scandinavia, Britain, Constantinople, and Arabia looked quite different and employed different construction techniques. In many cases, particularly noteworthy buildings stand as icons for the building civilization, marking it for all time as a culture that achieved greatness, if only temporarily. Examples of such Middle Age cultural icons are the Cathedral at Chartres, Charlemagne's Palace, and the Hagia Sophia at Constantinople.

### Technologies  (id 2267; text 82a17dfc @0x3308c)

Advancements in science and trade skills ultimately charted the rise or fall of a civilization.

#### Advanced Mining  (id 2135; text 6d40ca9b @0x2bcb6)

The principal building material in Europe during the Dark Ages was wood, which was available in abundance. Next most useful was stone salvaged from decaying Roman buildings that no one knew how to repair. As civilization coalesced in this area once more, the construction trades revived and stone became more desirable and affordable as a building material. Stone mining, or quarrying, required technology for making stone-cutting tools and moving stone from the quarry to the building site.

#### Archery Tournaments  (id 2269; text 6f95c998 @0x2e214)

One of the best ways to ensure the development of a particular skill was to incentivize the populace to practice it. In England specifically, there was a time during which all work and trades were outlawed on Sundays with the exception of practicing archery. Tournaments were held frequently to reward the cream of the crop; unlike Knightly Tourneys, the archery tournaments were open to commoners. By condoning the skill and providing rewards to those good at it, England ensured itself a reliable crop of skilled archers--a force that proved devastating in the Hundred Years War with France.

#### Architecture  (id 2140; text 57597345 @0x1ce8a)

The rebirth of masonry allowed the architecture of the Middle Ages to advance as well. New techniques for vaulting and support made possible the great cathedrals that stand as icons for this age. The famous architectural feature of this age was the flying buttress. This new element shifted part of the great weight of a cathedral's roof onto supports outside the walls, allowing great airy vaults to open over the center of the church. Massive load-bearing pillars left long open spaces between which beautiful stained glass windows could be placed.

#### Arena  (id 2141; text e1344d95 @0x57ea0)

Organized combat events, whether in an arena or at Knight's Tourney, gave trained soldiers a chance to demonstrate their ability. The victors of these competitions, the champions, could gain wealth, power, prestige, honor, and sometimes even the eye of an available maiden.

#### Atonement  (id 2146; text 836de3df @0x3314c)

Several of the most successful religions reach an atonement, or reconciliation, between their all-powerful god and the common men and women on Earth. This was an important feature that strengthened the faith of believers and attracted converts.

#### Ballistics  (id 2147; text 546772c0 @0x1b3de)

Missile weapons grew increasingly important as the Middle Ages proceeded, culminating in the development of firearms and cannons. Before these innovative weapons there were longbows, crossbows, and a variety of siege engines throwing rocks, spears, and arrows. Practical men studied how these missiles performed in flight and worked to improve velocity and accuracy. This was the science of Ballistics, the study of the motion of projectiles in flight. This experience led to improvements throughout the age as part of the arms race among weapons, armor, fortification, attack, and defense.

#### Banking  (id 2148; text f48ec8b4 @0x60488)

The loaning of money for interest, or usury, was long prohibited by the church in the West, and this proved a handicap for economic growth. The religious laws were avoided by a number of ploys, and non-Christians were often allowed into a community to provide this service. Preaching a pogrom against money-lending Jews or other non-Christians was a convenient way for more than one king to clear off a large debt. The religious and political climate changed gradually, especially in the great trading cities of Italy where the first of many great merchant banking firms came into existence.

#### Blast Furnace  (id 2152; text bd5dd77f @0x49e84)

The Saracens and later the Japanese made the first high-quality steel through the laborious process of folding iron over and over and hammering it. A tremendous number of repetitions of this process removed a very high percentage of impurities in the metal creating steel. The Saracens and Japanese were both known for the sharpness and strength of their best swords. Innovators learned to speed the process of making steel through a blast furnace. By blasting oxygen into the furnace when iron ore was being smelted, the temperature of the mixture was raised and more impurities were burned off. The result was steel, a useful material for weapons because it could hold a sharper point and did not fracture as easily as iron.

#### Block Printing  (id 2153; text 0f1efaf9 @0x166a)

Block printing, an old Chinese invention, made possible the printing press, one of the great inventions of the Middle Ages. This made possible the wide dissemination and easy storage of information on an amazing scale that continues to accelerate today. The first book printed was the Christian Bible. The important texts of other religions soon followed.

#### Bodkin Arrow  (id 2154; text 6d534c75 @0x2c08c)

The bodkin arrow was an innovation that made archers of all types more effective against men wearing armor. The bodkin was simply a straight point intended to puncture, rather than a typical broad point intended to slice as it penetrated. The broad point was fine for hunting or use against unarmored targets, but armor effectively dissipated its energy. The bodkin concentrated its power in the point and could penetrate any armor at a sufficiently short range. The English longbowmen at Agincourt lofted barrages of bodkin arrows down upon the dense ranks of French knights. The bodkins, aided by the force of gravity, penetrated helmets, shoulders, legs, and arms when they struck perpendicularly to the face of armor.

#### Bracers  (id 2156; text 8455a7e2 @0x33334)

The bracer was a hard leather guard worn on an archer's forward hand. This improvement had the dual advantage of supporting the wrist, which would grow quite weary after many shots, and protecting the inside of the arm from the fletching of launched arrows. Without protection, the arm could be cut over the course of many shots and weaken the archer to the point of taking him out of combat. The bracer was an important improvement for archers that made them more effective.

#### Cartography  (id 2160; text af2f9828 @0x42448)

There was a revival of European learning after the Dark Ages that started mainly in the monasteries of the Christian Church, particularly in Ireland. The west Europeans were far behind the educational standards of the Byzantines, the Saracens, and the Chinese. Part of this revival was an interest in geography that became even more pronounced when the Crusaders and adventurers brought back tales of exotic trade goods and riches beyond the horizon. Kings and churchmen commissioned maps and cartography, the science of map making, became a newly prized skill.

#### Chain Barding Armor  (id 2168; text 940da361 @0x39182)

Armor made of linked metal chains was an improvement over a cascade of metal scales. It had greater integrity and held up better after taking some damage. Where a row of scales might come loose after a blow, chain barding armor stayed largely intact. Because the linked chains were smaller than the scales they replaced, Chain Armor was more flexible and comfortable to wear. The chain mail technology could be applied to horses as well as men, with equally effective results.

#### Chain Mail Armor  (id 2169; text 4d212ac7 @0x17d8a)

Armor made of linked metal chains was an improvement over a cascade of metal scales. It had greater integrity and held up better after taking some damage. Whereas a row of scales might come loose after a blow, chain mail armor stayed largely intact. Because the linked chains were smaller than the scales they replaced, chain mail armor was more flexible and comfortable to wear. While an improvement, chain mail armor was also more expensive and time-consuming to manufacture.

#### Chemistry  (id 2171; text 3f34a2b2 @0x13976)

The science of chemistry was very crude during the Middle Ages and devoted almost entirely to finding ways to convert base metals into gold. This study was called alchemy and practitioners were called alchemists. Alchemists occasionally stumbled upon useful chemicals by accident. The most significant result of chemistry experiments was the European acquisition of gunpowder, which had been invented many centuries earlier by the Chinese.

#### Coinage  (id 2175; text 3526221c @0x1177e)

Money degraded during the Dark Ages in Western Europe because the barbarian tribes that took control were largely illiterate and had no system of government that could administer the making of coins. Those coins that exist from this era are very crude copies of Roman coins and usually of low-value metals. The rise of Charlemagne's empire and other strong kings created the stable administrations that could successfully provide coinage. A stable and available supply of money was a great boost to economic growth. The most useful European coins were silver pennies, roughly the size of the modern U.S. 10-cent piece, and smaller denominations made of copper and bronze.

#### Conscription  (id 2176; text 35a248cd @0x11cbc)

Lords of the Middle Ages had the ability to call up their vassals and the peasant militia for limited service. Conscription was the next evolution in acquiring men for military service. It allowed a lord to put men into military service for an extended period, not just a few months of campaigning each year. In some parts of the world, a man might be conscripted for many years of service.

#### Crop Rotation  (id 2177; text 9706a45b @0x3ca14)

With experience over time farmers noted that food production gradually declined on fields where the same crops were planted year after year. Experimentation showed that proper crop rotation could restore high yields. Farmers of the Middle Ages did not understand the science of this result but developed a practical plan through experience. Planting the same crops over and over depleted specific nutrients that a plant needed in quantity. Through crop rotation, different plants were found to restore the nutrients needed by something else. Alfalfa, for example, restores nitrogen to soils from which it has been depleted by other crops. Planting alfalfa restored the soil for the next year and made good winter feed for livestock.

#### Faith  (id 2181; text 1fdc8b70 @0xceaa)

Civilizations can conflict ideologically, as well as militarily and economically. When the Christian Crusaders invaded the Holy Lands, for example, they encountered the ideas of Islam, as well as new weapons, tactics, and desirable goods.

#### Fervor  (id 2183; text 16284478 @0x5a26)

The strongest religions inspire great passion and fervor among their faithful. The result is a high degree of commitment and effort, especially among the teachers and interpreters of the group.

#### Flaming Arrows  (id 2190; text 1f8372ab @0xca20)

Most man-fired projectiles could do little damage against buildings and other defense emplacements. But with the addition of flaming pitch, a single arrow could become a significant danger. Many Middle Age buildings were built with wood, thatch, or other flammable materials. Even large stone structures like castles were exceedingly vulnerable because of the copious amounts of wood used in flooring, roofs, and the like. Also, fire was one of the greatest hazards of clustered villages; it could spread from house to house and there was no effective way to combat it at the time.

#### Fletching  (id 2191; text 433b6e96 @0x1453e)

The provision of feathers or other wind foils at the rear of an arrow was called fletching and this innovation improved the stability of an arrow in flight. Fletching increased the range and accuracy of the arrow. Well-made arrows were essential to the success and effectiveness of archers.

#### Forging  (id 2192; text d93e0d32 @0x567cc)

Iron tools and weapons were hammered out of iron bars through forging. The bars were heated in the forge until they were red hot. At this point the metal could be shaped by hammering. The hot bar was held against an anvil and pounded into the desired shape. In the hands of an expert smithy, the process of continually heating, hammering, and cooling created quality tools and sharp, sturdy weapons. Men who worked the forges were called blacksmiths because they worked with black iron and got quite dirty during a day's work.

#### Guilds  (id 2197; text c365a152 @0x507fe)

Political and economic power during the Dark Ages was held by barbarian chiefs. This power eventually shifted to kings, churchmen, and powerful nobles. Near the end of the Middle Ages the middle class of townspeople grew more important and took a share of this power. One innovation of the middle class was the creation of guilds. Guilds controlled a specific enterprise such as cloth trading, butchering, or iron making within a town or region. They set the prices and determined who would work in the business. Outsiders were blocked from working. In return for a monopoly, usually bought from the king or town, they provided a superior product. Controlling trades through guilds resulted in high standards of living for guild members, a quality product, and high prices.

#### Hand Cart  (id 2199; text 3f4e735e @0x13ce4)

The hand cart or simple wagon pulled by a horse or other animal was an improvement in land transport and boosted productivity. A man with a cart could carry the load of many men and more cheaply. The demand for carts was a boost to the economy itself by creating jobs for horse breeders, harness makers, cart makers, and wheelwrights.

#### Hard Leather Soles  (id 2200; text 5b15255c @0x1e74c)

An important and often underestimated factor in the advancement of civilization was footwear. Without durable shoes, workers cannot be as productive, carry heavy loads, and labor consistently without injury and slowdown. Even armies relied heavily on their footwear--a force that marched too far, too fast, ran the risk of hobbling themselves as their shoes suffered wear and tear without stops to repair them. This left them vulnerable to enemy attack and maneuvers.

#### Heavy Plow  (id 2209; text 947c59ca @0x3953a)

Following the implementation of the chest horse collar, the next important innovation for European farming was the heavy plow. This was a large wood and metal plow that could bite deep into the dense, rich soil deposited on the European plains following the last Ice Age. The heavy grasses in these areas defied previous attempts to plow. The heavy plow pulled behind strong horses bred for power broke open these soils. This opened vast tracks of land that proved very productive and greatly increased food production. Populations climbed as a result.

#### Hoardings  (id 2202; text c281feeb @0x5004a)

Men fighting from the top of sheer castle walls could not shoot or otherwise attack enemies at the base of the wall without exposing themselves to arrows. Castles were improved with hoardings, which were fortifications and crenellations that extended out from the tops of walls to protect defenders. They could now more safely attack men below or those climbing up. Hoardings made castles more difficult to capture.

#### Horse Collar  (id 2204; text 9c2db631 @0x3d910)

During the Dark Ages oxen were the prime source of animal power on farms, even though horses were recognized as being stronger and easier to use. The available harness for horses, however, choked the animal and therefore seriously limited its pulling power. A chest horse collar was invented in the East, possibly China, and gradually worked its way to Europe. This was an important innovation for European farming because it tremendously increased the pulling power of horses. This reduced the time needed to plow land and led to more land being taken into cultivation.

#### Husbandry  (id 2206; text 592638f0 @0x1d8c0)

In an age dominated for centuries by knights, the breeding and provision of horses, a branch of animal husbandry, became an important skill. Knights needed heavy chargers to carry them into battle but also dependable lighter horses with stamina for campaigning in the country. Scouts and light cavalry needed fast and nimble horses when traveling cross-country in enemy territory. Horse breeders of the Middle Ages selected for these traits, and horses of different abilities were the result.

#### Illumination  (id 2210; text df362c61 @0x573a0)

The strength of any religion is its ideas and the faith that these ideas encourage. The message and spread of these ideas can be enhanced by their presentation. During the Middle Ages religions used icons, impressive churches, music, and artwork to help spread and strengthen their message. Enduring symbols of this effort from the Middle Ages are the illuminated manuscripts copied laboriously by hand in the Scriptoria of isolated monasteries.

#### Iron Casting  (id 2212; text 8620b01e @0x336ea)

The ability to pour molten iron into a mold to create complicated shapes was called iron casting. This was useful for making iron tools and weapons that could not be easily made by forging or to speed the process of manufacturing. The secrets of iron casting were discovered in China many centuries before this technology reached Europe. The ability to cast large metal objects became especially important when manufacturers were trying to figure out how to make cannons.

#### Leather Archer Armor  (id 2218; text b1b5304b @0x43374)

Padded armor for light troops was improved with an outer layer of leather over the cloth padding. Leather was light and flexible but provided more protection than simple cloth.

#### Loom  (id 2222; text 7b3bf1f3 @0x31464)

The invention of the loom and the ability to weave cloth was an important ancient technology that was quickly recovered during the Dark Ages. Good wool clothes were an important asset that lengthened life expectancy in the Northern European climate. Raising sheep for wool and then making cloth was one of the early important industries for the Middle Ages.

#### Masonry  (id 2226; text 389a74d3 @0x125e6)

Europeans of the Dark Ages and after had to relearn the techniques of masonry exhibited by the Roman ruins that surrounded them. Roman bridges and aqueducts stood for many centuries after the Roman Empire was gone, but the barbarian immigrants could not repair or duplicate these structures. The craft of masonry was gradually reclaimed and then advanced. The great achievements of European masonry in the Middle Ages were the cathedrals that appeared across the region.

#### Mechanician's Guild  (id 2227; text 2f6278d4 @0x11586)

The knowledge required to construct siege engines was very specialized, difficult to come by, and difficult to practice. By sharing information, techniques, and ideas, Siege Engineers were able to make more progress than if they operated "in a vacuum".

#### Merchant Network  (id 2229; text 63d76c09 @0x252b6)

By organizing, coordinating, and standardizing the practices of trade, a kingdom could ensure more stable prices and consistent access to important goods. This included easing the process of hiring mercenaries: "free-lancers". A kingdom with well-established connections could quickly bolster it's conscripted troops by hiring these trained professionals from neighboring lands.

#### Murder Holes  (id 2238; text 6b6a936d @0x2b8e8)

Hoardings were fortifications built at the top of castle walls and towers from which defenders could fight. They needed to be beyond the vertical plane of the wall so they could attack enemies at the base of the wall. At the bottom of the hoardings were trap doors called murder holes. These could be opened and defenders could shoot arrows and drop stones, boiling water, or burning sand directly down. Without murder holes, enemies up against the bottom of a wall were relatively safe.

#### Padded Archer Armor  (id 2240; text 64b21be0 @0x255aa)

Archers and skirmishers were not expected to engage in hand-to-hand fighting so they rarely wore armor early in the Middle Ages. They also needed flexibility of arm movement and might be required to move about a battlefield quickly. When available, however, these troops would add protective clothing that did not interfere significantly with their fighting ability. One early type of light armor was simply padded cloth. Worn on the torso, it provided a modicum of protection from blows or missiles.

#### Plate Barding Armor  (id 2243; text 5e381216 @0x1eaf2)

Armor made of large metal plates was the best defense obtainable against missiles and hand weapons. It was stronger and absorbed more energy. Large sheets of hammered steel were fashioned to fit the body of the horse.

#### Plate Mail Armor  (id 2244; text 0738d452 @0x7d6)

Armor made of large metal plates was the best defense obtainable against missiles and hand weapons. It was stronger and absorbed more energy. Large sheets of hammered steel were fashioned to fit the wearer's body. Making plate mail armor became an important craft. Specialists in Italy received orders for armor from all over Europe. The booty from battle or tournaments included valuable armor. Armor required regular oiling to prevent rust and this was the duty of squires indentured to knights. Plate mail armor appears ponderous today but was actually reasonably light and well designed for mobility. Athletic knights could perform handstands wearing armor. Knights could mount their horses without much difficulty and did not require cranes for a lift.

#### Redemption  (id 2246; text 4f78e61d @0x1b212)

The ability of someone fallen from the faith to redeem himself or herself was a powerful act of forgiveness on the part of a religion. Religions that were forgiving and allowed redemption had an advantage over those that did not.

#### Ring Archer Armor  (id 2248; text 9d4983a0 @0x3e138)

As the Middle Ages progressed, light troops were more aggressively employed in battle. They supported pikemen phalanxes and were put into combined formations with these units. Crossbowmen needed to get close to the enemy to shoot. During assaults on fortifications and castles, they were exposed to enemy fire. In conjunction with their more aggressive roles, the armor that light troops wore was upgraded to ring, or chain mail. This was the lightest and most flexible of the metal armors and minimized interference with fighting, while providing better protection than padded leather.

#### Sanctity  (id 2251; text aa02e84f @0x421b6)

To achieve sanctity was to achieve a holiness of life and character. The holy men of the great religions of the Middle Ages strove for sanctity through their obedience to sacred texts, their vows of poverty, and their respect for all living things. Through sanctity they inspired those of other religions or those less committed.

#### Sappers  (id 2252; text 9bef3406 @0x3d646)

Men who specialized in the techniques of attacking fortifications became known as sappers. They dug the trenches to bring weapons up close and they undermined walls to cause their collapse. Armies without a contingent of sappers were handicapped when attempting to take a castle or fortified town. Many sappers worked as mercenaries for the highest bidder.

#### Scale Barding Armor  (id 2254; text c3222e6a @0x50574)

Barding was armor placed on horses. Scale barding armor was made of layers of rounded metal scales that overlapped each other in a cascade. This partially protected the horse from both arrows and hand weapons. A blow against the armor was partially deflected, and the layers of scales absorbed much of the energy of the blow.

#### Scale Mail Armor  (id 2255; text fdfdf8fe @0x61c54)

Scale mail armor was made of layers of rounded metal scales that overlapped each other in a cascade, something like a covering of overlapping leaves. This partially protected the wearer from both missiles and hand weapons. A blow against scale mail armor was partially deflected and the layers of scales absorbed much of the energy of the blow. Scale mail armor was an improvement over leather.

#### Shaft Mining  (id 2258; text 0ef94c67 @0x1342)

When sources of gold and silver near the surface were exhausted, miners developed technology for going deep underground. This involved building lifts to send men down and bring ore up. It required pumps to pull water up and push air down. And it required new tunneling techniques for shoring up mine galleries and shafts to prevent cave-ins. Some of the richest silver mines were found in Eastern Europe.

#### Siege Engineers  (id 2259; text 79446c60 @0x2f346)

Men who specialized in designing, building, and operating siege weapons were called siege engineers. These weapons were marvels of their age and complicated to operate. Hitting a narrow stone wall from a distance with a plunging stone shot was a difficult problem. Kings prized men who could solve it.

#### Spies  (id 2264; text 4cb49608 @0x1792e)

Advanced civilizations of any age gathered information about potential enemies as part of their foreign policy. Much of this intelligence was gathered overtly through the normal channels of trade and diplomacy. Prudent civilizations with hostile neighbors actively enlisted spies and informants to monitor enemy activity. During the Middle Ages the Byzantines and Mongols were especially active in employing networks of agents among their enemies. Spies gave early warning of enemy forces marshalling for attack or searched for weaknesses in enemy defenses.

#### Squires  (id 2265; text 12fd341c @0x1e6e)

Prior to becoming a knight, young men put in a long apprenticeship as a squire. Squires were assigned to a knight for their training in weapons and social graces. In return they cared for the knight's equipment and horses, dressed him for combat, guarded him, and accompanied him into battle. All knights were squires at an early age, but not all squires became knights. Squires without noble birth, financial backing, or the support of superior lord might live out their life without becoming a knight. Squires fought alongside the knights, although their weapons and armor were of a lower standard. The support of squires made armies more effective.

#### Town Patrol  (id 2272; text 10d113c7 @0x1930)

As communities grew they had more to defend and more resources with which to defend. The town watch grew into a town patrol usually provided by the local lord as part of his responsibility for the community's safety. Town patrols ranged far from the community to crossing points or passes where enemies might appear. Longer ranged patrols meant earlier warnings and more time for preparation against attack.

#### Town Scouts  (id 2273; text f40c1190 @0x60398)

The loosest of community defenses, organized scouts helped ensure time to prepare defenses in the face of nearby danger.

#### Town Watch  (id 2274; text 4bd4fb34 @0x1760e)

Each town and community was responsible for its own defense for much of the Middle Ages, relying on the local lord and his retinue of soldiers for protection. The danger from bandits, raiders, or unfriendly neighbors was real. Communities developed a town watch that scouted the nearby countryside regularly. The town watch reported danger to give the community time to prepare what defense it could.

#### Tracking  (id 2275; text c2ea2829 @0x50388)

As the Dark Ages passed and barbarian clans became trained armies, military techniques improved. The new armies were better prepared for campaigning and maneuver. One result of these improvements was being less susceptible to surprise and ambush.

#### Trading  (id 2276; text c3d57aaf @0x50e08)

The trade cart represents the wagon, pack horses, and other means of land transport used for the overland trade of goods during the Middle Ages. One important land trade route was the movement of wool from England across the Channel into France. The wool was manufactured into cloth and this cloth was carried into Italy to exchange for spices and silk from the East. The most famous land trade route of the age was the Silk Road, from China to Constantinople and the Levant. Camel and horse trains carried silks across forbidding desert terrain in exchange for Western gold and silver.

#### Treadmill Crane  (id 2277; text 7acc4dbe @0x30e7c)

The construction of castles, cathedrals, and other major buildings projects required the invention of new techniques, as well as the rediscovery of ancient technolgoies. A critical tool known to the ancients but lost to the Europeans of the Dark Ages was the crane. The simple crane was a long pole with block and tackle gear that was used to pull loads to a height. The treadmill crane was an improvement over the simple version. It used a large circular treadmill upon which men walked. Gears converted the horizontal circular motion into vertical turning, providing power to wind ropes around a drum and pull up heavy loads. A variation of the treadmill crane employed a capstan that men could push against, like those on sailing ships to raise anchors.

#### Weaponsmiths  (id 2290; text 22d49c7e @0xe64c)

Tradesmen who devoted a majority of their time to crafting weapons produced better swords and axes than those produced by less specialized smiths. Better quality weapons meant that an organized miltia would be more effective in their duties because less men fell out of fighting preparedness that could result from equipment problems.

#### Wheelbarrow  (id 2291; text ea0ce250 @0x5e16c)

The simple wheelbarrow, or one-wheeled hand cart, was a significant invention at a time when most people worked with their hands in an agricultural community. There was little industry in the early part of the Middle Ages. The economy was powered largely by people growing crops, herding livestock, gathering, and buildings. The wheelbarrow provided an important productivity improvement.

### Ages  (id 2136; text 77767b46 @0x2f1ae)

From the fifth century AD to the fifteenth, the progress of civilization can be loosely divided into four Ages.

#### Dark Age  (id 2180; text af3f6c08 @0x428aa)

Following the final collapse of the Western Roman Empire in the fifth century, Western Europe plunged into an extended period of barbarity, lawlessness, and economic retreat that has come to be known as the Dark Age. The infrastructure of the Romans, including public works, courts, law enforcement, education, written records, coinage, and trade, largely disappeared. Germanic invaders from north of the Rhine and Danube Rivers substituted a tribal political structure based on loyalty to local strong warriors. A gradual recovery was fostered by three main influences: exceptional leaders who stabilized large areas, the Christian Church (operating from Rome and Ireland), which preserved and spread a modicum of learning, and revitalized economies based on agriculture (especially the wool and cloth trade).

#### Feudal Age  (id 2184; text feda118b @0x61f68)

The Frankish Empire assembled by Charlemagne in the ninth century can be considered the end of the Dark Age in Europe and the beginning of the Feudal Age. Barbarian tribal groups that overran much of Western Europe were giving way to better-organized regional powers. The church in Rome was providing a unifying social fabric. Charlemagne attempted to revive learning and encouraged a new interest in the arts. His empire fractured after his death, however, and new waves of barbarians undid much of his work. Political and economic power shifted away from kings to local lords who ruled within a shifting hierarchy of vassalage. The common people worked the land to support the hierarchy of nobles and churchmen above them.

#### Castle Age  (id 2162; text d36bec0a @0x55a32)

Castles began appearing across the landscape of Europe in the ninth century as local lords sought to solidify their power. Castles protected them from neighbors and provided a safe haven from which mounted warriors could ride out and control the nearby country. Typical of the Castle Age was the conquest of Wales by Edward I of England. By placing a series of massive castles at strategic points throughout Wales, Edward accomplished his conquest with a minimum of fighting. The castles were impregnable to the scattered warriors of Wales. English soldiers inside could ride out at their leisure and control the conduct of trade, gathering of crops, and collection of taxes. The Castle Age witnessed a rise in population, economic growth, increased trade, the Crusades to the Holy Land, a new interest in the arts, the rise of knights, and the formation of great kingdoms

#### Imperial Age  (id 2211; text ef04328d @0x5ef48)

The rise of great kings and their quest for empire brought about the final segment of the Middle Ages that can be called the Imperial Age. The feudal system was being replaced by kings at the head of nations in England, France, Spain, and Scandinavia. Trade was booming and cities were growing in size and power. The Renaissance was underway in Italy and spreading across Europe. Technology and learning surpassed that of the ancient world. Firearms and other innovations brought an end to the military dominance of knights and castles. This end of the Middle Ages can be marked by several important events, including the Turkish capture of Constantinople, the discovery of the New World, trading contact by sea with Asia, and Martin Luther's Reformation.

### Miscellaneous  (id 2234; text ce0a6b1c @0x53a3e)

The Great Library holds various topics below.

#### Castles: Overview  (id 2165; text 2076344f @0xd980)

Fortifications and earthworks had been employed for defense since the Stone Age. True castles did not appear in Europe until the ninth century, however, partly in response to Viking raids and partly as a manifestation of decentralized feudal political power. From the ninth through the fifteenth century, thousands of castles were constructed throughout Europe. A 1905 census in France counted more than 10,000 castle remains in that nation alone.

During the feudal period, local nobles provided law and order, as well as protection from marauders like the Vikings. Castles were built by the nobles for protection and to provide a secure base from which local military forces could operate. The obvious defensive value of a castle obscures the fact that it was primarily an offensive instrument. It functioned as a base for professional soldiers, mainly cavalry, which controlled the nearby countryside. At a time when the centralized authority of kings was weak for a number of reasons, a network of castles and the military forces they supported provided relative political stability.

#### Castle Evolution  (id 2164; text 88d652a5 @0x33a9a)

The Castellation of Europe

Beginning in the ninth century, local strongmen began dotting the landscape of Europe with castles. These were first of simple design and construction but evolved into stone strongholds. Many of these belonged to kings or the vassals of kings, but the majority appear to have been built out of self-interest by local nobles. They were justified by barbarian threats, but the nobles employed them to establish local control. This was possible because Europe had no strategic defenses and no strong central authorities at the time.

An example of the castellation of Europe was the Poitou region of France. There were three castles there before Viking raids began in the ninth century and 39 by the eleventh century. This pattern was repeated across Europe. Castles could be built quickly. Until the appearance of cannon, castle defenders had a great advantage over any attackers.

Widespread castle construction and the maintenance of large bodies of soldiers for their defense resulted not in peace and mutual defense against invaders but incessant warfare.

The Evolution of the Castle

The earliest castles were of a type called the "motte and bailey." The motte was a broad, leveled mound of earth, typically 50 feet high. A large wooden tower was built atop the motte. Below the motte was an enclosure within a wooden palisade called the bailey. Here were placed storehouses, stock pens, and huts. Both the motte and bailey were small islands surrounded by a water-filled ditch, excavated to construct the motte. A bridge and steep narrow path connected the two parts of the castle. At a time of danger, the defensive forces withdrew into the tower if the bailey could not be held.

In the eleventh century, stone began replacing earth and wood in castle construction. The wooden tower atop the motte was replaced with a round stone fortification called a shell keep. This grew into a tower or keep. A curtain wall of stone enclosed the old bailey and the keep, and was in turn surrounded by a ditch or moat. A single fortified gate protected by a drawbridge and portcullis led into the castle. The best-known example of a basic keep-type castle is the original Tower of London, built by William the Conqueror. This large square structure stood by itself at first and was whitewashed to draw attention. Later kings improved this castle with the curtain walls and other improvements seen today.

Castle design advanced when crusaders to the East returned with news of the fortifications and siege engines they had encountered in their travels. Concentric castles were designed that enclosed a central keep within two or more rings of walls. Walls were strengthened first with square towers and then with round towers. The angled corners on square towers were easy to shear off, making the whole tower very vulnerable. Round towers were more resistant to attack. Embattlements were added at the top of walls and towers to make fighting from above more effective.

Cannon appeared in Europe in the early fourteenth century, but effective siege artillery was not used until the middle fifteenth century. Castle designs changed in response to the power of cannon. High perpendicular walls were replaced by low sloping walls. By the middle of the fifteenth century castles were in decline because of the rising power of kings. In the eleventh century William the Conqueror claimed ownership of all castles in England to get them out of the hands of nobles. By the thirteenth century it was necessary to ask a king's permission to build a castle or strengthen an existing one. Kings worked to demilitarize castles to minimize their usefulness to potential rebels.

Castles were abandoned as living quarters for nobles and fell into ruin. Fortified towns were increasingly important because the wealth of the land had shifted to the cities.

Castle Construction

Construction of a castle might take less than a year or up to 20 years to complete. For several centuries castle-building was an important industry. Renowned master masons were in high demand and gangs of castle builders moved from site to site. Towns wishing to build cathedrals had to compete for skilled workers with lords wishing to build castles.

Construction of Beaumaris Castle in North Wales began in 1295. The design was symmetrical, with no weak points. At the height of its building, it required the effort of 30 blacksmiths, 400 masons, and 2000 laborers. Laborers did most of the excavation, carrying, lifting, well-digging, and stone-breaking. This particular castle was never completed. The massive castle at Conway, built in Wales by Edward I of England, took 40 months to build.

Castle walls were masonry shells filled with stone rubble and flint mixed with mortar. Wall width ranged from 6 to 16 feet.

#### Castle Defense  (id 2163; text 4de9ed2a @0x18144)

Castle Defense

The basic principle of castle defense was to maximize the danger and exposure of any attackers while minimizing the same for defenders. A well-designed castle could be defended effectively by a small force and hold out for a long period. A stout defense allowed well-supplied defenders to hold out until the besiegers could be driven away by a relief force or until the attacker was forced to fall back by lack of supplies, disease, or losses.

Keep

The keep was a small castle often found within a large castle complex. This was a fortified building that often served as the castle lord's residence. If the outer walls fell, the defenders could withdraw into the keep for a final defense. In the case of many castles, the complex began with the keep, which was the original fortification on the site. Over time, the complex might have been expanded to include an outer wall and towers as a first line of defense for the keep.

Walls

Stone walls were fireproof and protection against arrows and other missiles. An enemy could not climb sheer walls without equipment such as ladders or siege towers. Defenders on top of the walls could shoot down or throw objects down against attackers. Attackers wholly exposed in the open and shooting up were at a great disadvantage against defenders largely protected and shooting down. The strength and protection value of castle walls was increased where possible by building on cliffs or other elevations. Gates and doors in castle walls were minimized and given heavy protection.

Towers

At the corners of and perhaps at intervals along a long wall, towers were placed as strong points. Towers extended out beyond the vertical plane of the wall face, allowing defenders in a tower to shoot along the face. From a corner tower, defenders could shoot along two different wall faces. A gate might be protected by towers on each side. Some castles began as simple towers and evolved into a greater complex of walls, an inner keep, and additional towers.

Battlements

Walls and towers were often improved to provide greater protection for defenders. A platform behind the top of the wall allowed defenders to stand and fight. Gaps were built into the upper wall so defenders could shoot out or fight while partially covered. These gaps might have wooden shutters for additional protection. Thin firing slits might be placed in the upper walls from which archers could shoot while almost completely protected.

During an assault, covered wooden platforms (called hourds) were extended out from the top of the walls or from towers. These allowed defenders to shoot directly down on enemies below the walls, or drop stones or boiling liquids on them, while being protected. Hides on top of the hourds were kept wet to prevent fire. Stone versions of hourds, called machicolations, might be built over gates or other key points.

Ditches, Moats, and Drawbridges

To accentuate the height advantage of the walls, a ditch might be dug at their base, completely around the castle. Where possible, this ditch was filled with water to form a moat. Both ditches and moats made direct assaults against walls more difficult. Armored men risked drowning if they fell into even relatively shallow water. Moats made undermining a castle's walls difficult because of the risk of the mine collapsing during construction and drowning the miners. In some cases, attackers had to first drain the moat before moving forward with an assault. Then the ditch had to be filled in places to allow siege towers or ladders to go up against the wall.

Drawbridges across a moat or ditch allowed the castle occupants to come and go when necessary. In time of danger, the drawbridge was raised, reestablishing the ditch and sealing the walls. Bridges were raised by a mechanism within the castle that was protected from the attackers.

Portcullis

A portcullis was a strong grating that slid down the walls of the castle gate passageway to block the entrance. The gate of a castle was inside a gatehouse, which was a strong point in the castle defense. The passageway of the gate might be through a tunnel in the gatehouse. The tunnel was blocked by one or more portcullises, in the middle or at the ends. The winding mechanism that raised the portcullis was in the top of the gatehouse and heavily guarded. The portcullis itself was usually a grating of heavy timbers or iron. Defenders and attackers could both shoot or stab through the grating.

Barbican

A strong castle had both an outer gate and inner gate. Between the two was an open area called the barbican. This was surrounded by walls and designed to be a trap for any attackers who got through the outside gate. Once inside the barbican, attackers could only go back out the outer gate or fight their way through the inner gate. In the meantime they would be targets for arrows and other missiles in the open.

Defenders

A relatively small number of men could guard a castle in peacetime. At night any drawbridge was raised and the portcullis was lowered, effectively locking the door. Under threat of an assault, a much larger force was needed to defend a castle.

Competent archers and crossbowmen were needed to shoot from the walls and towers at attackers making an assault or just preparing for one by attempting to drain the moat or fill the ditch. Each attacking casualty lowered the morale and fighting power of the attackers. Heavy losses from missile fire could cause the attackers to break off.

If the attackers managed to actually close for hand-to-hand fighting, a strong fighting force of swordsmen was needed to hold them off. Men were needed to throw down rocks or pour hot liquids from the hourds. Men were needed to make repairs to damaged wall sections or put out fires started by flaming missiles. An aggressive defense looked for opportunities to sortie out from the castle and raid the besieging army. A quick raid that burned a siege tower or trebuchet under construction delayed an assault and lowered the morale of the attackers.

In times of emergency, local peasants were enlisted to help with the defense. Although untrained as soldiers and not skilled usually with the bow or sword, they could help with many of the other tasks.

#### Castle Siege  (id 2166; text b8de5177 @0x43742)

Capturing Castles

Capturing or defending strongholds was a common military activity during the late Middle Ages because of the proliferation of castles and fortified towns and their strategic importance. Although a small force could hold a castle, it took a large force to take one. The attacker had to have a sufficiently large army to control the countryside around a castle, fight off any relieving force, and assault the stronghold directly or at least hold the siege tight. This was an expensive proposition.

As an army approached the castle, the locals usually withdrew inside, taking anything of value with them, especially food and weapons. If the siege was expected to be a long one, however, peasants not capable of fighting might be refused entrance to conserve food. There were many recorded instances of people being thrown out of towns under siege to preserve food. When English king Henry V besieged the city of Rouen, the defenders expelled the weak and the poor to conserve food. The English refused to allow these unfortunates through their lines. Old men, women, and children huddled between the city and the English army for months, scrabbling for scraps and dying of starvation, until surrender was negotiated.

As an army approached, the possibility of surrender and terms might be negotiated immediately, especially if the castle or town was undermanned. The attackers weighed carefully the chance of assaulting the stronghold if negotiations failed. If a quick assault was thrown back or was judged too risky, the attackers sealed off the castle and began a siege. Once siege artillery had fired at the city, the siege was officially underway. To withdraw without good reason was dishonorable and unacceptable in most cases.

A large siege was something like a social event. The fifteenth-century siege of Neuss lasted only a few months, but the attackers built up a large camp that included taverns and tennis courts. Nobles taking part in sieges made themselves comfortable, often bringing along wives and their households. Merchants and craftsmen from neighboring towns rushed forward to set up shop and provide services.

Siege Formalities

The reality of warfare during this period was that castles and towns were very rarely captured by assault. Assaults were usually an act of desperation or made much easier by acts of treachery or stealth. Unless the garrison was greatly under strength, it was just too costly in lives to assault. It was much more typical to orchestrate a siege according to the prevailing rules of warfare and honor and take the castle with relatively little loss. It would be treason for the defenders to surrender without a fight so the siege was maintained and the castle walls were battered. If the castle's owner was not inside, his deputy in charge, called a castellan or constable, could surrender the castle with honor after so many days if no relief force had appeared. Castellans often requested a contract that specified exactly what were their obligations and under what circumstances they would not be punished for surrendering.

In those rare instances where surrender was not an option or an option disdained, it was the accepted policy that little mercy was shown after a successful assault. Common soldiers and even civilians inside might be massacred and the castle or town was looted. Captured knights were kept alive, usually, and held for ransom. All attackers received a share of the spoils. Practical application of this policy was a further inducement for defenders to negotiate surrender after a reasonable period of siege. King Henry V of England took the city of Caen after a long siege in 1417. He then allowed his army to sack the city from one end to the other in payment for the defender's stout resistance. Every man in the city who was not a priest was killed. At his next stop, the castle of Bonneville, the defenders agreed to surrender the keys after seven days with no relief, even though both sides understood there was no prospect for relief.

The Krak des Chevaliers was the most famous of the Crusader castles in the Middle East and still stands impressively in modern Syria. It was defended by the Knights Hospitaller during the era of the Crusades and withstood over a dozen sieges and attacks over 130 years before falling finally to Egyptian Arabs in 1271. The story of its capture was unusual but typical in the sense that the defenders did not fight to the death.

The Arabs disdained an attack on the main gate of the Krak des Chevaliers because breaking through there led into a series of deadly narrow passages and on to a second, even stronger gate. They attacked the south wall instead by undermining the great tower at the southwest corner. This got them inside the outer curtain wall. Before attacking the even stronger central keep, however, they tried a ruse. A carrier pigeon was sent into the castle with a message from the Hospitaller's grand master, ordering the garrison to surrender. Outnumbered and with no hope of relief, the defenders accepted the command of the message, understanding it was a fake, and surrendered the great castle with honor.

Mines

The key problem to taking a castle or fortified town was overcoming the walls that prevented entry and protected the defenders. One solution to this problem was undermining a section of the wall so that it collapsed. This was only possible before castles had moats or after the moat had been drained. It was not possible to undermine when the wall was built on solid stone.

The miners dug a tunnel up to the wall and then along it under its foundation. The tunnel was supported by timber supports that gradually took on the load of the wall overhead from the earth that was dug out and removed. At a prearranged time, the timbers in the tunnel were set on fire. As the timbers burned the support for the wall overhead disappeared gradually and a section of the wall collapsed, if all went as planned. The collapsed wall created an opening for a direct assault by soldiers into the castle.

Mines were laborious and time-consuming. Defenders who became aware of the tunneling reinforced the threatened wall with a secondary wall so that the collapse did not completely open the defenses. Defenders were also known to countermine, digging their own tunnels under the walls trying to intercept the enemy tunnel. When the tunnels encountered each other, actual fighting broke out underground.

Siege

The besieging army set up positions around the castle to prevent escape or sorties by the soldiers inside. The nearby farms and villages were taken over by the besiegers. Patrols were set to bring notice of any relieving army approaching and to forage for food. The leaders of the attackers examined the situation and decided whether to simply besiege the castle or to actively prepare to attack it. If the castle was to be simply starved into surrender, the attackers concentrated on keeping the defenders caged in and preventing any relief force from lifting the siege. Choosing how best to attack a castle might involve any of the following options:

--Undermining a part of the wall.

--Selecting a wall section to breach by battering it with hurled stones (or with cannons, although these were not effective until around 1450, near the end of this period).

--Selecting a part of the ditch (and moat, if present) to fill.

--Building siege towers and ladders to scale the walls.

--Choosing a gate or other section to batter with a ram.

The speed of work on assault preparations was in proportion to the urgency for taking the castle, the prospects of surrender, and the manpower available. If the attackers had ample supplies of food, no relief was expected, and the defenders were likely to surrender after their honor had been satisfied, work on assault preparations might be little more than a show. If the attacker's supplies were short, relief was expected any day, or the defenders were obstinate, preparations might go forward day and night.

When preparations were complete, the defenders were given one last chance to surrender before the assault.

Siege Equipment

Siege equipment was used to get past the walls and other defenses of the castle so that the superior strength of the attacking army could be brought to bear against the defenders at a minimum disadvantage. Most equipment was designed to knock down or breach the walls. In addition to the simple scaling ladder, siege equipment most commonly used during the Middle Ages included the trebuchet, the mangonel, the siege tower, the battering ram, and the pavise.

Once a breach was made or a siege tower put in place, a volunteer force of soldiers led the assault. This force came to be known as the "forlorn hope," because of the casualties they were expected to take. But the successful survivors of this force were usually the most highly rewarded with promotion, titles, and loot.

The trebuchet was a large catapult powered by a heavy counterweight, usually a large box of rocks. The long throwing arm was pulled down against the mass of the counterweight and a large stone was loaded. When the arm was released, the heavy weight dropped down, pulling the throwing arm up, and flinging the large stone missile in a high arcing trajectory. Missiles thrown by this weapon plunged downward and were best used to smash the tops of towers, embattlements, and hoardings. It was difficult to damage sheer vertical walls with the trebuchet unless the missiles came down right on top of the wall. The trebuchet was assembled out of bow shot and defended against a possible sortie by the defenders seeking to burn the weapon. The trebuchet was useful for smashing wooden roofs and then setting the rubble on fire with incendiary missiles.

The mangonel was a different type of catapult powered by twisted ropes or strips of hide. A ratchet gear twisted the ropes, building up tension. When released, the ropes spun, flinging the throwing arm forward. When the arm hit a heavy restraining bar, any missile in the basket at the end of the arm was thrown forward. The restraining bar could be adjusted to change the trajectory of the missile. Mangonels had a flat trajectory, in comparison to the trebuchet, but could generate the same power. It could take a large number of mangonel shots to do any appreciable damage to a wall. The thrown missiles and pieces of the broken wall helped to fill in the ditch, however, creating rubble pile which attackers could climb.

Siege towers were moved close to the walls and then a gangplank was dropped from the tower to the top of the wall. Soldiers in the tower could then advance across the gangplank and engage the defenders in hand-to-hand combat. Such a tower was often huge. It had to be protected with wet hides to prevent being burned. It was ponderous to move because of its weight. It had to be either pushed forward or pulled forward against pulleys previously mounted on stakes near the base of the castle wall. The ground had to be prepared ahead of time, usually with a roadway of flat wooden planking on heavily packed earth to ease the tower's movement. A fighting area on top of the tower let archers shoot down into the castle as the tower approached. Soldiers mounted the stairs inside the tower once it was close. Assaults from a siege tower were never a surprise to the defender because so much preparation had to be done. The defenders took steps to build up the threatened part of the wall or prevent the gangplank from dropping. They attempted to grapple the tower as it approached and pull it onto its side. Up to the last moment of the assault, siege engines would fire on the target section of wall to disrupt the defender's preparations to receive the assault. If the first group of attackers from the tower got over, a steady stream of men would follow over the gangplank to complete the capture of the castle.

A battering ram had a large pole with an iron head that was slung inside a moveable housing and rolled up to a wall section or gate. Once up to the wall, the pole was swung back and forth against the wall. The force of the blows broke through the wooden planking of the door or stone wall, creating an opening for attack. The roof of the ram was covered with wet hides to prevent burning. Operating battering was dangerous work. Enemies above dropped large rocks, boiling water, or burning fat on the ram, attempting to destroy it or kill the men operating it. Even when a gate or drawbridge was smashed, there were usually several portcullises and the gatehouse to be fought through. At the siege of Tyre during the winter of 1111-1112, the defending Arabs came up with an ingenious defense against the ram. They threw down gappling hooks, grabbed the ram, and pulled it away from the wall. Time after time they were able to disrupt the use of the ram.

Attacking archers and crossbowmen took shelter on the ground behind large wooden shields called pavises. A narrow firing slit at the top of the pavise allowed the man behind to shoot up at the defenders. England's King Richard I, the Lionheart, received a mortal shoulder wound from a crossbow bolt when looking around the side of a pavise.

#### Feudalism: Overview  (id 2189; text 910e56a0 @0x38f00)

The predominant economic and political structure of the Middle Ages was feudalism. This system evolved in response to a breakdown in central authority and a rise in social chaos following the end of Roman rule. A hierarchy of strongmen in allegiance replaced the Roman system of emperor, senate, province, city, and town.

#### Feudalism: The Contract  (id 2185; text a267e5d9 @0x3ec9e)

Feudalism was an agreement between two nobles, one the lord and one the vassal. The vassal pledged an oath of fealty (faithfulness) to the lord and agreed to carry out duties in his behalf. The most important duties were usually military service (normally limited to 40 days per year), providing soldiers to the lord's army, and providing revenue to the lord. The lord agreed to protect the vassal with the army at his command and to provide the vassal with the means of making a living. The vassal was given control of a fief that was usually a large holding of land, but he could also be assigned the job of tax collector, coiner, customs agent, or some other responsibility that created revenue. A lord with many vassals thus had steady sources of revenue and an army. A feudal contract was made for life. A lord could take back a fief if the vassal failed in his duties. It was much harder for a vassal to leave a lord. During the early Middle Ages fiefs were not inherited, which was to the advantage of the lord. The more fiefs he had to give out, the harder his vassals would work to earn them. As the Middle Ages progressed, vassals found opportunities to make their fiefs inheritable, leaving the lords fewer fiefs to pass out as rewards.

Only nobles and knights were allowed to take the oath of fealty. In practice most nobles were both vassals and lords, fitting in somewhere between the king and the lowest knight of rank. Feudalism was never neatly organized, however. Vassals might be more powerful than lords. The dukes of Normandy, controlling much of France and all of England, were more powerful than the kings of France who were their lords. Vassals might have several lords, causing problems when different lords wanted the vassal to provide a service. The senior lord, or liege lord, was usually given preference. Nobles also discovered that if they were strong enough they could ignore the rules of feudalism and attack neighbors to get what they wanted. Such private wars were endemic throughout the late Middle Ages.

#### Feudalism: The Manor  (id 2188; text 2c68dff6 @0xffe4)

The most common fief was a land holding called a manor. During the Middle Ages nine families worked on a manor producing food to feed themselves and provide food for a tenth family to do something else. (In the modern United States, the relationship is perhaps 100 to 1 in the other direction.)

A typical manor was a great house or castle, surrounded by fields, cottages, pastures, and woodlands. The manor was largely self-sufficient. Surpluses of a few commodities were traded with other manors for commodities in shortage. As the Middle Ages continued and the markets of towns grew, manors became more specialized because they were more efficient at producing only a few commodities. Some manors specialized in cheese, pigs, wine, grain, or vegetables, for example.

The lord of the manor (landlord) occupied the manor house or castle with his family, servants, and retainers. Retainers were usually knights and professional soldiers on hand to provide defense and be ready to fulfill any feudal military obligations to a senior lord. The larger the manor, the greater the number of retainers.

The population of a manor consisted mainly of peasants (nonnoble and nonprofessional). The farmhands were mostly serfs who spent up to half of their week working the lord's lands in return for his protection. Each serf family owned several rows in each of the manor's fields from which it obtained a living. Serfs were not slaves, but they were not free either. They could not marry, change jobs, or leave the manor without the lord's permission. But a serf had some rights, unlike a slave. His position was hereditary and passed down in his family. His land could not be taken so long as he fulfilled his obligations. While the relationship between vassal and lord seems comparable to serf and landlord, a clear distinction was made in the Middle Ages between an honorable contract to provide military service versus mere manual labor.

Farming technology gradually changed the lives of serfs as the Middle Ages progressed. Food production increased and surpluses were sold, providing serfs with the money to buy their freedom. By the end of the period, there were few serfs in western Europe.

#### Feudalism: Knights  (id 2187; text 68aa791f @0x25992)

The Rise of Knights

By the time of Charlemagne, mounted warriors had become the elite military units of the Franks and this innovation spread across Europe. Fighting from a horse was most glorious because the mounted man rode into battle, moved quickly, and trampled down lower-class enemies on foot. When cavalry faced cavalry, the charge at speed and resulting violent contact was exhilarating. Fighting while mounted was most prestigious because of the high cost of horses, weapons, and armor. Only wealthy individuals, or the retainers of the wealthy, could fight mounted.

Kings of the late Dark Ages had little money with which to pay for large contingents of expensive cavalry. Warriors were made vassals and given fiefs of land. They were expected to use their profits from the land to pay for horses and equipment. In most cases, vassals also supported groups of professional soldiers. At a time when central authority was weak and communications poor, the vassal, aided by his retainers, was responsible for law and order within the fief. In return for his fief, the vassal agreed to provide military service to his lord. In this way, high lords and kings were able to raise armies when desired. The elites of these armies were the mounted vassals.

As the Middle Ages progressed, the elite mounted warriors of western Europe became known as knights. A code of behavior evolved, called chivalry, which detailed how they should conduct themselves. They were obsessed with honor, both at war and at peace, although mainly when dealing with their peers, not the commoners and peasants who constituted the bulk of the population. Knights became the ruling class, controlling the land from which all wealth derived. The aristocrats were noble originally because of their status and prestige as the supreme warriors in a violent world. Later their status and prestige were based mainly on heredity, and the importance of being a warrior declined.

Chivalry

When first used, the term "chivalry" meant horsemanship. The warrior elite of the Middle Ages distinguished themselves from the peasants and clergy and each other by their skill as horsemen and warriors. Fast and strong horses, beautiful and efficient weapons, and well-made armor were the status symbols of the day.

By the twelfth century, chivalry had come to mean an entire way of life. The basic rules of the chivalric code were the following:

*  Protect women and the weak.

*  Champion justice against injustice and evil.

*  Love the homeland.

*  Defend the Church, even at the risk of death.

In practice, knights and aristocrats ignored the code of chivalry when it suited them. Feuds between nobles and fights over land took precedent over any code. The Germanic tribal custom that called for a chieftain's property to be split among his sons, rather than pass to the eldest, often triggered wars among brothers for the spoils. An example of this was the conflict between Charlemagne's grandsons. The Middle Ages were plagued with such civil wars in which the big losers were usually the peasants.

In the late Middle Ages, kings created orders of chivalry, which were exclusive organizations of high-ranking knights that swore allegiance to their king and each other. Becoming a member of chivalric order was extremely prestigious, marking a man as one of the most important of the realm. In 1347 during the Hundred Years War, Edward III of England founded the Order of the Garter, still in existence today. This order consisted of the 25 highest-ranking knights of England and was founded to ensure their loyalty to the king and dedication to victory in the war.

The Order of the Golden Fleece was established by Philip the Good of Burgundy in 1430 and became the richest and most powerful order in Europe. Louis XI of France established the Order of St. Michael to control his most important nobles. The Orders of Calatrava, Santiago, and Alcantara were founded to drive the Moors out of Spain. They were united under Ferdinand of Aragon, whose marriage to Isabella of Castile set the foundation for a single Spanish kingdom. He eventually became master of the three orders, although they remained separate.

Becoming a Knight

At the age of 7 or 8, boys of the noble class were sent to live with a great lord as a page. Pages learned basic social skills from the women of the lord's household and began basic training in the use of weapons and horsemanship. Around the age of 14 the youth became a squire, a knight in training. Squires were assigned to a knight who continued the youth's education. The squire was a general companion and servant to the knight. The duties of the squire included polishing armor and weapons (prone to rust), helping his knight dress and undress, looking after his belongings, and even sleeping across his doorway as a guard.

At tournaments and in battle, the squire assisted his knight as needed. He brought up replacement weapons and horses, treated wounds, brought a wounded knight out of danger, or made sure of a decent burial if needed. In many cases the squire went into battle with his knight and fought at his side. A knight avoided fighting a squire on the other side, if possible, seeking instead a knight of rank similar to or higher than his own. Squires, on the other hand, sought to engage enemy knights, seeking to gain glory by killing or capturing an enemy knight of high rank.

In addition to martial training, squires built up their strength through games, learned to at least read, if not write, and studied music, dancing, and singing.

By the age of 21, a squire was eligible to become a knight. Suitable candidates were "knighted" by a lord or other knight of high standing. The ceremony for becoming a knight was simple at first, usually being "dubbed" on the shoulder with a sword and then buckling on a sword belt. The ceremony grew more elaborate and the Church added to the rite. Candidates bathed, cut their hair close, and stayed up all night in a vigil of prayer. In the morning the candidate received the sword and spurs of a knight.

Knighthood was usually attainable only for those who possessed the land or income necessary to meet the responsibilities of the rank. Important lords and bishops could support a sizable contingent of knights, however, and many found employment in these circumstances. Squires who fought particularly well might also gain the recognition of a great lord during battle and be knighted on the field.

Tournaments

Mock battles between knights, called tournaments, began in the tenth century and were immediately condemned by the second Council of Letran, under Pope Innocentius II, and the kings of Europe who objected to the injuries and deaths of knights in what they considered frivolous activity. Tournaments flourished, however, and became an integral part of a knight's life.

Tournaments began as simple contests between individual knights but grew more elaborate through the centuries. They became important social events that would attract patrons and contestants from great distances. Special lists (tournament grounds) were erected with stands for spectators and pavilions for combatants. Knights continued to compete as individuals but also in teams. They dueled against each other using a variety of weapons and held mock mêlée battles with many knights on a side. Jousts, or tilts, involving two charging knights fighting with lances, became the premier event. Knights competed like modern-day athletes for prizes, prestige, and the eyes of the ladies who filled the stands.

So many men were being killed in tournaments by the thirteenth century, that leaders, including the pope, became alarmed. Sixty knights died in a 1240 tournament held in Cologne, for example. The pope wanted as many knights as possible to fight on the Crusades in the Holy Land, rather than be killed in tournaments. Weapons were blunted and rules attempted to reduce the incidence of injury, but serious and fatal injuries occurred. Henry II of France was mortally wounded, for example, in a joust at a tournament held to celebrate his daughter's wedding.

Challenges were usually issued for a friendly contest, but grudges between two enemies might be settled in a fight to the death. Tournament losers were captured and paid a ransom to the victors in horses, weapons, and armor to obtain their release. Heralds kept track of tournament records, like modern baseball box scores. A low-ranking knight could amass wealth through prizes and attract a wealthy wife.

Military Orders

During the Crusades military orders of knights were created to support the Christian goals of the movement. They became the fiercest of the Crusaders and the most hated enemies of the Arabs. These orders carried on after the Crusades in Palestine ended in failure.

The first of these orders were the Knights of the Temple, or the Templars, founded in 1108 to protect the Holy Sepulcher in Jerusalem. The Templars wore a white surcoat supplanted with a red cross and took the same vows as a Benedictine monk-poverty, chastity, and obedience. The Templars were among the bravest defenders of the Holy Land. They were the last Crusaders to leave the Holy Land. In the following years they grew wealthy from donations and by lending money at interest, attracting the envy and distrust of kings. In 1307 King Philip IV of France accused them of many crimes, including heresy, arrested them, and confiscated their lands. Other European leaders followed his lead and the Templars were destroyed.

The Knights of St. John of Jerusalem, or the Hospitallers, were set up originally to tend to sick and poor pilgrims visiting the Holy Sepulcher. They converted shortly into a military order. They wore a red surcoat with a white cross and also took the vows of St. Benedict. The Hospitallers set a high standard and did not allow their order to become rich and indolent. When forced out of the Holy Land following the surrender of their great castle, the Krak des Chevaliers, they retreated to the island of Rhodes, which they defended for many years. Driven from Rhodes by the Turks they took up residence on Malta.

The third great military order was the Teutonic Knights, founded in 1190 to protect German pilgrims traveling to the Holy Land. Before the end of the Crusades they had turned their efforts toward converting the heathens in Prussia and in the Baltic States.

Heraldry

To distinguish knights on the battlefield, a system of badges called heraldry was developed. A special badge was designed for each nobleman to be shown on his shield, surcoat, flags, and seal. A surcoat decorated with a knight's badge became known as a coat-of-arms and this term came to describe the badges themselves. An independent organization known as the College of Heralds designed the individual badges and ensured that each was unique. Badges were recorded by the heralds in special books under their care.

Coats-of-arms were handed down from one generation to the next and would be modified by marriage. Certain designs were reserved for royalty in different countries. By the late Middle Ages towns, guilds, and even prominent nonnoble townsmen were granted coats-of-arms.

On the battlefield, combatants used coats-of-arms to distinguish friend and foe and to choose a worthy opponent in a mêlée. Heralds made lists of knights about to fight based on their badges. Heralds were also considered neutrals and would act as intermediaries between two armies. In this manner they might pass messages between the defenders of a castle or town and its besiegers. After a battle, heralds identified the dead by their coats-of-arms.

#### Feudalism: Decline  (id 2186; text 177e700f @0x5ba8)

The Decline of Feudalism

Political Changes

By the beginning of the late Middle Ages, western Europe had been divided into feudal holdings of various sizes. Kings atop feudal hierarchies did not exercise a strong central authority and nations existed as cultural groups, not political entities. By the end of the late Middle Ages, strong central authority controlled England, Spain, Portugal, and France. Political power in those areas had been wrested away from the local feudal lords.

William the Conqueror established the first of the strong European monarchies after winning the throne of England in 1066. Following his victory at Hastings and five more years of fighting to break remaining resistance, he began taking steps to consolidate his power. He kept one-sixth of England as royal land. Half of the rest was given as fiefs to Norman barons who were his direct vassals. He gave one-quarter of the land to the Church and the remainder was divided among the Anglo-Saxons. The entire feudal hierarchy was forced to swear fealty to him as liege lord. He claimed ownership of all castles, prohibited wars between lords, and made royal coinage the only legal money. These were important first steps in the decline of feudalism, although they could not always be enforced, especially by later kings of lesser ability than William.

In the twelfth century, England's King Henry II created the chancery and exchequer, the beginnings of a civil service. The chancery kept records of laws and royal transactions; the exchequer was the treasury. Both offices were not hereditary, making it easy to remove unwanted officials. The staffs of the new civil service were paid a salary rather than given a fief, making them dependent only on the king.

In 1215 the unpopular King John of England was forced to sign the Magna Carta, a feudal document that made the king subject to the laws of the land and required that the barons have a voice in the king's decision through a Great Council. Wording of the Magna Carta led to important interpretations in later centuries, including the concept of "no taxation without representation." When a later English king ignored the Magna Carta, the barons seized power in 1264 and ruled temporarily through an expanded Great Council called the Parliament. The new Parliament included not only the barons and high-ranking churchmen but also representatives from the large towns.

Although this parliamentary government was short-lived (15 months), Parliament itself could not be suppressed or ignored. From this period on, only Parliament could repeal laws it had passed. No taxes could be imposed without its approval. When kings needed money in the short term (during the Hundred Years War, for example) they were often forced by Parliament to concede more power in exchange. Parliament and the civil service continued to grow in importance, and they proved capable of running the country, regardless of the current king's ability or any temporary rebellion by the nobility.

While the king, civil service, and Parliament were pushing down on the power of barons from above, pressure was also rising from the bottom of the feudal hierarchy. Several factors worked toward freeing the serfs from their contracts with the lords, including increasing town populations, cessation of barbarian raids, and a fearful plague that struck Europe in the fourteenth century. 

The Black Death

The plague that became known as the Black Death struck Europe suddenly and with devastating effect in the middle fourteenth century. It moved west from Central Asia, appearing in the Black Sea area in 1346. It spread southwest into the Mediterranean and then up and around the North Atlantic Coast and into the Baltic. By 1348 it was in Spain and Portugal, by 1349 in England and Ireland, by 1351 in Sweden, and by 1353 in the Baltic States and Russia. Only remote and sparsely populated areas were spared. Between a third and a half of the population of Europe, the Middle East, North Africa, and India died, based on modern estimates of the loss.

The Black Plague was probably a variety of the bubonic plague, a bacterial infection still encountered today and still dangerous. The bacteria were carried in the saliva of fleas that had sucked the blood of infected rats. The fleas jumped to human hosts when infected rats died and the bacteria spread rapidly in the human blood stream. The plague took its name from its most hideous symptom-large black and painful swellings that oozed blood and pus. Victims developed a high fever and became delirious. Most died within 48 hours, but a small minority were able to fight off the infection and survive.

Entire towns were depopulated and the social relation between serf and lord fell apart. People who could farm or make things were valuable. The move to cities accelerated once the plague had passed.

#### Medieval Armies: Overview  (id 2143; text 38d6910b @0x12992)

The first medieval armies were tribal war bands carried over from ancient times. These evolved into feudal armies made up of a lord's vassals and their respective retainers. Fief holders were required to provide a period of military service each year. This began as weeks or months of service by the vassal accompanied by professional soldiers he retained personally. The armies of later kings and wealthy lords consisted of a higher proportion of professionals and mercenaries. Late in the period, vassals sent money instead of actually serving in armies, and this "martial tax" helped kings to support armies year-round.

Service in feudal armies was a matter of duty and honor for the knights. In a warrior society, knights lived for the opportunity to fight. Success in battle was the main path to recognition and wealth. For professional soldiers, often the sons of the aristocracy left with little when the eldest began inheriting everything, fighting was a job. It was duty for peasants also, when they were called up, but certainly not an honor.

By the fourteenth and fifteenth centuries, many commoners joined the ranks for pay that was often much better than that for more peaceful employment. A strong attraction for a commoner to become a soldier was the prospect of loot. Tribal warriors stayed loyal to their warrior chief and fought for him so long as he provided them with a living and loot. These ideals of the war band carried over into the feudal age. Low-ranking knights and professional foot soldiers longed for the opportunity to take part in the assault against a rich town or castle because strongholds that resisted were traditionally looted. A soldier could gather up many times his year's pay during the sack of a city. Pitched battles also offered opportunities for gain. The armor and weapons of the dead could be sold and captured knights could be ransomed.

#### Medieval Armies: Organization  (id 2142; text 5f62a6c5 @0x1eca6)

Organization

The organization of feudal armies was kept simple in comparison to the large national armies of more modern time. There were no permanent regiments, divisions, or corps until the very end of the age. When a feudal army was summoned, each vassal traveled to the meeting point with any knights, archers, and footmen that he was required to bring. At the meeting point, the contingents would be reassembled by role. The knights and their squires kept and marched together, as did the archers and footmen.

Special units, such as engineers and the operators of siege artillery, were usually professionals hired for the campaign. Christian mercenaries, for example, operated the artillery employed by the Turks against Constantinople.

Being a mercenary soldier was a respected profession in the late Middle Ages. Warrior entrepreneurs formed mercenary companies that allowed a rich lord or city to hire a ready-made competent fighting force. Mercenary companies existed that were all of one skill. For example, 2000 Genoese crossbowmen served in the French army at the Battle of Crécy in 1346. Other mercenary companies were mixed forces of all arms. These were often described in terms of the number of lances they contained. Each lance represented a mounted man-at-arms plus additional mounted, foot, and missile troops. A company of 100 lances represented several hundred fighting men. This system was the origin of the word "freelance."

Command hierarchy within a feudal army was flat. Not much maneuvering was anticipated so there was little provision of large staffs to support the commander and pass orders.

In 1439 Charles VII of France raised Royal Ordinance Companies. These companies were filled with either knights or infantry and were paid from tax revenues. Each company had a fixed complement of men; their armor and weapons were chosen by the king rather than left to personal choice. This was the beginning of modern standing armies in the West.

Supply

There was little provision for food and medical supplies. Medieval armies lived off the land, to the detriment of everyone residing in an area they occupied or passed through. Having a friendly army march through was no better than having the enemy pass. Medieval armies did not linger in one area for long because local supplies of food and forage were quickly exhausted. This was a particular problem during sieges. If an army laying siege did not make arrangements to have food and supplies brought in, it might have to lift its siege to avoid starvation long before the defenders had to surrender.

Sanitation was also a problem when an army stayed in one place. A medieval army brought along many animals, in addition to the horses of the knights, and sewage problems led to dysentery. Feudal armies tended to waste away to disease and desertion. During his campaign in France, Henry V of England lost an estimated 15 percent of his army to disease at the siege of Harfleur and more on the march leading up to Agincourt. At the battle itself, he lost only 5 percent. Henry V died of disease related to poor sanitation at another siege.

Deployment for Battle

Most battles were set-piece affairs where the two sides arranged themselves before the fighting began. Campaigns of maneuver and meeting engagements were rare.

Prior to battle, commanders divided their forces into contingents with specific tasks in mind for each. The first separation might be into foot soldiers, archers, and cavalry. These groups might be divided further into groups to be given individual missions or to be held in reserve. A commander might arrange several "battles" or "divisions" of knights, for example. These could be launched individually as desired or held in reserve. Archers might be deployed in front of the army with blocks of infantry in support. Once the army had been arranged, the only major decisions were when to send in the prearranged pieces. There was little provision for pulling back, reforming, or rearranging once the fighting started. A force of knights, for example, could rarely be used more than once. After they had been committed to action, they were usually reinforced or withdrawn. A full charge by heavy cavalry caused such disruption, lost equipment, and loss of horses that the force was essentially spent. The Norman knights at Hastings were reformed for further attacks, but they did not launch a full charge because they could not penetrate the Saxon shield-wall.

Superior commanders made use of the terrain to their advantage and conducted reconnaissance to evaluate the enemy's strength and weaknesses.

Ransom

The ultimate rewards from successful battle included honors and grants of fiefs. The proximate rewards included booty from looting bodies, ransacking captured towns and castles, selling the armor and weapons of the dead, and ransoming high-ranking prisoners. Knights were expected to pay ransoms to save their lives. One of the highest recorded ransoms was more than US $20 million paid to a German prince for the release of Richard I of England, captured during his return from the Crusades.

At Agincourt the English were holding a large group of French knights at the rear for ransom. During the battle, a French contingent raided toward the rear of the English and briefly panicked Henry V. He ordered the execution of the held French knights to prevent their release, thereby forgoing a fortune in ransoms.

The capture of knights was recorded by heralds who kept a tally of which soldiers were responsible and thereby due the bulk of the ransom. The heralds then notified the prisoner's family, arranged the ransom payment, and obtained the prisoner's release.

The popularity of ransoms seems remarkably civil but masks a darker story. Low-ranking prisoners of no value might be killed out-of-hand to eliminate the problem of guarding and feeding them.

#### Medieval Armies: Strategy  (id 2144; text 57523d25 @0x1be10)

Medieval military strategy was concerned with control of the economic basis for wealth and, thus, the ability to put armies in the field. At the start of the era this meant primarily ravaging or defending the countryside because all wealth originated in the fields and pastures. As the age progressed, towns became important control points as centers of wealth from trade and manufacturing.

Holding and taking castles was a key element of war because they defended the farmland. The warrior occupants of the castle controlled the neighborhood. As towns grew they were fortified also. Defending and taking them gradually became more important than fighting for castles.

Field armies maneuvered to take the key fortified points and ravage the countryside, or to prevent the enemy from conducting such a campaign. Pitched battles were fought to end the destruction of enemy invasions. The Battle of Hastings in 1066, for example, was fought by the Anglo-Saxons to stop an invasion by the Normans. The Anglo-Saxons lost and the Normans under William spent the next several years establishing control of England in a campaign of conquest. The Battle of Lechfield in 955 was fought between the Germans and Magyar raiders from the East. The decisive victory of the Germans under Otto I brought an end to further Magyar invasions. The defeat of the Moors in 732 by Charles Martel ended Muslim raids and expansion out of Spain.

The battles of Crécy, Poitiers, and Agincourt, all fought during the Hundred Years War between the English and French, were all attempts by the French to stop English incursions. The French lost all three battles and the English raids carried on. In this case, however, the raids did not establish permanent control for the English and the French eventually won the war.

The Crusades were attempts to take and hold key strong points in the Holy Land from which control of the area could be maintained. Battles in the Crusades were fought to break the control of one side or the other. The victory at Hattin in 1187 by the Saracens under Saladin made possible the recapture of Jerusalem.

#### Medieval Armies: Tactics  (id 2145; text e392d149 @0x580c2)

Battle Tactics

Medieval battles evolved slowly from clashes of poorly organized war bands into battles where tactics and maneuvers were employed. Part of this evolution was in response to the development of different types of soldiers and weapons and learning how to use these. The early armies of the Dark Ages were mobs of foot soldiers. With the rise of heavy cavalry, the best armies became mobs of knights. Foot soldiers were brought along to devastate farmlands and do the heavy work in sieges. In battle, however, foot soldiers were at risk from both sides as the knights sought to engage their enemies in single combat. This was mainly true of foot soldiers early in the period who were feudal levies and untrained peasants. Archers were useful in sieges as well, but also at risk of being rundown on the battlefield.

By the late 1400's commanders were making better progress in disciplining their knights and getting their armies to work as a team. In the English army, knights gave their grudging respect to the longbowmen after the archers demonstrated their value on so many battlefields. Discipline improved also as more and more knights fought for pay and less for honor and glory. Mercenary soldiers in Italy became well known for long campaigns during which no appreciable blood was spilt. By that time soldiers of all ranks were assets not to be discarded lightly. Feudal armies seeking glory evolved into professional armies more interested in living to spend their pay.

Cavalry Tactics

Cavalry was divided typically into three groups, or divisions, to be sent into battle one after another. The first wave would either break through or disrupt the enemy so that the second or third wave could break through. Once the enemy was running, the real killing and capturing could take place.

In practice, knights followed personal agendas to the detriment of any commander's plan. The knights were interested primarily in honor and glory and jockeyed for positions in the first rank of the first division. Overall victory on the field was a secondary concern to personal glory. In battle after battle, the knights charged as soon as they saw the enemy, dissolving any plan.

Commanders dismounted their knights on occasion as a way to better control them. This was a popular option with the smaller army that had little hope in a contest of charges. Dismounted knights bolstered the fighting power and morale of common foot troops. The dismounted knights and other foot soldiers fought from behind stakes or other battlefield constructions designed to minimize the impact of cavalry charges.

An example of undisciplined behavior by knights was the Battle of Crécy in 1346. The French army greatly outnumbered the English (40,000 to 10,000), having many more mounted knights. The English divided into three groups of longbowmen protected by stakes driven into the ground. Between the three groups were two groups of dismounted knights. A third group of dismounted knights was held in reserve. Genoese mercenary crossbowmen were sent out by the French king to shoot into the dismounted English army while he tried to organize his knights into three divisions. The crossbows had gotten wet, however, and were ineffective. The French knights ignored their king's efforts at organization as soon as they saw the enemy and worked themselves into a frenzy, shouting, "Kill! Kill!" over and over. Impatient with the Genoese, the French king ordered his knights forward and they trampled down the crossbowmen in their way. Although the fighting went on all day, the dismounted English knights and longbowmen (who had kept their bowstrings dry) defeated the mounted French who fought as an undisciplined mob.

By the end of the Middle Ages, heavy cavalry had been reduced to roughly equal value on the battlefield in comparison to missile and foot troops. By this time, the futility of charging well-emplaced and disciplined infantry was well understood. The rules had changed. Stakes, horse traps, and trenches were routinely employed by armies to protect against cavalry charges. Charges against massed ranks of pikemen and archers/gunners left only a pile of broken horses and men. Knights were forced to fight on foot or wait for the right opportunity to charge. Devastating charges were still possible, but only when the enemy was in flight, disorganized, or out from behind his temporary battlefield defenses.

Missile Troop Tactics

For most of this era missile troops were archers using one of several types of bow. At first this was the short bow, then the crossbow and longbow. Archers had the advantage of being able to kill and wound enemies at range without joining in hand-to-hand combat. The value of these troops was well known in ancient times, but the lessons were temporarily lost in the Dark Ages. The land-controlling warrior knights were supreme in the early Middle Ages and their code demanded hand-to-hand combat with a worthy enemy. Killing with arrows at a distance was dishonorable to the knights so the ruling class did little to develop this weapon and use it effectively.

It became apparent gradually, however, that archers were effective and very useful, both in sieges and in battle. More and more armies made room for them, if grudgingly. The decisive victory of William I at Hastings in 1066 may have been won by archery, although his knights traditionally get the most credit. The Anglo-Saxons held a hillside and were so packed into their shield-wall that the Norman knights had great difficulty penetrating. The fighting flowed back and forth all day. The Anglo-Saxons ventured out of their shield-wall, partly to get at the Norman archers. When the Anglo-Saxons came out, they were easily run down. For some time it seemed that the Normans must fail, but many believe that Norman archery was winning the battle. A lucky shot mortally wounded Harold, the Anglo-Saxon king, and the battle ended soon thereafter.

Foot archers fought in massed formations of hundreds or even thousands of men. When within a hundred yards of the enemy, both crossbow and longbow shots could penetrate armor. At this range, archers shot at individual targets. It was maddening for the enemy to take this damage, especially if they could not respond. In the ideal situation, the archers disrupted the enemy formation by shooting into it for some time. The enemy might be safe from cavalry behind stakes, but it could not block all the arrows or bolts coming in. If the enemy left its protection and charged the archers, friendly heavy cavalry would respond, hopefully in time to save the archers. If the enemy formation just stood its ground, it might waver eventually to the point that cavalry could charge effectively.

Archers were actively encouraged and subsidized in England because the English were at a population disadvantage when waging war on the mainland. When the English learned how to use large contingents of bowmen, they began winning battles, even though they were usually outnumbered. The English developed the arrow barrage, taking advantage of the range of the longbow. Instead of firing at individual targets, the longbowmen fired into the area occupied by the enemy. Firing up to 6 shots a minute, 3000 longbowmen could put 18,000 arrows into a massed enemy formation. The effect of this barrage upon horses and men was devastating. French knights in the Hundred Years War spoke of the sky being black with arrows and of the noise of these missiles in flight.

Crossbowmen became prominent in mainland armies, especially in the militia and professional forces raised by towns. With a minimum of training, a crossbowmen became an effective soldier.

By the fourteenth century the first primitive handguns were appearing on the battlefield. When these worked, they were even more powerful than bows.

The difficulty in using archers was protecting them while they shot. To be effective they had to be fairly close to the enemy. English longbowmen carried stakes onto the battlefield that they pounded into the ground with mallets in front of the spot from which they wished to shoot. These stakes gave them some protection from enemy cavalry. They relied on their firepower to fight off enemy archers. They were at a disadvantage if attacked by enemy foot soldiers. Crossbowmen carried a large pavise shield into battle. This came with supports and could be set up in walls, from behind which the men could shoot.

By the end of the era, crossbowmen and pikemen were working together in combined formations. The pikes kept enemy hand-to-hand troops away while the missile troops (crossbowmen or handgunners) fired into the enemy formations. These mixed formations learned how to move and actually attack. Enemy cavalry had to withdraw in the face of a disciplined mixed force of pikemen and crossbowmen/gunners. If the enemy could not respond with missiles and pikes of their own, the battle was probably lost.

Infantry Tactics

The tactic of foot soldiers in the Dark Ages was simply to close with the enemy and start chopping. The Franks threw their axes just before closing to disrupt the enemy. Warriors relied on strength and ferocity to win.

The rise of knights put infantry into a temporary eclipse on the battlefield, mainly because disciplined and well-trained infantry did not exist. The foot soldiers of early medieval armies were mainly peasants who were poorly armed and trained.

The Saxons and Vikings developed a defensive posture called the shield-wall. The men stood adjacent and held their long shields together to form a barrier. This helped to protect them from archers and cavalry, both of which their armies lacked.

Infantry underwent a revival in those areas that did not have the resources to field armies of heavy cavalry-hilly countries like Scotland and Switzerland and in the rising towns. Out of necessity, these two sectors found ways to field effective armies that contained little or no cavalry. Both groups discovered that horses would not charge into a barrier of bristling stakes or spear points. A disciplined force of spearmen could stop the elite heavy cavalry of the richer nations and lords, for a fraction of the cost of a heavy cavalry force.

The schiltron formation was a circle of spearmen that the Scots began using during their wars for independence around the end of the thirteenth century. They learned that the schiltron was an effective defensive formation. Robert Bruce offered battle to the English knights only in swampy terrain that greatly impeded the heavy cavalry charge.

The Swiss became renowned for fighting with pikes. They essentially revived the Greek phalanx and became very proficient at fighting with the long pole arms. They formed a square of pikemen. The outer four ranks held their pikes nearly level, pointing slightly down. This was an effective barrier against cavalry. The rear ranks used bladed pole arms to attack enemies that closed with the formation. The Swiss drilled to the point that they could move in formation relatively quickly. They turned a defensive formation into an effective attacking formation also.

The response to massed pikemen was artillery that plowed through the ranks of dense formations. The Spanish appear to have first done this effectively. The Spanish also fought the pikemen effectively with sword and buckler men. These were lightly armed men who could get in among the pikes and fight effectively with short swords. Their buckler was a small and handy shield. At the end of the Middle Ages, the Spanish also first experimented with the combination of pikemen, swordsmen, and handgunners in the same formation. This was an effective force that could take on all arms in varying terrain, on both defense and attack. At the end of this era the Spanish were the most effective fighting force in Europe.

#### Medieval Weapons: Overview  (id 2289; text f7fcf493 @0x60926)

For most of the Middle Ages, the technology of weapons was little changed from that of the ancient world, remaining primarily variants of the club, knife, spear, axe, and arrow. An important innovation was the heavy mounted horseman using the lance. The mounted knight was significantly more potent than any cavalry of the ancient world. The closest ancient equivalent may have been the Companion cavalry of Alexander the Great.

By the tenth century Europe had bypassed the ancients in most areas, including weaponry. The evolution of the heavy horseman triggered corresponding innovation to defend against him. This resulted in new pole arms to ward off or engage knights.

The longbow and crossbow were innovations in the West. The crossbow was known to the ancient Chinese, however.

The revolutionary technology of the Middle Ages was the development of gunpowder weapons, both cannons and hand weapons, discussed later.

#### Medieval Weapons: Cavalry  (id 2285; text 962bf650 @0x3998a)

Since the first appearance of cavalry around 1000 BC, mounted troops have fulfilled several important roles in battle. They acted as scouts, skirmishers, a shock force for mêlée combat, a rear guard, and the pursuit of a retreating enemy. Cavalry were divided into several different categories depending on equipment and training, and some categories were better suited for certain roles than others. Light cavalry wore little or no armor and was best suited for scouting, skirmishing, and acting as a rear guard. Heavy cavalry wore armor and was better suited for use as a shock force that charged the enemy. All types of cavalry excelled at pursuit.

Knights of the Middle Ages were heavy cavalry, and the code of chivalry emphasized their role as shock troops charging enemy cavalry and infantry. From the thirteenth century on, the term man-at-arms was used to describe armored warriors fighting on horse and on foot. The new term applied to knights as well as squires, gentry, and professional soldiers.

The advantages of knights in battle were speed, intimidation, power, and height. As the Middle Ages progressed, the equipment of knights improved to enhance these advantages.

Weapons

The spear, and later the larger lance, was the weapon with which cavalry opened a battle. It was ideal for stabbing opponents on foot, especially those in flight. The presentation of the spear in front of a mounted horseman added greatly to the intimidation caused by an approaching charge. Much of the force of the horse could be transmitted through the spear point at the moment of impact. The charging knight became a thundering missile.

Historians disagree on the importance of the stirrup to the rise of knights. The stirrup first appeared in Asia and reached Europe in the eighth century. Some believe that it was critical to the rise of knights because it allowed the rider to brace himself and his lance, thereby transmitting the entire force of the charging horse through the lance point. No one argues with the advantage of this force multiplication, but others suggest that the high saddle developed in Roman times allowed riders to transmit this power before the stirrup appeared. The Bayeux Tapestry, which depicts William's conquest of England in 1066, shows the highly regarded Norman knights using their spears mainly as overhand stabbing or throwing spears, not as couched lances. By this time the stirrup had been known in Europe for at least two centuries. For the remainder of the Middle Ages, the mounted charge by knights holding couched lances was the epitome of combats for knights. It was not always the correct tactic, however.

The initial charge by knights often resulted in the loss of spears or lances, or the charge ended in a general mêlée. In either case, knights switched to another weapon. This was usually their sword. The cavalry sword evolved into the saber, a wide, heavy blade that a man standing in his stirrups could swing down with tremendous force on the head and upper body of opponents. Swords were the weapons that knights prized most highly because they could be carried on the person, prominently displayed, and personalized. They were the most common weapons for hand-to-hand combat between knights. Good swords were also expensive, so ownership was another distinction of the nobility.

Other choices of mêlée weapon included the hammer and mace (evolutions of the club), the axe, and the flail. Hammers and maces were popular with fighting churchmen and warrior monks trying to obey the letter of the Bible's admonition about shedding blood, which edged weapons were prone to do.

Under no circumstances did knights use missile weapons of any kind. Killing an opponent at range with an arrow, bolt, or bullet was considered dishonorable. Knights fought worthy foes of the same rank when possible and killed face to face or not at all.

Armor

Chain mail armor was worn by the late Romans and by some of the invading Germanic tribes, including the Goths. Chain mail remained popular with the nobility of medieval Europe until more protective plate armor came into use in the thirteenth century. The change was made in part because an arrow or sharp sword point could pierce chain mail. A cloth tunic, called a surcoat, was worn over the chain mail, especially during the Crusades to reflect the sun.

Helmets also evolved from simple conical designs, to large metal buckets, to large sculpted pieces designed to deflect arrows. Later, helmets could be bolted to the armor worn on the body.

Full suits of armor weighing up to 60 pounds appeared in the fourteenth century. Plate armor was well designed and knights retained a surprising amount of agility. An armored knight on the ground was not helpless and could easily stand up. There are accounts and depictions of armored men doing handstands and other gymnastics in lighter moments. Later suits put increased emphasis on deflecting missiles and reinforced areas most exposed to blows. Elaborate full suits of engraved plate armor appeared late during the age and were more ceremonial and prestigious than practical.

Armor was a large expense for a knight who equipped himself and a squire. An important lord had to provide armor for many knights. The making of armor was an important business, and a large market in used armor developed during the Middle Ages. Common soldiers on the victorious side of a battle could make a substantial sum by stripping dead knights of their armor and selling it.

Horses

Knights took special pride in their horses, which were bred for speed and strength. They required extensive training, as well, to be manageable during a charge and mêlée. Horses were trained to charge with minimal guidance, freeing the knight to hold his shield and lance. Historians disagree as to whether the horses of knights were the heavy horse thought necessary to carry the weight of a fully equipped knight or a smaller horse valued for its speed and agility.

Horsemanship was another characteristic by which the elite knights distinguished themselves from the commoners. It was practiced while hunting, a popular leisure activity of the nobles that carries on today in the traditional foxhunt.

#### Medieval Weapons: Hand  (id 2287; text 63315ca9 @0x23758)

Foot soldiers armed with hand weapons were the third principal component of medieval armies, along with cavalry and missile troops. Mêlée infantry fought hand to hand and were important both in pitched battles and during sieges. Infantry consisted of peasants, common soldiers, and dismounted knights.

Hand Weapons

The Franks of the Dark Ages fought with a throwing axe called the francisca, from which their tribe took its name. Their neighbors, the Saxons, fought with a large, one-sided knife called a scramasax, from which they took their name.

With the development of the heavy cavalryman came the heavy sword, which was used in hand-to-hand fighting on foot as well. Variants of the sword included a two-handed version that required a lot of space to wield. Men-at-arms employed a variety of weapons on foot, including axes (both one-handed and two-handed), maces, flails, and hammers. A variant of the mace was a spiked ball fastened to a shaft by a chain. As armor improved to reduce the effect of sword blows, crushing and puncturing weapons became more favored.

Pole Arms

The basic spear was a useful weapon throughout the Middle Ages because it was cheap to make and simple to use. Common foot soldiers and peasants could be armed with it and pressed into battle service. In most cases such an expedient was of little use, but with experience and some training large bodies of spearmen could be effective.

Pole arms evolved through the medieval period and eventually reached a point where formations of foot troops skilled in their use were extremely effective. Advanced pole arms consisted of a spear point with one or more weapon faces below the point. This additional weapon might be a large long blade, an axe, a billhook, a hammer, or a spike.

Long pole arms evolved in response to the mounted knight and resulted in a revival of a formation something like the ancient Greek phalanx. Horses would not charge a disciplined formation of men that bristled with extended pole weapons. A dense formation of pole arms held high also served as some protection from arrows.

Foot soldiers first learned to stand behind wooden stakes set in the ground to ward off cavalry. They then learned to deploy spears, pikes, and other pole arms to ward off cavalry. This allowed the formation to move and take its anti-cavalry stakes with it, in effect. In a mêlée, the various attachments at the end of the pole were used to pull horsemen off their mounts, push them off, or cause wounds to the rider or horse. Although armored men were not helpless when prone on the ground, as some have thought, they were at a disadvantage, at least temporarily, to men wearing little or no armor before they could rise.

As the towns grew in the second half of the Middle Ages, they built up their own militias of troops for defense and for feudal military service. Pole arms were popular weapons with the town militias because they were relatively cheap to provide and effective for the cost. Town militias trained with these weapons and developed useful battlefield tactics. In time, formations of pole-armed men learned to be aggressive, not simply defensive. Massed formations of pikeman could physically attack other infantry and even cavalry. The Swiss lacked the pastureland to support horse armies but became famous as pikemen. They often served as mercenaries in other continental armies. The lowland cities of Flanders and the highlands of Scotland also fielded pike units that were highly regarded.

#### Medieval Weapons: Missile  (id 2288; text 1d71b1ac @0x882a)

Bows of one type or another played an important role in battle throughout the Middle Ages. They were used as direct fire weapons against individual targets on battlefields and during sieges. In some cases they were used as area fire weapons.

Missile fire allowed men to cause casualties at range. Archers were used as light troops to cause casualties and weaken enemy morale due to losses before mêlée combat. If the enemy force could be weakened or shaken, the chances of winning the mêlée were enhanced.

Bows

Bows used during the Middle Ages were of various types, including the short bow, the composite bow, and the longbow. The short bow was 3 to 4 feet long and rather easy to make and use. It was employed widely and the most common bow encountered. It had medium range, power, and accuracy and required substantial experience and training for effective use.

The composite bow was of Asiatic origin. It was made from a composite of wood or bone strips bonded together. The lamination created a more powerful bow, but one that required more strength and training than the common bow. This relatively short bow was the preferred weapon of horse archers, especially the Mongols and other horse peoples from Asia. A variant of the composite bow was curved forward at the tips during manufacture (by steaming and bending the laminate). This recurved bow generated more power and required a high degree of strength and skill.

The longbow originated in Wales and spread to England. It was a 6-foot bow made from a single piece of wood, usually from the yew tree. The longbow shot a 3-foot arrow (cloth yard). These were fitted with broad tips for use against infantry (for piercing leather armor and causing lacerations) and narrow tips for use against armored men (to pierce mail or plate armor). Shooting the longbow required extensive training and practice; men experienced with the weapon could get off six well-aimed shots in a minute. Longbows had a long range and were quite powerful. Large contingents of experienced longbowmen were a devastating force on many battlefields of the Middle Ages. They could fire individually aimed shots or rain down a barrage of arrows into an area.

The English encouraged the use of the longbow by sponsoring archery tournaments throughout the land. All other sports were banned on Sundays. This created a large pool of experienced bowmen from which they could recruit. Each English shire was required by law to provide a number of bowmen each year. There was usually no shortage of applicants because the pay of soldiers was so good relative to other work.

Crossbows

The crossbow was known in ancient China but seems to have been reinvented in Europe around 900. It had good range and was more powerful than most bows, but it took much more time to load. An average crossbowman fired 2 shots per minute.

The bow of the crossbow was held horizontally and fired with a trigger that released the taut bowstring. To load, the front of the weapon was pointed to the ground and held in place by foot. The bowstring was pulled up and back with both hands or with the help of cranks. The crossbow fired a quarrel, or bolt, which was much shorter than a typical arrow. The quarrel did have flights (feathers) for stabilization in flight and had a sharpened metal point.

Crossbowmen often carried a pavise shield into battle to provide cover while they loaded. This was a tall shield with wooden braces attached. A force of crossbowmen set up a wall of such shields and bent down behind the wall to load. When they shot, only the crossbows and their helmeted heads appeared over the wall of shields. If forced to fight in the open against a comparable force of longbowmen, they were usually forced to withdraw.

The crossbow was a deadly weapon and was very popular for the simple reason that it took little training to operate. Relatively raw soldiers could become proficient with a crossbow very quickly, and a well-aimed shot could kill a knight in armor who had spent a lifetime in combat training. The crossbow was considered unfair in some circles (those of the knights, primarily) because it took so little skill. Richard I of England, the Lionheart, was wounded twice by crossbow bolts. The second proved fatal. The idea of such great men being killed easily by common soldiers or worse was appalling to the nobility. In the twelfth century a pope tried to get the crossbow banned for being inhumane.

#### Medieval Weapons: Gunpowder  (id 2286; text ca75ec5f @0x52262)

The Chinese had gunpowder by the eleventh century and made some military use of it to propel rockets. These were more weapons of terror than useful missile weapons, however. The Chinese also experimented with fireworks. They did not realize the potential of gunpowder as an explosive or propellant for missile weapons.

Gunpowder gradually worked its way to the west where Europeans found much more destructive uses for it. The oldest surviving artwork from Europe that portrays a gunpowder weapon appeared in 1326. This primitive cannon was loaded with a spear of some sort, not a cannonball. Europeans had been experimenting with gunpowder for the previous half-century. The oldest surviving description of the formula for gunpowder appeared in 1260 and was attributed to an English friar named Roger Bacon. By 1340 cannonballs of lead, iron, and stone were being used. The English had cannons on the battlefield at Crécy in 1346, but there is no mention in the battle accounts of their usefulness.

Cannons

It took several centuries of experimentation before gunpowder weapons became truly useful. One difficulty was developing gunpowder that ignited quickly, uniformly, and powerfully. Another was designing suitable cannons that would not burst. Poor manufacturing techniques plagued early cannons, and it was almost as dangerous to serve them as to be shot at by them. King James II of Scotland, for example, was killed by an exploding cannon in 1460.

Cannon and gunpowder technologies were sufficiently advanced by the middle of the fifteenth century that they were recognized as important weapons. This was made clear in 1453 when huge siege bombards firing massive stone cannonballs battered the walls of Constantinople. Although the proximate cause of the fall of Constantinople was a small gate being left open, the bombardment would have eventually made a direct assault possible.

Cannons of the Middle Ages were used in sieges to batter walls and on battlefields to fire into massed ranks of the enemy. Their ability to batter sheer vertical walls led to refinements in castle-building. Low sloping walls replaced high vertical walls. The usefulness of cannon on the battlefield was limited during this period because the cannons were so ponderous. It was difficult to move them into new positions during the action.

Handguns

Illustrations of various types of handguns appeared around 1350. These were primitive weapons consisting of a hollow tube blocked at one end and a hole in the side near the blocked end for igniting the powder. A slow match (a slow-burning cord) was placed in the hole to ignite the powder and fire the ball previously loaded down the barrel. There was little use in attempting to aim the early handguns. They were effective only when fired in volleys by many men at massed targets. By 1450 handguns were being used by most of the advanced European armies. Bows and crossbows continued in use as infantry missile weapons through the sixteenth century, however, because they were still inexpensive and effective.

#### Medieval Warfare: Overview  (id 2284; text 823207d4 @0x3225c)

The traditional and popular understanding of European warfare in the Middle Ages held that mounted knights dominated European battlefields during the years 800 to 1400. Knights were encased in plate armor and charged with lances, scattering, skewering, and riding down any foot troops in the way as they closed with each other to decide the battle. The era of the knight came to an end when infantry reestablished a prominent battlefield role with new weapons (firearms) and revived skills (formations of massed pikeman). This view was fostered by the art and limited accounts of the era that featured the mounted nobility while ignoring the commoners and peasants who fought on foot. The perception that knights dominated and that warfare consisted mainly of cavalry charges is false.

Foot troops were an important component of all armies in the Middle Ages. They fought in hand-to-hand mêlées and as missile troops (bows of various types and later handguns). Foot soldiers were critical for both sides in sieges against castles and fortified towns.

Warfare in the Middle Ages was dominated actually by sieges of one sort or another. Battles on open ground between armies were infrequent. Armies played a sort of chess match, maneuvering to take important castles and towns, while avoiding engagements where a large and expensive force might be lost.

On those occasions where pitched battles did occur, knights could be devastating. A determined charge by armored knights was a powerful force. It was more likely, however, that victory went to the side making best use of the three major army components together-mêlée infantry, missile troops, and cavalry. Also important were the factors that have always influenced battle, such as intelligent use of terrain, troop morale, leadership, discipline, and tactics.

### Great Conquests  (id 2196; text d683656f @0x56102)

Each civilization featured in the game underwent great conflicts that tested the people's resolve. Victories meant glory for all time, and defeats meant the possibility that the cruel sands of time would erase all memories of their culture and way of life.

#### The Crusades  (id 2179; text 15376c50 @0x316c)

Making pilgrimages to holy sites had been a popular activity for European Christians for centuries. There were important religious centers in Europe but the most important site was the Holy Land in Palestine. The rise of the Seljuk Turks made travel to Jerusalem and other Middle Eastern locales suddenly much more dangerous. The Turks had little use for non-Muslims and ended the relatively peaceful relations between the Arabs and Christians. At the same time, the Turks put tremendous pressure on the Byzantines by capturing the valuable lands in Asia Minor. As a result, Pope Urban called for a Crusade by Christian warriors to recapture Palestine from the Muslims.

The call for a Crusade electrified the knights of Europe. They were strong believers, and the pope promised a heavenly reward for those who died in the cause. Of equal or greater importance was the opportunity to grab land and wealth abroad, rather than continuing to squabble with relatives and neighbors at home.

By 1097, an army of 30,000, including many pilgrims and camp followers, had crossed into Asia Minor from Constantinople. Despite feuding among the leaders and broken promises between the Crusaders and their Byzantine supporters, the Crusade stumbled forward. The Turks were just as disorganized, or more so. The Frankish heavy knights and infantry had no experience fighting the Arab light cavalry and archers, and vice versa. The endurance and strength of the knights won the campaign over a series of often very close victories. Antioch was captured through treachery in 1098 and Jerusalem in 1099 by assault against a weak garrison. The Christians debased themselves after both victories by slaughtering many of the residents regardless of age, faith, or gender. Many of the Crusaders returned home, but a hardy band remained to set up feudal kingdoms similar to those in Europe.

The Crusader rulers of Palestine were greatly outnumbered by the Muslim population they attempted to control, so they built castles and hired mercenary troops to hold them. The culture and religion of the Franks was too alien to win over the residents of the area, however. From their secure castle bases, the Crusaders struck out to intercept raiding Arabs. For about a century the two sides engaged in a classic guerrilla war. The Frankish knights were powerful but slow. The Arabs could not stand up to charges by the heavy cavalry but could ride circles around them, hoping to disable their units and catch them in ambushes in the desert. The Crusader kingdoms kept mainly to the coast, from which they could get supplies and reinforcements, but the constant raids and unhappy populace meant they were not an economic success.

Orders of Christian warrior monks were formed to fight for the Holy Lands. The Knights Templar and Hospitaller were mainly Frankish. The Teutonic Knights were German. These were the fiercest and most determined of the Crusaders, but there were never enough of them to make the region secure.

The Crusader kingdoms survived for a while in part because they learned to negotiate, compromise, and play the different Arab groups off against each other. A great Arab leader appeared, however, who united the various Islamic groups. Saladin became Sultan of Egypt and Syria in 1174. In 1187 he won a great victory over the Crusaders in the desert and recaptured Jerusalem.

For another century the Europeans made several attempts to reassert control over the Holy Land and Jerusalem, with only a rare temporary success. Eight more Crusades followed and most failed to do more than get ashore and make some progress inland before being pushed back. The Fourth Crusade did not even reach Palestine. Under the guidance of the Doge of Venice, they sacked Constantinople instead, a blow from which the Byzantines never recovered. One of the worst Crusades was a Children's Crusade launched in 1212. Several thousand European children got as far as Alexandria in Egypt, where they were sold into slavery.

The legacy of the Crusades included a new hostility between Christians and Muslims, a deterioration of the feudal system, and exposure to new cultures. Feudalism declined because many lords went bankrupt, leaving their lands to their kings. Many serfs became Crusaders and never returned. New words entered the European languages, such as cotton, muslin, divan, and bazaar. Europeans brought back new textiles, foods, and spices. Demand back home for these new goods increased trade and contributed to the growth of the Italian trading city-states, especially Genoa and Venice. This demand was also the impetus for the great age of discovery that began in fourteenth century. Treasure brought home increased the local money supplies, aiding economic growth.

#### The Genpei War  (id 2195; text dc73e13f @0x56dee)

The Genpei War was fought between 1180 and 1185 in Feudal Japan. It was the culmination of a long-standing rivalry between the Taira and Minamoto clans, who were pitched against each other for control of the Imperial Court.

During the preceding Heike (also known as Heiji) Uprising of 1160, the ruling Taira crushed the Minamoto clan and executed its primary leaders. But two heirs, Yoritomo and Yoshitsune, were spared - a fact that the Taira would eventually regret.

Decades later, the Minamoto clan would rise up again, and eventually depose the Taira. Minamoto Yoritomo established the first shogunate, or military government of Japan. 

This final struggle between the Taira and Minamoto clans is known as the Genpei War.

#### The Hundred Years War  (id 2205; text 48cd293c @0x16870)

For 116 years, during the 14th and 15th centuries, the English and French waged war over control of France.

The war had its ultimate roots in the Viking settlement of Normandy (a part of France), and the following Norman invasion of English under William the Conqueror, in 1066. This new power, the Anglo-Normans, retained control of both England and Normandy for a century and a half. Although France eventually took control of Normandy, the ruling caste of England maintained a claim and sense of cultural ownership over it.

The ruling Capetian bloodline of France failed in 1328, because King Charles IV died leaving only female heirs. At this time, the King's sister, Isabella, was effectively ruling England after she was widowed by the English King Edward II. Isabella's son, Edward III, was therefore the most senior male heir to the Capetian bloodline. England had a claim on the throne of France.

In 1337, war was declared, and would not see resolution until 1453, when the Battle of Castillon signaled the ultimate victory of the French. The war ebbed and flowed, with periods of relative calm punctuated by monumental battles that created new paradigms of military strategy.

Between those years came untold heroic exploits and turning-point battles. The Hundred Years War was the time of Henry V, Edward the Black Prince, and Joan of Arc. It was the time of the Battles of Crécy, Poitiers, and Agincourt. Militarily, the Hundred Years War is perhaps best known for the rise of archers as a battle-winning force, and the associated decline of heavy cavalry as the same. Some of Shakespeare's best-known works are set during the epic conflict, and it continues to serve as dramatic fuel for artistic endeavor and strategic debate.

#### The Mongol Expansion  (id 2235; text 43664d0a @0x14784)

The nomadic horse peoples of Mongolia assembled the world's largest land empire in a series of military conquests spread over a few generations, beginning in the twelfth century. In the course of their conquests, the Mongols fought most of the other world powers of medieval Asia and Europe, winning in almost every case. Their empire was built entirely on military conquest, thanks to an army that was unlike any other in the world. They were thought invincible by most of their opponents. Their campaign into Europe turned back only after a death in the ruling family. The possible claimants to the throne headed home with their forces and never returned.

The Mongol Army

The Mongols were nomadic herders and hunters who spent their lives in the saddles of their steppe ponies. They learned to ride and use weapons, especially the composite bow, at an early age. For hunting and war, every able-bodied male under the age of 60 years was expected to take part. The armies of the united Mongol tribes consisted of the entire adult male population.

They fought under a strict code of discipline. Booty was held collectively. The penalty was death for abandoning a comrade in battle. This discipline, together with leadership, intelligence-gathering, and organization, raised the Mongol force from a cavalry swarm into a true army.

The Mongol army was organized according to a decimal system, with units of 10, 100, 1000, and 10,000 men. These numbers for units were probably rarely approached due to casualties and attrition. The 10,000-man unit was the major fighting unit, like a modern division, capable of sustained fighting on its own. Individual soldiers identified most with the 1000-man unit of which they were a part, the equivalent of a modern regiment. Original Mongol tribes fielded their own 1000-man units. Conquered peoples, such as the Tatars and Merkits, were broken up and distributed among other units so that they could pose no organized threat to the ruling family.

Genghis Khan created a personal guard unit of 10,000 men. This unit was recruited across tribal boundaries and selection was a high honor. In its early stages, it served as a form of honorable hostage-holding. It grew into the family household and the source of the growing empire's ruling class.

Mongol soldiers at first received no pay other than booty. Advancement was based on merit. Once the rapid conquests slowed, a new system of pay was put in place. Officers were later able to pass on their posts to heirs.

Each soldier went on campaign with approximately five horses, allowing quick changes and rapid movements. No comparable armies moved as rapidly as the Mongols until the mechanized armies of the twentieth century.

The Mongols fought mainly as light cavalry archers (unarmored), using the compound bow. This was a compact weapon of impressive range and penetration power. They employed Chinese and Middle Easterners as siege engineers. Infantry, garrison troops, and heavy cavalry (wearing armor) that used lances came from the armies of subjected peoples.

Mongol Tactics

The Mongol armies relied on firepower, the ability to move quickly, and a reputation for ruthlessness that came to precede them. All of their opponents moved much more slowly and deliberately. The Mongols looked for opportunities to divide an enemy force and overwhelm the pieces with rapid bowshots. They sought to surround or encircle enemies and achieve local superiority of numbers. Horses of mounted enemies were wounded, dismounting the riders and making them more vulnerable.

The Mongol light cavalry could not stand against a heavy cavalry charge, so they feigned flight to draw the knights into exhaustive charges that left them vulnerable. The fleeing Mongols turned rapidly and became the hunter. They excelled in setting ambushes and surprise attacks. Mongol army leaders made great use of scouts and synchronized force movements to catch the enemy at a disadvantage.

The Mongols made extensive use of terror. If the population of one city was massacred after capture, the next city was more likely to surrender without a fight. This proved the case, as city after city surrendered upon the approach of Mongol armies.
