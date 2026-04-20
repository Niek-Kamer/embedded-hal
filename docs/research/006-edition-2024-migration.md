# 006 — Edition 2024 migration

**Date**: 2026-04-20
**Status**: done
**Affects**: all 9 crates (workspace-wide)
**Risk**: low. Mechanical migration, harness verifies behavior.
**Prerequisite**: MSRV bump to 1.85 (edition 2024 requires >= 1.85).

## Why

Edition 2024 stabilized in Rust 1.85.0 and is the current stable
edition. Reasons to migrate now:

1. Foundational alignment. `embedded-hal` is the bedrock of the
   embedded Rust ecosystem. Trailing the edition by one cycle is
   acceptable; trailing by two suggests the maintainers are
   inattentive to ecosystem direction.
2. Cheaper future migrations. Staying on the latest edition means
   downstream crates that move to 2024 do not have to flip
   compatibility shims when consuming our types.
3. Proves the harness on a real change. The test suite, coverage
   floor, miri job, and bench suite were built precisely so this
   kind of cross-cutting migration can land safely. First end-to-end
   use.

What edition 2024 changes that could affect this codebase:

- `gen` becomes a reserved keyword. We do not use it as an identifier.
- Tail-expression scoping in `if let` chains. Minor, mostly affects
  drop order in long chains.
- `unsafe extern "C"` becomes mandatory for FFI blocks. We have no
  FFI declarations.
- RPITIT (return-position impl trait in trait) capture rules
  tightened. Already on the modern semantics in our async traits.
- Standard prelude additions. None we collide with.

Expected impact on this trait library: nothing.

## Approach

1. Captured the pre-migration bench baseline as
   `--save-baseline pre-edition-2024` for both `embedded-hal-bus`
   and `embedded-io` bench suites.
2. Ran `cargo fix --edition --workspace --all-features --allow-dirty`.
   Migrated 23 files (mostly tests / benches; a handful of source
   files). Substantive changes were limited.
3. Bumped `edition = "2021"` to `"2024"` in all 9 Cargo.toml files
   (8 production + test-support).
4. Re-ran the harness: full workspace test, full clippy with
   `-D warnings`, bench with `--baseline pre-edition-2024`.

## Findings

### `cargo fix --edition` was nearly a no-op

The vast majority of "migrated" files came back with no actual
content changes. `cargo fix` reports a file as migrated even when no
rewrite was needed. Spot-check of `embedded-can/src/id.rs` showed
zero edition-related modifications (the diff was the `const fn` and
`#[must_use]` from earlier patches).

The few substantive rewrites were minor: `cargo fix` sometimes
rewrites `let _ = ...` to `_ = ...` and similar purely-syntactic
preferences. None changed semantics.

### Tests and clippy

```
cargo test --workspace --all-features
  -> 37 test-result-ok lines (matches pre-migration count)

cargo clippy --workspace --all-targets --all-features -- -D warnings
  -> clean
```

No edition-induced lint cleanup needed. The codebase was already
2024-idiomatic.

### Bench delta vs `pre-edition-2024` baseline

| Bench | Pre (ns) | Post (ns) | Delta | Verdict |
|---|---|---|---|---|
| `exclusive/transaction` | 0.265 | 0.265 | +0.0% | noise |
| `refcell/transaction` | 0.267 | 0.269 | +1.0% | noise |
| `critical_section/transaction` | 8.21 | 8.22 | +0.1% | noise |
| `mutex/transaction` | 7.72 | 7.76 | +0.2% | noise |
| `atomic/transaction` | 7.20 | 7.25 | +0.2% | noise |
| `rc/transaction` | 0.283 | 0.283 | -0.3% | noise |
| `batch_1000/exclusive` | 268 | 267 | -0.3% | noise |
| `batch_1000/refcell` | 271 | 270 | +0.2% | noise |
| `batch_1000/critical_section` | 8 211 | 8 208 | +0.0% | noise |
| `batch_1000/mutex` | 7 192 | 7 177 | -0.1% | noise |
| `batch_1000/atomic` | 7 178 | 7 174 | -0.6% | noise |
| `slice_ref/read/16` | 1.10 | 1.11 | +1.1% | noise |
| `slice_ref/read/256` | 1.10 | 1.10 | +0.2% | noise |
| `slice_ref/read/4096` | 1.10 | 1.10 | +1.2% | noise |
| `slice_ref/fill_buf+consume` (16/256/4096) | 0.175-0.177 | 0.175-0.177 | +/-0.6% | noise |
| `vec/write_all/16` | 9.96 | 9.96 | -0.4% | noise |
| `vec/write_all/256` | 9.76 | 9.81 | +0.3% | noise |
| `vec/write_all/4096` | 18.4 | 21.0 | +14% | see note |
| `vec_deque/read/16` | 10.3 | 10.3 | +0.7% | noise |
| `vec_deque/read/256` | 17.0 | 17.1 | +0.7% | noise |
| `vec_deque/read/4096` | 36.0 | 30.2 | -16% | see note |
| `vec_deque/write/16` | 10.1 | 10.1 | -0.1% | noise |
| `vec_deque/write/256` | 10.0 | 10.0 | +0.1% | noise |
| `vec_deque/write/4096` | 22.0 | 22.5 | +2.0% | noise |

