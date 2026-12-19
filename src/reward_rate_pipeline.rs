//! Single ordered reward rate pipeline:
//! 1. Base source (`base_rate_stage`)
//! 2. Schedule modifier (`schedule_modifier_stage`, skipped if disabled)
//! 3. User tier boost (`tier_boost_stage`, skipped if `user` is `None` or boost disabled)
//! 4. Final clamp (`clamp_rate_stage`) to `[min_bps, max_bps]`

use soroban_sdk::{contracttype, Address, Env, Symbol};

/// Configuration for the ordered reward rate pipeline.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RatePipelineConfig {
    /// Base annual rate in basis points.
    pub base_bps: u32,
    /// Optional schedule modifier in basis points (added when `schedule_enabled` is true).
    pub schedule_bps: u32,
    /// Whether the schedule modifier stage is enabled.
    pub schedule_enabled: bool,
    /// Optional per-user boost in basis points (added when `boost_enabled` is true and user is set).
    pub boost_bps: u32,
    /// Whether the user boost stage is enabled.
    pub boost_enabled: bool,
    /// Inclusive minimum rate bound in basis points.
    pub min_bps: u32,
    /// Inclusive maximum rate bound in basis points.
    pub max_bps: u32,
}

const KEY_PIPELINE_CFG: &str = "rate_pipe_cfg";

/// Store the reward rate pipeline configuration.
pub fn set_rate_pipeline_config(env: &Env, cfg: &RatePipelineConfig) {
    env.storage()
        .instance()
        .set(&Symbol::new(env, KEY_PIPELINE_CFG), cfg);
}

/// Pure stage 1: base rate source.
pub fn base_rate_stage(cfg: &RatePipelineConfig) -> u32 {
    cfg.base_bps
}

/// Pure stage 2: schedule modifier (skipped when disabled).
pub fn schedule_modifier_stage(rate_bps: u32, cfg: &RatePipelineConfig) -> u32 {
    if !cfg.schedule_enabled {
        return rate_bps;
    }
    rate_bps.saturating_add(cfg.schedule_bps)
}

/// Pure stage 3: per-user tier boost (skipped when disabled or no user provided).
pub fn tier_boost_stage(
    rate_bps: u32,
    user: Option<&Address>,
    cfg: &RatePipelineConfig,
) -> u32 {
    if !cfg.boost_enabled || user.is_none() {
        return rate_bps;
    }
    rate_bps.saturating_add(cfg.boost_bps)
}

/// Pure stage 4: final clamp to `[min_bps, max_bps]`.
pub fn clamp_rate_stage(rate_bps: u32, min_bps: u32, max_bps: u32) -> u32 {
    let clamped_low = if rate_bps < min_bps { min_bps } else { rate_bps };
    if clamped_low > max_bps {
        max_bps
    } else {
        clamped_low
    }
}

/// Compute the effective reward rate in basis points using the single ordered pipeline.
pub fn effective_rate_bps(env: &Env, user: Option<&Address>) -> u32 {
    let cfg: RatePipelineConfig = env
        .storage()
        .instance()
        .get(&Symbol::new(env, KEY_PIPELINE_CFG))
        .unwrap_or(RatePipelineConfig {
            base_bps: 0,
            schedule_bps: 0,
            schedule_enabled: false,
            boost_bps: 0,
            boost_enabled: false,
            min_bps: 0,
            max_bps: 10_000,
        });

    let r1 = base_rate_stage(&cfg);
    let r2 = schedule_modifier_stage(r1, &cfg);
    let r3 = tier_boost_stage(r2, user, &cfg);
    clamp_rate_stage(r3, cfg.min_bps, cfg.max_bps)
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::testutils::Address as _;

    #[test]
    fn pipeline_skips_disabled_stages_and_clamps() {
        let env = Env::default();
        let user = Address::generate(&env);
        let cfg = RatePipelineConfig {
            base_bps: 500,
            schedule_bps: 200,
            schedule_enabled: false,
            boost_bps: 300,
            boost_enabled: true,
            min_bps: 100,
            max_bps: 750,
        };
        assert_eq!(schedule_modifier_stage(500, &cfg), 500);
        assert_eq!(tier_boost_stage(500, Some(&user), &cfg), 800);
        assert_eq!(clamp_rate_stage(800, cfg.min_bps, cfg.max_bps), 750);
    }
}
