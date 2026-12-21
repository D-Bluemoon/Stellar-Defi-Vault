# Threat Model & Issuer Trust Analysis (Issue #864)

## Overview
Stellar Asset Contract (SAC) tokens represent classic Stellar assets bridged into the Soroban smart contract environment. Under Stellar protocol rules, asset issuers can configure specific asset flags that grant significant administrative control over balances and operations.

---

## Stellar Asset Flags & Issuer Powers

### 1. `AUTH_REQUIRED` (0x1)
- **Mechanism**: Users and contracts cannot hold or transact the asset without prior explicit authorization from the issuer.
- **Vault Impact**: The vault contract address must be pre-authorized with a trustline before accepting deposits.

### 2. `AUTH_REVOCABLE` (0x2)
- **Mechanism**: The asset issuer retains the unilateral authority to de-authorize (freeze) any account or contract holding the token.
- **Vault Impact**: If an issuer freezes the vault's contract address:
  - Token transfers will revert on-chain.
  - **Fail-Safe Guarantee**: Reverting transfers roll back the transaction cleanly. Internal vault state (`total_deposited`, `total_shares`, user positions) is never mutated or corrupted when an issuer freeze blocks a transfer.

### 3. `AUTH_CLAWBACK_ENABLED` (0x8)
- **Mechanism**: The issuer can claw back (burn) tokens from any account's balance without holder consent or signature.
- **Vault Impact**: Claws back tokens directly from the vault contract's raw balance. Because vault accounting relies on internal counters rather than `token.balance(contract)`, an unannounced clawback creates a solvency deficit identifiable via `get_solvency_report()`.

---

## Trust Model & Risk Mitigation

1. **Explicit Risk Acknowledgement**:
   Administrators configuring SAC tokens with revocation or clawback flags must configure and record `TokenRiskFlags` via `set_token_risk_flags()`.
2. **Transaction Atomicity**:
   All transfer failures cleanly abort operations, preventing partial state execution.
3. **Solvency Auditing**:
   Routine automated monitoring via `get_solvency_report()` detects external balance modifications.

## Same-transaction composition (#1038)

The test-only `Attacker` contract executes deposit, direct donation, harvest,
governance vote, claim, and exit steps in one transaction using a small action
DSL. Composition coverage confirms direct donations do not increase internal
share accounting, an empty strategy set cannot produce harvest proceeds, and
an immediate claim cannot pay rewards that have not accrued. For contract-owned
positions, governance stake weight is capped by both the current balance and
the previous ledger's share checkpoint, so a contract caller cannot gain vote
weight by depositing and voting in the same ledger or vote after exiting.
Account-owned positions retain the existing live-balance behavior. The tests
cover deposit/donate/harvest/exit, deposit/vote/exit, and deposit/claim/exit
sequences.

## Storage Growth Griefing Audit (#1036)

| Storage Structure | Growth Trigger | Current Bound / Guard | Attacker Cost & Mitigation |
|---|---|---|---|
| `DepositorIndex` / `Stakers` | First deposit per address | `min_stake` minimum deposit + unique-depositor cap | Requires at least `min_stake` per entry; dust deposits rejected |
| `DepositWaitlist` | `join_waitlist` | Bounded queue capacity + per-address deduplication | One entry per address; bounded iteration |
| `BalanceCheckpoints` | Stake/unstake/transfer actions | Capped checkpoint history / pruning | Bounded per-user checkpoint ring |
| `ShareAllowance` | `approve` / `increase_allowance` | Temporary storage with explicit `expiration_ledger` | Auto-expires at `expiration_ledger`; zero persistent bloat |
| `ValidatorDelegation` | `delegate` | Single active delegate per staker | Overwrites existing key; O(1) storage per user |

## Transaction ordering (MEV)

Front-running, sandwich and snapshot-gaming risks are analysed in
[`docs/MEV.md`](./MEV.md).
