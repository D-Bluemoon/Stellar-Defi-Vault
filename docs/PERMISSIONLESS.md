# Permissionless entrypoints

`scripts/check_auth.py` (run in CI by the **Auth Check** job) parses every
`#[contractimpl]` block and fails when a public function changes state
(storage writes, events, token moves) without calling `require_auth`,
`require_auth_for_args`, or a helper that does (`require_admin`,
`require_upgrader`, `require_multisig_admin`, ...).

A function that is **meant** to be callable by anyone (keepers, cranks,
self-checking flows) must be listed here, one `` - `path::function` `` per
line, with the reason it is safe without an authorization. CI fails on any
unlisted function, and on any entry here that no longer matches an
unauthorized mutating function, so this list cannot drift.

To add a new permissionless function: add the entry and its reason in the
same PR, and get a second reviewer to confirm the reason holds. Run
`python3 scripts/check_auth.py --list` to print the current set.

Entries marked **review** were present when the check was introduced and
their reason was inferred from the code; each one should be confirmed (or
given a `require_auth`) by its module owner.

## Keeper / crank calls (time- or state-gated, no caller-specific effect)

- `src/admin_recovery.rs::execute_admin_recovery`: executes a recovery proposal that was already authorized when proposed; only runs after `executable_at_ledger`.
- `src/benchmark_rate.rs::refresh_rate`: keeper refresh of the benchmark rate from the admin-configured source; rate-limited by `refresh_interval_ledgers`.
- `src/price_twap.rs::record_price_observation`: keeper-recorded TWAP observation; at most one per ledger, value comes from the configured oracle. **review**
- `src/scheduled_exit.rs::execute_scheduled_exit`: executes an exit the user scheduled (and authorized) earlier; only after `target_ledger`, proceeds go to the recorded user.
- `src/auto_renew.rs::renew_lock`: keeper renewal of a lock the user opted into with auto-renew enabled.
- `src/vault_extensions_502_505.rs::compound`: keeper compounding for users who opted into auto-compound; rewards stay in the user's position.
- `src/vault.rs::take_share_price_snapshot`: records the current share price for history; at most one per interval, no caller input.
- `src/vault.rs::sync_cross_pool_stake`: recomputes a user's cross-pool total from linked pools; only reads other pools and writes the derived total.
- `src/vault.rs::revoke_access_token`: revokes an access tier only when the user is no longer eligible; anyone may trigger the downgrade.
- `src/vault.rs::execute_proposal`: executes a multisig proposal that already reached its approval threshold; approvals were authorized in `approve_action`.
- `src/vault_extensions_761_764.rs::enact_categorized_proposal`: enacts a proposal that already passed its vote; checks quorum, delay and `enacted`.
- `src/vault_extensions_761_764.rs::enact_expedited_proposal`: same as `enact_categorized_proposal`, for the expedited path.

## Authorization delegated to a callee

- `src/vault.rs::renounce_admin`: `admin::renounce` checks the stored admin and calls `require_auth` on it.
- `src/vault.rs::flash_stake`: pulls funds with `token.transfer(&user, ...)`, which makes the token contract require `user`'s auth.
- `src/position_top_up.rs::top_up_locked_position`: forwards to `VaultContract::stake`, which requires `user`'s auth. **review**
- `src/snapshot_airdrop.rs::claim_airdrop`: pays only the recorded snapshot holder and marks the claim; anyone can trigger delivery to the rightful user. **review**

## Bookkeeping in read-style functions (should become pure views)

- `src/api_key_contract.rs::verify_api_key`: updates usage counters for a valid key; the key bytes are the credential. **review**
- `src/insurance_snapshot.rs::get_insurance_snapshot`: emits an event for indexers; returns placeholder data. **review**
- `src/vault.rs::get_tournament_scores`: view that also caches/sorts scores. **review**
- `src/vault.rs::compare_pools`: view that emits a comparison event. **review**
- `src/event_verbosity.rs::emit_test_event`: emits a diagnostic event only; changes no state.

## Deploy-time

- `contracts/linear-vesting/src/lib.rs::initialize`: one-shot initializer, rejected once `TOKEN_KEY` is set. Must be called in the deploy transaction (front-running risk). **review**

## Duplicate authorization (#1100)

Host behavior, pinned `soroban-sdk =29.0.1`:

- **Recording mode** (`env.mock_all_auths()`, used by most tests): a second
  `require_auth` for the same address in one invocation is accepted and
  recorded. This is why duplicates went unnoticed.
- **Enforcing mode** (real transactions, and `env.mock_auths(&[...])` in
  tests): every `require_auth` call must be matched by an authorized
  invocation in the transaction's auth entries, and each entry is consumed
  once. A user who signed the composite call once is rejected on the second
  `require_auth` (`Error(Auth, InvalidAction)`), unless the client happens to
  attach a duplicate entry.

Composite functions fixed to authorize once:

| Function | Before | After |
|----------|--------|-------|
| `deposit_and_lock` | `deposit` (auth) + `lock_position` (auth) | `deposit` (auth) + `lock_position_authorized` |
| `zap_compound` | `require_auth` + `claim` (auth) | `require_auth` + `claim_authorized` |
| `exit` | already once (`do_claim`, `do_unstake_to`) | unchanged, now tested |
| `withdraw_to` | already once | unchanged, now tested |

The tests in `src/test_exit.rs` (`auth_tree_1100`) assert the recorded auth
tree. `batch_withdraw` calls `unstake` after its own `require_auth`; whether
that re-authorizes depends on which `do_unstake` path is compiled in, so it is
left for a follow-up that adds the same tree assertion.
