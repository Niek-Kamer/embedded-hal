# 009 — Optimization opportunity analysis

**Date**: 2026-04-20
**Status**: done. Negative result; no significant opportunities found.
**Affects**: full workspace
**Risk**: none. Analysis only, no source changes.

## Why

After bench numbers ([000](./000-bench-baseline.md)) showed runtime
at memcpy / lock-primitive limits, and after the soundness audit
([007](./007-bus-soundness-audit.md)) cleared, the question was: is
there anything we can make smaller, faster, or simpler that we have
not already?

Standing rule: **don't get slower**. Size and clarity wins are
welcome but not required.

## Approach

Two complementary tools, two angles:

1. `cargo bloat`. Compiled binary size attribution per function.
   What is actually big in the released artifact.
2. `cargo llvm-lines`. Pre-codegen LLVM line counts per
   monomorphization. Where the compiler is doing the most work,
   which often correlates with binary size and compile time.

Both installed locally. Ran against:

- `embedded-hal-bus` lib (no concrete monomorphizations).
- `test-support` lib (the closest in-tree consumer).
- `embedded-io` integration tests (real downstream-shaped usage).

Also surveyed:

- `#[inline]` pragma distribution across the workspace.
- Allocation sites in production code.
- Generic monomorphization patterns.

## Findings

### 1. The workspace contributes ~200 LLVM lines to a real consumer

`embedded-io` integration test compiled output: **3 818 LLVM lines
total**. The workspace's own contribution:

| Function | Lines | % of total |
|---|---|---|
| `<embedded_io::ErrorKind as Debug>::fmt` | 85 | 2.2% |
| `embedded_io::Read::read_exact` (default impl) | 69 | 1.8% |
| `embedded_io::Write::write_all` (default impl) | 62 | 1.6% |

That is the entire list. All three are auto-derived or tiny default
impls. Everything else (test scaffolding,
`core::result::Result::unwrap`, `alloc::vec::*`) comes from std /
test code, not from us.

### 2. `embedded-hal-bus` lib emits 5 LLVM lines standalone

```
$ cargo llvm-lines --release -p embedded-hal-bus --features std --lib
Lines  Copies  Function name
5      1       (TOTAL)
5      1       embedded_hal_bus::spi::no_delay_panic
```

The bus crate is entirely generic. Until a downstream consumer
specifies concrete (BUS, CS, D) types, nothing emits. That is the
ideal shape for a trait library.

### 3. Inline pragma distribution is correct

| Pragma | Count |
|---|---|
| `#[inline]` | 251 (across 37 source files) |
| `#[inline(always)]` | 0 |
| `#[inline(never)]` | 0 |

Plain `#[inline]` on every method is the right default for a trait
crate. It enables cross-crate inlining without forcing it. The
compiler decides per call site.

`inline(always)` is correctly absent because no benchmark identified
a hot path that needed it. `inline(never)` is correctly absent
because there is no oversized cold path that should stay out of the
caller.

### 4. No allocation in production hot paths

Survey of `Box::`, `Vec::new`, `Vec::with_capacity`, `format!` etc.
in production crates (excluding `test-support`):

- `embedded-io-adapters/src/std.rs:167` — `format!("{e:?}")` inside
  `to_std_error`. Cold path; only invoked on actual I/O errors.
- `embedded-io*/src/impls/{vec,vec_deque,boxx}.rs` — entire files
  are `alloc`-feature-gated. Do not compile for `no_std` consumers.

That is the entire allocation surface. Nothing to optimize.

### 5. `test-support` is heavy but irrelevant

`test-support` lib alone: 13 952 LLVM lines, 417 functions. The top
consumers are all `alloc::collections::vec_deque::*`:
`slice_ranges`, `pop_front`, `iter`, `Drop`. With 10-13 copies each
because every mock has `VecDeque<XOp>` for its script.

Could we swap the mocks to `Vec<XOp> + idx` instead of `VecDeque`?
Yes, would save ~3K LLVM lines. But:

