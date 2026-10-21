#!/usr/bin/env python3
"""One-off bootstrap of aok-engine/data/library.ron from the ROM text dump
(Design Docs/ROM Findings/game_text.md), like csv_to_ron.py (ARCHITECTURE.md §24).

The dump has two parts this script reads:

* Part 1, the string bank: technology effects and blurbs, hero power descriptions, match
  setting descriptions, the civilization bonus lines, the Age Up quotes, the library's index
  of titles (ids 2135-2293) and the special ability names (ids 2809-2848).
* Part 2, the library (the "Great Library" encyclopedia). Its articles are stored without
  titles and in no particular order, and the dump's entry boundaries are only a guess, so
  ARTICLES below gives, by hand, the paragraphs of each titled article.

The ROM has names but no descriptions for the special abilities; those descriptions are
written here from REQUIREMENTS.md §7.4.

Once written, library.ron is the source and is edited by hand. This script refuses to
overwrite it unless given --force; it is kept for reference and is not run by the build or CI.

    python3 tools/library_to_ron.py [--out FILE] [--force]

Standard library only. Every assumption about the dump is checked; a failed check aborts.
"""

import argparse
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DUMP = ROOT / "Design Docs" / "ROM Findings" / "game_text.md"
OUT = ROOT / "aok-engine" / "data" / "library.ron"

LIBRARY_TITLES = range(2135, 2294)

