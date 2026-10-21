//! The closed sets of game content, one enum each (ARCHITECTURE.md §4.1). Each variant is
//! written by its data name (`"KNIGHTS"`) in RON, map files, saves and the frontend's JSON.
//! Variants are declared in the order of their names, so ordering is the same as by name.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;

macro_rules! name_enum {
    ($(#[$meta:meta])* $name:ident { $($variant:ident = $s:literal,)* }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum $name {
            $($variant,)*
        }

        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$variant,)*];
            pub const COUNT: usize = Self::ALL.len();

            pub const fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $s,)*
                }
            }

            /// The variant written as `name` in data files, if any.
            pub fn from_name(name: &str) -> Option<Self> {
                match name {
                    $($s => Some(Self::$variant),)*
                    _ => None,
                }
            }

            /// Position in `ALL`, for tables indexed by this enum.
            pub const fn index(self) -> usize {
                self as usize
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(self.as_str())
            }
        }

        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.serialize_str(self.as_str())
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let name = std::borrow::Cow::<str>::deserialize(d)?;
                Self::from_name(&name).ok_or_else(|| {
                    serde::de::Error::custom(format!(
                        concat!("unknown ", stringify!($name), " {:?}"),
                        name
                    ))
                })
            }
        }
    };
}

name_enum!(
    /// A unit type, e.g. `"KNIGHTS"`. Keys `units.ron`.
    UnitKind {
        Arbalesters = "ARBALESTERS",
        Archers = "ARCHERS",
        BatteringRams = "BATTERING_RAMS",
        BombardCannons = "BOMBARD_CANNONS",
        Camels = "CAMELS",
        Cavaliers = "CAVALIERS",
        CelticWoadRaiders = "CELTIC_WOAD_RAIDERS",
        Champions = "CHAMPIONS",
        ChineseChuKoNu = "CHINESE_CHU_KO_NU",
        Crossbowmen = "CROSSBOWMEN",
        DarkRam = "DARK_RAM",
        Dopplehanders = "DOPPLEHANDERS",
        DoubleHandedSwordsmen = "DOUBLE_HANDED_SWORDSMEN",
        EliteArchers = "ELITE_ARCHERS",
        EliteCelticWoadRaiders = "ELITE_CELTIC_WOAD_RAIDERS",
        EliteChineseChuKoNu = "ELITE_CHINESE_CHU_KO_NU",
        EliteKnightsTemplar = "ELITE_KNIGHTS_TEMPLAR",
        EliteLongbowmen = "ELITE_LONGBOWMEN",
        EliteMamelukes = "ELITE_MAMELUKES",
        EliteMangudai = "ELITE_MANGUDAI",
        EliteMonks = "ELITE_MONKS",
        ElitePersianWarElephants = "ELITE_PERSIAN_WAR_ELEPHANTS",
        ElitePikemen = "ELITE_PIKEMEN",
        EliteSamurai = "ELITE_SAMURAI",
        EliteSkirmishers = "ELITE_SKIRMISHERS",
        EliteThrowingAxemen = "ELITE_THROWING_AXEMEN",
        EliteTurkishJanissaries = "ELITE_TURKISH_JANISSARIES",
        EliteVikingBerserkers = "ELITE_VIKING_BERSERKERS",
        ExpertSkirmishers = "EXPERT_SKIRMISHERS",
        GenghisKhan = "GENGHIS_KHAN",
        GenoeseCrossbowmen = "GENOESE_CROSSBOWMEN",
        HandCannoneers = "HAND_CANNONEERS",
        HeavyCamels = "HEAVY_CAMELS",
        HeavyHorseArchers = "HEAVY_HORSE_ARCHERS",
        HeavyScorpions = "HEAVY_SCORPIONS",
        HorseArchers = "HORSE_ARCHERS",
        JoanOfArc = "JOAN_OF_ARC",
        Knights = "KNIGHTS",
        KnightsOfTheRound = "KNIGHTS_OF_THE_ROUND",
        KnightsTemplar = "KNIGHTS_TEMPLAR",
        LightCavalry = "LIGHT_CAVALRY",
        Longbowmen = "LONGBOWMEN",
        Longswordsmen = "LONGSWORDSMEN",
        Mamelukes = "MAMELUKES",
        Mangudai = "MANGUDAI",
        MenAtArms = "MEN_AT_ARMS",
        Militia = "MILITIA",
        MinamotoYoshitsune = "MINAMOTO_YOSHITSUNE",
        Monks = "MONKS",
        MonsMeg = "MONS_MEG",
        Onagers = "ONAGERS",
        Paladins = "PALADINS",
        PersianWarElephants = "PERSIAN_WAR_ELEPHANTS",
        Pikemen = "PIKEMEN",
        RichardTheLionheart = "RICHARD_THE_LIONHEART",
        Saladin = "SALADIN",
        Samurai = "SAMURAI",
        Scorpions = "SCORPIONS",
        ScoutCavalry = "SCOUT_CAVALRY",
        SiegeRams = "SIEGE_RAMS",
        Skirmishers = "SKIRMISHERS",
        Spearmen = "SPEARMEN",
        SwissPikemen = "SWISS_PIKEMEN",
        ThrowingAxemen = "THROWING_AXEMEN",
        Trebuchet = "TREBUCHET",
        TurkishJanissaries = "TURKISH_JANISSARIES",
        VikingBerserkers = "VIKING_BERSERKERS",
        Villager = "VILLAGER",
        WarWolf = "WAR_WOLF",
        WelshBowmen = "WELSH_BOWMEN",
    }
);