- This is test code only, never shipped.
- The mocks would gain a tracking field (`current: usize`) and lose
  the natural `pop_front` API.
- The win is in test-binary compile time, not in production.

Verdict: not worth the test-code complexity.

## Marginal opportunities considered, not pursued

| Idea | Saving | Why not |
|---|---|---|
| Hand-roll `Debug for ErrorKind` to `f.write_str(name)` | ~85 lines / consumer | Auto-derive is more maintainable; consumers monomorphize once at most. |
| Extract `read_exact` / `write_all` non-generic worker | ~130 lines / consumer when multi-T | Pollutes the trait shape; saves a single-digit % in the rare multi-T consumer. |
| Replace test-support `VecDeque` with `Vec + idx` | ~3 000 lines in test compile | Test-only; not user-visible. |
| `#[inline(always)]` on hottest functions | benchmarks show no need | Existing `#[inline]` already lets the optimizer choose; forcing would only hurt code size. |
| Specialize `BufRead::fill_buf` for `&[u8]` to skip a level of indirection | already specialized in 0.7 | Done upstream. |

## Not opportunities at all

- `const fn` audit. Already done in
  [001](./001-const-fn-accessors.md).
- `must_use` audit. Already done in
  [003](./003-must-use-as-raw-unchecked.md).
- Default-impl method routing. Every default impl already routes to
  required methods minimally. The conformance tests proved this
  empirically.
- Lock primitive choice in bus crate.
  [000](./000-bench-baseline.md) shows costs are at the primitive's
  floor. Atomic 7.2 ns, Mutex 7.7 ns, CS 8.2 ns. There is no lower
  floor for cross-thread safety.

## Implications

1. The workspace is well-optimized. After 9 patches of test harness,
   MSRV bump, edition migration, soundness audit, and pedantic-lint
   cleanup, there is no meaningful room left to chase.
2. The real future work is API-shape, not optimization. The
   readiness assessment
   ([008](./008-pre-1-0-readiness-assessment.md)) identifies the
   API gaps that block 1.0 declarations. Closing those would have
   far more impact than any micro-optimization.
3. Negative results are worth recording. Without this analysis, a
   future maintainer might launch a multi-day "let's make
   embedded-hal faster" project. The numbers above are the receipt
   that says: do not.

## Notes (post-analysis baseline)

No source changes. Bench numbers unchanged from
[006](./006-edition-2024-migration.md). Reference baseline:
`post-edition-2024`.

## Reproduction

```bash
# Tools used (one-time install):
cargo install cargo-bloat cargo-llvm-lines --locked

# LLVM lines per consumer (the workspace contributes ~200 lines):
cargo llvm-lines --release --test conformance -p embedded-io --features std

# Workspace own emission (essentially zero; generic traits):
cargo llvm-lines --release -p embedded-hal-bus --features std --lib

# Inline pragma distribution:
grep -rh "#\\[inline" embedded-hal*/src embedded-io*/src embedded-can/src \
  | sort | uniq -c | sort -rn

# Allocation site survey:
grep -rn "Box::\|Vec::\|alloc::\|format!" embedded-hal*/src embedded-io*/src embedded-can/src
```

## Next steps

The optimization angle is closed. The genuine remaining items (from
earlier audits and negative results) are:

1. Track the Send-fix upstream contribution.
   [007](./007-bus-soundness-audit.md) identified a real bug in
   `embedded-hal-bus 0.3.0` that should be reported and fixed in
   `rust-embedded/embedded-hal`. Independent of any 1.0 decision.
2. Re-evaluate 1.0 readiness in 6 months.
   [008](./008-pre-1-0-readiness-assessment.md) listed time-bound
   "hold" verdicts for 4 of 5 pre-1.0 crates.
3. Loom integration for `embedded-hal-bus`. Deferred from Phase 2
   task 18. Needs `#[cfg(loom)]` source paths in the atomic bus
   variant. Miri covers the practical UB cases; loom would add
   cross-thread interleaving model-checking.

None of these are "optimization" in the sense the question asked.
The codebase sits at tested, sound, fast, and small.
