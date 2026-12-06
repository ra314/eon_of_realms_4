//! The DS AI's data, as read from the ROM (Design Docs/ROM Findings/AI.md §2–§3): the nine
//! personality files (`Attila1-3`, `Ave1-3`, `Turtle1-3`) and the resource tree files
//! (`3c5a1988` Army, `6b2f80bf` Building, `e95cb7a6` Research). Q8 values: 256 = 1.0.

use crate::data::building::BuildingKind;
use crate::state::{AiPersonality, Difficulty};

/// A personality "like" slot (table at arm9 0x0219fc54). `Improvement` is the hash 07d01ebb,
/// whose name is not in the ROM; it tags the economy upgrades (Wheelbarrow, Mining, Market...).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tag {
    // The category tags fill slots 0–1; research and buildings carry them separately
    // (483547c6) and no score reads them.
    #[allow(dead_code)]
    Military,
    #[allow(dead_code)]
    Economic,
    Improvement,
    Aggressive,
    Defensive,
    Infantry,
    Ranged,
    Cavalry,
    Siege,
    Monk,
}

impl Tag {
    pub fn slot(self) -> usize {
        self as usize
    }

    /// The four unit-class tags: a research gets +2 for one only when it is the favourite.
    pub fn is_class(self) -> bool {
        matches!(
            self,
            Tag::Infantry | Tag::Ranged | Tag::Cavalry | Tag::Siege
        )
    }
}

/// One personality file. The per-age {a, b, c} triple (key 439a6384) is left out: only its
/// age-0 slot is ever filled, so the per-turn base weights are the same for every file.
#[derive(Clone, Copy, Debug)]
pub struct Personality {
    /// Key bca178bb: how often it attacks and how much it builds army over economy.
    pub aggression: u32,
    /// Key 31a7c76f: rises with difficulty. The battle rules once thought to read it read
    /// aggression (ROM Findings/AI.md §6–7); kept for the data tables.
    #[allow(dead_code)]
    pub skill: u32,
    /// Key bcde71b1 (TacticalManager +0xd8): Hard only; sees Wonders and relics through fog.
    pub hard_flag: bool,
    /// `dd3be10a` (tactics +0xd9): set at Medium and Hard. Flags are rebuilt only once explored,
    /// and resource sites may be unexplored; at Easy it is the other way round.
    pub site_flag: bool,
    /// Key 91cd6f87, indexed by `Tag::slot`.
    pub likes: [u32; 10],
}

/// The ROM file for this personality and difficulty; `None` for personalities that are not
/// DS ports.
pub fn personality(p: AiPersonality, d: Difficulty) -> Option<Personality> {
    let i = match d {
        Difficulty::Easy => 0,
        Difficulty::Medium => 1,
        Difficulty::Hard => 2,
    };
    let (aggression, skill, likes) = match p {
        AiPersonality::DsAttila => (
            [256, 256, 256],
            [102, 153, 230],
            [4, 2, 1, 5, 1, 1, 1, 1, 1, 1],
        ),
        AiPersonality::DsAve => ([128, 128, 128], [153, 204, 256], [1; 10]),
        AiPersonality::DsTurtle => (
            [51, 64, 89],
            [256, 256, 256],
            [1, 3, 3, 1, 5, 1, 1, 1, 1, 1],
        ),
        _ => return None,
    };
    Some(Personality {
        aggression: aggression[i],
        skill: skill[i],
        hard_flag: i == 2,
        site_flag: i >= 1,
        likes,
    })
}

/// A building leaf (`6b2f80bf`): base score `8026e6e6`, bonus `48b0809c` while none is owned,
/// `maximum`, and the class tag that earns +2 when it is the favourite.
pub struct BuildingLeaf {
    pub kind: BuildingKind,
    pub base: i32,
    pub if_none: i32,
    pub maximum: Option<u32>,
    pub tag: Option<Tag>,
}

