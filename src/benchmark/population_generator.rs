//! Population Generator for Benchmarks and Simulations (#1058)
//!
//! Generates realistic depositor sets with weighted distribution for load and
//! cost testing. Supports Zipf and log-normal distributions with mixed activity
//! levels, deterministic by seed for reproducibility.
//!
//! Usage:
//! - Generate depositor sets for performance tests
//! - Create synthetic user bases for runway simulators
//! - Documented parameters and defaults for easy configuration

use rand::distributions::{Distribution, WeightedIndex, LogNormal};
use rand::Rng;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Configuration for population generation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PopulationConfig {
    /// Number of depositors to generate.
    pub size: usize,
    /// Seed for deterministic generation.
    pub seed: u64,
    /// Distribution type: "zipf" or "lognormal".
    pub distribution: DistributionType,
    /// Zipf parameter (s > 0).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub zipf_s: Option<f64>,
    /// Log-normal parameters (mu, sigma).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lognormal_mu: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lognormal_sigma: Option<f64>,
    /// Activity level: "active", "mixed", or "passive".
    pub activity: ActivityLevel,
    /// Minimum stake amount in base units.
    pub min_stake: u128,
    /// Maximum stake amount in base units.
    pub max_stake: u128,
}

/// Distribution types supported.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DistributionType {
    /// Zipf distribution (power-law, skewed toward small values).
    Zipf,
    /// Log-normal distribution (bell-curved, realistic).
    LogNormal,
}

/// Activity levels for depositors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActivityLevel {
    /// All depositors are highly active.
    Active,
    /// Mix of active and passive depositors.
    Mixed,
    /// All depositors are mostly passive.
    Passive,
}

/// Generated depositor entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Depositor {
    /// Unique identifier.
    pub id: String,
    /// Stellar account address (formatted).
    pub address: String,
    /// Stake amount in base units.
    pub stake: u128,
    /// Activity level: active/mixed/passive.
    pub activity: ActivityLevel,
    /// Last activity ledger timestamp.
    pub last_activity: u64,
}

/// Generate a population of depositors.
///
/// # Arguments
///
/// * `config` - Configuration for population generation.
///
/// # Returns
///
/// A vector of `Depositor` entries.
pub fn generate_population(config: &PopulationConfig) -> Vec<Depositor> {
    let mut rng = rand::rngs::StdRng::seed_from_u64(config.seed);

    let depositors = match config.distribution {
        DistributionType::Zipf => generate_zipf_population(&mut rng, config),
        DistributionType::LogNormal => generate_lognormal_population(&mut rng, config),
    };

    depositors
}

/// Generate Zipf-distributed population.
fn generate_zipf_population(rng: &mut impl Rng, config: &PopulationConfig) -> Vec<Depositor> {
    let zipf_s = config.zipf_s.unwrap_or(1.5);
    let min_stake = config.min_stake;
    let max_stake = config.max_stake;
    let size = config.size;

    // Zipf weights: smaller values get higher weight
    let weights: Vec<f64> = (1..=size)
        .map(|i| {
            let rank = (size as f64) / (i as f64);
            rank.powf(-zipf_s)
        })
        .collect();

    let distribution = WeightedIndex::new(weights).unwrap();
    let mut depositors = Vec::with_capacity(size);

    let activity_match = |level: ActivityLevel| match config.activity {
        ActivityLevel::Active => level == ActivityLevel::Active,
        ActivityLevel::Passive => level == ActivityLevel::Passive,
        ActivityLevel::Mixed => rng.random(),
    };

    for i in 0..size {
        let weight_idx = distribution.sample(&mut rng);
        let stake = min_stake
            + (rng.random_range(min_stake..max_stake) - min_stake)
                .clamp(0, max_stake - min_stake);

        let activity = if activity_match(ActivityLevel::Mixed) {
            if rng.random() {
                ActivityLevel::Active
            } else {
                ActivityLevel::Passive
            }
        } else {
            config.activity
        };

        let last_activity = rng.random_range(0..=config.seed.saturating_sub(1000));

        depositors.push(Depositor {
            id: format!("user-{:06}", i),
            address: format!("GA{}", format!("{:055}", rng.random::<u64>() % 9_000_000_000_000_000_000 + 1_000_000_000_000_000_000)),
            stake,
            activity,
            last_activity,
        });
    }

    depositors
}

/// Generate Log-normal distributed population.
fn generate_lognormal_population(rng: &mut impl Rng, config: &PopulationConfig) -> Vec<Depositor> {
    let mu = config.lognormal_mu.unwrap_or(10.0);
    let sigma = config.lognormal_sigma.unwrap_or(2.0);
    let min_stake = config.min_stake;
    let max_stake = config.max_stake;
    let size = config.size;

    let mut depositors = Vec::with_capacity(size);

    let activity_match = |level: ActivityLevel| match config.activity {
        ActivityLevel::Active => level == ActivityLevel::Active,
        ActivityLevel::Passive => level == ActivityLevel::Passive,
        ActivityLevel::Mixed => rng.random(),
    };

    for i in 0..size {
        // Log-normal: sample from normal then exponentiate
        let log_stake = rng.normal_quantile(mu, sigma).max(0.0);
        let stake = (log_stake.exp() as u128)
            .clamp(min_stake, max_stake);

        let activity = if activity_match(ActivityLevel::Mixed) {
            if rng.random() {
                ActivityLevel::Active
            } else {
                ActivityLevel::Passive
            }
        } else {
            config.activity
        };

        let last_activity = rng.random_range(0..=config.seed.saturating_sub(1000));

        depositors.push(Depositor {
            id: format!("user-{:06}", i),
            address: format!("GA{}", format!("{:055}", rng.random::<u64>() % 9_000_000_000_000_000_000 + 1_000_000_000_000_000_000)),
            stake,
            activity,
            last_activity,
        });
    }

    depositors
}

