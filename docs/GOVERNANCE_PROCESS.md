# Governance Process Guide

The smart contracts define the state machine and arithmetic for proposals and
votes; this guide defines the **human and operational process** around them so
proposers, voters, guardians, and admins follow a predictable workflow.

For the low-level `ProposalState` priority rules and boundary conditions, see
[`GOVERNANCE.md`](./GOVERNANCE.md). For ledger-clock conventions, see
[`TIME_UNITS.md`](./TIME_UNITS.md).

---

## End-to-End Lifecycle

```
1. Idea Discussion (off-chain)
        │
        ▼
2. Draft & Specification (docs/proposal-template.md)
        │
        ▼
3. On-Chain Proposal ──▶ create_proposal / propose_spending  ──▶ Active
        │                                                            │
        │                                  cancel_proposal (pre-vote)▼
        │                                                        Cancelled
        ▼
4. Voting Window ──────▶ vote / batch_vote / vote_spending / post_proposal_comment
        │
        │  voting ends (now > ends_at)
        ├──── failed quorum/majority ──────────────────────────▶ Expired
        ▼
5. Execution Delay ────▶ Queued (now < ends_at + execution_delay)
        │
        ├──── guardian_veto_proposal / veto_proposal ──────────▶ Vetoed
        ▼
6. Execution ──────────▶ Succeeded (now >= ends_at + execution_delay)
        │
        ▼
   enact_proposal / execute_spending ──────────────────▶ Executed / Defeated
```

---

## Stage-by-Stage Guide

### Stage 1: Idea Discussion (Off-Chain)

- **Goal:** Gather early feedback on problem statement, economic impact, and
  alternatives before spending stake, bonds, or on-chain storage.
- **Where:** Protocol forum, GitHub Discussions, or an issue in this repository.
- **Checks:**
  - Confirm whether the change fits an on-chain `ProposableParam`
    (`RewardRate`, `UnstakeFee`, `PoolCap`, `MinStake`), a community treasury
    spend (`propose_spending`), or requires an admin/upgrader action
    (`queue_upgrade`, `set_rate_ramp`, etc.).
  - Review [`DATA_POLICY.md`](./DATA_POLICY.md) — never put personal data in
    proposal text or comments.

### Stage 2: Draft & Specification

- **Goal:** Produce a complete, reviewable specification using
  [`docs/proposal-template.md`](./proposal-template.md).
- **Required sections:** Motivation, exact Specification (function name, target
  parameter, units in bps/base-units/ledgers), Risks & Mitigations (including
  runway/solvency impact via `get_solvency_report` and `get_projected_runway`),
  and a concrete Rollback Plan.
- **Pre-flight on-chain checks before submitting:**
  1. **Active stake & minimum proposer stake:** Caller must hold non-zero
     shares and at least `get_min_proposal_stake()` in staked token value.
  2. **Proposal bond:** Check `get_proposal_bond()`. If non-zero,
     `create_proposal` pulls that token amount into escrow. The bond is
     refunded on `cancel_proposal` or if quorum (`get_proposal_quorum_bps()`)
     is reached at `enact_proposal`; otherwise it is routed to the slash
     treasury.
  3. **Proposal limits:** Check `get_proposal_limits()` (`(max_active,
     max_per_proposer)`), `get_active_proposal_count()`, and
     `get_proposer_active_count(proposer)`. Default global cap when unconfigured
     is `MAX_OPEN_PROPOSALS`.
  4. **Governance parameters:** Read `get_governance_params()` (`quorum_bps`,
     `pass_threshold_bps`), `get_execution_delay()`, `get_execution_window()`,
     and `get_cancellation_cutoff()`. Parameters are snapshotted at creation.

### Stage 3: On-Chain Proposal Creation

- **Parameter proposals:** Call
  `create_proposal(user, parameter, new_value, duration_ledgers)`.
  - Immediately enters `ProposalState::Active` (`ends_at = created_at +
    duration_ledgers`).
  - Snapshots `GovernanceParams`, `GovernanceSource` (`Stake` / `Token` /
    `Both`), and `VoteWeightMode` (`Linear` / `Quadratic`).
- **Treasury spending proposals:** Call
  `propose_spending(user, recipient, amount, purpose, duration_ledgers)`
  (`purpose` <= `MAX_SPENDING_PURPOSE_LEN` = 200 bytes).
- **Generic cross-contract proposals (allowlisted targets):** Call
  `create_generic_proposal(proposer, target_contract, function, args_payload)`.
- **Pre-vote cancellation:** If a typo or parameter mistake is spotted before
  any vote is cast (and within `get_cancellation_cutoff()` if configured), the
  original proposer can call `cancel_proposal(proposer, proposal_id)` to
  transition to `ProposalState::Cancelled` and reclaim their bond.

### Stage 4: Voting

