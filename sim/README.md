# Agent-Based Economic Simulation Harness (`sim/`)

Simulate populations of depositors and adversaries under configurable vault parameters to identify unstable configurations (reward-pool exhaustion, excessive concentration, or profitable just-in-time reward timing) before launch.

## Shared Contract Math & Constants

[`sim/constants.py`](./constants.py) and [`sim/vault.py`](./vault.py) mirror the exact integer arithmetic and constants from the Soroban contract:

| Constant | Value | Contract Source |
|---|---|---|
| `BPS_DENOMINATOR` | `10_000` | `src/constants.rs` |
| `LEDGERS_PER_DAY` | `17_280` | `src/constants.rs` |
| `LEDGERS_PER_WEEK` | `120_960` | `src/constants.rs` |
| `STELLAR_LEDGERS_PER_YEAR` | `6_307_200` | `src/constants.rs` |
| `BOOST_BPS_BASE` | `10_000` | `src/vault.rs` |
| `MAX_UNSTAKE_FEE_BPS` | `500` | `src/vault.rs` |
| `ACCUMULATOR_SCALE` | `1_000_000_000_000` (`1e12`) | `src/reward_accumulator.rs` |
| `DEFAULT_TOKEN_DECIMALS` | `7` | `src/balance/rewards.rs` |

Share conversions (`amount_to_shares`, `shares_to_amount`), floor/ceiling `mul_div`, global accumulator updates (including the zero-supply policy from `src/reward_accumulator.rs`), and runway projections (`projected_runway_ledgers` from `src/runway_guard.rs`) use arbitrary-precision integer division matching Rust `i128` truncation.

## Agent Archetypes

Defined in [`sim/agents.py`](./agents.py):

- **Passive stakers (`PassiveStaker`)**: Enter early, hold long-term, and claim on a slow periodic cadence.
- **Yield chasers (`YieldChaser`)**: Enter when APR and projected runway clear their hurdle (`entry_apr_bps`, `min_runway_days`) and flee when APR compresses or runway drops.
- **Whales (`Whale`)**: Hold concentrated positions and execute staged exits or panic withdrawals when runway falls below `panic_runway_days`.
- **Reward-timing attackers (`RewardTimingAttacker`)**: Time deposits around `add_yield` injections and high-APR windows, then claim and exit immediately afterward to capture short-term value.

## Running Seeded Simulations

All runs accept `--seed <int>` for exact reproducibility (via `random.Random(seed)`):

```bash
python3 -m sim --scenario healthy-baseline --seed 42
python3 -m sim --all-scenarios --seed 42
python3 -m sim --scenario jit-attacker-zero-fee --seed 42 --unstake-fee-bps 100
python3 -m sim --scenario healthy-baseline --seed 42 --json
```

Run the unit and scenario test suite:

```bash
python3 -m unittest discover -s sim -v
```

## Three Example Scenarios

Outputs below are from actual seeded runs (`--seed 42`).

### 1. `healthy-baseline` — Balanced Pool with 1% Unstake Fee

Parameters: `rate=800 bps` (8% APR), `reward_pool=150,000`, `unstake_fee=100 bps` (1%), two `15,000`-token yield injections, 90-day horizon (`30` steps × `3` days).

```bash
python3 -m sim --scenario healthy-baseline --seed 42
```