pub const BUILDINGS: &[BuildingLeaf] = &[
    BuildingLeaf {
        kind: BuildingKind::TownCenter,
        base: 10,
        if_none: 0,
        maximum: None,
        tag: None,
    },
    BuildingLeaf {
        kind: BuildingKind::Tower,
        base: 2,
        if_none: 0,
        maximum: None,
        tag: None,
    },
    BuildingLeaf {
        kind: BuildingKind::Wonder,
        base: 5,
        if_none: 0,
        maximum: Some(1),
        tag: None,
    },
    BuildingLeaf {
        kind: BuildingKind::Mine,
        base: 15,
        if_none: 0,
        maximum: None,
        tag: None,
    },
    BuildingLeaf {
        kind: BuildingKind::Mill,
        base: 9,
        if_none: 0,
        maximum: None,
        tag: None,
    },
    BuildingLeaf {
        kind: BuildingKind::Farm,
        base: 6,
        if_none: 0,
        maximum: None,
        tag: None,
    },
    BuildingLeaf {
        kind: BuildingKind::Barracks,
        base: 5,
        if_none: 0,
        maximum: Some(5),
        tag: Some(Tag::Infantry),
    },
    BuildingLeaf {
        kind: BuildingKind::ArcheryRange,
        base: 5,
        if_none: 0,
        maximum: Some(5),
        tag: Some(Tag::Ranged),
    },
    BuildingLeaf {
        kind: BuildingKind::Stable,
        base: 2,
        if_none: 0,
        maximum: Some(5),
        tag: Some(Tag::Cavalry),
    },
    BuildingLeaf {
        kind: BuildingKind::SiegeWorkshop,
        base: 5,
        if_none: 0,
        maximum: Some(5),
        tag: Some(Tag::Siege),
    },
    BuildingLeaf {
        kind: BuildingKind::Church,
        base: 5,
        if_none: 5,
        maximum: Some(3),
        tag: None,
    },
    BuildingLeaf {
        kind: BuildingKind::Castle,
        base: 4,
        if_none: 7,
        maximum: Some(4),
        tag: None,
    },
    BuildingLeaf {
        kind: BuildingKind::Market,
        base: 4,
        if_none: 5,
        maximum: Some(3),
        tag: None,
    },
    BuildingLeaf {
        kind: BuildingKind::Blacksmith,
        base: 10,
        if_none: 0,
        maximum: Some(1),
        tag: None,
    },
    BuildingLeaf {
        kind: BuildingKind::University,
        base: 8,
        if_none: 0,
        maximum: Some(1),
        tag: None,
    },
];