- **Who can vote:** Determined by the snapshotted `GovernanceSource` (by
  default, active stakers). Weight is fixed at the moment of voting — adding or
  removing stake afterward does not retroactively alter cast votes.
- **Casting votes:**
  - Single vote: `vote(user, proposal_id, support)` (`true` = for, `false` =
    against).
  - Batch vote: `batch_vote` for voting on multiple proposals in one transaction.
  - Treasury spend vote: `vote_spending(user, proposal_id, support)`.
  - Delegation: `delegate_vote_weight(user, delegate)` routes a staker's weight
    to `delegate` (while delegated, the delegator cannot vote directly until
    calling `revoke_vote_delegation(user)`).
- **On-chain discussion:** Any participant can post to the stake-ranked thread
  via `post_proposal_comment(proposal_id, author, text)` (capped at 500 bytes,
  top 50 comments by stake weight retained). Read via
  `proposal_comment_thread(proposal_id)`.
- **Duration:** Voting stays open while `current_ledger <= ends_at`
  (`ProposalState::Active`).

### Stage 5: Delay Window & Guardian Review

Once `current_ledger > ends_at`:

- If the vote failed (`votes_for <= votes_against`, or snapshotted
  quorum/threshold failed), the proposal enters `ProposalState::Expired` and
  can never be enacted.
- If the vote passed and `execution_delay > 0` (`get_execution_delay()`), the
  proposal enters `ProposalState::Queued` until
  `executable_at = ends_at + execution_delay`.

#### What the Guardian Can (and Cannot) Do

The guardian (`set_guardian` / `get_guardian`) is a narrowly scoped safety role
designed to block harmful or compromised actions without holding full admin
control:

| Capability | Function | When It Applies | Permanence / Bounds |
|---|---|---|---|
| **Veto a passed governance proposal** | `guardian_veto_proposal(guardian, proposal_id)` | Only while the proposal is `Queued` (`ends_at < now < ends_at + execution_delay`) | **Permanent** (`ProposalState::Vetoed`). Counts toward `get_guardian_veto_usage()` (`(used, limit)` configured via `set_guardian_veto_limit`). |
| **Emergency pause** | `guardian_pause(guardian, message)` | Anytime the contract is not permanently stopped | Sets `Paused` with `PauseReason::SecurityIncident`. Guardian **cannot unpause** — only the admin can call `unpause()`. |
| **Cancel a queued Wasm upgrade** | `cancel_upgrade(caller)` | While an upgrade is pending during `UPGRADE_DELAY_LEDGERS` (`34,560` ledgers / ~2 days) | Clears the queued upgrade and emits `upg_cncl`. |

**What the Guardian CANNOT do:**
- Cannot create, modify, or enact governance proposals.
- Cannot veto a proposal that failed its vote or whose execution delay has
  already elapsed (`Succeeded`).
- Cannot change reward rates, fees, caps, or withdraw user/treasury funds.
- Cannot unpause the vault or rotate the admin.

In addition to the guardian veto, stakers themselves can trigger a
stake-weighted veto during the open/delay window via
`veto_proposal(user, proposal_id)` once the configured threshold
(`get_veto_threshold_bps()`) is met.

### Stage 6: Execution (Enactment)

- When `current_ledger >= ends_at + execution_delay` (and before
  `executable_at + execution_window` if `get_execution_window() > 0`), the
  proposal state is `ProposalState::Succeeded`.
- Anyone (proposer, voter, or keeper) can call `enact_proposal(proposal_id)`
  (or `execute_spending(proposal_id)` for treasury spends):
  - If snapshotted quorum and pass threshold pass, the parameter change is
    applied immediately and the state becomes `ProposalState::Executed`.
  - If quorum or pass threshold fails, no parameter changes and the state
    becomes `ProposalState::Defeated` (cannot be retried).
  - Any escrowed proposal bond is settled (`is_proposal_bond_settled`) —
    refunded if `get_proposal_quorum_bps()` was reached, or sent to the slash
    treasury otherwise.
- If an execution window was configured and `now > executable_at + window`,
  enactment reverts with `ProposalExpired`.

---

## Stage-to-Contract Mapping

| Process Stage | Human Actors | Contract Entrypoints | Resulting `ProposalState` | Key Events |
|---|---|---|---|---|
| 1. Idea Discussion | Community / Proposers | *(Off-chain)*; optionally `post_proposal_comment` once created | — | `prop_cmt` (if on-chain) |
| 2. Draft & Pre-Flight | Proposer / Reviewers | `get_min_proposal_stake`, `get_proposal_bond`, `get_proposal_limits`, `get_governance_params`, `get_execution_delay` | — | — |
| 3. Proposal Creation | Proposer (staker) | `create_proposal` (or `propose_spending`) | `Active` | `prop_new` / treasury event |
| 3a. Pre-Vote Withdrawal | Original Proposer | `cancel_proposal` | `Cancelled` (terminal) | `prop_cncl` |
| 4. Voting | Stakers / Delegates | `vote`, `batch_vote`, `delegate_vote_weight`, `vote_spending`, `post_proposal_comment` | `Active` | `prop_vt` |
| 5. Delay & Guardian Review | Guardian / Vetoers | `get_proposal_state`, `guardian_veto_proposal`, `veto_proposal`, `guardian_pause` | `Queued` (or `Expired` / `Vetoed`) | `grd_veto`, `grd_paus` |
| 6. Execution | Anyone (permissionless) | `enact_proposal` (or `execute_spending`) | `Succeeded` -> `Executed` or `Defeated` | `prop_en`, `rate_chg` / treasury transfer |

