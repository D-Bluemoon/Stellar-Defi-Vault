# Verifying Pool Activity on a Block Explorer

Anyone — depositors, researchers, and auditors — can independently inspect the
Stellar DeFi Vault contract, read its live configuration and events, and verify
that its deployed Wasm bytecode matches a published release.

---

## 1. Find the Vault Contract

You need the deployed **Contract ID** (`C...`, 56-character Strkey) and the
network (`testnet` or `mainnet` / `Public Global Stellar Network ; September 2015`):

- Check your deployment config (`config/testnet.toml` or your production config)
  or the GitHub Release notes (see [`RELEASING.md`](./RELEASING.md)).
- Confirm the underlying token address matches what you expect by reading
  `get_pool_config` (fields `stake_token`, `reward_token`, `admin`).

### Block Explorer Links

| Explorer | Mainnet URL Pattern | Testnet URL Pattern |
|---|---|---|
| **Stellar Expert** | `https://stellar.expert/explorer/public/contract/<CONTRACT_ID>` | `https://stellar.expert/explorer/testnet/contract/<CONTRACT_ID>` |
| **Stellar Lab (Smart Contracts)** | `https://lab.stellar.org/smart-contracts/contract-explorer` (select **Mainnet**, paste `<CONTRACT_ID>`) | `https://lab.stellar.org/smart-contracts/contract-explorer` (select **Testnet**, paste `<CONTRACT_ID>`) |

---

## 2. Read Pool Events

Every state-changing call emits events following the topic schema in
[`docs/EVENTS.md`](./EVENTS.md) (`topic[0]` is a short `Symbol`, `topic[1]` is
the primary `Address`, and the data payload ends with the `u32` ledger
sequence).

### Explorer 1: Stellar Expert
1. Open `https://stellar.expert/explorer/<public|testnet>/contract/<CONTRACT_ID>`.
2. Select the **Events** (or **Operations / History**) tab.
3. Filter or scan by `topic[0]` symbol (e.g., `deposit`, `withdraw`,
   `claimed`, `rate_chg`, `paused`, `adm_act`).
4. Click any transaction hash to inspect the full invocation arguments, auth
   entries, and resulting balance changes.

### Explorer 2: Stellar Lab (Contract Explorer / RPC)
1. Open `https://lab.stellar.org/smart-contracts/contract-explorer`, select the
   network, and enter `<CONTRACT_ID>`.
2. Open **Events** (or use **API Explorer -> RPC -> `getEvents`** with
   `filters: [{ type: "contract", contractIds: ["<CONTRACT_ID>"] }]` from a
   chosen `startLedger`).
3. Inspect the decoded `topic` and `value` ScVal fields alongside the ledger
   sequence.

### Stellar CLI Equivalent

```bash
# Stream/fetch contract events starting at a ledger sequence
stellar events \
  --id $CONTRACT_ID \
  --network testnet \
  --start-ledger $START_LEDGER

# Or use the repository's live watcher (formats alerts & pool events)
RPC_URL=https://soroban-testnet.stellar.org CONTRACT_ID=$CONTRACT_ID \
  npx tsx scripts/watch-events.ts
```

---

## 3. Verify the Deployed Wasm Hash Against a Release

Verifying the Wasm hash proves that the on-chain contract executes the exact
source code tagged in GitHub Releases.

### Step A: Build Reproducibly from Source

Check out the release tag (e.g., `vX.Y.Z`) and run the reproducibility check:

```bash
./scripts/verify-build-reproducibility.sh
```

This builds `target/wasm32-unknown-unknown/release/stellar_defi_vault.wasm`
twice with `RUSTFLAGS="-C codegen-units=1 --remap-path-prefix=${PWD}=."` and
prints:

```text
Verified reproducible SHA256: <RELEASE_WASM_SHA256>
```

### Step B: Fetch and Hash the On-Chain Wasm

#### Stellar CLI
```bash
stellar contract fetch \
  --id $CONTRACT_ID \
  --network testnet \
  --out-file /tmp/onchain-vault.wasm

sha256sum /tmp/onchain-vault.wasm
# On macOS: shasum -a 256 /tmp/onchain-vault.wasm
```

Compare the output SHA-256 hex digest byte-for-byte with `<RELEASE_WASM_SHA256>`
and with the SHA-256 recorded in the GitHub Release notes.

#### Explorer Equivalents
- **Stellar Expert:** Open the contract page and check the **Code Hash / Wasm
  Hash** link in the summary header. Clicking it opens the Wasm binary record
  and shows all contracts sharing that exact code hash.
- **Stellar Lab:** Open **Contract Explorer -> Contract Info** for
  `<CONTRACT_ID>` and compare the displayed `wasmHash` (64-character hex)
  against `<RELEASE_WASM_SHA256>`.

---

## 4. Check Admin, Roles, and Configuration Values

### Stellar CLI (Read-Only Simulation)

`--send=no` simulates the call against current ledger state without signing or
submitting a transaction.