# (section, article id, library title, first paragraph, last paragraph). Paragraph numbers
# index Part 2 split on blank lines and on the dump's `---` separators. Section intros have
# no title of their own in the index.
ARTICLES = [
    ("Units", "KNIGHTS_TEMPLAR", "Knights Templar", 0, 0),
    ("Technologies", "PLATE_MAIL", "Plate Mail Armor", 1, 1),
    ("Units", "BERSERKERS", "Berserkers", 2, 2),
    ("Technologies", "SHAFT_MINING", "Shaft Mining", 3, 3),
    ("Technologies", "PRINTING", "Block Printing", 4, 4),
    ("Technologies", "TOWN_PATROL", "Town Patrol", 5, 5),
    ("Technologies", "SQUIRES", "Squires", 7, 7),
    ("Units", "WOAD_RAIDERS", "Celtic Woad Raiders", 8, 8),
    ("Units", "MANGUDAI", "Mangudai", 9, 9),
    ("Great Conquests", "CRUSADES", "The Crusades", 10, 17),
    ("Units", "SCORPIONS", "Scorpions", 18, 18),
    ("Technologies", "FERVOR", "Fervor", 19, 19),
    ("Miscellaneous", "FEUDALISM_DECLINE", "Feudalism: Decline", 21, 31),
    ("Buildings", "ARCHERY_RANGE", "Archery Range", 32, 32),
    ("Miscellaneous", "WEAPONS_MISSILE", "Medieval Weapons: Missile", 33, 44),
    ("Heroes", "JOAN_OF_ARC", "Joan of Arc", 45, 55),
    ("Units", "ARCHERS", "Archers", 56, 56),
    ("Technologies", "FLAMING_ARROWS", "Flaming Arrows", 57, 57),
    ("Units", "HAND_CANNONEERS", "Hand Cannoneers", 59, 59),
    ("Miscellaneous", "CASTLES_OVERVIEW", "Castles: Overview", 60, 61),
    ("Units", "JANISSARIES", "Turkish Janissaries", 62, 62),
    ("Technologies", "WEAPONSMITHS", "Weaponsmiths", 63, 63),
    ("Units", "THROWING_AXEMEN", "Throwing Axemen", 64, 64),
    ("Units", "PALADINS", "Paladins", 65, 65),
    ("Buildings", "FARM", "Farms", 66, 66),
    ("Buildings", "CHURCH", "Church", 67, 67),
    ("Units", "TWO_HANDED_SWORDSMEN", "Two Handed Swordsmen", 68, 68),
    ("Miscellaneous", "FEUDALISM_MANOR", "Feudalism: The Manor", 69, 73),
    ("Units", "MAMELUKES", "Mamelukes", 74, 74),
    ("Technologies", "MECH_GUILD", "Mechanician's Guild", 75, 75),
    ("Technologies", "COINAGE", "Coinage", 76, 77),
    ("Technologies", "CONSCRIPTION", "Conscription", 78, 78),
    ("Units", "SIEGE_RAMS", "Siege Rams", 79, 79),
    ("Units", "HEAVY_HORSE_ARCHERS", "Heavy Horse Archers", 80, 80),
    ("Technologies", "MASONRY", "Masonry", 81, 81),
    ("Miscellaneous", "ARMIES_OVERVIEW", "Medieval Armies: Overview", 82, 84),
    ("Technologies", "CHEMISTRY", "Chemistry", 86, 86),
    ("Technologies", "HAND_CART", "Hand Cart", 87, 87),
    ("Units", "BOMBARD_CANNONS", "Bombard Cannons", 88, 88),
    ("Technologies", "FLETCHING", "Fletching", 89, 89),
    ("Great Conquests", "MONGOL_EXPANSION", "The Mongol Expansion", 90, 102),
    ("Great Conquests", "HUNDRED_YEARS_WAR", "The Hundred Years War", 103, 107),
    ("Technologies", "TOWN_WATCH", "Town Watch", 108, 108),
    ("Technologies", "SPIES", "Spies", 109, 109),
    ("Technologies", "CHAIN_MAIL", "Chain Mail Armor", 110, 110),
    ("Miscellaneous", "CASTLE_DEFENSE", "Castle Defense", 112, 133),
    ("Technologies", "REDEMPTION", "Redemption", 134, 134),
    ("Technologies", "BALLISTICS", "Ballistics", 135, 135),
    ("Units", "SCOUT_CAVALRY", "Scout Cavalry", 136, 136),
    ("Miscellaneous", "ARMIES_STRATEGY", "Medieval Armies: Strategy", 137, 141),
    ("Technologies", "ARCHITECTURE", "Architecture", 142, 142),
    ("Units", "SKIRMISHERS", "Skirmishers", 143, 143),
    ("Technologies", "HUSBANDRY", "Husbandry", 144, 144),
    ("Units", "MEN_AT_ARMS", "Men-at-Arms", 145, 145),
    ("Technologies", "LEATHER_SOLES", "Hard Leather Soles", 146, 146),
    ("Technologies", "PLATE_BARDING", "Plate Barding Armor", 147, 147),
    ("Miscellaneous", "ARMIES_ORGANIZATION", "Medieval Armies: Organization", 149, 165),
    ("Units", "ARBALESTERS", "Arbalesters", 166, 166),
    ("Civilizations", "SARACENS", "Saracens", 167, 174),
    ("Miscellaneous", "WEAPONS_HAND", "Medieval Weapons: Hand", 175, 184),
    ("Technologies", "MERCHANTS", "Merchant Network", 185, 185),
    ("Technologies", "PADDED_ARMOR", "Padded Archer Armor", 186, 186),
    ("Miscellaneous", "FEUDALISM_KNIGHTS", "Feudalism: Knights", 187, 220),
    ("Buildings", "TOWER", "Tower", 221, 221),
    ("Technologies", "MURDER_HOLES", "Murder Holes", 222, 222),
    ("Technologies", "ADV_MINING", "Advanced Mining", 223, 223),
    ("Technologies", "BODKIN_ARROW", "Bodkin Arrow", 224, 224),
    ("Civilizations", "FRANKS", "Franks", 225, 230),
    ("Technologies", "TOURNAMENTS", "Archery Tournaments", 231, 231),
    ("Buildings", "WONDER", "Wonder", 232, 232),
    ("Units", "CROSSBOWMEN", "Crossbowmen", 233, 233),
    ("Technologies", "SIEGE_ENG", "Siege Engineers", 236, 236),
    ("Civilizations", "JAPANESE", "Japanese", 237, 243),
    ("Technologies", "TREAD_CRANE", "Treadmill Crane", 244, 244),
    ("Technologies", "LOOM", "Loom", 245, 245),
    ("Units", "PIKEMEN", "Pikemen", 246, 246),
    ("Units", "LONGSWORDSMEN", "Longswordsmen", 247, 247),
    ("Miscellaneous", "WARFARE_OVERVIEW", "Medieval Warfare: Overview", 248, 251),
    ("Technologies", "ATONEMENT", "Atonement", 253, 253),
    ("Technologies", "BRACERS", "Bracers", 254, 254),
    ("Technologies", "IRON_CASTING", "Iron Casting", 255, 255),
    ("Miscellaneous", "CASTLE_EVOLUTION", "Castle Evolution", 256, 269),
    ("Units", "MONKS", "Monks", 270, 270),
    ("Units", "RAMS", "Rams", 271, 271),
    ("Heroes", "RICHARD", "Richard I (the Lionhearted)", 272, 279),
    ("Units", "KNIGHTS", "Knights", 280, 280),
    ("Miscellaneous", "FEUDALISM_OVERVIEW", "Feudalism: Overview", 281, 281),
    ("Technologies", "CHAIN_BARDING", "Chain Barding Armor", 282, 282),
    ("Technologies", "HEAVY_PLOW", "Heavy Plow", 283, 283),
    ("Miscellaneous", "WEAPONS_CAVALRY", "Medieval Weapons: Cavalry", 284, 300),
    ("Technologies", "CROP_ROTATION", "Crop Rotation", 301, 301),
    ("Units", "TREBUCHETS", "Trebuchets", 302, 302),
    ("Technologies", "SAPPERS", "Sappers", 303, 303),
    ("Technologies", "HORSE_COLLAR", "Horse Collar", 304, 304),
    ("Buildings", "MARKET", "Market", 305, 305),
    ("Technologies", "RING_ARMOR", "Ring Archer Armor", 306, 306),
    ("Units", "HORSE_ARCHERS", "Horse Archers", 307, 307),
    ("Miscellaneous", "FEUDALISM_CONTRACT", "Feudalism: The Contract", 308, 309),
    ("Buildings", "MILL", "Mill", 310, 310),
    ("Buildings", "MINE", "Mine", 311, 311),
    ("Civilizations", "MONGOLS", "Mongols", 312, 318),
    ("Technologies", "CARTOGRAPHY", "Cartography", 319, 319),
    ("Ages", "DARK_AGE", "Dark Age", 320, 320),
    ("Units", "CHU_KO_NU", "Chinese Chu Ko Nu", 321, 321),
    ("Technologies", "LEATHER_ARMOR", "Leather Archer Armor", 322, 322),
    ("Buildings", "BARRACKS", "Barracks", 323, 323),
    ("Miscellaneous", "CASTLE_SIEGE", "Castle Siege", 324, 354),
    ("Technologies", "BLAST_FURNACE", "Blast Furnace", 355, 355),
    ("Heroes", "MINAMOTO", "Minamoto Yoshitsune", 356, 365),
    ("Buildings", "STABLE", "Stables", 366, 366),
    ("Units", "SAMURAI", "Samurai", 367, 367),
    ("Civilizations", "BRITONS", "Britons", 368, 375),
    ("Heroes", "GENGHIS_KHAN", "Genghis Khan", 376, 383),
    ("Technologies", "HOARDINGS", "Hoardings", 384, 384),
    ("Technologies", "TRACKING", "Tracking", 385, 385),
    ("Technologies", "SCALE_BARDING", "Scale Barding Armor", 386, 386),
    ("Technologies", "GUILDS", "Guilds", 387, 387),
    ("Technologies", "TRADING", "Trading", 388, 388),
    ("Buildings", "BLACKSMITH", "Blacksmith", 389, 389),
    ("Units", "ONAGERS", "Onagers", 390, 390),
    ("Units", "LONGBOWMEN", "Longbowmen", 391, 391),
    ("Miscellaneous", "WEAPONS_GUNPOWDER", "Medieval Weapons: Gunpowder", 392, 399),
    ("Heroes", "SALADIN", "Saladin", 402, 411),
    ("Units", "CAMELS", "Camels", 412, 412),
    ("Ages", "CASTLE_AGE", "Castle Age", 413, 413),
    ("Units", "LIGHT_CAVALRY", "Light Cavalry", 414, 414),
    ("Technologies", "FORGING", "Forging", 415, 415),
    ("Units", "HEAVY_CAMELS", "Heavy Camels", 416, 416),
    ("Great Conquests", "GENPEI_WAR", "The Genpei War", 417, 420),
    ("Technologies", "ILLUMINATION", "Illumination", 421, 421),
    ("Buildings", "UNIVERSITY", "University", 422, 423),
    ("Technologies", "ARENA", "Arena", 424, 424),
    ("Miscellaneous", "ARMIES_TACTICS", "Medieval Armies: Tactics", 425, 450),
    ("Buildings", "TOWN_CENTER", "Town Center", 451, 451),
    ("Technologies", "WHEELBARROW", "Wheelbarrow", 452, 452),
    ("Units", "CAVALIERS", "Cavaliers", 453, 453),
    ("Units", "CHAMPIONS", "Champions", 454, 454),
    ("Ages", "IMPERIAL_AGE", "Imperial Age", 455, 455),
    ("Buildings", "CASTLE", "Castle", 456, 456),
    ("Units", "WAR_ELEPHANTS", "Persian War Elephants", 457, 457),
    ("Buildings", "SIEGE_WORKSHOP", "Siege Workshop", 458, 458),
    ("Technologies", "TOWN_SCOUTS", "Town Scouts", 459, 459),
    ("Technologies", "BANKING", "Banking", 460, 460),
    ("Miscellaneous", "WEAPONS_OVERVIEW", "Medieval Weapons: Overview", 461, 464),
    ("Units", "MILITIA", "Militia", 465, 465),
    ("Units", "VILLAGERS", "Villagers", 466, 466),
    ("Technologies", "SCALE_MAIL", "Scale Mail Armor", 467, 467),
    ("Ages", "FEUDAL_AGE", "Feudal Age", 468, 468),
]

