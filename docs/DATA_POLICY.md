# Data Handling and No-PII-On-Chain Policy

This document defines what may and may not be written to Soroban contract
storage, transaction memos, or contract events in **Stellar DeFi Vault**, and
provides operational guidance for handling off-chain user and operator data.

## Core Policy

1. **Never store personal data (PII) on-chain.**
   Do not pass names, email addresses, phone numbers, postal addresses,
   government IDs, tax identifiers, IP addresses, dates of birth, biometric
   data, KYC documents, or private credentials into any contract entrypoint,
   storage entry, event payload, or Stellar transaction memo.
2. **Everything on-chain is public and permanent.**
   Soroban instance/persistent storage, ledger history, and emitted events
   (`events.rs`) are readable by any RPC node, block explorer, or indexer.
   Calling a "clear" or "overwrite" entrypoint (for example `clear_staker_bio`,
   `clear_region_tag`, `clear_webhook_url`, or `unpin_ipfs_hash`) removes
   only the *current* storage slot — prior ledger entries, transaction
   arguments, and historical events remain permanently visible in ledger history.
3. **Only store cryptographic hashes of off-chain documents.**
   When an on-chain workflow must reference an off-chain document, specification,
   vulnerability report, or media asset, write a fixed-length **32-byte SHA-256
   digest** (`BytesN<32>` or 32-byte `Bytes`) rather than raw text or raw
   document contents. If a preimage could expose PII (for example, an email or
   user identifier), include a high-entropy off-chain salt before hashing so the
   on-chain digest cannot be dictionary-attacked.
4. **Memo and free-text fields are public and permanent.**
   Fields such as `deposit_with_memo`'s `memo`, `set_staker_bio`'s `bio`,
   `post_proposal_comment`'s `text`, `propose_spending`'s `purpose`,
   `*_with_reason`'s `reason`, and `pause`/`pause_until`/`guardian_pause`'s
   `message` are broadcast in transaction arguments and/or emitted in contract
   events. Treat every free-text parameter as a public broadcast.

---

## Review of Existing Memo, Metadata, Contact-Hash, and Free-Text Fields

The table below audits existing fields across the contract codebase against
this policy.

### Free-Text and Memo Parameters

