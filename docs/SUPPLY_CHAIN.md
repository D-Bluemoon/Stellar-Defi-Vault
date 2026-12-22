# Supply-chain review with cargo-vet

`cargo deny check advisories` only catches crates with a published
advisory. [cargo-vet](https://mozilla.github.io/cargo-vet/) goes further:
every third-party crate version in `Cargo.lock` must have been reviewed,
by us or by an organization we trust, or be explicitly exempted.

## Layout

| File | What it holds |
|------|---------------|
| `supply-chain/config.toml` | Trusted audit imports (Bytecode Alliance, Google, ISRG, Mozilla, Zcash), our policy (`safe-to-deploy` for shipped code, `safe-to-run` for dev-only), and the exemptions list |
| `supply-chain/audits.toml` | Audits we performed ourselves (`cargo vet certify`) |
| `supply-chain/imports.lock` | Pinned snapshot of the imported audits; written by `cargo vet` |

## CI

The **Supply Chain (cargo-vet)** job in `.github/workflows/ci.yml` runs
`cargo vet --locked`. It fails when `Cargo.lock` contains a crate version
that is neither audited (by us or an import) nor exempted, so a PR that
adds or bumps a dependency cannot merge until that version is vetted.

## Exemptions

Every crate that was in `Cargo.lock` when cargo-vet was adopted is
exempted at that exact version. The owner and the plan to shrink the list
are recorded at the top of the exemptions section of
`supply-chain/config.toml`:

1. Run `cargo vet prune` after refreshing imports: it removes every
   exemption an imported audit already covers. Commit the result.
2. Each release cycle, audit at least the `soroban-*` host crates and any
   crate doing crypto or Wasm parsing, record it with `cargo vet certify`,
   and delete its exemption.
3. Never add an exemption for a **new** dependency without a reason in the
   PR description and a maintainer review. `cargo vet certify` is the
   default.

## Reviewing and recording a new dependency

When CI reports `unvetted dependencies`:

1. `cargo install --locked cargo-vet` (once).
2. `cargo vet` locally: it lists each unvetted crate and suggests the
   smallest review (a full audit or a diff from an already vetted version):
   `cargo vet suggest`.
3. Inspect the code: `cargo vet inspect <crate> <version>` or
   `cargo vet diff <crate> <old> <new>`. Check against the criteria
   (`safe-to-deploy`: no unsound `unsafe`, no surprising I/O, network or
   build-script behavior, nothing that can be triggered by untrusted
   input to cause harm).
4. Record it: `cargo vet certify <crate> <version>` (or the diff form).
   This appends an entry with your name to `supply-chain/audits.toml`.
5. If a trusted organization is missing, add it under `[imports.*]` in
   `config.toml` instead of re-auditing; run `cargo vet` to refresh
   `imports.lock`.
6. Commit `supply-chain/` with the `Cargo.lock` change. The reviewer of the
   PR checks the audit entry like any other code change.