/// Export population as JSON for test usage.
pub fn export_json(population: &[Depositor]) -> String {
    serde_json::to_string_pretty(population).unwrap()
}

/// Calculate stake distribution statistics.
pub fn statistics(population: &[Depositor]) -> StakeStatistics {
    let total_stake: u128 = population.iter().map(|d| d.stake).sum();
    let avg_stake: u128 = if population.is_empty() {
        0
    } else {
        total_stake / population.len() as u128
    };

    let max_stake: u128 = population
        .iter()
        .map(|d| d.stake)
        .max()
        .unwrap_or(0);

    let min_stake: u128 = population
        .iter()
        .map(|d| d.stake)
        .min()
        .unwrap_or(0);

    let active_count = population
        .iter()
        .filter(|d| d.activity == ActivityLevel::Active)
        .count();

    StakeStatistics {
        total_stake,
        average_stake: avg_stake,
        median_stake: median(population),
        max_stake,
        min_stake,
        active_count,
        active_percentage: (active_count as f64 / population.len() as f64) * 100.0,
    }
}

/// Calculate median stake.
fn median(population: &[Depositor]) -> u128 {
    let mut stakes: Vec<u128> = population.iter().map(|d| d.stake).collect();
    stakes.sort();
    let n = stakes.len();
    if n == 0 {
        return 0;
    }
    if n % 2 == 1 {
        stakes[n / 2]
    } else {
        (stakes[n / 2 - 1] + stakes[n / 2]) / 2
    }
}

/// Statistics about stake distribution.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StakeStatistics {
    /// Total stake across all depositors.
    pub total_stake: u128,
    /// Average stake per depositor.
    pub average_stake: u128,
    /// Median stake per depositor.
    pub median_stake: u128,
    /// Maximum stake held by any single depositor.
    pub max_stake: u128,
    /// Minimum stake held by any single depositor.
    pub min_stake: u128,
    /// Number of active depositors.
    pub active_count: usize,
    /// Percentage of active depositors.
    pub active_percentage: f64,
}

/// Default configuration for population generation.
pub fn default_config() -> PopulationConfig {
    PopulationConfig {
        size: 100,
        seed: 42,
        distribution: DistributionType::Zipf,
        zipf_s: Some(1.5),
        lognormal_mu: None,
        lognormal_sigma: None,
        activity: ActivityLevel::Mixed,
        min_stake: 1_000_000,
        max_stake: 1_000_000_000,
    }
}

/// Test module.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = default_config();
        assert_eq!(config.size, 100);
        assert_eq!(config.seed, 42);
        assert_eq!(config.distribution, DistributionType::Zipf);
        assert_eq!(config.activity, ActivityLevel::Mixed);
    }

    #[test]
    fn test_generate_population_zipf() {
        let config = PopulationConfig {
            size: 10,
            seed: 123,
            distribution: DistributionType::Zipf,
            zipf_s: Some(1.5),
            ..default_config()
        };
        let population = generate_population(&config);
        assert_eq!(population.len(), 10);
        for d in &population {
            assert!(d.stake >= config.min_stake);
            assert!(d.stake <= config.max_stake);
            assert!(
                d.activity == ActivityLevel::Active
                    || d.activity == ActivityLevel::Passive
                    || d.activity == ActivityLevel::Mixed
            );
        }
    }

    #[test]
    fn test_generate_population_lognormal() {
        let config = PopulationConfig {
            size: 10,
            seed: 123,
            distribution: DistributionType::LogNormal,
            lognormal_mu: Some(10.0),
            lognormal_sigma: Some(2.0),
            ..default_config()
        };
        let population = generate_population(&config);
        assert_eq!(population.len(), 10);
        for d in &population {
            assert!(d.stake >= config.min_stake);
            assert!(d.stake <= config.max_stake);
        }
    }

    #[test]
    fn test_export_json() {
        let config = default_config();
        let population = generate_population(&config);
        let json = export_json(&population);
        let parsed: Vec<Depositor> = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.len(), 100);
    }

    #[test]
    fn test_statistics() {
        let config = PopulationConfig {
            size: 5,
            seed: 42,
            distribution: DistributionType::Zipf,
            zipf_s: Some(1.5),
            ..default_config()
        };
        let population = generate_population(&config);
        let stats = statistics(&population);
        assert!(stats.total_stake > 0);
        assert!(stats.average_stake > 0);
        assert!(stats.max_stake >= stats.min_stake);
        assert!(stats.active_percentage >= 0.0);
        assert!(stats.active_percentage <= 100.0);
    }

    #[test]
    fn test_deterministic_by_seed() {
        let config1 = PopulationConfig {
            size: 10,
            seed: 42,
            ..default_config()
        };
        let config2 = PopulationConfig {
            size: 10,
            seed: 42,
            ..default_config()
        };
        let pop1 = generate_population(&config1);
        let pop2 = generate_population(&config2);
        assert_eq!(pop1, pop2);
    }

    #[test]
    fn test_different_seeds_give_different_results() {
        let config1 = PopulationConfig {
            size: 10,
            seed: 42,
            ..default_config()
        };
        let config2 = PopulationConfig {
            size: 10,
            seed: 99,
            ..default_config()
        };
        let pop1 = generate_population(&config1);
        let pop2 = generate_population(&config2);
        assert_ne!(pop1, pop2);
    }
}
