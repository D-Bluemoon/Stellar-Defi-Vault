# Operator Guide: Funding the Reward Pool and Changing Rates

Funding the reward pool (`fund_reward_pool`) and changing the reward rate
(`set_reward_rate_bps` / `set_reward_rate_bps_with_reason` / `set_rate_ramp`)
are the two most frequent operator actions — and the easiest to get wrong if
units, token addresses, or solvency runway are not checked first.

Use this checklist-driven procedure for every funding top-up and rate change.

---

## 1. Pre-Flight Checks (`get_solvency_report` and `get_projected_runway`)

Before moving funds or proposing a new rate, inspect live solvency and runway
using read-only simulations (`--send=no`):

```bash
# 1. Point-in-time solvency snapshot
stellar contract invoke --id $CONTRACT_ID --source $IDENTITY --network $NETWORK --send=no -- get_solvency_report

# 2. Projected reward-pool runway in ledgers at current rate and TVL
stellar contract invoke --id $CONTRACT_ID --source $IDENTITY --network $NETWORK --send=no -- get_projected_runway

# 3. Minimum runway guard (0 = disabled; otherwise ledgers floor)
stellar contract invoke --id $CONTRACT_ID --source $IDENTITY --network $NETWORK --send=no -- get_min_runway_ledgers

# Or use the operator CLI
CONTRACT_ID=$CONTRACT_ID IDENTITY=$IDENTITY NETWORK=$NETWORK npx tsx scripts/vaultctl.ts status
CONTRACT_ID=$CONTRACT_ID IDENTITY=$IDENTITY NETWORK=$NETWORK npx tsx scripts/vaultctl.ts solvency
```

### Interpreting `SolvencyReport`

`get_solvency_report()` returns five fields (all in **base token units**, e.g.
`10^7` stroops per whole 7-decimal token):

| Field | Meaning | Action if Unexpected |
|---|---|---|
| `token_balance` | Actual token balance held by the vault contract | Should always cover `total_principal + accrued_unclaimed` |
| `total_principal` | Staked principal backing all outstanding shares | Compare against `vault_state()` |
| `reward_pool_balance` | Balance currently earmarked for reward claims (`get_reward_pool_balance()`) | Top up before `get_projected_runway()` reaches your alert threshold |
| `accrued_unclaimed` | Rewards already accrued to users but not yet claimed | Must be funded before claims can settle |
| `surplus_or_deficit` | `token_balance - (total_principal + accrued_unclaimed)` | **If negative, the vault is under-collateralized for accrued obligations — fund immediately and do NOT raise rates.** |

### Interpreting `get_projected_runway`

`get_projected_runway()` computes:

```text
runway_ledgers = reward_pool_balance * 10_000 * 6_307_200 / (reward_rate_bps * total_deposited)
```

- At Stellar's ~5 s/ledger target, **`17,280` ledgers ≈ 1 day** and
  **`6,307,200` ledgers ≈ 1 year** (see [`TIME_UNITS.md`](./TIME_UNITS.md)).
- A return value of `4294967295` (`u32::MAX`) means `reward_rate_bps == 0` or
  `total_deposited == 0` (the reward pool is not draining).
- A return value of `0` while rate and TVL are positive means the reward pool
  is empty.

---

## 2. Sizing a Funding Amount with the Runway Simulator

Use [`scripts/runway-sim.ts`](../scripts/runway-sim.ts) to project how long
the reward pool will last under **low (-25%/yr)**, **base (+50%/yr)**, and
**high (+200%/yr)** TVL growth scenarios before committing funds.

### Simulate Current Runway (Live RPC)

```bash
CONTRACT_ID=$CONTRACT_ID IDENTITY=$IDENTITY NETWORK=$NETWORK \
  npx tsx scripts/runway-sim.ts --months 12
```

### Simulate a Prospective Top-Up (`--fund` in Whole Tokens)

