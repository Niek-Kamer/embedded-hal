# Contributing

## Required CI checks (branch protection)

Configure the following as **required status checks** on the protected
branches in the GitHub repository settings. Every PR must have all of these
green before merge.

### Pre-existing gates

| Check name | Source | Purpose |
|---|---|---|
| `test` | `test.yml` | `cargo test --workspace` on stable |
| `test-all-features` | `test.yml` | `cargo test --workspace --all-features` |
| `build-nostd` | `test.yml` | `cargo build --target thumbv7m-none-eabi --workspace` |
| `msrv-1-85` | `test.yml` | `cargo test` on Rust 1.85 (workspace MSRV — floor for edition 2024) |
| `clippy` | `clippy.yml` | Production-crate clippy with `--deny=warnings` |
| `rustfmt` | `rustfmt.yml` | `cargo fmt --check` |
| `rustdoc` | `rustdoc.yml` | Doc build with broken-link denial |

### Harness gates

| Check name | Source | Purpose |
|---|---|---|
| `feature-powerset` | `harness.yml` | `cargo hack check --feature-powerset --no-dev-deps` |
| `no-std-target (embedded-hal)` | `harness.yml` | Per-crate matrix on `thumbv7em-none-eabihf --no-default-features` |
| `no-std-target (embedded-hal-async)` | `harness.yml` | (one matrix entry per library crate) |
| `no-std-target (embedded-hal-nb)` | `harness.yml` | |
| `no-std-target (embedded-hal-bus)` | `harness.yml` | |
| `no-std-target (embedded-can)` | `harness.yml` | |
| `no-std-target (embedded-io)` | `harness.yml` | |
| `no-std-target (embedded-io-async)` | `harness.yml` | |
| `doctests` | `harness.yml` | `cargo test --doc --workspace --all-features` |
| `direct-minimal-versions` | `harness.yml` | Verifies declared lower bounds resolve and build (nightly) |
| `test-support-clippy` | `harness.yml` | `cargo clippy -p test-support` (workspace lints opt-in) |
| `coverage` | `harness.yml` | `cargo llvm-cov` floor check (currently 40%) |
| `cargo-deny` | `harness.yml` | Licenses + advisories + bans + sources via `deny.toml` |
| `miri` | `harness.yml` | `cargo +nightly miri test -p embedded-hal-bus` |

## Coverage floor

The coverage gate fails if line coverage on production crates (excludes
`test-support`) drops below **45%**. The current baseline is **46.20%**
(after the targeted defaults push — `embedded-io/src/lib.rs` is now at
75.14% and most of the remaining low-coverage files are trivial
delegating impls or doc examples).

When adding tests that materially raise coverage, raise the floor in the
`coverage` job in `harness.yml` to lock in the gain. **Never lower the
floor without explicit justification in the PR description** (e.g. a
production-code addition that's untested for documented reasons).

## Dependency hygiene

The workspace currently has **zero duplicate dependencies**. The
`cargo-deny` job enforces this — adding any duplicate fails CI. To
intentionally add a duplicate:

1. Determine why the upgrade isn't possible
2. Add a `skip` entry to `deny.toml` with a clear `reason`
3. Open a tracking issue for eventual de-duplication

## Local dev quickstart

```bash
# Run the same gates CI runs, locally:
cargo xtest                           # alias for `cargo test --workspace --all-features`
cargo xclippy                         # alias for clippy with `-D warnings`
cargo deny check                      # supply-chain audit
cargo llvm-cov --workspace --all-features --exclude test-support --summary-only
cargo +nightly miri test -p embedded-hal-bus --features std --tests
```

## Benchmarks

Two crates carry criterion benchmarks: `embedded-hal-bus` (per-variant
device-wrapper overhead) and `embedded-io` (hot byte-shuffling impls).
**CI compiles the benches but does not run them** — perf gates are too
noisy on shared GitHub runners.

The intended workflow is **local before/after comparison**:

```bash
# Before making your change, save the current numbers as a named baseline:
cargo bench -p embedded-hal-bus --features std --bench devices -- --save-baseline before
cargo bench -p embedded-io --features std --bench impls -- --save-baseline before

# Make the change.

# Re-run the same benches against the saved baseline:
cargo bench -p embedded-hal-bus --features std --bench devices -- --baseline before
cargo bench -p embedded-io --features std --bench impls -- --baseline before
```

Criterion will print `regressed` / `improved` / `no change` per
measurement and the relative percent. Investigate any `regressed`
entry. Baselines live in `target/criterion/` and are machine-specific —
do not commit them.

The standing rule: **don't get slower without an explicit reason in
the PR description**. Wins are welcome but not required.

## Phase 2 (deferred)

`loom` model-checks for `embedded-hal-bus` (atomic + critical-section
variants) require source changes to use `loom::sync::atomic::AtomicBool` /
`loom::cell::UnsafeCell` under `#[cfg(loom)]`. Tracked as a future PR.
Miri catches the practical UB cases without needing this.
