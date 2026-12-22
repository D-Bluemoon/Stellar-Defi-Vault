# Auditor guide

Exact commands to reproduce the project's checks, so audit results are easy to
compare with ours. Run `make audit-prep` for the deterministic subset.

## Prerequisites

- Rust stable with the `wasm32-unknown-unknown` target
- `cargo-llvm-cov`, `cargo-mutants`, `cargo-scout-audit`
- Nightly toolchain and `cargo-fuzz` (fuzzing only)

## Commands

| Check | Command |
|---|---|
| Build (wasm) | `make build` |
| Release wasm (no test features) | `make wasm-release` |
| Tests | `make test` |
| Fuzz (compile check) | `make fuzz-check` |
| Fuzz (run, `FUZZ_TIME` seconds per target) | `make fuzz FUZZ_TIME=60` |
| Mutation testing | `make mutants` |
| Coverage | `make coverage` |
| Static analysis | `make scout` |
| Interface snapshot | `make interface-spec-check` |
| Event snapshots | `make event-snapshots-check` |
| All deterministic checks | `make audit-prep` |

`audit-prep` runs build, release wasm, tests, interface and event snapshot
checks and the fuzz compile check. Mutation, coverage, scout and long fuzz runs
are slower or toolchain-dependent and are run separately.

## Reproducing the release Wasm hash

```sh
make wasm-release
sha256sum target/wasm32-unknown-unknown/release/*.wasm
```

Compare with the hash in the release notes (see [RELEASING](./RELEASING.md)).
Use the pinned toolchain from `rust-toolchain`/`.devcontainer` so the build is
byte-identical.

## Module map and where to start

| Area | Responsibility | Priority |
|---|---|---|
| `src/lib.rs`, `src/vault.rs` | Contract entrypoints, deposit/withdraw/claim | High |
| `src/math*`/reward accrual modules | Share and reward arithmetic, rounding | High |
| Fee and admin modules | Fee routing, two-step admin, timelocked proposals | High |
| Storage/TTL modules | Key layout, TTL extension | Medium |
| Governance/strategy adapters | Delegation, snapshots, validators | Medium |
| `contracts/*` | Helper contracts (vesting, faucet), not core | Low |

Highest-risk areas: rounding in share/reward conversion, admin and upgrade
paths, token transfer handling, and storage growth. See
[INVARIANTS](./INVARIANTS.md), [THREAT_MODEL](./THREAT_MODEL.md) and
[MEV](./MEV.md) when present.

## Known issues and accepted risks

- Ordering (MEV) risks cannot be fully removed; see the threat model.
- Rounding dust favours the vault by design (ADR 0001).
- Admin is trusted within timelock bounds.
- Test-only helper contracts are out of audit scope.

Update this list whenever a risk is accepted.