```bash
# Test adding 25,000 whole tokens to the live pool
CONTRACT_ID=$CONTRACT_ID IDENTITY=$IDENTITY NETWORK=$NETWORK \
  npx tsx scripts/runway-sim.ts --fund 25000 --months 12

# Or pass manual parameters (e.g. modeling a prospective new rate_bps too)
npx tsx scripts/runway-sim.ts \
  --tvl 1000000 \
  --rate-bps 800 \
  --reward-pool 15000 \
  --fund 25000 \
  --months 12
```

### Sizing Checklist
1. Confirm the **base** scenario survives your full funding cadence (for example,
   at least 90–180 days) with buffer.
2. Check the **high-growth** scenario: individual position boosts (tier,
   campaign, season multipliers) stack *above* the simulator's 1x pool-wide
   baseline, so keep at least a **20–30% margin** above the base-case spend.
3. Convert your chosen whole-token top-up into **base units** (`amount * 10^decimals`,
   default `10_000_000` per token for 7 decimals) before calling `fund_reward_pool`.

---

## 3. Funding Steps and Verification

### Pre-Flight Checklist
- [ ] Confirmed `surplus_or_deficit` and `get_projected_runway` from Section 1.
- [ ] Confirmed the exact token contract address via `get_pool_config` (`reward_token` / `stake_token`).
- [ ] Verified the funding address is the stored `admin` (or authorized role for `role_fund_reward_pool`) and holds sufficient token balance.
- [ ] Converted whole tokens to raw integer base units (`whole_tokens * 10^decimals`).

### Execute Funding (`vaultctl.ts` or Stellar CLI)

Always **dry-run** first so Soroban simulation validates auth, balance, and
token transfer before signing:

```bash
# Step 1: Dry-run (simulates only, never submits)
# Example: 25,000 tokens at 7 decimals = 250000000000 raw base units
CONTRACT_ID=$CONTRACT_ID IDENTITY=$IDENTITY NETWORK=$NETWORK \
  npx tsx scripts/vaultctl.ts --dry-run fund 250000000000

# Step 2: Submit (add --i-understand on mainnet)
CONTRACT_ID=$CONTRACT_ID IDENTITY=$IDENTITY NETWORK=$NETWORK \
  npx tsx scripts/vaultctl.ts fund 250000000000
```

Direct Stellar CLI equivalent:

```bash
stellar contract invoke --id $CONTRACT_ID --source $IDENTITY --network $NETWORK -- \
  fund_reward_pool \
  --admin_addr $ADMIN_ADDR \
  --amount 250000000000
```

### Post-Funding Verification
- [ ] `get_reward_pool_balance()` increased by the exact raw amount.
- [ ] `get_solvency_report()` shows `surplus_or_deficit >= 0`.
- [ ] `get_projected_runway()` reflects the new expected number of ledgers.
- [ ] `adm_act` (`FundRewardPool`) event is visible on the block explorer (see [`VERIFY.md`](./VERIFY.md)).

---

## 4. Planning a Rate Change with Notice

Changing `reward_rate_bps` changes user yield immediately unless scheduled via a
ramp or announced in advance. Give depositors clear notice — especially for
rate **decreases** — so they can evaluate their positions or exit cleanly.

### Step 1: Check Runway Guard & Bounds
- `set_reward_rate_bps` enforces `rate_bps <= MAX_RATE_BPS` and checks
  `runway_guard`: if `get_min_runway_ledgers() > 0`, the contract rejects any
  new rate whose `projected_runway_ledgers(new_rate)` is below
  `min_runway_ledgers` (`InvalidRunway`).
- **Rule of thumb:** Fund the reward pool *before* raising the rate; announce
  and wait out notice *before* lowering the rate.

### Step 2: Announce On-Chain (Recommended for Material Changes)