```bash
# 1. Roles & Governance Authority
stellar contract invoke --id $CONTRACT_ID --source $IDENTITY --network $NETWORK --send=no -- get_admin
stellar contract invoke --id $CONTRACT_ID --source $IDENTITY --network $NETWORK --send=no -- get_pending_admin
stellar contract invoke --id $CONTRACT_ID --source $IDENTITY --network $NETWORK --send=no -- get_guardian
stellar contract invoke --id $CONTRACT_ID --source $IDENTITY --network $NETWORK --send=no -- get_upgrader
stellar contract invoke --id $CONTRACT_ID --source $IDENTITY --network $NETWORK --send=no -- get_pending_upgrade

# 2. Core Pool Config, Balances, Solvency & Runway
stellar contract invoke --id $CONTRACT_ID --source $IDENTITY --network $NETWORK --send=no -- get_pool_config
stellar contract invoke --id $CONTRACT_ID --source $IDENTITY --network $NETWORK --send=no -- vault_state
stellar contract invoke --id $CONTRACT_ID --source $IDENTITY --network $NETWORK --send=no -- is_paused
stellar contract invoke --id $CONTRACT_ID --source $IDENTITY --network $NETWORK --send=no -- get_reward_rate_bps
stellar contract invoke --id $CONTRACT_ID --source $IDENTITY --network $NETWORK --send=no -- get_reward_pool_balance
stellar contract invoke --id $CONTRACT_ID --source $IDENTITY --network $NETWORK --send=no -- get_solvency_report
stellar contract invoke --id $CONTRACT_ID --source $IDENTITY --network $NETWORK --send=no -- get_projected_runway

# 3. Version & Metadata
stellar contract invoke --id $CONTRACT_ID --source $IDENTITY --network $NETWORK --send=no -- get_contract_version
stellar contract invoke --id $CONTRACT_ID --source $IDENTITY --network $NETWORK --send=no -- contract_metadata
```

You can also run the bundled operator CLI or deployment verifier:

```bash
CONTRACT_ID=$CONTRACT_ID IDENTITY=$IDENTITY NETWORK=$NETWORK npx tsx scripts/vaultctl.ts status
CONTRACT_ID=$CONTRACT_ID IDENTITY=$IDENTITY NETWORK=$NETWORK npx tsx scripts/vaultctl.ts config
CONTRACT_ID=$CONTRACT_ID IDENTITY=$IDENTITY NETWORK=$NETWORK npx tsx scripts/vaultctl.ts solvency
CONTRACT_ID=$CONTRACT_ID IDENTITY=$IDENTITY NETWORK=$NETWORK npx tsx scripts/verify-deployment.ts --config config/testnet.toml
```

### Explorer Equivalents
- **Stellar Expert:** Open the **Storage** (Contract Data) tab to inspect
  instance keys (`Paused`, `RewardRateBps`, `Admin`, `guardian`, `upgrader`,
  `upg_pend`) and persistent position keys.
- **Stellar Lab:** Open **Contract Explorer -> Invoke** (read-only simulation)
  to call `get_pool_config`, `get_admin`, `get_guardian`, `get_upgrader`,
  `get_solvency_report`, and `get_contract_version` directly in the browser.

---

## 5. Spotting Upgrades and Parameter Changes from Events

Auditors and stakers should monitor the following events and on-chain logs for
material changes to contract logic or economic parameters:

### Contract Upgrades

| Event Topic (`topic[0]`) | Data Payload | Meaning |
|---|---|---|
| `upg_queue` | `(upgrader, wasm_hash, executable_at)` | An upgrade to `wasm_hash` has been queued; it cannot execute until ledger `executable_at` (`UPGRADE_DELAY_LEDGERS` = ~2 days). |
| `upg_exec` | `(upgrader, wasm_hash, ledger_sequence)` | The queued Wasm upgrade was executed and is now live. Verify the new `wasm_hash` per Section 3. |
| `upg_cncl` | `(caller, wasm_hash, ledger_sequence)` | The upgrader or guardian cancelled a pending upgrade before execution. |
| `upgrade` | `(admin, new_wasm_hash, ledger_sequence)` | Direct admin Wasm upgrade (only possible when no `upgrader` is configured). |
| `upgr_set` | `(upgrader, ledger_sequence)` | Admin appointed or replaced the `upgrader` address. |

**Cross-check state:** Call `get_pending_upgrade` to see `(wasm_hash,
executable_at_ledger)` if an upgrade is currently queued.

### Parameter, Fee, and Role Changes

| Event Topic (`topic[0]`) | Data Payload / Topics | Meaning |
|---|---|---|
| `rate_chg` | `(old_rate_bps, new_rate_bps, ledger)` (`topic[1]` = contract) | Reward rate changed. |
| `params_updated` | `(changed_by, parameter, old_value, new_value, reason, ledger)` | Parameter updated via `*_with_reason` with an on-chain justification. |
| `adm_act` | `topic[2]` = `AdminAction` discriminator; data = `(actor, ledger, ...)` | Audit event emitted on `pause`, `unpause`, `set_reward_rate_bps`, `fund_reward_pool`, `transfer_admin`, etc. |
| `admin_set` | `topic[1]` = old admin; `(new_admin, ledger)` | Admin address transferred. Also watch `propose_admin` / `get_pending_admin` for two-step transfers. |
| `grd_set` / `grd_rm` | `(guardian, ledger)` / `ledger` | Guardian role assigned/replaced or removed. |
| `acp_ann` | `(id, change_type, new_value, announced_at, delay_ledgers)` | Time-locked admin configuration change announced (opens rage-quit exit window). |
| `paused` / `unpaused` / `grd_paus` | `(admin/guardian, ...)` | Vault paused or resumed. |

**Cross-check on-chain audit logs:**
- `get_changelog()` — rolling last 10 core admin actions (`set_reward_rate_bps`, `pause`, `unpause`, `transfer_admin`).
- `get_rate_history()` / `get_reward_rate_history()` — chronological reward-rate changes.
- `pool_parameter_change_log(offset, limit)` — paginated parameter change log with `reason` strings.