---

## Worked Examples

### Example 1: Reward Rate Change (`500` bps -> `800` bps)

Suppose the vault currently pays 5% APR (`500` bps) and a staker proposes raising
it to 8% APR (`800` bps) for a 7-day vote (`120,960` ledgers at ~5 s/ledger).

1. **Pre-flight checks:**
   - Verify reward-pool runway at `800` bps using `scripts/runway-sim.ts` and
     `get_solvency_report()` so the pool can sustain the higher rate.
   - Check proposer eligibility:
     ```bash
     stellar contract invoke --id $CONTRACT_ID --source $IDENTITY --network $NETWORK --send=no -- get_min_proposal_stake
     stellar contract invoke --id $CONTRACT_ID --source $IDENTITY --network $NETWORK --send=no -- get_proposal_bond
     stellar contract invoke --id $CONTRACT_ID --source $IDENTITY --network $NETWORK --send=no -- get_governance_params
     ```
2. **Create proposal (`ProposableParam::RewardRate`):**
   ```bash
   stellar contract invoke --id $CONTRACT_ID --source $PROPOSER --network $NETWORK --      create_proposal      --user $PROPOSER_ADDR      --parameter RewardRate      --new_value 800      --duration_ledgers 120960
   ```
   Returns `proposal_id` (e.g., `0`). `get_proposal_state(0)` returns `Active`.
3. **Vote during the 120,960-ledger window:**
   ```bash
   stellar contract invoke --id $CONTRACT_ID --source $VOTER --network $NETWORK --      vote --user $VOTER_ADDR --proposal_id 0 --support true
   ```
4. **Wait out voting + execution delay:**
   - Once `current_ledger > ends_at`, `get_proposal_state(0)` returns `Queued`
     if `get_execution_delay() > 0` (during which the guardian may call
     `guardian_veto_proposal` if the rate change is unsafe or unbacked).
   - Once `current_ledger >= ends_at + execution_delay`, `get_proposal_state(0)`
     returns `Succeeded`.
5. **Enact:**
   ```bash
   stellar contract invoke --id $CONTRACT_ID --source $ANY_ACCOUNT --network $NETWORK --      enact_proposal --proposal_id 0
   ```
   `enact_proposal` validates `800 <= MAX_RATE_BPS`, updates `reward_rate_bps` to
   `800`, settles any proposer bond, and marks proposal `0` as `Executed`.
   Confirm with `get_reward_rate_bps()`.

### Example 2: Community Treasury Spend (`5,000` tokens for an audit)

Suppose a contributor proposes paying `5,000` tokens (`50_000_000_000` base units
at 7 decimals) from the community treasury for an independent security review.

1. **Pre-flight checks:**
   - Verify available balance:
     ```bash
     stellar contract invoke --id $CONTRACT_ID --source $IDENTITY --network $NETWORK --send=no -- get_community_treasury_balance
     ```
     Ensure `balance >= 50000000000`.
   - Confirm `purpose` is <= 200 bytes (`MAX_SPENDING_PURPOSE_LEN`) and contains
     no PII (only a public deliverable title and proposal/hash reference).
2. **Create spending proposal:**
   ```bash
   stellar contract invoke --id $CONTRACT_ID --source $PROPOSER --network $NETWORK --      propose_spending      --user $PROPOSER_ADDR      --recipient $AUDITOR_ADDR      --amount 50000000000      --purpose "SIP-12 Security Audit Milestone 1 (sha256:9f86d081...)"      --duration_ledgers 120960
   ```
   Returns `proposal_id` (e.g., `1`).
3. **Vote on the spending proposal:**
   ```bash
   stellar contract invoke --id $CONTRACT_ID --source $VOTER --network $NETWORK --      vote_spending --user $VOTER_ADDR --proposal_id 1 --support true
   ```
   Inspect tally and deadline anytime via `get_spending_proposal --proposal_id 1`.
4. **Execute after voting ends:**
   ```bash
   stellar contract invoke --id $CONTRACT_ID --source $ANY_ACCOUNT --network $NETWORK --      execute_spending --proposal_id 1
   ```
   If the proposal passed and the treasury still holds sufficient funds,
   `execute_spending` transfers `50,000,000,000` base units to `$AUDITOR_ADDR`
   and decrements the tracked community treasury balance.