- **Option A — Public time-locked announcement (opens a rage-quit exit window):**
  ```bash
  # Example: announce lowering reward_rate_bps to 500 after 17,280 ledgers (~1 day)
  stellar contract invoke --id $CONTRACT_ID --source $IDENTITY --network $NETWORK -- \
    announce_config_change \
    --admin_addr $ADMIN_ADDR \
    --change_type "reward_rate_bps" \
    --new_value 500 \
    --delay_ledgers 17280
  ```
  This emits `acp_ann` and opens a rage-quit window until `executes_at`. After
  `delay_ledgers` elapses, call `execute_config_change` and apply the rate.
- **Option B — Gradual linear ramp:**
  Use `set_rate_ramp(admin, target_bps, ramp_duration_ledgers)` to interpolate
  linearly from the current rate to `target_bps` over `ramp_duration_ledgers`,
  then settle with `complete_rate_ramp()` after duration elapses.

### Step 3: Apply the Rate Change

Prefer `set_reward_rate_bps_with_reason` so the rationale is recorded in
`params_updated` and `pool_parameter_change_log` (max 128 bytes, **no PII**):

```bash
# Dry-run via vaultctl (calls set_reward_rate_bps)
CONTRACT_ID=$CONTRACT_ID IDENTITY=$IDENTITY NETWORK=$NETWORK \
  npx tsx scripts/vaultctl.ts --dry-run set-rate 800

# Or apply with an on-chain audit reason via Stellar CLI
stellar contract invoke --id $CONTRACT_ID --source $IDENTITY --network $NETWORK -- \
  set_reward_rate_bps_with_reason \
  --admin $ADMIN_ADDR \
  --rate_bps 800 \
  --reason "Q2 emission budget approved in governance #14"
```

### Post-Rate-Change Verification
- [ ] `get_reward_rate_bps()` (and `get_current_rate()` if ramping) matches the intended `bps`.
- [ ] `get_projected_runway()` remains comfortably above `get_min_runway_ledgers()`.
- [ ] `get_rate_history()` / `get_reward_rate_history()` / `get_changelog()` show the new entry.
- [ ] `rate_chg` (and `params_updated` if `_with_reason` was used) emitted in explorer events.

---

## 5. What to Announce and When

| Action | When to Announce | Channels | What to Include |
|---|---|---|---|
| **Reward Pool Top-Up** | Immediately after tx finality (or ahead of schedule for major epochs) | Discord/Telegram announcements, status page | Amount funded (whole tokens), tx hash, new `reward_pool_balance`, new projected runway (ledgers + approx. days) |
| **Rate Increase** | At execution (or 24h prior if paired with a campaign/season) | Discord/Telegram, governance thread, frontend banner | Old rate -> new rate (both APR % and `bps`), effective ledger, verified runway |
| **Rate Decrease** | **At least 24h–7d before execution** (`17,280`–`120,960` ledgers) AND again at execution | Discord/Telegram, governance thread, frontend banner | Old rate -> new rate, target execution ledger / approx. UTC time, link to `announce_config_change` tx, reminder that users can withdraw/rage-quit |

### Message Templates

#### Template A: Reward Pool Funded
```text
[Vault Update] Reward Pool Top-Up Confirmed
- Network: <Mainnet / Testnet>
- Contract: <CONTRACT_ID>
- Amount Added: <X,XXX> <TOKEN_SYMBOL>
- New Reward Pool Balance: <Y,YYY> <TOKEN_SYMBOL>
- Current Reward Rate: <RATE_BPS> bps (<RATE_PCT>% APR)
- Projected Runway: ~<DAYS> days (<RUNWAY_LEDGERS> ledgers)
- Transaction: <EXPLORER_TX_URL>
```

