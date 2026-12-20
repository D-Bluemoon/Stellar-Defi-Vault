# Front-running and sandwich (MEV) analysis

This document describes how transaction ordering can affect users of the vault
and which features mitigate it. Stellar has no public mempool auction like
Ethereum, but validators/nominated ledger proposers and anyone who can observe
pending transactions (for example through an RPC provider or a relayer) can
still influence ordering within a ledger. Treat every ordering risk below as
possible.

See also: [Threat model](./THREAT_MODEL.md), [FAQ](./FAQ.md),
[Economics](./ECONOMICS.md).

## Mitigation table

| Scenario | Who can do it | What they gain | Mitigation |
|---|---|---|---|
| Deposit just before a reward injection | Any depositor who sees a pending `inject_reward`/funding transaction | A share of rewards without having carried risk over the accrual period | Deposit warm-up / lock period before rewards accrue, reward streaming over a period rather than a lump sum, withdrawal cooldown |
| Deposit/withdraw around a reward-rate change | Any depositor watching a pending admin rate change; admin itself | Capture a higher rate for a short window, or exit before a cut | Time-locked admin proposals (public delay before a rate change takes effect), bounded rate changes, events emitted for monitoring |
| Deposit/withdraw around a fee change | Any depositor watching a pending fee change | Avoid a fee increase or enter before a decrease | Time-locked admin proposals, fee caps, fees applied to the amount at execution time with min-out checks |
| Sandwiching a zap or router swap | A searcher who can order transactions around the user's swap | Price movement extracted from the user's swap (user receives less) | `min_out` / minimum-shares parameters, transaction deadlines (`deadline` ledger/timestamp), price bounds on the swap route |
| Governance snapshot gaming | Any holder who can acquire voting shares just before a snapshot | Temporary voting power with no lasting commitment | Balance checkpoints taken at a fixed ledger prior to the proposal, transfer cooldown, vote-weight delegation rules |

## 1. Deposits around reward injections

**Attack.** An observer sees a pending reward injection, deposits a large
amount in the same ledger or earlier, then withdraws immediately afterwards.

**Who / gain.** Any address that can deposit; gains pro-rata rewards dilution
from long-term stakers.

**Mitigations.** Rewards accrue per ledger from the time of deposit (no
retroactive credit); the withdrawal cooldown and lock options increase the
capital-at-risk time; streaming injections shrink the single-ledger window.
Set `min_stake` and cooldown conservatively.

## 2. Reward-rate changes

**Attack.** A depositor front-runs a rate decrease by withdrawing, or a rate
increase by depositing.

**Mitigations.** Rate changes go through the time-locked admin proposal path
and are visible on-chain before taking effect. Integrators should subscribe to
the proposal events and warn users.

## 3. Fee changes

**Attack.** Same shape as rate changes: act before the new fee applies.

**Mitigations.** Fee changes are bounded by a hard cap and go through the same
timelock. Users should pass a `min_out` (minimum assets or shares) so a fee
change in the same ledger cannot silently reduce proceeds.

## 4. Zaps and router swaps

**Attack.** A searcher places a buy before and a sell after the user's swap
leg, moving the price against the user.

**Mitigations.**

- Always supply a non-zero `min_out`; compute it from a fresh quote and a
  slippage tolerance (for example 0.5%).
- Always supply a near-term deadline; stale transactions then fail rather than
  execute at a worse price.
- Prefer routes with price bounds and deep liquidity.
- The SDK should default to simulation-derived `min_out` rather than zero.

## 5. Governance snapshots

**Attack.** Acquire shares immediately before a snapshot to inflate voting
power and release them right after.

**Mitigations.** Voting power is read from balance checkpoints at a ledger
fixed by the proposal, and transfer cooldowns limit rapid share movement.
Delegation changes only apply to later snapshots.

## Residual risks

- A validator/proposer or RPC operator that sees transactions early can still
  reorder within a ledger; mitigations reduce but do not eliminate profit.
- Users who pass `min_out = 0` or very loose slippage or no deadline are
  unprotected against sandwiching.
- Warm-up and cooldown parameters are only as strong as the configured values;
  weak settings leave a profitable window.
- Admin timelocks protect against surprise changes, but not against users
  racing each other once a change is public.
- Large reward injections remain attractive targets; operators should stream
  or schedule them.
- Off-chain liquidity venues used by zaps are outside the vault's control.
