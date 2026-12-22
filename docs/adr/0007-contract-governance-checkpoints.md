# ADR-0007: Contract-owned governance checkpoints

- **Status:** Accepted
- **Date:** 2026-11-21
- **Related:** issue #1038; `docs/GOVERNANCE.md`, `docs/THREAT_MODEL.md`

## Context

A contract caller can compose vault operations in one transaction. If voting
weight is calculated from its live share balance, a contract can deposit and
vote before the ledger advances, gaining governance weight without holding
those shares across a ledger boundary. A same-ledger withdrawal can likewise
leave a stale checkpoint that should not qualify an empty current position.

## Decision

For contract-owned positions, governance stake weight is the lesser of current
shares and the share balance recorded at the previous ledger. Account-owned
positions retain the existing live-balance rule.

## Consequences

- A contract's same-ledger deposit does not increase its voting weight until a
  later ledger.
- A contract with no current shares cannot vote using a prior-ledger checkpoint.
- The previous-ledger checkpoint remains part of the governance eligibility
  rule and must be covered by composition tests.
- No storage layout or public contract interface changes.

## Alternatives considered

- **Use the live balance for all callers.** Rejected because same-transaction
  composition lets a contract convert newly deposited shares into immediate
  voting power.
- **Use the previous-ledger checkpoint without checking current shares.**
  Rejected because a contract could withdraw and still vote using stale shares.
- **Apply checkpoint eligibility to account-owned positions.** Rejected to
  avoid changing existing account voting semantics beyond the contract-caller
  composition risk addressed by this decision.

## References

- Code: `src/governance_source.rs`, `src/balance_checkpoints.rs`
- Tests: `src/test_issue_1038.rs`
- Documents: `docs/GOVERNANCE.md`, `docs/THREAT_MODEL.md`
- Issue: #1038