#### Template B: Advance Notice of Reward Rate Change
```text
[Notice] Scheduled Reward Rate Change
- Network: <Mainnet / Testnet>
- Contract: <CONTRACT_ID>
- Current Rate: <OLD_BPS> bps (<OLD_PCT>% APR)
- Proposed Rate: <NEW_BPS> bps (<NEW_PCT>% APR)
- Earliest Effective Ledger: <TARGET_LEDGER> (approx. <YYYY-MM-DD HH:MM UTC>)
- Rationale: <Short summary / governance proposal link>
- Announcement Tx: <EXPLORER_TX_URL>

Depositors who do not wish to stake at the new rate may exit before ledger <TARGET_LEDGER>.
```

#### Template C: Reward Rate Change Executed
```text
[Vault Update] Reward Rate Updated
- Network: <Mainnet / Testnet>
- Contract: <CONTRACT_ID>
- Previous Rate: <OLD_BPS> bps (<OLD_PCT>% APR)
- New Active Rate: <NEW_BPS> bps (<NEW_PCT>% APR)
- Effective Ledger: <EXECUTION_LEDGER>
- Updated Projected Runway: ~<DAYS> days (<RUNWAY_LEDGERS> ledgers)
- Transaction: <EXPLORER_TX_URL>
```

---

## 6. Common Operator Mistakes (and How to Avoid Them)

### Mistake 1: Funding the Wrong Token (or Direct Transfer Instead of `fund_reward_pool`)
- **What goes wrong:** Sending tokens via a plain `token transfer` to
  `CONTRACT_ID` (or sending the wrong Stellar Asset Contract) increases the
  contract's raw token balance without crediting `reward_pool_balance`. Claims
  will still fail with `InsufficientRewardPool`, or the stray token will sit
  untracked until recovered with `rescue_token` (note `rescue_token` cannot
  move the configured stake/reward token).
- **How to avoid:** Always inspect `get_pool_config()` first to confirm
  `reward_token` / `stake_token`, and **only** fund through `fund_reward_pool`
  (or `vaultctl.ts fund`), never a raw wallet transfer.

### Mistake 2: Setting the Rate in the Wrong Units (Percent vs. Basis Points)
- **What goes wrong:** Passing `5` or `10` instead of `500` or `1000` sets the
  APR to **0.05%** or **0.10%** instead of **5%** or **10%**; conversely, passing
  `50000` sets **500% APR** (if within `MAX_RATE_BPS`) and drains the reward
  pool 100x faster than intended.
- **Scale reference:**
  - `1 bps` = `0.01%`
  - `100 bps` = `1.00%`
  - `500 bps` = `5.00%`
  - `1,000 bps` = `10.00%`
  - `10,000 bps` = `100.00%`

### Mistake 3: Passing Whole Tokens Instead of Base Units to `fund_reward_pool`
- **What goes wrong:** Passing `1000` for a 7-decimal Stellar token funds only
  `0.0001000` tokens (`1,000` stroops).
- **How to avoid:** Multiply by `10^decimals` (for 7 decimals: `1 token =
  10_000_000` base units) and verify the human-readable `Amount` line printed by
  `vaultctl.ts --dry-run fund <raw>` before submitting.

### Mistake 4: Raising the Rate Without Checking `get_projected_runway`
- **What goes wrong:** `set_reward_rate_bps` reverts with `InvalidRunway` if
  `min_runway_ledgers` is configured, or — if the guard is `0` — leaves the
  pool with only hours of runway so claims begin failing mid-epoch.
- **How to avoid:** Always run `get_solvency_report`, `get_projected_runway`,
  and `scripts/runway-sim.ts` before changing rates, and keep `set_min_runway_ledgers`
  enabled (>= `17,280` ledgers / 1 day).

### Mistake 5: Passing Seconds Instead of Ledgers
- **What goes wrong:** Entering `86400` expecting 24 hours actually sets ~5 days
  (`86,400 * 5 s = 432,000 s`).
- **How to avoid:** All duration parameters (`delay_ledgers`, `ramp_duration_ledgers`,
  `min_runway_ledgers`) are **ledger counts** (`~17,280` ledgers per day). See
  [`TIME_UNITS.md`](./TIME_UNITS.md).