/// A research leaf (`e95cb7a6`): our tech id, base score `8026e6e6`, the sum of its benefit
/// multipliers, and its tags. The ROM reads the benefit's object under the wrong key
/// (42d8bb23, the data uses 13ac2e7f), so a benefit adds its multiplier and nothing else.
pub const RESEARCH: &[(&str, i32, i32, &[Tag])] = &[
    ("LOOM", 4, 0, &[]),
    ("TOWN_WATCH", 4, 1, &[Tag::Defensive]),
    ("WHEELBARROW", 4, 0, &[Tag::Improvement]),
    ("TOWN_PATROL", 4, 1, &[Tag::Defensive]),
    ("HAND_CART", 4, 0, &[Tag::Improvement]),
    ("SCALE_MAIL", 2, 1, &[Tag::Infantry]),
    ("SCALE_BARDING", 2, 1, &[Tag::Cavalry]),
    ("FLETCHING", 2, 1, &[Tag::Ranged]),
    ("PADDED_ARMOR", 2, 1, &[Tag::Ranged]),
    ("FORGING", 2, 2, &[Tag::Infantry, Tag::Cavalry]),
    ("CHAIN_MAIL", 2, 1, &[Tag::Infantry]),
    ("CHAIN_BARDING", 2, 1, &[Tag::Cavalry]),
    ("BODKIN_ARROW", 2, 1, &[Tag::Ranged]),
    ("LEATHER_ARMOR", 2, 1, &[Tag::Ranged]),
    ("IRON_CASTING", 2, 2, &[Tag::Infantry, Tag::Cavalry]),
    ("PLATE_MAIL", 2, 1, &[Tag::Infantry]),
    ("PLATE_BARDING", 2, 1, &[Tag::Cavalry]),
    ("BRACERS", 2, 1, &[Tag::Ranged]),
    ("RING_ARMOR", 2, 1, &[Tag::Ranged]),
    ("BLAST_FURNACE", 2, 2, &[Tag::Infantry, Tag::Cavalry]),
    ("REDEMPTION", 1, 4, &[Tag::Monk]),
    ("FERVOR", 1, 4, &[Tag::Monk]),
    ("SANCTITY", 1, 4, &[Tag::Monk]),
    ("ATONEMENT", 1, 4, &[Tag::Monk]),
    ("PRINTING", 1, 4, &[Tag::Monk]),
    ("ILLUMINATION", 1, 4, &[]),
    ("FAITH", 1, 4, &[Tag::Monk]),
    ("ADV_MINING", 6, 1, &[Tag::Improvement]),
    ("SHAFT_MINING", 6, 1, &[Tag::Improvement]),
    ("HORSE_COLLAR", 6, 2, &[Tag::Improvement]),
    ("HEAVY_PLOW", 6, 2, &[Tag::Improvement]),
    (
        "CROP_ROTATION",
        6,
        2,
        &[Tag::Improvement, Tag::Siege, Tag::Aggressive],
    ),
    ("TRACKING", 1, 1, &[Tag::Improvement]),
    ("ARENA", 4, 1, &[Tag::Improvement]),
    ("HUSBANDRY", 4, 1, &[Tag::Cavalry]),
    ("SQUIRES", 2, 1, &[Tag::Cavalry]),
    ("CARTOGRAPHY", 1, 1, &[]),
    ("TRADING", 4, 0, &[Tag::Improvement]),
    ("COINAGE", 4, 1, &[Tag::Improvement]),
    ("BANKING", 4, 0, &[Tag::Improvement]),
    ("MERCHANTS", 4, 1, &[Tag::Aggressive]),
    ("GUILDS", 4, 0, &[Tag::Improvement]),
    ("SAPPERS", 3, 1, &[Tag::Aggressive]),
    ("HOARDINGS", 3, 0, &[Tag::Defensive]),
    ("SPIES", 5, 0, &[]),
    ("BALLISTICS", 2, 1, &[Tag::Aggressive]),
    ("MURDER_HOLES", 3, 1, &[Tag::Defensive]),
    ("MASONRY", 3, 2, &[Tag::Improvement]),
    ("SIEGE_ENG", 6, 1, &[Tag::Aggressive]),
    ("ARCHITECTURE", 3, 2, &[Tag::Defensive]),
    ("CHEMISTRY", 4, 2, &[Tag::Ranged, Tag::Siege]),
    ("TOWN_SCOUTS", 3, 0, &[]),
    ("LEATHER_SOLES", 20, 0, &[]),
    ("WEAPONSMITHS", 3, 0, &[Tag::Aggressive]),
    ("CONSCRIPTION", 4, 1, &[Tag::Infantry]),
    ("TOURNAMENTS", 4, 1, &[Tag::Ranged]),
    ("FLAMING_ARROWS", 4, 1, &[Tag::Ranged]),
    ("MECH_GUILD", 4, 1, &[Tag::Siege]),
];

/// The unit groups under Army (`3c5a1988`); Hero and Mercenary are single leaves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Group {
    Infantry,
    Cavalry,
    Ranged,
    Siege,
    Monk,
    Support,
}

/// A Train leaf: its group, our unit kinds of the line (lowest age first), and the research
/// it needs (`42d8bb23`). Civ-only lines are offered only to their civ by the engine.
pub struct Line {
    pub name: &'static str,
    pub group: Group,
    pub units: &'static [&'static str],
    pub requires: Option<&'static str>,
}