# Section intro paragraphs. 58 (on the Crusaders meeting Islam) heads the Great Conquests;
# 400 ("The Great Library holds various topics below.") heads the whole library.
SECTION_INTROS = {
    "Civilizations": 6, "Great Conquests": 58, "Heroes": 85, "Ages": 234, "Units": 235,
    "Technologies": 252, "Buildings": 401,
}
LIBRARY_INTRO = 400
# Headings that only repeat their article's title.
DROPPED = [20, 111, 148]

# Library titles with no article in Part 2 (the section names and four entries).
NO_ARTICLE = {
    "Ages", "Buildings", "Civilizations", "Heroes", "Technologies", "Units", "Great Conquests",
    "Miscellaneous", "Faith", "Sanctity", "Spearmen",
}

# Game units -> article. Elite and bonus units share their base unit's article.
UNITS = {
    "ARBALESTERS": "ARBALESTERS", "ARCHERS": "ARCHERS", "ELITE_ARCHERS": "ARCHERS",
    "BATTERING_RAMS": "RAMS", "DARK_RAM": "RAMS", "SIEGE_RAMS": "SIEGE_RAMS",
    "VIKING_BERSERKERS": "BERSERKERS", "ELITE_VIKING_BERSERKERS": "BERSERKERS",
    "BOMBARD_CANNONS": "BOMBARD_CANNONS", "MONS_MEG": "BOMBARD_CANNONS",
    "CAMELS": "CAMELS", "HEAVY_CAMELS": "HEAVY_CAMELS",
    "CAVALIERS": "CAVALIERS", "PALADINS": "PALADINS", "KNIGHTS_OF_THE_ROUND": "PALADINS",
    "CELTIC_WOAD_RAIDERS": "WOAD_RAIDERS", "ELITE_CELTIC_WOAD_RAIDERS": "WOAD_RAIDERS",
    "CHAMPIONS": "CHAMPIONS",
    "CHINESE_CHU_KO_NU": "CHU_KO_NU", "ELITE_CHINESE_CHU_KO_NU": "CHU_KO_NU",
    "CROSSBOWMEN": "CROSSBOWMEN", "GENOESE_CROSSBOWMEN": "CROSSBOWMEN",
    "TURKISH_JANISSARIES": "JANISSARIES", "ELITE_TURKISH_JANISSARIES": "JANISSARIES",
    "KNIGHTS_TEMPLAR": "KNIGHTS_TEMPLAR", "ELITE_KNIGHTS_TEMPLAR": "KNIGHTS_TEMPLAR",
    "LONGBOWMEN": "LONGBOWMEN", "ELITE_LONGBOWMEN": "LONGBOWMEN", "WELSH_BOWMEN": "LONGBOWMEN",
    "MAMELUKES": "MAMELUKES", "ELITE_MAMELUKES": "MAMELUKES",
    "MANGUDAI": "MANGUDAI", "ELITE_MANGUDAI": "MANGUDAI",
    "MONKS": "MONKS", "ELITE_MONKS": "MONKS",
    "PIKEMEN": "PIKEMEN", "ELITE_PIKEMEN": "PIKEMEN", "SWISS_PIKEMEN": "PIKEMEN",
    "SAMURAI": "SAMURAI", "ELITE_SAMURAI": "SAMURAI",
    "SKIRMISHERS": "SKIRMISHERS", "ELITE_SKIRMISHERS": "SKIRMISHERS",
    "EXPERT_SKIRMISHERS": "SKIRMISHERS",
    "THROWING_AXEMEN": "THROWING_AXEMEN", "ELITE_THROWING_AXEMEN": "THROWING_AXEMEN",
    "PERSIAN_WAR_ELEPHANTS": "WAR_ELEPHANTS", "ELITE_PERSIAN_WAR_ELEPHANTS": "WAR_ELEPHANTS",
    "DOUBLE_HANDED_SWORDSMEN": "TWO_HANDED_SWORDSMEN", "DOPPLEHANDERS": "TWO_HANDED_SWORDSMEN",
    "TREBUCHET": "TREBUCHETS", "WAR_WOLF": "TREBUCHETS",
    "SCORPIONS": "SCORPIONS", "HEAVY_SCORPIONS": "SCORPIONS",
    "HAND_CANNONEERS": "HAND_CANNONEERS", "HEAVY_HORSE_ARCHERS": "HEAVY_HORSE_ARCHERS",
    "HORSE_ARCHERS": "HORSE_ARCHERS", "KNIGHTS": "KNIGHTS", "LIGHT_CAVALRY": "LIGHT_CAVALRY",
    "LONGSWORDSMEN": "LONGSWORDSMEN", "MEN_AT_ARMS": "MEN_AT_ARMS", "MILITIA": "MILITIA",
    "ONAGERS": "ONAGERS", "SCOUT_CAVALRY": "SCOUT_CAVALRY", "VILLAGER": "VILLAGERS",
    "GENGHIS_KHAN": "GENGHIS_KHAN", "JOAN_OF_ARC": "JOAN_OF_ARC",
    "MINAMOTO_YOSHITSUNE": "MINAMOTO", "RICHARD_THE_LIONHEART": "RICHARD", "SALADIN": "SALADIN",
}