name_enum!(
    /// A technology, e.g. `"IRON_CASTING"`. Keys `techs.ron`.
    TechId {
        AdvMining = "ADV_MINING",
        Architecture = "ARCHITECTURE",
        Arena = "ARENA",
        Atonement = "ATONEMENT",
        Ballistics = "BALLISTICS",
        Banking = "BANKING",
        BlastFurnace = "BLAST_FURNACE",
        BodkinArrow = "BODKIN_ARROW",
        Bracers = "BRACERS",
        Cartography = "CARTOGRAPHY",
        ChainBarding = "CHAIN_BARDING",
        ChainMail = "CHAIN_MAIL",
        Chemistry = "CHEMISTRY",
        Coinage = "COINAGE",
        Conscription = "CONSCRIPTION",
        CropRotation = "CROP_ROTATION",
        Faith = "FAITH",
        Fervor = "FERVOR",
        FlamingArrows = "FLAMING_ARROWS",
        Fletching = "FLETCHING",
        Forging = "FORGING",
        Guilds = "GUILDS",
        HandCart = "HAND_CART",
        HeavyPlow = "HEAVY_PLOW",
        Hoardings = "HOARDINGS",
        HorseCollar = "HORSE_COLLAR",
        Husbandry = "HUSBANDRY",
        Illumination = "ILLUMINATION",
        IronCasting = "IRON_CASTING",
        LeatherArmor = "LEATHER_ARMOR",
        LeatherSoles = "LEATHER_SOLES",
        Loom = "LOOM",
        Masonry = "MASONRY",
        MechGuild = "MECH_GUILD",
        Merchants = "MERCHANTS",
        MurderHoles = "MURDER_HOLES",
        PaddedArmor = "PADDED_ARMOR",
        PlateBarding = "PLATE_BARDING",
        PlateMail = "PLATE_MAIL",
        Printing = "PRINTING",
        Redemption = "REDEMPTION",
        RingArmor = "RING_ARMOR",
        Sanctity = "SANCTITY",
        Sappers = "SAPPERS",
        ScaleBarding = "SCALE_BARDING",
        ScaleMail = "SCALE_MAIL",
        ShaftMining = "SHAFT_MINING",
        SiegeEng = "SIEGE_ENG",
        Spies = "SPIES",
        Squires = "SQUIRES",
        Tournaments = "TOURNAMENTS",
        TownPatrol = "TOWN_PATROL",
        TownScouts = "TOWN_SCOUTS",
        TownWatch = "TOWN_WATCH",
        Tracking = "TRACKING",
        Trading = "TRADING",
        TreadCrane = "TREAD_CRANE",
        Weaponsmiths = "WEAPONSMITHS",
        Wheelbarrow = "WHEELBARROW",
    }
);

name_enum!(
    /// A civilization, e.g. `"FRANKS"`. Keys `civs.ron`.
    CivId {
        Britons = "BRITONS",
        Franks = "FRANKS",
        Japanese = "JAPANESE",
        Mongols = "MONGOLS",
        Saracens = "SARACENS",
    }
);

name_enum!(
    /// A terrain type, e.g. `"PLAINS"`. Keys `terrain.ron`.
    TerrainType {
        Bridge = "BRIDGE",
        Chasm = "CHASM",
        Desert = "DESERT",
        DesertHills = "DESERT_HILLS",
        DesertMountain = "DESERT_MOUNTAIN",
        DesertRoad = "DESERT_ROAD",
        Ford = "FORD",
        Forest = "FOREST",
        Hills = "HILLS",
        HillsRoad = "HILLS_ROAD",
        Mountain = "MOUNTAIN",
        MountainRoad = "MOUNTAIN_ROAD",
        Ocean = "OCEAN",
        Plains = "PLAINS",
        PlainsRoad = "PLAINS_ROAD",
        River = "RIVER",
        Swamp = "SWAMP",
    }
);