pub const LINES: &[Line] = &[
    Line {
        name: "Militia",
        group: Group::Infantry,
        units: &[
            "MILITIA",
            "MEN_AT_ARMS",
            "LONGSWORDSMEN",
            "DOUBLE_HANDED_SWORDSMEN",
        ],
        requires: None,
    },
    Line {
        name: "Champion",
        group: Group::Infantry,
        units: &["CHAMPIONS"],
        requires: Some("ARENA"),
    },
    Line {
        name: "Spearman",
        group: Group::Infantry,
        units: &["SPEARMEN", "PIKEMEN", "ELITE_PIKEMEN"],
        requires: None,
    },
    Line {
        name: "Samurai",
        group: Group::Infantry,
        units: &["SAMURAI", "ELITE_SAMURAI"],
        requires: None,
    },
    Line {
        name: "Throwing_Axeman",
        group: Group::Infantry,
        units: &["THROWING_AXEMEN", "ELITE_THROWING_AXEMEN"],
        requires: None,
    },
    Line {
        name: "Scout_Cavalry",
        group: Group::Cavalry,
        units: &["SCOUT_CAVALRY"],
        requires: None,
    },
    Line {
        name: "Light_Cavalry",
        group: Group::Cavalry,
        units: &["LIGHT_CAVALRY"],
        requires: None,
    },
    Line {
        name: "Knight",
        group: Group::Cavalry,
        units: &["KNIGHTS", "CAVALIERS"],
        requires: None,
    },
    Line {
        name: "Paladin",
        group: Group::Cavalry,
        units: &["PALADINS"],
        requires: Some("SQUIRES"),
    },
    Line {
        name: "Camel",
        group: Group::Cavalry,
        units: &["CAMELS", "HEAVY_CAMELS"],
        requires: None,
    },
    Line {
        name: "Mameluke",
        group: Group::Cavalry,
        units: &["MAMELUKES", "ELITE_MAMELUKES"],
        requires: None,
    },
    Line {
        name: "Archer",
        group: Group::Ranged,
        units: &["ARCHERS", "ELITE_ARCHERS"],
        requires: None,
    },
    Line {
        name: "Crossbowman",
        group: Group::Ranged,
        units: &["CROSSBOWMEN", "ARBALESTERS"],
        requires: None,
    },
    Line {
        name: "Skirmisher",
        group: Group::Ranged,
        units: &["SKIRMISHERS", "ELITE_SKIRMISHERS", "EXPERT_SKIRMISHERS"],
        requires: None,
    },
    Line {
        name: "Horse_Archer",
        group: Group::Ranged,
        units: &["HORSE_ARCHERS", "HEAVY_HORSE_ARCHERS"],
        requires: None,
    },
    Line {
        name: "Hand_Cannoneer",
        group: Group::Ranged,
        units: &["HAND_CANNONEERS"],
        requires: Some("CHEMISTRY"),
    },
    Line {
        name: "Mangudai",
        group: Group::Ranged,
        units: &["MANGUDAI", "ELITE_MANGUDAI"],
        requires: None,
    },
    Line {
        name: "Longbowman",
        group: Group::Ranged,
        units: &["LONGBOWMEN", "ELITE_LONGBOWMEN"],
        requires: None,
    },
    Line {
        name: "Scorpion",
        group: Group::Siege,
        units: &["SCORPIONS", "HEAVY_SCORPIONS"],
        requires: None,
    },
    Line {
        name: "Onager",
        group: Group::Siege,
        units: &["ONAGERS"],
        requires: None,
    },
    Line {
        name: "Bombard_Cannon",
        group: Group::Siege,
        units: &["BOMBARD_CANNONS"],
        requires: Some("CHEMISTRY"),
    },
    Line {
        name: "Trebuchet",
        group: Group::Siege,
        units: &["TREBUCHET"],
        requires: Some("SIEGE_ENG"),
    },
    Line {
        name: "Battering_Ram",
        group: Group::Siege,
        units: &["BATTERING_RAMS", "SIEGE_RAMS"],
        requires: None,
    },
    Line {
        name: "Monk",
        group: Group::Monk,
        units: &["MONKS", "ELITE_MONKS"],
        requires: None,
    },
    Line {
        name: "Villager",
        group: Group::Support,
        units: &["VILLAGER"],
        requires: None,
    },
];