BUILDINGS = ["ARCHERY_RANGE", "BARRACKS", "BLACKSMITH", "CASTLE", "CHURCH", "FARM", "MARKET",
             "MILL", "MINE", "SIEGE_WORKSHOP", "STABLE", "TOWER", "TOWN_CENTER", "UNIVERSITY",
             "WONDER"]

# Game techs -> their name in the string bank (for the effect and blurb).
TECHS = {
    "LOOM": "Loom", "TOWN_SCOUTS": "Town Scouts", "LEATHER_SOLES": "Leather Soles",
    "TOWN_WATCH": "Town Watch", "WHEELBARROW": "Wheel- barrow", "TOWN_PATROL": "Town Patrol",
    "HAND_CART": "Hand Cart", "ADV_MINING": "Advanced Mining", "SHAFT_MINING": "Shaft Mining",
    "HORSE_COLLAR": "Horse Collar", "HEAVY_PLOW": "Heavy Plow", "CROP_ROTATION": "Crop Rotation",
    "SCALE_MAIL": "Scale Mail Armor", "SCALE_BARDING": "Scale Barding Armor",
    "FLETCHING": "Fletching", "PADDED_ARMOR": "Padded Armor", "FORGING": "Forging",
    "CHAIN_MAIL": "Chain Mail Armor", "CHAIN_BARDING": "Chain Barding Armor",
    "BODKIN_ARROW": "Bodkin Arrow", "LEATHER_ARMOR": "Leather Armor",
    "IRON_CASTING": "Iron Casting", "PLATE_MAIL": "Plate Mail Armor",
    "PLATE_BARDING": "Plate Barding Armor", "BRACERS": "Bracers",
    "RING_ARMOR": "Ring Archer Armor", "BLAST_FURNACE": "Blast Furnace",
    "WEAPONSMITHS": "Weapon- smiths", "TRACKING": "Tracking", "CONSCRIPTION": "Conscription",
    "ARENA": "Arena", "HUSBANDRY": "Husbandry", "SQUIRES": "Squires",
    "TOURNAMENTS": "Archery Tournaments", "FLAMING_ARROWS": "Flaming Arrows",
    "MECH_GUILD": "Mech.'s Guild", "SAPPERS": "Sappers", "HOARDINGS": "Hoardings",
    "SPIES": "Spies", "CARTOGRAPHY": "Cartography", "TRADING": "Trading", "COINAGE": "Coinage",
    "BANKING": "Banking", "MERCHANTS": "Merchant Network", "GUILDS": "Guilds",
    "REDEMPTION": "Redemption", "FERVOR": "Fervor", "SANCTITY": "Sanctity",
    "ATONEMENT": "Atonement", "PRINTING": "Block Printing", "ILLUMINATION": "Illumination",
    "FAITH": "Faith", "MURDER_HOLES": "Murder Holes", "MASONRY": "Masonry",
    "TREAD_CRANE": "Treadmill Crane", "SIEGE_ENG": "Siege Engineers",
    "ARCHITECTURE": "Architecture", "CHEMISTRY": "Chemistry", "BALLISTICS": "Ballistics",
}