| Module / Entrypoint | Parameter(s) | Storage / Event Behaviour | Length Cap | Policy Assessment & Guidance |
|---|---|---|---|---|
| `vault_extensions_538_541.rs`: `deposit_with_memo` | `memo: String` | Not stored in persistent state; emitted in `deposit_completed` event | 64 bytes | **Compliant if used for opaque reference IDs only.** Never pass customer names, emails, or account numbers in `memo`. |
| `vault.rs`: `set_staker_bio` | `bio: String` | Stored in persistent storage (`clear_staker_bio` only clears current state) | `MAX_BIO_LEN` (160 bytes) | **High PII risk if misused.** Users must be warned in UI and doc comments not to enter real names, handles, emails, or personal links. |
| `vault.rs`: `pause`, `pause_until` | `message: String` | Stored in `PauseInfo` and emitted in `paused` event | `MAX_PAUSE_MESSAGE_LEN` | **Admin free-text.** Limit to operational incident summaries or public status URLs; never include reporter or operator personal contact details. |
| `guardian_pause.rs`: `guardian_pause` | `message: String` | Stored in `PauseInfo` and emitted in `grd_paus` event | `MAX_PAUSE_MESSAGE_LEN` | **Guardian free-text.** Same rule as `pause`; keep strictly operational and PII-free. |
| `param_reasons.rs`: `set_*_with_reason` (7 entrypoints) | `reason: String` | Stored in `pool_parameter_change_log` and emitted in `params_updated` event | `MAX_REASON_LEN` (128 bytes) | **Admin audit text.** Reference governance proposal IDs, RFC numbers, or metrics; never name individuals or personal emails. |
| `vault.rs` / `community_treasury.rs`: `propose_spending` | `purpose: String` | Stored in `SpendingProposal` | `MAX_SPENDING_PURPOSE_LEN` (200 bytes) | **Public governance text.** Describe the deliverable, invoice/milestone hash, or proposal ID; never include personal tax/KYC details of the recipient. |
| `proposal_comment_thread.rs`: `post_proposal_comment` | `text: String` | Stored in `ProposalComment` vector and indexed by proposal | `MAX_COMMENT_LENGTH` (500 bytes) | **Public user text.** Warn stakers in frontend forms not to share personal data or private keys. |
| `daily_community_tip.rs`: `submit_daily_tip` | `content: String` | Stored in `TipCandidate` | `MAX_TIP_CONTENT_LEN` (140 bytes) | **Public user text.** Staking tips/announcements only; no personal data. |
| `vault.rs`: `set_pool_description` | `description: String` | Stored in instance storage and emitted in `desc_upd` event | `MAX_POOL_DESCRIPTION_LEN` (200 bytes) | **Public pool metadata.** Describe pool mechanics and risk disclosures only. |
| `pool_metadata.rs`: `set_pool_metadata` | `PoolMetadata` (`name`, `description`, `website`, `icon_hash`) | Stored in instance storage, logged to parameter change log, emitted in `pool_meta` | `name` 64 B, `description` 512 B, `website` 128 B | **Public display metadata.** Use an institutional domain in `website` and a 32-byte digest in `icon_hash`; never place personal emails or operator phone numbers in `description`. |
| `vault.rs`: `set_branding` | `BrandingConfig` (`display_name`, `website_url`, `logo_hash`) | Stored in instance storage and emitted in `branding_updated` | Bounded in `vault.rs` | **Public whitelabel metadata.** Same rules as `PoolMetadata`. |
| `vault.rs`: `set_webhook_url` | `url: String` | Stored in instance storage and emitted in `webhook_url_updated` | `MAX_WEBHOOK_URL_LENGTH` (200 bytes) | **Operator endpoint risk.** Never embed bearer tokens, API keys, Slack/Discord webhook secrets, or personal email/phone URIs (`mailto:`, `tel:`). Use a public, non-secret relay URL. |
| `stake_gated_ipfs_storage.rs`: `pin_ipfs_hash`, `unpin_ipfs_hash` | `hash: String`, `description: String` | Stored in `IPFSRecord` per user | `hash` 64 B, `description` 100 B | **Public pointer & label.** `hash` must be a content-addressed CID; off-chain pinned content should itself avoid unencrypted PII, and `description` must be non-personal. |
| `stake_weighted_news_feed.rs`: `submit_news_item` | `title: String`, `content_hash: Bytes` | Stored in `NewsItem` and emitted in `news_sub` | `title` 80 B, `content_hash` 32 B | **Compliant pattern.** Hash-referenced off-chain body plus short non-PII headline. |
| `vault.rs`: `add_season`, `add_milestone`, `set_price_condition`, `log_reward_movement` | `name: String`, `asset_id: String`, `triggered_by: String` | Stored in state and/or emitted in events | Bounded per module | **Operational labels.** Use short neutral identifiers (e.g., `"Q1_BOOST"`, `"XLM"`, `"pay_bug_bounty"`). |
| `time_locked_admin_proposal.rs`: `announce_config_change` | `change_type: String` | Stored in `AdminProposal` and emitted in `acp_ann` | `MAX_CHANGE_TYPE_LEN` (64 bytes) | **Operational label.** Use parameter names such as `"reward_rate_bps"`. |
| `staker_region_tag.rs`: `set_region_tag` | `region_code: String` | Stored per user (`rgn_tag`) and aggregated in `get_region_distribution` | `MAX_REGION_CODE_LEN` (10 ASCII chars) | **Minimal coarse metadata.** Voluntary ISO 3166 country/region code only (e.g., `"NG"`, `"EU"`). Never store city, postal code, street, or IP address. |
| `content_curation.rs`: `submit_content`, `vote_on_content`, `close_content_vote`, `get_content_item` | `content_hash: String` | Stored in `ContentItem` | `MAX_CONTENT_HASH_LEN_BYTES` (64 bytes) | **Legacy text-hash field.** Keep strictly to encoded SHA-256 hex/base58 digests; prefer `BytesN<32>` for new features. |
| `events.rs`: `emergency_contact_updated` | `contact: &String` | Event helper only (not currently exposed as a `VaultContract` setter) | Unbounded helper | **Legacy hazard.** Do **not** wire this event to accept raw phone numbers, personal emails, or personal handles. If an emergency-contact feature is ever added, store only a SHA-256 contact hash or public institutional security alias (e.g., `security@example.org` / Security.txt URL). |

### Cryptographic Hash, Byte-Payload, and Boolean Compliance Fields

| Module / Entrypoint | Field / Parameter | What Goes On-Chain | Policy Assessment |
|---|---|---|---|
| `vault.rs`: `add_quiz`, `submit_quiz_answer` | `question_hash: Bytes`, `answer_hash: Bytes` | Exact 32-byte (`QUIZ_HASH_LEN`) SHA-256 digests | **Compliant.** Plaintext questions and answers never touch the chain. |
| `vault.rs`: `pay_bug_bounty` | `description_hash: Bytes` | Hash of the confirmed vulnerability report | **Compliant.** Report text and researcher identity stay off-chain; only the digest is logged. |
| `node_operator.rs`: `register_operator` | `metadata_hash: BytesN<32>` | 32-byte hash of off-chain operator profile | **Compliant.** Operator metadata document stays off-chain; verify hash match off-chain. |
| `vault.rs`: `publish_merkle_root`, `distribute_revenue` | `root` / `merkle_root: Bytes` | 32-byte Merkle root | **Compliant.** Leaf preimages contain only `(Address, amount)` or hashed records. |
| `vault_extensions_890.rs`: `create_generic_proposal`, `execute_generic_proposal` | `args_payload: Bytes` (hashed to `args_hash: BytesN<32>`) | SHA-256 `args_hash` stored on proposal; `args_payload` passed in transaction calldata at creation and execution | **Caution.** Even though only `args_hash` is persisted, `args_payload` is visible in transaction history. Never pass PII inside `args_payload`. |
| `vault.rs`: `set_kyc_status`, `bulk_set_kyc`, `DataKey::KycApproved(Address)` | `approved: bool` | Only a `bool` flag keyed by Stellar `Address` | **Compliant.** No names, documents, or jurisdiction strings are stored on-chain. |

