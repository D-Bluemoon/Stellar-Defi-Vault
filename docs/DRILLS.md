# Operational Drills

Runbooks fail when they are only read during an outage. This document defines
repeatable operational drills that operators run against **Stellar Testnet**
before mainnet releases and on a regular post-launch schedule.

All commands target the deployed [`VaultContract`](../src/vault.rs) and its
role/upgrade modules. Do **not** run mutating drills against Stellar Mainnet;
the helper scripts in [`scripts/drills/`](../scripts/drills/) enforce an explicit
test-network allowlist and passphrase check.

---

## Cadence and Triggers

| Cadence / Trigger | Scope | Required Participants | Evidence |
| --- | --- | --- | --- |
| **Before every mainnet release** (`vX.Y.Z-rc.N`) | Full drill suite (Drills 1–5) alongside the [RC testnet soak](./RELEASING.md#release-candidate-rc-testnet-soak) | Incident Commander (IC), Contract Operator, Verifier/Scribe | Completed drill log attached to release notes / ops record |
| **Quarterly** (every 90 days) | Full drill suite (Drills 1–5) on Testnet + offline seed/backup verification per [`KEY_MANAGEMENT.md`](./KEY_MANAGEMENT.md#backup-procedures) | Rotating on-call operators + Security Lead | Signed quarterly drill log |
| **Event-driven** | Targeted drill before a contract Wasm upgrade (Drill 2), after any admin/guardian/upgrader signer rotation (Drills 3–4), or within 14 days of a SEV-1/SEV-2 incident | Relevant role holders + IC | Updated drill log and runbook diff if gaps found |

---

## Time Targets Summary

| Drill | Target Time | Maximum Acceptable | Primary Script |
| --- | --- | --- | --- |
| 1. Emergency Pause & Unpause | <= 5 min | 10 min | [`scripts/drills/drill-pause-unpause.sh`](../scripts/drills/drill-pause-unpause.sh) |
| 2. Upgrade with Rollback | <= 15 min (Testnet/fixture) | 30 min | [`scripts/drills/drill-upgrade-rollback.sh`](../scripts/drills/drill-upgrade-rollback.sh) |
| 3. Admin Key Rotation (Two-Step) | <= 10 min | 20 min | [`scripts/drills/drill-key-rotation.sh`](../scripts/drills/drill-key-rotation.sh) |
| 4. Guardian Activation | <= 5 min | 10 min | [`scripts/drills/drill-guardian-activation.sh`](../scripts/drills/drill-guardian-activation.sh) |
| 5. Restoring Archived Entries | <= 10 min | 20 min | [`scripts/drills/drill-restore-archived.sh`](../scripts/drills/drill-restore-archived.sh) |

---

## Prerequisites

1. Stellar CLI (`stellar`) installed and configured with Testnet identities.
2. Node.js + `tsx` installed for `scripts/vaultctl.ts` and `scripts/invariant-sweep.ts`.
3. Rust toolchain + `cargo` installed for running the local upgrade and archival test fixtures.
4. A Testnet vault deployment (`./scripts/deploy_testnet.sh`) with `.env` or environment variables set:
   - `CONTRACT_ID`: Testnet vault contract ID (`C...`)
   - `IDENTITY`: Admin Stellar CLI identity name
   - `NETWORK`: `testnet` (or `futurenet` / `local` / `standalone`)
5. Never commit secret keys, seed phrases, or webhook URLs into drill logs or this repository.

---

## Drill 1: Emergency Pause and Unpause

**Objective:** Verify that an operator can halt vault inflows and outflows
within the [first five minutes](./INCIDENT_RESPONSE.md#first-five-minutes) of an
incident, confirm `emergency_withdraw` behavior while paused, and cleanly resume
normal operation.

- **Time target:** <= 5 minutes (Pause containment <= 2 minutes; full pause + verify + unpause <= 5 minutes).
- **Scripted version:** [`scripts/drills/drill-pause-unpause.sh`](../scripts/drills/drill-pause-unpause.sh)

### Steps and Expected Outcomes

1. **Capture baseline state**
   - Command: `npx tsx scripts/vaultctl.ts status` (or `stellar contract invoke ... -- is_paused`).
   - **Expected outcome:** `is_paused` returns `false`; baseline TVL and depositor count are recorded.
2. **Execute emergency pause**
   - Command: `stellar contract invoke --id "$CONTRACT_ID" --source "$IDENTITY" --network "$NETWORK" -- pause --reason SecurityIncident --message "drill-pause-check"`
     (or `npx tsx scripts/vaultctl.ts pause SecurityIncident "drill-pause-check"`).
   - **Expected outcome:** Transaction succeeds and emits `paused` and `adm_act` events; `vaultctl` simulation succeeds before submission.
3. **Verify paused state and metadata**
   - Command: `is_paused` and `get_pause_info`.
   - **Expected outcome:** `is_paused()` returns `true`; `get_pause_info()` reports `SecurityIncident` with `"drill-pause-check"` and the pause ledger.
4. **Confirm user impact boundary**
   - Check `max_deposit(user)` and recall that `pause` blocks both normal deposits and normal withdrawals with `VaultPaused` (code 6), while `emergency_withdraw(user)` remains available only while paused (forfeiting accrued rewards).
   - **Expected outcome:** `max_deposit` returns `0` while paused; operator confirms break-glass communications match [`INCIDENT_RESPONSE.md`](./INCIDENT_RESPONSE.md#suspected-exploit-or-unexplained-outflow).
5. **Resume normal operations**
   - Command: `stellar contract invoke --id "$CONTRACT_ID" --source "$IDENTITY" --network "$NETWORK" -- unpause` (or `npx tsx scripts/vaultctl.ts unpause`).
   - **Expected outcome:** Transaction succeeds and emits `unpaused`; `is_paused()` returns `false`. Note any active pause-grace-period cooldown (`src/pause_grace_period.rs`) if `force_unpause` was ever triggered.

---

## Drill 2: Upgrade with Rollback via the Upgrade Test Fixture

**Objective:** Validate Wasm upgrade compatibility before touching live state,
exercise the on-chain upgrade path (direct `upgrade_wasm` or queued
`queue_upgrade` / `cancel_upgrade` / `execute_upgrade`), and prove operators can
revert to the known-good prior Wasm hash if post-upgrade checks fail.

> **Rollback boundary (Soroban semantics):** A software rollback replaces the
> contract's executable Wasm bytecode with the previously reviewed Wasm hash. It
> does **not** automatically undo ledger state or transactions committed while
> the new Wasm was live (see [`MAINNET_CHECKLIST.md`](./MAINNET_CHECKLIST.md#rollback-and-pause-plan-complete-before-launch)).
> That is why storage-layout verification and post-upgrade invariant checks are mandatory.

- **Time target:** <= 15 minutes (Fixture verification <= 3 minutes; Testnet upgrade + rollback + invariant sweep <= 15 minutes).
- **Scripted version:** [`scripts/drills/drill-upgrade-rollback.sh`](../scripts/drills/drill-upgrade-rollback.sh)

### Steps and Expected Outcomes

1. **Run the local upgrade test fixture and storage-layout snapshot**
   - Commands:
     - `cargo test --features testutils test_issues_770_upgrade`
     - `cargo test --features testutils test_storage_layout`
   - **Expected outcome:** All tests in [`src/test_issues_770_upgrade.rs`](../src/test_issues_770_upgrade.rs) (`UpgradeFixture`: empty state, share balances, reward rate, pause state, admin transfer, invariants, error handling, public interface) and [`src/test_storage_layout.rs`](../src/test_storage_layout.rs) pass with 0 failures.
2. **Record pre-upgrade state and known-good Wasm hash**
   - Query `vault_state`, `get_admin`, `get_upgrader`, `get_pending_upgrade`, and `get_version` on Testnet; record the current (prior) Wasm hash `PRIOR_WASM_HASH` from deployment records or build output.
   - **Expected outcome:** Baseline state and `PRIOR_WASM_HASH` (32-byte hex) are logged before any mutation.
3. **Install candidate Wasm artifact**
   - Command: `stellar contract install --wasm "$NEW_WASM_PATH" --source "$IDENTITY" --network "$NETWORK"`.
   - **Expected outcome:** Returns `NEW_WASM_HASH` without modifying the live contract instance yet.
4. **Test the upgrade and rollback path**
   - **Path A — Queued upgrade (`src/upgrade_queue.rs`, when `get_upgrader()` is configured):**
     1. Upgrader calls `queue_upgrade(upgrader, new_wasm_hash)`. Verify `get_pending_upgrade()` returns `(new_wasm_hash, executable_at)` (`current_ledger + UPGRADE_DELAY_LEDGERS`, where `UPGRADE_DELAY_LEDGERS = 2 * LEDGERS_PER_DAY`).
     2. Confirm immediate `upgrade_wasm` is rejected with `Unauthorized` while an upgrader is configured.
     3. Simulate an aborted release: upgrader or guardian calls `cancel_upgrade(caller)` before `executable_at`. Verify `upg_cncl` event and `get_pending_upgrade()` is `None`.
     4. For a full execution + rollback drill on a dedicated Testnet sandbox where the delay has elapsed (or when testing forward+back Wasm swap), execute `execute_upgrade(upgrader)` and roll back by queuing/executing `PRIOR_WASM_HASH`.
   - **Path B — Direct admin upgrade (`upgrade_wasm` in `src/vault.rs`, when `get_upgrader()` is `None`):**
     1. Admin calls `upgrade_wasm(admin, new_wasm_hash)`.
     2. Verify `upgrade` event and post-upgrade reads (`vault_state`, `get_admin`, `get_version`).
     3. Trigger rollback: admin calls `upgrade_wasm(admin, prior_wasm_hash)`.
   - **Expected outcome:** Live contract bytecode returns to `PRIOR_WASM_HASH` (or pending upgrade is cleanly cancelled) with zero orphaned storage keys.
5. **Run post-rollback verification**
   - Command: `npx tsx scripts/invariant-sweep.ts --contract-id "$CONTRACT_ID"` and query `assert_invariants` / `get_solvency_report`.
   - **Expected outcome:** Invariant sweep exits `0`; `vault_state` and `get_admin` match pre-drill baseline.

---

## Drill 3: Admin Key Rotation

**Objective:** Practice rotating contract admin control using the safe two-step
handover (`propose_admin` -> `accept_admin`) rather than the deprecated
single-step `transfer_admin`, and verify pending timelock invalidation and signer
revocation steps from [`KEY_MANAGEMENT.md`](./KEY_MANAGEMENT.md#key-rotation-procedure).

- **Time target:** <= 10 minutes.
- **Scripted version:** [`scripts/drills/drill-key-rotation.sh`](../scripts/drills/drill-key-rotation.sh)

### Steps and Expected Outcomes

1. **Prepare and verify the destination admin identity**
   - Confirm `NEW_ADMIN_IDENTITY` resolves to a valid Stellar address (`stellar keys address "$NEW_ADMIN_IDENTITY"`) and can sign on Testnet (funded via Friendbot if newly created).
   - **Expected outcome:** Destination address is verified and under operator control (production drills should mirror the target multisig threshold/weight setup).
2. **Capture current admin and pending state**
   - Query `get_admin()` and `get_pending_admin()`.
   - **Expected outcome:** `get_admin()` equals current `ADMIN_ADDRESS`; `get_pending_admin()` is `None` (or cleared intentionally).
3. **Propose the new admin**
   - Command: `stellar contract invoke --id "$CONTRACT_ID" --source "$IDENTITY" --network "$NETWORK" -- propose_admin --admin "$ADMIN_ADDRESS" --new_admin "$NEW_ADMIN_ADDRESS"`.
   - **Expected outcome:** Transaction succeeds and emits `admin_proposal_created`; `get_pending_admin()` returns `NEW_ADMIN_ADDRESS`, while `get_admin()` remains `ADMIN_ADDRESS`.
4. **Accept the admin role from the new key**
   - Command: `stellar contract invoke --id "$CONTRACT_ID" --source "$NEW_ADMIN_IDENTITY" --network "$NETWORK" -- accept_admin --new_admin "$NEW_ADMIN_ADDRESS"`.
   - **Expected outcome:**
     - `get_admin()` now returns `NEW_ADMIN_ADDRESS`.
     - `get_pending_admin()` returns `None`.
     - Any stale pending timelocked actions queued by the outgoing admin are automatically invalidated (`adm_inval` event in `src/admin.rs`).
5. **Verify authority change and restore Testnet baseline (if rotating back)**
   - Confirm a read-only or dry-run admin check under the old key fails authorization, and under the new key succeeds.
   - In a Testnet drill where the original identity must retain control for subsequent CI/QA, run the two-step transfer back from `NEW_ADMIN_IDENTITY` to `IDENTITY` and verify `get_admin() == ADMIN_ADDRESS`.
   - In real production rotations, remove old signers from multisig accounts and update the offline custody log per [`KEY_MANAGEMENT.md`](./KEY_MANAGEMENT.md#key-rotation-procedure).

---

## Drill 4: Guardian Activation

**Objective:** Verify that the independent guardian key can pause the vault in
an emergency (`guardian_pause`), cannot unilaterally unpause (`unpause` stays
admin-only), and can be audited or rotated by the admin (`src/guardian_pause.rs`).

- **Time target:** <= 5 minutes.
- **Scripted version:** [`scripts/drills/drill-guardian-activation.sh`](../scripts/drills/drill-guardian-activation.sh)

### Steps and Expected Outcomes

1. **Verify or configure the guardian address**
   - Query `get_guardian()` and `is_guardian(guardian_addr)`. If unset on Testnet, admin runs `set_guardian(guardian_addr)`.
   - **Expected outcome:** `get_guardian()` returns `GUARDIAN_ADDRESS` and `is_guardian` returns `true` (`grd_set` event emitted when newly set).
2. **Trigger guardian emergency pause**
   - Command: `stellar contract invoke --id "$CONTRACT_ID" --source "$GUARDIAN_IDENTITY" --network "$NETWORK" -- guardian_pause --guardian "$GUARDIAN_ADDRESS" --message "drill-guardian-activation"`.
   - **Expected outcome:**
     - Transaction succeeds without requiring the primary admin signature.
     - Emits `grd_paus` event with `(message, ledger)`.
     - `is_paused()` returns `true` and `get_pause_info()` records `SecurityIncident`.
3. **Verify separation of duties (guardian cannot unpause)**
   - Simulate `unpause` using `GUARDIAN_IDENTITY` (`--send=no`) when guardian != admin.
   - **Expected outcome:** Simulation fails with `Unauthorized` (`VaultError`), confirming a compromised or single-purpose guardian cannot resume outflows.
4. **Admin verifies containment and resumes operations**
   - Admin runs `unpause` using `IDENTITY`.
   - **Expected outcome:** `is_paused()` returns `false` and `unpaused` event is emitted. (If the drill created a temporary Testnet guardian, optionally run `remove_guardian` or retain the dedicated guardian identity as configured.)

---

## Drill 5: Restoring Archived Entries

**Objective:** Ensure operators can prevent archival with keeper TTL bumps,
recognize archived persistent entries (reads fail loudly instead of returning
`0`), and execute `stellar contract restore` on both instance and composite
user persistent entries per [`docs/RESTORE.md`](./RESTORE.md).

- **Time target:** <= 10 minutes.
- **Scripted version:** [`scripts/drills/drill-restore-archived.sh`](../scripts/drills/drill-restore-archived.sh)

### Steps and Expected Outcomes

1. **Run the archival semantics test fixture**
   - Command: `cargo test --features testutils test_restore_archived_entries`
   - **Expected outcome:** Tests in [`src/test_restore_archived_entries.rs`](../src/test_restore_archived_entries.rs) pass, verifying that archived reads fail rather than returning `0` and that `bump_user_entries` preserves exact balances and accrued rewards.
2. **Verify preventive TTL extension entrypoints on Testnet**
   - Read `get_ttl_extension_threshold`, `get_user_ttl_extension_threshold`, and `get_user_ttl_extension_target`.
   - Invoke `extend_contract_ttl(caller)` for instance storage and `bump_user_entries(user)` for a representative staker.
   - **Expected outcome:** Both calls succeed, keeping contract instance and user persistent entries (`ShareBalance`, `RewardCheckpointLedger`, `AccruedReward`, etc.) above threshold.
3. **Restore contract instance storage (or verify already live)**
   - Command: `stellar contract restore --id "$CONTRACT_ID" --source "$IDENTITY" --network "$NETWORK"`
   - **Expected outcome:** Completes cleanly (no-op if live, restores instance entries if archived).
4. **Verify and restore a composite persistent user entry (`--key-xdr`)**
   - Given a base64 `LedgerKey::ContractData` XDR (`KEY_XDR`) for a composite key such as `DataKey::ShareBalance(user)`:
     - Sanity-check before restore: `stellar contract read --id "$CONTRACT_ID" --key-xdr "$KEY_XDR" --durability persistent --output json`
     - Restore explicitly: `stellar contract restore --id "$CONTRACT_ID" --source "$IDENTITY" --network "$NETWORK" --durability persistent --key-xdr "$KEY_XDR"`
     - Re-run `stellar contract read` and contract getters (`staked_amount(user)`, `calc_pending_reward(user)`).
   - **Expected outcome:** Prior share balance and accrued reward are recovered intact with zero reset or loss.

---

## Drill Log Template

Copy this template into your operational log (or release notes / tracking
issue) for each drill execution. **Do not include private keys, seed phrases, or
secret RPC/webhook URLs.**

```markdown
## Operational Drill Log — YYYY-MM-DD

- **Drill ID / Release / Commit SHA:** `<e.g. Q2-2026 / v1.x.y-rc.1 / abcdef1>`
- **Network & Contract ID:** `<testnet | futurenet> / <C...>`
- **Cadence Trigger:** `<Pre-release | Quarterly | Post-incident | Key/Role change>`
- **Start Time (UTC):** `YYYY-MM-DDTHH:MM:SSZ`
- **End Time (UTC):** `YYYY-MM-DDTHH:MM:SSZ`

### Participants
- **Incident Commander (IC):** `<name / handle>`
- **Contract Operator:** `<name / handle>`
- **Verifier / Scribe:** `<name / handle>`

### Drill Results

| Drill | Target Time | Actual Duration | Status | Key Tx Hashes / Ledger Refs | Notes |
| --- | --- | --- | --- | --- | --- |
| 1. Emergency Pause & Unpause | <= 5 min | `<Xm Ys>` | `<PASS / FAIL>` | `<pause tx, unpause tx>` | |
| 2. Upgrade with Rollback | <= 15 min | `<Xm Ys>` | `<PASS / FAIL>` | `<install hash, upgrade/cancel/rollback tx>` | |
| 3. Admin Key Rotation | <= 10 min | `<Xm Ys>` | `<PASS / FAIL>` | `<propose tx, accept tx>` | |
| 4. Guardian Activation | <= 5 min | `<Xm Ys>` | `<PASS / FAIL>` | `<set_guardian tx, guardian_pause tx, unpause tx>` | |
| 5. Restoring Archived Entries | <= 10 min | `<Xm Ys>` | `<PASS / FAIL>` | `<bump/restore tx or key-xdr>` | |

### Findings and Follow-ups
- **What worked well:**
- **Friction / surprises / deviations from runbook:**
- **Follow-up actions:**
  - [ ] `<Action item>` — Owner: `<name>`, Tracking issue: `#...`, Due: `YYYY-MM-DD`

### Sign-off
- **IC Approval:** `<name, UTC timestamp>`
- **Security / Reviewer Verification:** `<name, UTC timestamp>`
```
