//! The single modifier stack (ARCHITECTURE.md §7): effective ATK, DEF and range, and every
//! cost. Pure functions over `&GameState` and `&GameData`.

pub mod cost;
pub mod source;
pub mod stack;

pub use cost::{CostKind, demolish_refund, effective_cost, repair_cost};
pub use source::{ModifierSource, total_pct};
pub use stack::{
    apply_pct, atk_modifiers, base_stats, def_modifiers, effective_atk, effective_def,
    effective_range, ribbons,
};