# Civ bonus lines are string ids 328-332, in this order (checked against civs.ron by hand:
# Britons discount the Archery Range, Franks the Stable and Castle, and so on).
CIVS = [("BRITONS", 328), ("FRANKS", 329), ("JAPANESE", 330), ("MONGOLS", 331),
        ("SARACENS", 332)]

# Age -> (article, string id of the "You have advanced" quote).
AGES = [("Dark", "DARK_AGE", None), ("Feudal", "FEUDAL_AGE", 7), ("Castle", "CASTLE_AGE", 9),
        ("Imperial", "IMPERIAL_AGE", 11)]

# Match settings (the setup menu's keys) -> name in the string bank.
SETTINGS = [
    ("age_Dark", "Age 1"), ("age_Feudal", "Age 2"), ("age_Castle", "Age 3"),
    ("age_Imperial", "Age 4"), ("civ_specials", "Civilization Specials"),
    ("blackmap", "Blackmap"), ("random_events", "Random Events"), ("heroes_enabled", "Heroes"),
    ("fog_of_war", "Fog of War"), ("victory_Conquest", "Conquest"), ("victory_Wonder", "Wonder"),
    ("victory_TimeLimit", "25 Days"),
]

# Ability -> (ROM name id or a name of our own, description from REQUIREMENTS.md §7.4).
ABILITIES = [
    ("ANTI_CAVALRY", 2816, "+83% ATK and DEF against cavalry, and strikes first when cavalry attacks it."),
    ("BUILDINGS_ONLY", 2810, "Can only attack buildings, so it never counterattacks."),
    ("BUILD", 2811, "Builds and repairs buildings."),
    ("CAUSES_FEAR", 2814, "Units fighting it suffer -25% DEF, and anything that strikes it, buildings included, suffers -25% ATK."),
    ("CONVERT", 2818, "Can try to convert an enemy unit to its side. Heroes, Monks, mercenaries and civilization special units cannot be converted."),
    ("DESERT_CHARGE", 2812, "+33% ATK when it attacks a unit standing on desert or desert road, unless that unit also has Desert Charge."),
    ("FIRST_STRIKE", 2822, "Strikes before units without First Strike. When both have it, the attacker strikes first."),
    ("FISHING_NET", "Fishing Net", "Can gather fish (experimental)."),
    ("FRENZY", 2824, "Always fights as if at full health."),
    ("HEAL", 2826, "Heals an adjacent friendly unit for 20 Health."),
    ("HERO_POWERS", 2827, "Has hero powers: one may be used each turn, in place of the hero's action."),
    ("IMPROVED_CONVERT", 2830, "Converts at the Elite Monk's higher base chance."),
    ("IMPROVED_HEAL", 2831, "Heals 30 Health instead of 20."),
    ("MIN_RANGE_2", 2820, "Cannot attack adjacent targets."),
    ("NO_COUNTERATTACK", 2832, "Never counterattacks when attacked."),
    ("NO_MOVE_AND_ATTACK", 2834, "Cannot move and attack in the same turn."),
    ("PLAINS_CHARGE", 2828, "+33% ATK when it attacks a unit standing on plains or plains road, unless that unit also has Plains Charge."),
    ("RELIC_CAPTURE", "Relic Capture", "Can pick up relics and donate them to a Church."),
    ("RAPID_FIRE", 2835, "Strikes a second time in each battle, unless the defender strikes first."),
    ("SCARES_HORSES", 2837, "+33% ATK and DEF against units with Plains Charge."),
    ("SCOUT", 2839, "Crosses rough terrain (mountains, hills, forest and swamp) at a move cost of 2."),
    ("SEASONED_VETERAN", 2840, "Earns veteran ribbons after 2, 4 and 6 battles instead of 3, 6 and 9."),
    ("SKIRMISH", 2841, "Strikes first against attackers with a range of 1 that lack First Strike."),
    ("TRANSPORT", "Transport", "Carries up to 2 land units across water (experimental)."),
    ("UNITS_ONLY", 2808, "Can only attack units, not buildings."),
    ("VOLLEY", 2843, "+33% ATK while it has at least 50 Health."),
    ("WOODSMAN", 2845, "+33% ATK against targets in forest, and +33% DEF when it is attacked in forest."),
    ("ZEAL", 2847, "Recovers 15 Health after each battle it survives."),
]


