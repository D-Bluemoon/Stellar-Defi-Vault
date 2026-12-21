# User-Facing Risk Disclosure

> **Important Notice — Plain-Language Disclosure (Not Legal Advice)**
>
> This document explains, in plain language, what can go wrong when you deposit
> or stake tokens in the Stellar DeFi Vault. It reflects what the smart
> contract code in [`src/vault.rs`](../src/vault.rs) and its extension modules
> actually does today.
>
> - **Rewards are not guaranteed.** Reward rates can be reduced or set to zero,
>   reward pools can run dry, and emergency exits forfeit accrued rewards.
> - **The code may be unaudited.** As of this writing, the contract is
>   **unaudited** (see [`docs/SECURITY.md`](./SECURITY.md#audit-status) and
>   [`docs/AUDIT_READINESS.md`](./AUDIT_READINESS.md)). Update this status only
>   when an independent security audit is completed and published.
> - **Not legal or financial advice.** Nothing here is legal, financial, or
>   investment advice. Deployers and operators should have this disclosure
>   reviewed by qualified legal counsel before any public launch.

---

## Quick Risk Summary

| Risk Area | What Can Happen to You | Existing Mitigations | Feature / Reference Doc |
| --- | --- | --- | --- |
| Smart Contract & Platform | Bugs, rounding edge cases, dependency flaws, or Soroban entry archival could freeze or lose funds | Checked arithmetic, invariant suite, fuzzing, TTL extensions, explicit restore | [`SECURITY.md`](./SECURITY.md), [`INVARIANTS.md`](./INVARIANTS.md), [`RESTORE.md`](./RESTORE.md) |
| Admin & Upgrade Powers | Admin or role holders can pause exits, change rates/fees/caps, slash positions, or upgrade contract code | Two-step admin transfer, role separation, optional timelock & upgrader delay, no normal-path principal withdrawal | [`README.md` (Admin Powers)](../README.md#trust-assumptions-and-admin-powers), [`SECURITY.md`](./SECURITY.md), [`KEY_MANAGEMENT.md`](./KEY_MANAGEMENT.md) |
| Token Issuer (SAC) | Asset issuer may require authorization, freeze the vault address, or claw back tokens | Atomic transfer rollback, `TokenRiskFlags` disclosure, `get_solvency_report()` | [`THREAT_MODEL.md`](./THREAT_MODEL.md), [`MAINNET_CHECKLIST.md`](./MAINNET_CHECKLIST.md) |
| Reward Funding & Accrual | Accrued rewards may be unpayable if the reward pool is empty; APR can drop; `emergency_withdraw` forfeits rewards | Dedicated reward pool isolation, `get_projected_runway()`, optional `runway_guard` | [`ECONOMICS.md`](./ECONOMICS.md), [`FAQ.md`](./FAQ.md) |
| External Strategies *(if enabled)* | Deployed idle funds can suffer third-party protocol losses or illiquidity, reducing vault share value | `strategies` feature flag, max 3 strategies, per-strategy caps, insurance buffer | [`FEATURES.md`](./FEATURES.md), [`GOVERNANCE_AND_STRATEGY_ADAPTERS.md`](./GOVERNANCE_AND_STRATEGY_ADAPTERS.md) |
| Price Oracles *(if used)* | Stale, compromised, or unavailable oracle feeds can distort USD valuations or oracle-gated checks | Contract-address check on oracle registration; `emergency_withdraw` ignores oracles | [`FAQ.md`](./FAQ.md), [`INCIDENT_RESPONSE.md`](./INCIDENT_RESPONSE.md) |

---

## 1. Smart Contract & Platform Risk

### What can go wrong
- **Unaudited code:** The contract is currently **unaudited** (update this
  section when a public audit report is published). Undiscovered logic,
  accounting, or authorization bugs could result in partial or total loss of
  deposited principal or rewards.
- **Upgrade & storage compatibility risks:** Soroban encodes persisted structs
  in XDR. An unsafe contract upgrade that alters storage layouts without
  migration could make existing positions unreadable.
- **Soroban TTL & archival:** Soroban archives persistent ledger entries when
  their Time-To-Live (TTL) reaches zero. If a dormant user's entries expire,
  reads and writes for that position fail until the entries are explicitly
  restored on-ledger.
- **Rounding and integer math:** Share conversions (`amount_to_shares`,
  `shares_to_amount`) and reward accumulators use fixed-point integer division,
  which can leave tiny rounding remainders inside the pool.
- **Third-party dependency risk:** The contract depends on `soroban-sdk` and
  underlying Stellar host behavior, including temporary advisory exceptions
  tracked in `deny.toml`.

### Relevant docs
- [`docs/SECURITY.md`](./SECURITY.md) (Audit Status & Dependency Advisory Triage)
- [`docs/AUDIT_READINESS.md`](./AUDIT_READINESS.md)
- [`docs/INVARIANTS.md`](./INVARIANTS.md)
- [`docs/INFLATION_DEFENSE.md`](./INFLATION_DEFENSE.md)
- [`docs/STORAGE.md`](./STORAGE.md) & [`docs/STORAGE_LAYOUT.md`](./STORAGE_LAYOUT.md)
- [`docs/RESTORE.md`](./RESTORE.md)
- [`docs/RESOURCE_LIMITS.md`](./RESOURCE_LIMITS.md)

### Mitigations
- **Checked arithmetic & invariants:** Core share math uses `checked_*`
  operations, rejects negative balance writes (`assert_non_negative`), uses
  virtual share/asset offsets plus dead-share burning to defend against
  first-depositor inflation attacks, and exposes read-only `assert_invariants()`
  and `get_solvency_report()`.
- **Continuous verification:** CI enforces unit tests, `proptest` property
  tests, fuzz targets (`fuzz/`), mutation testing (`docs/MUTATION_TESTING.md`),
  Scout static analysis (`docs/STATIC_ANALYSIS.md`), `cargo-deny` advisory
  checks, and golden XDR storage-layout snapshots (`src/test_storage_layout.rs`).
- **TTL management:** Deposits, withdrawals, and claims automatically extend
  instance and user TTLs (`ttl_management.rs`, `user_ttl.rs`), and anyone can
  call `bump_user_entries(user)` or `stellar contract restore` to recover
  archived entries with balances intact.

---

## 2. Admin and Upgrade Powers

### What can go wrong
Depositors must trust the admin key and any delegated role holders
(`Treasurer`, `Pauser`, `Rater`, `Guardian`, `EmergencyAdmin`, `Upgrader`).
Depending on deployment configuration:

- **Pausing and shutdowns:** `pause()`, `pause_until()`, `role_pause()`, or
  `guardian_pause()` halts both deposits **and normal withdrawals** (`VaultPaused`).
  `enter_withdraw_only_mode()` blocks new deposits; `start_graceful_shutdown()`,
  `initiate_sunset()`, and `emergency_stop()` permanently stop new deposits.
- **Code upgrades:** If an `Upgrader` is not set, the admin can replace the
  contract Wasm immediately via `upgrade_wasm()`. If an `Upgrader` is set
  (`src/upgrade_queue.rs`), upgrades are queued with a ledger delay
  (`UPGRADE_DELAY_LEDGERS`, ~2 days) and can still replace contract logic after
  that delay unless cancelled by the upgrader or guardian. Malicious or buggy
  upgrades could alter future contract behavior.
- **Economic & access parameters:** Admin or `Treasurer` can change reward
  rates, unstake fees (capped at 500 bps / 5% in `set_unstake_fee_bps`), deposit
  fees, fee recipients, caps, boost schedules, withdrawal limits, KYC/allowlist
  gates, and `set_reward_token()`.
- **Position-level actions:** Admin can call `slash()` on a position without the
  owner's signature, configure `dust_cleanup` (`close_dust_position`) for
  positions below `dust_threshold` (paying proceeds to the owner or configured
  dust treasury, minus up to a 10% keeper tip), or export/import state during
  migrations.
- **Zero-timelock possibility:** While `queue_action` supports delayed
  execution, the timelock delay can be configured to zero, so delays are not an
  absolute guarantee against immediate admin changes.
- **Single-step / irreversible key loss:** If an admin key is compromised or
  rotated to an unreachable address, governance or emergency control can be
  disrupted (and `renounce_admin()` permanently removes admin authority).

### What the admin CANNOT do
Verified against [`src/vault.rs`](../src/vault.rs) and [`docs/SECURITY.md`](./SECURITY.md#what-admin-cannot-do):
- **Cannot withdraw your principal** via normal withdrawal (`withdraw()` /
  `unstake()` requires the depositor's own `require_auth()`).
- **Cannot mint shares to themselves** via `add_yield()` (`add_yield` pulls
  tokens *from* the admin into the vault without minting shares).
- **Cannot extract the stake or reward token** via `rescue_token()` (explicitly
  rejected by the contract; only unrelated stuck tokens can be rescued).
- **Cannot change the stake token or re-initialize** an initialized vault.

### Relevant docs
- [`README.md` — Trust Assumptions and Admin Powers](../README.md#trust-assumptions-and-admin-powers)
- [`docs/SECURITY.md`](./SECURITY.md) (Admin-Only Functions & What Admin Cannot Do)
- [`docs/KEY_MANAGEMENT.md`](./KEY_MANAGEMENT.md)
- [`docs/GOVERNANCE.md`](./GOVERNANCE.md) & [`docs/GOVERNANCE_AND_STRATEGY_ADAPTERS.md`](./GOVERNANCE_AND_STRATEGY_ADAPTERS.md)
- [`docs/DEPRECATION.md`](./DEPRECATION.md)

### Mitigations
- **Role separation & multisig guidance:** Deployments can split `Guardian`
  (pause-only, cannot unpause), `Upgrader` (2-day queued upgrade delay),
  `Treasurer`, `Pauser`, and `Rater`, and back the primary admin with a
  hardware-wallet multisig (see [`KEY_MANAGEMENT.md`](./KEY_MANAGEMENT.md)).
- **Two-step admin transfer:** `propose_admin` + `accept_admin` prevents
  accidental handoff to a typo address (the legacy `transfer_admin` is
  deprecated).
- **Break-glass exit while paused:** `emergency_withdraw(user)` lets a depositor
  withdraw principal while the vault is paused without reading optional
  subsystems (oracles, strategies, hooks, governance), though it forfeits
  accrued rewards.
- **Transparency before depositing:** Users can query `get_admin()`,
  `get_roles()`, `get_guardian()`, `get_upgrader()`, `get_pending_upgrade()`,
  and `get_pool_mode()` on-chain before committing funds.

---

## 3. Token Issuer Risk (Freeze or Clawback)

### What can go wrong
The vault holds Stellar tokens via the Stellar Asset Contract (SAC) interface.
For classic Stellar assets wrapped as SACs, the **asset issuer** controls flags
that the vault contract cannot override:

- **`AUTH_REQUIRED` (`0x1`):** Accounts and contracts cannot hold or move the
  token without an authorized trustline from the issuer.
- **`AUTH_REVOCABLE` (`0x2` — Freeze):** The issuer can unilaterally freeze
  (de-authorize) the vault contract address or a depositor's account. If the
  vault's trustline or balance is frozen, **all token transfers fail**, blocking
  deposits, reward claims, normal withdrawals, **and** `emergency_withdraw()`.
- **`AUTH_CLAWBACK_ENABLED` (`0x8` — Clawback):** The issuer can burn/claw back
  tokens directly from the vault's balance without vault or depositor consent.
  Because vault share accounting tracks internal counters (`total_deposited`,
  `total_shares`), a clawback creates an on-chain **solvency deficit** where the
  vault holds fewer tokens than depositor shares claim.
- **Non-standard token behavior:** Custom Soroban tokens with fee-on-transfer
  mechanics or pausing logic can cause transfers to fail or deliver less than
  requested.

### Relevant docs
- [`docs/THREAT_MODEL.md`](./THREAT_MODEL.md) (Stellar Asset Flags & Issuer Powers)
- [`docs/INCIDENT_RESPONSE.md`](./INCIDENT_RESPONSE.md#stake-reward-token-contract-issue)
- [`docs/MAINNET_CHECKLIST.md`](./MAINNET_CHECKLIST.md)

### Mitigations
- **Explicit issuer risk flags:** Admins can record SAC compliance flags on-chain
  via `set_token_risk_flags()`, readable by anyone via `get_token_risk_flags()`.
- **Atomic transaction rollback:** Failed token transfers revert the entire
  Soroban transaction cleanly so internal share counters are never corrupted.
- **Live solvency detection:** Anyone can call `get_solvency_report()` or
  `assert_invariants()` to check whether the vault's live token balance covers
  tracked principal and rewards.
- **Transfer-safety accounting:** `transfer_safety::pull_tokens` credits the
  actual balance delta received rather than assuming zero transfer fees.

---

## 4. Reward Funding Risk

### What can go wrong
**Rewards are not guaranteed.** Even when `calc_pending_reward(user)` displays
accrued rewards:

- **Reward pool exhaustion:** Rewards are paid out of a separate funded reward
  pool (`get_reward_pool_balance()`), not minted out of thin air. If the admin
  or treasurer stops calling `fund_reward_pool()` / `supply_rewards()`, `claim()`
  reverts with `InsufficientRewardPool` once the pool is depleted.
- **Rate changes & unsettled accumulators:** The admin or treasurer can lower
  `set_reward_rate_bps()` (including to `0`) at any time. Users who have not
  checkpointed via a stake/unstake/claim interaction settle against the updated
  rate rules documented in [`ECONOMICS.md`](./ECONOMICS.md#example-3b--full-lifecycle-with-rate-change).
- **Forfeiture on break-glass exit:** Calling `emergency_withdraw()` while the
  vault is paused returns principal shares only and **forfeits accrued rewards**.
- **Separate reward token precision caveat:** When a distinct reward token is
  configured via `set_reward_token()`, note that `src/vault.rs` documents that
  precision-aware normalization for `reward_decimals` is not yet applied in the
  accrual path.

### Relevant docs
- [`docs/ECONOMICS.md`](./ECONOMICS.md) (Section 3: Reward Accrual)
- [`docs/FAQ.md`](./FAQ.md#how-do-rewards-work)
- [`docs/INCIDENT_RESPONSE.md`](./INCIDENT_RESPONSE.md#reward-pool-drained-or-claims-failing)
- [`README.md` — Reward Pool Runway Simulation](../README.md#reward-pool-runway-simulation)

### Mitigations
- **Principal isolation:** Reward claims (`claim`, `claim_with_principal_protection`)
  cannot draw down depositor principal even when the stake and reward tokens are
  identical (`src/vault_extensions_863_864_865_867.rs`).
- **Runway monitoring and guard:** Anyone can inspect `get_reward_pool_balance()`
  and `get_projected_runway()`, and operators can enforce a minimum runway floor
  via `set_min_runway_ledgers()` (`src/runway_guard.rs`, disabled by default at
  `0`; minimum non-zero floor is 1 day of ledgers).
- **Off-chain alerts:** `scripts/watch-events.ts` and `scripts/runway-sim.ts`
  monitor low reward-pool runway (`rwpl_low` / `rfil_alt`) ahead of depletion.

---

## 5. Strategy Risk *(if enabled)*

### What can go wrong
When compiled with the `strategies` feature (included in the `default` profile)
**and** configured by the admin via `add_strategy()`, idle vault deposits can be
allocated to external Soroban yield adapters (`StrategyAdapter` in
`src/vault_extensions_761_764.rs`):

- **External protocol & adapter bugs:** An external lending market, AMM, or
  adapter contract could be exploited, paused, or misbehave, causing loss of
  deployed capital.
- **Illiquidity & withdrawal delays:** If a high share of vault assets is
  deployed in strategies (`allocate_to_strategy`), large or simultaneous user
  withdrawals may fail or wait until the admin calls `withdraw_from_strategy()`.
- **Socialized losses:** Strategy losses not covered by an insurance reserve
  reduce `total_vault_assets()` and lower the share price (`get_vault_share_price()`)
  for all depositors.
- **Keeper / admin allocation trust:** Up to `MAX_STRATEGIES = 3` adapters can
  be registered with combined `cap_bps` up to `10,000` (100% of `total_deposited`).

### Relevant docs
- [`docs/FEATURES.md`](./FEATURES.md)
- [`docs/GOVERNANCE_AND_STRATEGY_ADAPTERS.md`](./GOVERNANCE_AND_STRATEGY_ADAPTERS.md#4-strategyadapter-architecture-for-idle-yield-issue-764)
- [`docs/INCIDENT_RESPONSE.md`](./INCIDENT_RESPONSE.md#yield-sourcestrategy-failure-only-if-enabled-for-this-deployment)
- [`docs/FAQ.md`](./FAQ.md#what-are-the-risks)

### Mitigations
- **Compile-time opt-out:** Deployments using the `--no-default-features --features minimal`
  build omit strategy entrypoints entirely.
- **Hard caps & transparency:** On-chain limits cap active strategies at 3,
  enforce per-strategy `cap_bps <= 10,000` and total `<= 100%`, and expose live
  allocations via `get_strategies()`, `total_strategy_assets()`, and
  `total_vault_assets()`.
- **Insurance & break-glass isolation:** Insurance reserves (`src/insurance.rs`),
  when funded, absorb losses before socialisation, and `emergency_withdraw()`
  never invokes external strategy adapters.

---

## 6. Oracle Risk *(if used)*

### What can go wrong
When a deployment configures an external price oracle via `set_price_oracle()`
(`src/external_price_oracle.rs`) or relies on admin-published snapshots
(`src/price_oracle.rs`) or oracle-gated lock waivers:

- **Stale, inaccurate, or manipulated prices:** The external oracle contract
  (`PriceOracleInterface::get_price(token)`) is a third-party dependency. If it
  returns stale, zero, negative, or manipulated prices — or uses unexpected
  decimal scaling (the vault assumes 7-decimal fixed point in
  `get_position_value_usd()`) — USD valuations or oracle-dependent checks will
  be wrong or overflow.
- **Oracle downtime or revert:** If the external oracle contract panics or is
  unavailable, calls that depend on it (such as `get_position_value_usd()`)
  revert until the oracle recovers or the admin updates it.
- **Single-point admin oracle registration:** The admin can change the oracle
  contract address via `set_price_oracle()` without a built-in delay.

### Relevant docs
- [`docs/FAQ.md`](./FAQ.md#what-are-locks-and-penalties)
- [`docs/INCIDENT_RESPONSE.md`](./INCIDENT_RESPONSE.md#suspected-exploit-or-unexplained-outflow)
- [`src/external_price_oracle.rs`](../src/external_price_oracle.rs) & [`src/price_oracle.rs`](../src/price_oracle.rs)

### Mitigations
- **Core accounting independence:** Core deposit, share mint/burn, and reward
  accrual math (`INVARIANTS.md`) do **not** depend on external USD price feeds.
- **Contract-address validation:** `set_price_oracle()` verifies the oracle
  address is a contract StrKey (`C...`) via `require_contract_address()`.
- **Guaranteed exit isolation:** `emergency_withdraw()` explicitly avoids
  reading external oracles so an oracle outage cannot block break-glass
  principal withdrawals.

---

## Pre-Release Review Checklist (Maintainers)

Before every release (and before any public launch):

- [ ] Diff **Admin and Upgrade Powers** above against the **Trust Assumptions and
      Admin Powers** table in [`README.md`](../README.md#trust-assumptions-and-admin-powers)
      and [`docs/SECURITY.md`](./SECURITY.md); update `docs/RISKS.md` if any
      admin-gated entrypoint, role, cap, or shutdown mode changed.
- [ ] Confirm **Audit Status** accurately states whether an independent audit
      has been completed (link the report/tag in [`docs/AUDIT_READINESS.md`](./AUDIT_READINESS.md)
      if audited; keep the "unaudited" warning otherwise).
- [ ] Verify whether `strategies` or an external price oracle (`set_price_oracle`)
      is enabled in the target deployment and disclose exact active adapters,
      oracles, and `TokenRiskFlags`.
- [ ] Have qualified legal counsel review this disclosure prior to public
      launch.
