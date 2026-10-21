//! The in-game library and other descriptive text (`library.ron`): the original's encyclopedia
//! articles, technology effects and blurbs, civilization bonuses, hero power and ability
//! descriptions, and match setting descriptions. Display only; no rule reads it.

use super::building::BuildingKind;
use super::unit::Ability;
use super::{Age, CivId, TechId, UnitKind};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Library {
    /// The library's opening line.
    pub intro: String,
    /// Each section's opening line.
    pub sections: BTreeMap<LibrarySection, String>,
    pub articles: Vec<Article>,
    /// Article id per unit. Elite and bonus units share their base unit's article.
    pub units: BTreeMap<UnitKind, String>,
    pub buildings: BTreeMap<BuildingKind, String>,
    pub techs: BTreeMap<TechId, TechText>,
    pub civs: BTreeMap<CivId, CivText>,
    pub ages: BTreeMap<Age, AgeText>,
    /// Description per hero power name.
    pub hero_powers: BTreeMap<String, String>,
    pub abilities: BTreeMap<Ability, AbilityText>,
    /// Description per match setting, keyed as the setup menu names them.
    pub settings: BTreeMap<String, String>,
}

impl Library {
    pub fn article(&self, id: &str) -> Option<&Article> {
        self.articles.iter().find(|a| a.id == id)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum LibrarySection {
    Units,
    Buildings,
    Technologies,
    Civilizations,
    Heroes,
    Ages,
    GreatConquests,
    Miscellaneous,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Article {
    pub id: String,
    pub title: String,
    pub section: LibrarySection,
    /// A paragraph starting with "# " is a subheading.
    pub paragraphs: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TechText {
    pub article: Option<String>,
    /// The original's one-line effect summary.
    pub effect: String,
    /// A short history, shorter than the article.
    pub blurb: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CivText {
    pub article: String,
    /// The original's summary of the civ's income bonus, discounts and premiums.
    pub bonuses: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AgeText {
    pub article: String,
    /// Shown on reaching the age; the Dark Age has none.
    pub quote: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AbilityText {
    pub name: String,
    pub text: String,
}