def fail(msg):
    sys.exit(f"library_to_ron.py: {msg}")


def load_dump():
    text = DUMP.read_text(encoding="utf-8")
    p1a = text[text.index("## Part 1A"):text.index("## Part 1B")]
    p1b = text[text.index("## Part 1B"):text.index("## Part 2")]
    p2 = text[text.index("## Part 2"):].split("\n", 1)[1]

    # Part 1A: "### Name  (id N)" followed by "- **KIND** (id M): text" lines.
    named = {}
    for block in re.split(r"\n### ", p1a)[1:]:
        head, _, body = block.partition("\n")
        name = re.match(r"(.*?)  \(id \d+\)$", head)
        if not name:
            fail(f"bad Part 1A heading {head!r}")
        fields = {m.group(1): m.group(2).strip()
                  for m in re.finditer(r"^- \*\*(\w+)\*\* \(id \d+\): (.*)$", body, re.M)}
        named.setdefault(name.group(1), fields)

    strings = {int(m.group(1)): m.group(2).strip()
               for m in re.finditer(r"^(\d+)\. (.*)$", p1b, re.M)}

    paras = []
    for chunk in p2.split("\n---\n"):
        for para in re.split(r"\n\s*\n", chunk):
            if para.strip():
                paras.append(para.strip())
    return named, strings, paras