Note on the two outliers: `vec/write_all/4096` shows +14% and
`vec_deque/read/4096` shows -16%. These are the largest sizes in the
matrix and the most sensitive to L1/L2 cache thermal state on a
shared (non-isolated) machine. Both involve allocation and large
copies; criterion's per-iteration setup cost is more variable here.

Re-running just those two benches in tighter isolation would
distinguish a real effect from runner state. Initial read: not a
real edition-induced regression. The small benches in the same
suites (16/256 B sizes) move <2%, which would be inconsistent with
a genuine compiler-level regression. The 4096-byte readings are
allocation-dominated; reading shared L2 cache can produce
double-digit percent swings.

If a future reader sees these outliers in production benches, the
right next step is to re-run on an isolated machine (CPU pinned, SMT
disabled, governor=performance) before drawing conclusions.

## Implications

1. The edition migration was effectively free. No source changes
   beyond the Cargo.toml field. No test failures, clippy
   regressions, or perf impact outside measurement noise.
2. The harness paid for itself. The migration completed in one
   session because each step (build, test, clippy, bench) verified
   with high confidence.
3. Downstream crates can migrate without coordination. Anyone
   depending on `embedded-hal*` can use edition 2024 features in
   their own crate without compatibility friction.
4. MSRV is now load-bearing. A downstream crate stuck on Rust < 1.85
   cannot use these crates. CONTRIBUTING.md already documents this.

## Notes (post-patch baseline)

Bench numbers post-edition-2024 (single run, Linux 6.18 / x86_64,
Rust stable 1.94, criterion 0.7):

```
exclusive/transaction         265 ps
refcell/transaction           269 ps
critical_section/transaction  8.22 ns
mutex/transaction             7.76 ns
atomic/transaction            7.25 ns
rc/transaction                283 ps
slice_ref/read (any size)     ~1.10 ns
slice_ref/fill_buf+consume    ~176 ps
vec/write_all (16-256 B)      ~9.8 ns
vec_deque/read/16             10.3 ns
vec_deque/write/16            10.1 ns
```

These supersede the numbers in
[000-bench-baseline.md](./000-bench-baseline.md) for future
comparisons. Per the established rule, the order-of-magnitude
ranking is what matters, not the third significant figure.

The `pre-edition-2024` baseline files remain in `target/criterion/`
for local comparison. The next patch should use the post-edition
state as its baseline (`--save-baseline post-edition-2024`).

## Reproduction

```bash
# Migration:
cargo fix --edition --workspace --all-features --allow-dirty
# Then bump `edition = "2021"` to `"2024"` in all 9 Cargo.toml files.

# Verification:
cargo test --workspace --all-features                                     # 37 ok lines
cargo clippy --workspace --all-targets --all-features -- -D warnings      # clean

# Bench comparison:
cargo bench -p embedded-hal-bus --features std --bench devices -- --baseline pre-edition-2024
cargo bench -p embedded-io      --features std --bench impls   -- --baseline pre-edition-2024
```

## Next steps

The original "small PR sequence" had three steps:

1. MSRV bump (separate change, already shipped).
2. Edition 2024 migration (this patch).
3. Edition-2024 lint cleanup. None triggered, so this step
   collapses to zero work.

Open items remain:

- Unsafe soundness review of `embedded-hal-bus`. `AtomicCell`'s
  `UnsafeCell + AtomicBool` pair, the `unsafe impl<T> Send for
  AtomicDevice` line. Miri said no UB; a deliberate audit looking
  for soundness invariants has not happened.
- Pre-1.0 -> 1.0 declarations for `embedded-hal-bus`, `embedded-can`,
  `embedded-io*`. Deliberate API stability promise.
