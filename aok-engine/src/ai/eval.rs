//! Scoring a state for the AI (ARCHITECTURE.md §14.7): a trait over the feature vector, so a
//! tuned or learned evaluator can replace the hand-written one (§14.10).

use super::features::{Feature, Features};
use std::collections::BTreeMap;

pub trait Evaluator: Send + Sync {
    /// Higher is better for the player the features were extracted for.
    fn evaluate(&self, features: &Features) -> f32;
}

/// A weighted sum of the features.
#[derive(Clone, Debug, PartialEq)]
pub struct LinearEvaluator {
    pub weights: [f32; Feature::COUNT],
}

impl LinearEvaluator {
    /// Weights by feature; a missing feature weighs 0.
    pub fn new(weights: &BTreeMap<Feature, f32>) -> Self {
        let mut w = [0.0; Feature::COUNT];
        for (f, v) in weights {
            w[*f as usize] = *v;
        }
        Self { weights: w }
    }
}

impl Evaluator for LinearEvaluator {
    fn evaluate(&self, features: &Features) -> f32 {
        self.weights
            .iter()
            .zip(&features.values)
            .map(|(w, v)| w * v)
            .sum()
    }
}