def article_paragraphs(paras, first, last):
    out = []
    for p in paras[first:last + 1]:
        # The dump split two sentences after the abbreviations "U." and "A.".
        if out and re.search(r"\b[AU]\.$", out[-1]):
            out[-1] += " " + p
        elif len(p) <= 40 and not p.endswith((".", "!", "?")):
            out.append("# " + p)
        else:
            out.append(p)
    return out


def ron_str(s):
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", type=Path, default=OUT)
    ap.add_argument("--force", action="store_true")
    args = ap.parse_args()
    if args.out.exists() and not args.force:
        fail(f"{args.out} exists; it is the source now (pass --force to overwrite)")

    named, strings, paras = load_dump()

    titles = [strings[i] for i in LIBRARY_TITLES]
    covered = {a[2] for a in ARTICLES} | NO_ARTICLE
    if sorted(covered) != sorted(titles):
        fail(f"titles not covered: {sorted(set(titles) - covered)}; "
             f"unknown: {sorted(covered - set(titles))}")
    used = sorted([i for a in ARTICLES for i in range(a[3], a[4] + 1)]
                  + list(SECTION_INTROS.values()) + [LIBRARY_INTRO] + DROPPED)
    if used != list(range(len(paras))):
        fail("ARTICLES must use every Part 2 paragraph exactly once")
    ids = {a[1] for a in ARTICLES}
    for k, v in UNITS.items():
        if v not in ids:
            fail(f"unit {k} names unknown article {v}")
    for b in BUILDINGS:
        if b not in ids:
            fail(f"building {b} has no article")

    w = []
    w.append("// The in-game library (the Great Library encyclopedia) and the other descriptive text of")
    w.append("// the original, from Design Docs/ROM Findings/game_text.md. First draft generated by")
    w.append("// tools/library_to_ron.py; this file is now the source: edit it by hand and never")
    w.append("// regenerate over it (ARCHITECTURE.md §24). Text is the ROM's, typos included, except the")
    w.append("// ability descriptions, which the ROM lacks (written from REQUIREMENTS.md §7.4).")
    w.append("// In article paragraphs, a leading \"# \" marks a subheading.")
    w.append("(")
    w.append(f"    intro: {ron_str(paras[LIBRARY_INTRO])},")
    w.append("    sections: {")
    for sec, i in SECTION_INTROS.items():
        w.append(f"        {sec.replace(' ', '')}: {ron_str(paras[i])},")
    w.append("    },")
    w.append("    articles: [")
    for sec, aid, title, first, last in ARTICLES:
        w.append("        (")
        w.append(f"            id: {ron_str(aid)},")
        w.append(f"            title: {ron_str(title)},")
        w.append(f"            section: {sec.replace(' ', '')},")
        w.append("            paragraphs: [")
        for p in article_paragraphs(paras, first, last):
            w.append(f"                {ron_str(p)},")
        w.append("            ],")
        w.append("        ),")
    w.append("    ],")

    w.append("    units: {")
    for k, v in sorted(UNITS.items()):
        w.append(f"        {ron_str(k)}: {ron_str(v)},")
    w.append("    },")
    w.append("    buildings: {")
    for b in BUILDINGS:
        w.append(f"        {b}: {ron_str(b)},")
    w.append("    },")

    w.append("    techs: {")
    for tid, name in TECHS.items():
        f = named.get(name) or fail(f"tech {tid}: no string-bank entry {name!r}")
        if "DESC" not in f or "blurb" not in f:
            fail(f"tech {tid}: missing DESC or blurb")
        article = f"Some({ron_str(tid)})" if tid in ids else "None"
        w.append(f"        {ron_str(tid)}: (article: {article}, effect: {ron_str(f['DESC'])}, "
                 f"blurb: {ron_str(f['blurb'])}),")
    w.append("    },")

    w.append("    civs: {")
    for cid, sid in CIVS:
        w.append(f"        {ron_str(cid)}: (article: {ron_str(cid)}, bonuses: {ron_str(strings[sid])}),")
    w.append("    },")

    w.append("    ages: {")
    for age, aid, quote in AGES:
        q = f"Some({ron_str(strings[quote])})" if quote else "None"
        w.append(f"        {age}: (article: {ron_str(aid)}, quote: {q}),")
    w.append("    },")

    w.append("    hero_powers: {")
    for n in HERO_POWER_NAMES:
        d = named.get(n, {}).get("DESC") or fail(f"hero power {n!r}: no description")
        w.append(f"        {ron_str(n)}: {ron_str(d)},")
    w.append("    },")

    w.append("    abilities: {")
    for ab, name, text in ABILITIES:
        name = strings[name] if isinstance(name, int) else name
        w.append(f"        {ab}: (name: {ron_str(name)}, text: {ron_str(text)}),")
    w.append("    },")

    w.append("    settings: {")
    for key, name in SETTINGS:
        f = named.get(name) or fail(f"setting {key}: no string-bank entry {name!r}")
        w.append(f"        {ron_str(key)}: {ron_str(f['desc'])},")
    w.append("    },")
    w.append(")")

    args.out.write_text("\n".join(w) + "\n", encoding="utf-8")
    print(f"wrote {args.out}")


HERO_POWER_NAMES = [
    "Aura of Invincibility", "Benefactor", "Blinding Faith", "Weakened Resolve", "Divine Purpose",
    "Firing Line", "Rain of Arrows", "Inspiration", "Inspiring General", "Hit and Run",
    "Minamoto's Guard", "Mongol Terror", "Nomadic Travel", "Overwhelming Siege",
    "Patron of the Arts", "Pillage", "Reckless and Fierce", "Recruit for the Cause",
    "Superb Leader", "Warrior Code",
]

if __name__ == "__main__":
    main()
