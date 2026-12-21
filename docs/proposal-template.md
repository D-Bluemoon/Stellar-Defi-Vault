# Governance Proposal Template

Copy this template into a forum post or GitHub Discussion/PR before submitting
an on-chain proposal via `create_proposal` or `propose_spending`.

> **Data Policy Reminder ([`DATA_POLICY.md`](./DATA_POLICY.md)):** Never include
> personal data (names, emails, phone numbers, KYC documents, or secrets) in
> on-chain `purpose` strings, `reason` strings, or `post_proposal_comment` calls.

---

## Metadata

- **Proposal Title:** `<Short descriptive title>`
- **Proposal Type:** `<Parameter Change | Treasury Spend | Upgrade | Other>`
- **Author / Proposer Address:** `<G... or C...>`
- **On-Chain Proposal ID:** `<Assigned after create_proposal / propose_spending>`
- **Target Entrypoint / Parameter:** `<e.g. create_proposal(RewardRate) | propose_spending>`
- **Proposed Value / Amount:** `<e.g. 800 bps | 50000000000 base units (5,000 tokens)>`
- **Voting Duration (Ledgers):** `<e.g. 120960 (~7 days at 5 s/ledger)>`
- **Execution Delay (Ledgers):** `<Current get_execution_delay() value>`

---

## 1. Motivation

*Why is this change needed now? What problem does it solve or what goal does it
advance? Link to any prior discussion threads, metrics, or incident reports.*

- Current state: `<e.g. reward_rate_bps is 500 (5% APR); projected runway is X ledgers>`
- Proposed state: `<e.g. reward_rate_bps = 800 (8% APR)>`
- Expected user / protocol benefit:

---

## 2. Specification

*Provide the exact on-chain parameters, units, and CLI/contract calls so any
reviewer can verify what will execute.*

- **Contract ID:** `<C...>`
- **Entrypoint:** `<create_proposal | propose_spending | queue_upgrade | ...>`
- **Arguments:**
  - `parameter` / `recipient`: `<...>`
  - `new_value` / `amount`: `<integer in exact contract units (bps or base units)>`
  - `duration_ledgers`: `<u32 ledgers>`
  - `purpose` (if treasury spend, <= 200 bytes, no PII): `<...>`
- **Pre-flight verification results:**
  - `get_solvency_report`: `surplus_or_deficit = <value>`
  - `get_projected_runway`: `<ledgers> (~<days> days)`
  - `get_community_treasury_balance` (if treasury spend): `<value>`
  - `get_governance_params`: `quorum_bps = <...>, pass_threshold_bps = <...>`

```bash
# Example exact invocation
stellar contract invoke --id <CONTRACT_ID> --source <PROPOSER> --network <NETWORK> -- \
  <ENTRYPOINT> <ARGS...>
```

---

## 3. Risks & Mitigations

*List economic, smart-contract, liquidity, and governance risks.*

| Risk | Likelihood | Impact | Mitigation |
|---|---|---|---|
| Reward pool drains faster than expected / insolvency deficit | `<Low/Med/High>` | `<High>` | `<Simulated with scripts/runway-sim.ts; minimum runway guard set to ... ledgers>` |
| Low voter turnout or whale capture | `<Low/Med/High>` | `<Med>` | `<Snapshotted quorum_bps = ..., execution_delay = ... ledgers for review>` |
| Recipient or parameter typo | `<Low>` | `<High>` | `<Verified units (bps vs %; base units vs whole tokens); cancel_proposal available pre-vote>` |

---

## 4. Rollback Plan

*Explain exactly how the protocol recovers if the change causes unintended harm
or needs to be reversed.*

1. **Before voting starts / before first vote:**
   - Original proposer calls `cancel_proposal(proposer, proposal_id)` within
     `get_cancellation_cutoff()`.
2. **During `Queued` execution delay (after vote passes, before `enact_proposal`):**
   - Guardian calls `guardian_veto_proposal(guardian, proposal_id)` to
     permanently block enactment (`ProposalState::Vetoed`), OR stakers reach
     `get_veto_threshold_bps()` via `veto_proposal`.
   - If an emergency affects funds, guardian calls `guardian_pause(guardian, message)`
     (or admin calls `pause`).
3. **After execution (`ProposalState::Executed`):**
   - Submit a follow-up governance proposal restoring `<parameter>` to `<previous_value>`,
     or have the admin invoke the emergency/parameter setter (e.g.
     `set_reward_rate_bps_with_reason` / `set_unstake_fee_bps_with_reason`) if
     immediate mitigation is required.
   - Note: Treasury transfers executed by `execute_spending` are **irreversible**
     once sent on-chain; mitigate beforehand via milestone splitting.

---

## 5. Pre-Submission Checklist

- [ ] Discussed off-chain and incorporated reviewer feedback.
- [ ] All numeric values checked for exact contract units (`bps`, `10^decimals` base units, `ledgers`).
- [ ] `scripts/runway-sim.ts` and `get_solvency_report` checked (for rate/fee/spend proposals).
- [ ] Confirmed zero PII in any on-chain string (`purpose`, `reason`, comments).
- [ ] Verified proposer holds `>= get_min_proposal_stake()` and enough token balance for `get_proposal_bond()`.
