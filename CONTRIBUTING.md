# Contributing to Stellar DeFi Vault

Thank you for your interest in contributing! This project is part of the **Stellar Wave Program** on Drips. All contributions that resolve tagged issues during an active Wave are eligible for rewards.

## Full Contributor Guide

For a detailed walkthrough — including environment setup, architecture overview, a worked example PR, and common mistakes — see **[docs/CONTRIBUTING_GUIDE.md](docs/CONTRIBUTING_GUIDE.md)**.

## Getting Started

### Prerequisites

- Rust (stable) — install via [rustup](https://rustup.rs/)
- `wasm32-unknown-unknown` target:
  ```bash
  rustup target add wasm32-unknown-unknown
  ```
- Stellar CLI (optional, for local deployment):
  ```bash
  cargo install --locked stellar-cli
  ```

### Setup

```bash
git clone https://github.com/YOUR_ORG/stellar-defi-vault.git
cd stellar-defi-vault
cargo build
```

### Pre-commit hooks (#1015)

Formatting, linting, typos, and shellcheck run automatically before each
commit via [pre-commit](https://pre-commit.com):

```bash
pip install pre-commit   # or: brew install pre-commit
pre-commit install
pre-commit run --all-files
```

The devcontainer runs `pre-commit install` for you. Hooks cover `cargo fmt --check`,
`cargo clippy` on changed crates, `typos`, `shellcheck` on `scripts/*.sh`, and
gitleaks. CI runs the same set so local and remote agree.

### Running Tests

```bash
cargo test --features testutils
```

### Soroban test budgets

Tests use Soroban's normal resource limits by default. Avoid resetting a test
environment to an unlimited budget: it can hide CPU or memory use that would
fail on-network. In the pinned Soroban SDK 29, the unlimited-budget API is
`env.budget().reset_unlimited()`; SDK versions can expose differently named
budget APIs, so update the CI check in
[`scripts/check-unlimited-budget-resets.sh`](scripts/check-unlimited-budget-resets.sh)
when upgrading the SDK. A remaining reset must have an immediately preceding
`// budget-ok: <reason>` comment explaining why the test intentionally needs
it (for example, to seed a large benchmark fixture before measuring one call).

### Building the WASM Contract

```bash
cargo build --target wasm32-unknown-unknown --release
```

The compiled `.wasm` file will be at `target/wasm32-unknown-unknown/release/stellar_defi_vault.wasm`.

---

## How to Contribute (Wave Program)

1. Browse open issues tagged **`Stellar Wave`** at [drips.network/wave/stellar](https://www.drips.network/wave/stellar/issues).
2. For newcomer-friendly tasks, start with the curated [`good first issue` list](https://github.com/Rickyy1017/Stellar-Defi-Vault/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22).
3. Apply for an issue through the Drips Wave app.
4. Wait to be **assigned** before starting work — do not open a PR before assignment.
5. Fork the repo, create a branch named `fix/<issue-number>-short-description` or `feat/<issue-number>-short-description`.
6. Open a PR with `Closes #<issue-number>` in the description so the Drips bot can track it.
7. Sign off every commit (see **DCO Sign-off** below).
8. Respond promptly to review feedback — the Wave window is short.

## DCO Sign-off (#1009)

Every commit must carry a `Signed-off-by` line certifying you have the right
to submit the work under the project license (Developer Certificate of Origin).

Use `git commit -s` to add the line automatically:

```bash
git commit -s -m "fix(scope): description"
```

If you forgot, amend the last commit (or rebase) and add the trailer:

```bash
git commit --amend -s --no-edit
# or for an older commit:
git rebase -i HEAD~N   # mark commit as edit, then:
git commit --amend -s --no-edit
git rebase --continue
```

The DCO check runs on every PR. Bot commits (Dependabot, GitHub Actions) are
exempt. The DCO-versus-CLA decision is recorded in
[`docs/adr/0006-dco-sign-off.md`](docs/adr/0006-dco-sign-off.md).

## Code Style

- Run `cargo fmt` before committing.
- Ensure `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` pass.
- Pull requests must keep the formatting and clippy CI checks green; these checks
  run automatically on every pull request.
- All new functionality must include unit tests.
- Public functions must have doc comments (`///`).
- Keep the README's **Trust Assumptions and Admin Powers** section and
  `docs/SECURITY.md` synchronized whenever an admin-gated function, role, or
  admin-controlled parameter is added or changed.
- When introducing or altering public contract functions, add the signature to `VaultTrait` (`src/interface.rs`) first before implementing it on `VaultContract`.
- Update `COSTS.md` with benchmarked CPU instructions and memory consumption for any new public functions.
- Keep `CONTRACT_VERSION` in sync with `Cargo.toml` when updating the contract version.

## Test Snapshots

Soroban writes JSON snapshot files to `test_snapshots/` when tests run. This
directory is listed in `.gitignore` and **must never be committed**. See
[`docs/TEST_SNAPSHOTS.md`](docs/TEST_SNAPSHOTS.md) for the full policy and
CI enforcement details.

If you accidentally stage snapshot files, remove them with:

```bash
git rm -r --cached test_snapshots/
```

## Ledger snapshots

`tests/ledger_snapshot.rs` replays checks against a snapshot of the deployed
contract in `tests/snapshots/ledger/`. This is separate from the gitignored
`test_snapshots/` folder above. To refresh it:

```bash
CONTRACT_ID=C... NETWORK=testnet ./scripts/export-ledger-snapshot.sh
cargo test --test ledger_snapshot
```

The script needs the Stellar CLI and refuses a snapshot over 5 MiB. Commit
`vault.json` and `contract_id.txt` together, and say which ledger you took it
at in the PR. Without a snapshot the tests skip.

## Authorization rules (#1100, #1101)

- Call `require_auth` (or `require_auth_for_args`) **only at public
  entrypoints**, once per address per invocation. Internal helpers take
  already-authorized data and never authorize again.
- A composite entrypoint (`exit`, `zap_*`, `deposit_and_lock`, batch calls)
  must not call another public entrypoint that authorizes the same address.
  Call its `*_authorized` / `do_*` helper instead (for example
  `claim_authorized`, `lock_position_authorized`).
- Why: under `mock_all_auths()` a repeated `require_auth` for the same
  address is silently recorded, so tests pass; on a real network each
  `require_auth` must match its own signed authorization entry, so a wallet
  that signed the call once is rejected with `Error(Auth, InvalidAction)`.
  See docs/PERMISSIONLESS.md "Duplicate authorization" for the record.
- Every new composite function gets a test that asserts the recorded auth
  tree (`env.auths()`): one root for the user, on the function itself. See
  `auth_tree_1100` in `src/test_exit.rs`.
- Every new mutating entrypoint either authorizes its caller or is listed,
  with a reason, in `docs/PERMISSIONLESS.md` (`python3 scripts/check_auth.py`).

## PR Checklist

Opening a pull request pre-fills
[`.github/pull_request_template.md`](.github/pull_request_template.md), which
covers the full checklist (tests, events, docs, lint), a storage-layout
declaration, and a section for any deferred work. The essentials:

- [ ] Tests pass (`cargo test --features testutils`)
- [ ] `cargo fmt --check` passes
- [ ] `cargo clippy --all-targets -- -D warnings` passes with no warnings
- [ ] New logic is covered by tests
- [ ] PR description references the issue (`Closes #N`)

## Questions?

Open a [GitHub Discussion](../../discussions) or ask in the [Drips Discord](https://discord.gg/BakDKKDpHF).

### Issue references and duplicate checks

Include a closing line such as `Closes #123`, `Fixes #123` or `Resolves #123`
in the PR description for each issue. Each must be open in this repository
and either unassigned or assigned to the PR author. Maintainers can apply
`no-issue` to exempt a PR. Use plain references for related work.

New issues are compared with open issues and those closed in the last 90 days.
The bot suggests up to three matches without closing anything. Reapply
`duplicate-check` to rerun. The repository variable `DUPLICATE_THRESHOLD`
defaults to 0.65. Scores use token overlap (75% title and 25% summary, or
title alone if a summary is absent).

For an offline batch check, run
`python3 scripts/issue_checks.py batch drafts.json existing.json`.
Both files are JSON arrays of objects with title and body (or summary).
Existing issues also need number, and for closed issues state and closed_at
in UTC ISO format. Each draft is also compared with earlier drafts.
Run `python3 -B scripts/test_issue_checks.py` to test the checks.

## Declaring Issue & PR Dependencies

If an issue or PR depends on another issue or PR being merged first, include `Depends on #N` in the body. CI will automatically add the `blocked` label until all declared dependencies are closed (maintainers can override with `dependency-waived`).

## Public API coverage gate (#1054)

Every public contract function must be called by at least one test through the
generated client (`client.fn_name(...)` or `try_fn_name`). CI runs
`python3 scripts/check_api_coverage.py` (also `make api-coverage`) and fails
listing untested functions.

Temporary exceptions go in `.github/api-coverage-allowlist.txt` as
`function | owner | YYYY-MM-DD`; entries fail CI after their date.