---

## Guidance for Operators Holding Off-Chain Data

Operators running KYC gates, notification relays, or governance tooling often
handle sensitive off-chain records. Follow these rules so off-chain data never
leaks on-chain or creates unnecessary liability:

### 1. KYC Records (`set_kyc_status`, `bulk_set_kyc`)

- **On-chain footprint:** Write only `(Address, bool)` via `set_kyc_status` or
  `bulk_set_kyc`. Never encode customer names, ID numbers, country documents,
  or rejection reasons into transaction memos or other contract calls.
- **Off-chain storage:** Store identity documents, vendor verification results,
  sanctions-screening logs, and consent records in encrypted, access-controlled
  off-chain infrastructure separated from public web servers.
- **Retention & deletion:** Enforce a documented retention schedule and support
  right-to-erasure workflows (GDPR/CCPA) off-chain. Because the on-chain state
  holds only an address-to-boolean approval flag, off-chain PII can be purged or
  rotated without leaving personal attributes on-chain (though the link between
  a public Stellar address and KYC status remains in ledger history).
- **Least-privilege operations:** Restrict who can invoke `set_kyc_status` /
  `bulk_set_kyc` and separate KYC compliance reviewers from treasury/upgrade
  signers (see [`KEY_MANAGEMENT.md`](./KEY_MANAGEMENT.md)).

### 2. Notification Endpoints and Webhooks (`set_webhook_url`, Alerting Bots)

- **No secrets or personal endpoints on-chain:** `set_webhook_url` writes to
  public contract storage and emits `webhook_url_updated`. Never store:
  - Personal email addresses (`alice@example.com`) or phone numbers
  - Secret webhook URLs that act as bearer credentials (e.g., raw Slack
    `hooks.slack.com/services/...` or Discord webhook tokens)
  - Basic-auth URLs or query-parameter API keys
- **Recommended pattern:** Publish only a public, unauthenticated event-relay
  or documentation URL on-chain (or keep `webhook_url` unset), and maintain the
  mapping from `CONTRACT_ID` / user `Address` -> notification destination
  (email, Telegram, PagerDuty, Slack) strictly inside the off-chain alerting
  service (`scripts/watch-events.ts` + Prometheus/Alertmanager).
- **Opt-in user alerts:** If a frontend offers wallet-to-email/push
  notifications, store the subscription off-chain behind wallet signature auth,
  encrypt the endpoint at rest, and provide one-click unsubscribe and deletion.

### 3. Off-Chain Document Hashing & Preimage Safety

- When hashing off-chain compliance reports, vulnerability disclosures
  (`pay_bug_bounty`), or operator profiles (`register_operator`), store the
  raw file in private or access-controlled object storage (or public IPFS only
  when the document itself is intentionally public and PII-free).
- Never hash a low-entropy personal attribute (such as an email address or phone
  number) without a per-record cryptographic salt; unsalted SHA-256 hashes of
  emails are trivially reversible via rainbow tables.

### 4. Frontend, Indexer, and Telemetry Hygiene

- **No PII in RPC or analytics logs:** Avoid logging raw IP addresses paired
  with wallet addresses in public dashboards or error trackers.
- **UI input warnings:** Any frontend form backed by a free-text contract
  parameter (`deposit_with_memo`, `set_staker_bio`, `post_proposal_comment`,
  `submit_daily_tip`, `propose_spending`) should display an inline notice:
  *"This text is written permanently to the public Stellar ledger. Do not enter
  personal information."*

---

## Contributor PR Review Checklist

Before merging any PR that adds or modifies a contract parameter, struct, or
event:

- [ ] No new field accepts names, emails, phone numbers, physical addresses,
      government IDs, IP addresses, or secrets.
- [ ] Any off-chain document reference uses a 32-byte hash (`BytesN<32>` or
      validated 32-byte `Bytes`) rather than raw text/URLs containing tokens.
- [ ] Every free-text `String` parameter has a strict byte-length cap and a doc
      comment warning that values are public and permanent on-chain.
- [ ] Off-chain scripts (`scripts/`) and tests (`src/test_*.rs`) use synthetic
      fixtures only — never real user addresses, emails, or API secrets.
