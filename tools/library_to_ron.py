#!/usr/bin/env python3
"""One-off bootstrap of aok-engine/data/library.ron from the ROM text dump
(Design Docs/ROM Findings/game_text.md), like csv_to_ron.py (ARCHITECTURE.md §24).

The dump has two parts this script reads:

* Part 1, the string bank: technology effects and blurbs, hero power descriptions, match
  setting descriptions, the civilization bonus lines, the Age Up quotes and the special
  ability names (ids 2809-2848).
* Part 2, the library (the "Great Library" encyclopedia): "### Section" headings, each with
  its intro, then "#### Title" entries, with titles and boundaries from the ROM's library
  menu and offset index. ARTICLES below gives each entry our article id.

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


# (section, article id, library title). Every entry of the dump's Part 2 must be listed; the
# ids are ours and name the article in library.ron.
ARTICLES = [
    ("Units", "KNIGHTS_TEMPLAR", "Knights Templar"),
    ("Technologies", "PLATE_MAIL", "Plate Mail Armor"),
    ("Units", "BERSERKERS", "Berserkers"),
    ("Technologies", "SHAFT_MINING", "Shaft Mining"),
    ("Technologies", "PRINTING", "Block Printing"),
    ("Technologies", "TOWN_PATROL", "Town Patrol"),
    ("Technologies", "SQUIRES", "Squires"),
    ("Units", "WOAD_RAIDERS", "Celtic Woad Raiders"),
    ("Units", "MANGUDAI", "Mangudai"),
    ("Great Conquests", "CRUSADES", "The Crusades"),
    ("Units", "SCORPIONS", "Scorpions"),
    ("Technologies", "FERVOR", "Fervor"),
    ("Technologies", "FAITH", "Faith"),
    ("Technologies", "SANCTITY", "Sanctity"),
    ("Units", "SPEARMEN", "Spearmen"),
    ("Miscellaneous", "FEUDALISM_DECLINE", "Feudalism: Decline"),
    ("Buildings", "ARCHERY_RANGE", "Archery Range"),
    ("Miscellaneous", "WEAPONS_MISSILE", "Medieval Weapons: Missile"),
    ("Heroes", "JOAN_OF_ARC", "Joan of Arc"),
    ("Units", "ARCHERS", "Archers"),
    ("Technologies", "FLAMING_ARROWS", "Flaming Arrows"),
    ("Units", "HAND_CANNONEERS", "Hand Cannoneers"),
    ("Miscellaneous", "CASTLES_OVERVIEW", "Castles: Overview"),
    ("Units", "JANISSARIES", "Turkish Janissaries"),
    ("Technologies", "WEAPONSMITHS", "Weaponsmiths"),
    ("Units", "THROWING_AXEMEN", "Throwing Axemen"),
    ("Units", "PALADINS", "Paladins"),
    ("Buildings", "FARM", "Farms"),
    ("Buildings", "CHURCH", "Church"),
    ("Units", "TWO_HANDED_SWORDSMEN", "Two Handed Swordsmen"),
    ("Miscellaneous", "FEUDALISM_MANOR", "Feudalism: The Manor"),
    ("Units", "MAMELUKES", "Mamelukes"),
    ("Technologies", "MECH_GUILD", "Mechanician's Guild"),
    ("Technologies", "COINAGE", "Coinage"),
    ("Technologies", "CONSCRIPTION", "Conscription"),
    ("Units", "SIEGE_RAMS", "Siege Rams"),
    ("Units", "HEAVY_HORSE_ARCHERS", "Heavy Horse Archers"),
    ("Technologies", "MASONRY", "Masonry"),
    ("Miscellaneous", "ARMIES_OVERVIEW", "Medieval Armies: Overview"),
    ("Technologies", "CHEMISTRY", "Chemistry"),
    ("Technologies", "HAND_CART", "Hand Cart"),
    ("Units", "BOMBARD_CANNONS", "Bombard Cannons"),
    ("Technologies", "FLETCHING", "Fletching"),
    ("Great Conquests", "MONGOL_EXPANSION", "The Mongol Expansion"),
    ("Great Conquests", "HUNDRED_YEARS_WAR", "The Hundred Years War"),
    ("Technologies", "TOWN_WATCH", "Town Watch"),
    ("Technologies", "SPIES", "Spies"),
    ("Technologies", "CHAIN_MAIL", "Chain Mail Armor"),
    ("Miscellaneous", "CASTLE_DEFENSE", "Castle Defense"),
    ("Technologies", "REDEMPTION", "Redemption"),
    ("Technologies", "BALLISTICS", "Ballistics"),
    ("Units", "SCOUT_CAVALRY", "Scout Cavalry"),
    ("Miscellaneous", "ARMIES_STRATEGY", "Medieval Armies: Strategy"),
    ("Technologies", "ARCHITECTURE", "Architecture"),
    ("Units", "SKIRMISHERS", "Skirmishers"),
    ("Technologies", "HUSBANDRY", "Husbandry"),
    ("Units", "MEN_AT_ARMS", "Men-at-Arms"),
    ("Technologies", "LEATHER_SOLES", "Hard Leather Soles"),
    ("Technologies", "PLATE_BARDING", "Plate Barding Armor"),
    ("Miscellaneous", "ARMIES_ORGANIZATION", "Medieval Armies: Organization"),
    ("Units", "ARBALESTERS", "Arbalesters"),
    ("Civilizations", "SARACENS", "Saracens"),
    ("Miscellaneous", "WEAPONS_HAND", "Medieval Weapons: Hand"),
    ("Technologies", "MERCHANTS", "Merchant Network"),
    ("Technologies", "PADDED_ARMOR", "Padded Archer Armor"),
    ("Miscellaneous", "FEUDALISM_KNIGHTS", "Feudalism: Knights"),
    ("Buildings", "TOWER", "Tower"),
    ("Technologies", "MURDER_HOLES", "Murder Holes"),
    ("Technologies", "ADV_MINING", "Advanced Mining"),
    ("Technologies", "BODKIN_ARROW", "Bodkin Arrow"),
    ("Civilizations", "FRANKS", "Franks"),
    ("Technologies", "TOURNAMENTS", "Archery Tournaments"),
    ("Buildings", "WONDER", "Wonder"),
    ("Units", "CROSSBOWMEN", "Crossbowmen"),
    ("Technologies", "SIEGE_ENG", "Siege Engineers"),
    ("Civilizations", "JAPANESE", "Japanese"),
    ("Technologies", "TREAD_CRANE", "Treadmill Crane"),
    ("Technologies", "LOOM", "Loom"),
    ("Units", "PIKEMEN", "Pikemen"),
    ("Units", "LONGSWORDSMEN", "Longswordsmen"),
    ("Miscellaneous", "WARFARE_OVERVIEW", "Medieval Warfare: Overview"),
    ("Technologies", "ATONEMENT", "Atonement"),
    ("Technologies", "BRACERS", "Bracers"),
    ("Technologies", "IRON_CASTING", "Iron Casting"),
    ("Miscellaneous", "CASTLE_EVOLUTION", "Castle Evolution"),
    ("Units", "MONKS", "Monks"),
    ("Units", "RAMS", "Rams"),
    ("Heroes", "RICHARD", "Richard I (the Lionhearted)"),
    ("Units", "KNIGHTS", "Knights"),
    ("Miscellaneous", "FEUDALISM_OVERVIEW", "Feudalism: Overview"),
    ("Technologies", "CHAIN_BARDING", "Chain Barding Armor"),
    ("Technologies", "HEAVY_PLOW", "Heavy Plow"),
    ("Miscellaneous", "WEAPONS_CAVALRY", "Medieval Weapons: Cavalry"),
    ("Technologies", "CROP_ROTATION", "Crop Rotation"),
    ("Units", "TREBUCHETS", "Trebuchets"),
    ("Technologies", "SAPPERS", "Sappers"),
    ("Technologies", "HORSE_COLLAR", "Horse Collar"),
    ("Buildings", "MARKET", "Market"),
    ("Technologies", "RING_ARMOR", "Ring Archer Armor"),
    ("Units", "HORSE_ARCHERS", "Horse Archers"),
    ("Miscellaneous", "FEUDALISM_CONTRACT", "Feudalism: The Contract"),
    ("Buildings", "MILL", "Mill"),
    ("Buildings", "MINE", "Mine"),
    ("Civilizations", "MONGOLS", "Mongols"),
    ("Technologies", "CARTOGRAPHY", "Cartography"),
    ("Ages", "DARK_AGE", "Dark Age"),
    ("Units", "CHU_KO_NU", "Chinese Chu Ko Nu"),
    ("Technologies", "LEATHER_ARMOR", "Leather Archer Armor"),
    ("Buildings", "BARRACKS", "Barracks"),
    ("Miscellaneous", "CASTLE_SIEGE", "Castle Siege"),
    ("Technologies", "BLAST_FURNACE", "Blast Furnace"),
    ("Heroes", "MINAMOTO", "Minamoto Yoshitsune"),
    ("Buildings", "STABLE", "Stables"),
    ("Units", "SAMURAI", "Samurai"),
    ("Civilizations", "BRITONS", "Britons"),
    ("Heroes", "GENGHIS_KHAN", "Genghis Khan"),
    ("Technologies", "HOARDINGS", "Hoardings"),
    ("Technologies", "TRACKING", "Tracking"),
    ("Technologies", "SCALE_BARDING", "Scale Barding Armor"),
    ("Technologies", "GUILDS", "Guilds"),
    ("Technologies", "TRADING", "Trading"),
    ("Buildings", "BLACKSMITH", "Blacksmith"),
    ("Units", "ONAGERS", "Onagers"),
    ("Units", "LONGBOWMEN", "Longbowmen"),
    ("Miscellaneous", "WEAPONS_GUNPOWDER", "Medieval Weapons: Gunpowder"),
    ("Heroes", "SALADIN", "Saladin"),
    ("Units", "CAMELS", "Camels"),
    ("Ages", "CASTLE_AGE", "Castle Age"),
    ("Units", "LIGHT_CAVALRY", "Light Cavalry"),
    ("Technologies", "FORGING", "Forging"),
    ("Units", "HEAVY_CAMELS", "Heavy Camels"),
    ("Great Conquests", "GENPEI_WAR", "The Genpei War"),
    ("Technologies", "ILLUMINATION", "Illumination"),
    ("Buildings", "UNIVERSITY", "University"),
    ("Technologies", "ARENA", "Arena"),
    ("Miscellaneous", "ARMIES_TACTICS", "Medieval Armies: Tactics"),
    ("Buildings", "TOWN_CENTER", "Town Center"),
    ("Technologies", "WHEELBARROW", "Wheelbarrow"),
    ("Units", "CAVALIERS", "Cavaliers"),
    ("Units", "CHAMPIONS", "Champions"),
    ("Ages", "IMPERIAL_AGE", "Imperial Age"),
    ("Buildings", "CASTLE", "Castle"),
    ("Units", "WAR_ELEPHANTS", "Persian War Elephants"),
    ("Buildings", "SIEGE_WORKSHOP", "Siege Workshop"),
    ("Technologies", "TOWN_SCOUTS", "Town Scouts"),
    ("Technologies", "BANKING", "Banking"),
    ("Miscellaneous", "WEAPONS_OVERVIEW", "Medieval Weapons: Overview"),
    ("Units", "MILITIA", "Militia"),
    ("Units", "VILLAGERS", "Villagers"),
    ("Technologies", "SCALE_MAIL", "Scale Mail Armor"),
    ("Ages", "FEUDAL_AGE", "Feudal Age"),
]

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
    "SPEARMEN": "SPEARMEN",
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

    # Part 2: section -> (intro paragraphs, {title: paragraphs}).
    library = {}
    entries = None
    for block in re.split(r"^(#{3,4} .*)$", p2, flags=re.M)[1:]:
        if block.startswith("#"):
            head = re.match(r"(#{3,4}) (.*?)  \(id \d+; text \w+ @0x[0-9a-f]+\)$", block)
            if not head:
                fail(f"bad Part 2 heading {block!r}")
            level, title = head.groups()
            continue
        paras = [p.strip() for p in re.split(r"\n\s*\n", block) if p.strip()]
        if level == "###":
            entries = {}
            library[title] = (paras, entries)
        else:
            entries[title] = paras
    return named, strings, library


def article_paragraphs(title, paras):
    # Some articles open with their own title as a heading.
    if paras and paras[0] == title:
        paras = paras[1:]
    out = []
    for p in paras:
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

    named, strings, library = load_dump()

    sections = {sec: sec.replace(" ", "") for sec, _, _ in ARTICLES}
    if set(library) != set(sections):
        fail(f"Part 2 sections {sorted(library)} differ from ours {sorted(sections)}")
    found = {(sec, title) for sec, (_, entries) in library.items() for title in entries}
    ours = {(sec, title) for sec, _, title in ARTICLES}
    if found != ours:
        fail(f"Part 2 entries not in ARTICLES: {sorted(found - ours)}; "
             f"in ARTICLES only: {sorted(ours - found)}")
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
    w.append("    sections: {")
    for sec, (intro, _) in library.items():
        w.append(f"        {sections[sec]}: {ron_str(' '.join(intro))},")
    w.append("    },")
    w.append("    articles: [")
    for sec, aid, title in ARTICLES:
        w.append("        (")
        w.append(f"            id: {ron_str(aid)},")
        w.append(f"            title: {ron_str(title)},")
        w.append(f"            section: {sec.replace(' ', '')},")
        w.append("            paragraphs: [")
        for p in article_paragraphs(title, library[sec][1][title]):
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