```text
Reward Pool Runway:
  Initial projected runway : 2058.5d
  Final projected runway   : 1308.8d
  Reward pool (start->end) : 150,000.00 -> 138,964.57 tokens
  Total rewards paid       : 11,035.43 tokens
  Exhausted at             : never (shortfall events: 0)

Share Price Path:
  Start / Min / Max / End  : 1.000000 / 1.000000 / 1.106855 / 1.106855
  Fees retained in vault   : 29,534.39 tokens

Concentration:
  Top-1 share (init/peak/end) : 16.0% / 29.1% / 12.2%
  Top-3 share (peak/end)      : 55.8% / 36.3%
  HHI (peak/end)              : 0.1437 / 0.1118
  Gini (peak/end)             : 0.2869 / 0.0441

Attacker PnL:
  Attackers / Actions      : 2 agents / 121 total vault actions
  Capital deployed         : 2,760,225.37 tokens
  Total returned           : 2,738,763.94 tokens
  Net attacker PnL         : -21,461.44 tokens (-0.78% ROI)

Findings:
  - STABLE: reward pool remained solvent, attacker timing yielded net loss/neutral PnL, and share price progressed cleanly.
```

### 2. `mercenary-runway-drain` — High APR + Underfunded Pool + Whale Exit

Parameters: `rate=3,500 bps` (35% APR), `reward_pool=12,000`, `unstake_fee=50 bps`, heavy yield-chaser inflows followed by whale exit.

```bash
python3 -m sim --scenario mercenary-runway-drain --seed 42
```

```text
Reward Pool Runway:
  Initial projected runway : 18.1d
  Final projected runway   : 0.0d
  Reward pool (start->end) : 12,000.00 -> 0.00 tokens
  Total rewards paid       : 12,000.00 tokens
  Exhausted at             : step 9 (ledger 518400) (shortfall events: 8)

Share Price Path:
  Start / Min / Max / End  : 1.000000 / 1.000000 / 1.023552 / 1.023552
  Fees retained in vault   : 9,461.41 tokens

Concentration:
  Top-1 share (init/peak/end) : 21.8% / 74.4% / 25.9%
  Top-3 share (peak/end)      : 88.9% / 77.1%
  HHI (peak/end)              : 0.5698 / 0.2506
  Gini (peak/end)             : 0.5488 / 0.0241

Attacker PnL:
  Attackers / Actions      : 2 agents / 41 total vault actions
  Capital deployed         : 1,198,009.05 tokens
  Total returned           : 1,196,991.78 tokens
  Net attacker PnL         : -1,017.28 tokens (-0.08% ROI)

Findings:
  - UNSTABLE RUNWAY: reward pool exhausted at step 9 (shortfall_events=8).
  - HIGH CONCENTRATION: peak single-staker share reached 74.4% (HHI=0.570).
```

### 3. `jit-attacker-zero-fee` — Zero Exit Fee Around Yield Injections

Parameters: `rate=1,000 bps` (10% APR), `reward_pool=100,000`, `unstake_fee=0 bps`, three `25,000`-token `add_yield` injections timed by 3 adversaries.

```bash
python3 -m sim --scenario jit-attacker-zero-fee --seed 42
```

```text
Reward Pool Runway:
  Initial projected runway : 379.7d
  Final projected runway   : 1216.5d
  Reward pool (start->end) : 100,000.00 -> 90,367.06 tokens
  Total rewards paid       : 9,632.94 tokens
  Exhausted at             : never (shortfall events: 0)

Share Price Path:
  Start / Min / Max / End  : 1.000000 / 1.000000 / 1.097009 / 1.097009
  Fees retained in vault   : 0.00 tokens

Concentration:
  Top-1 share (init/peak/end) : 26.0% / 50.4% / 16.5%
  Top-3 share (peak/end)      : 78.0% / 46.8%
  HHI (peak/end)              : 0.2899 / 0.1443
  Gini (peak/end)             : 0.4598 / 0.0564

Attacker PnL:
  Attackers / Actions      : 3 agents / 153 total vault actions
  Capital deployed         : 10,035,840.30 tokens
  Total returned           : 10,084,516.26 tokens
  Net attacker PnL         : +48,675.96 tokens (+0.49% ROI)

Findings:
  - HIGH CONCENTRATION: peak single-staker share reached 50.4% (HHI=0.290).
  - EXPLOITABLE TIMING: attackers extracted +48,675.96 tokens (0.49% ROI on deployed capital).
```
