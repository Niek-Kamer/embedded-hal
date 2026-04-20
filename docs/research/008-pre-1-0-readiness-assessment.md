# 008 — Pre-1.0 -> 1.0 readiness assessment

**Date**: 2026-04-20
**Status**: done. Assessment only; no version bumps applied.
**Affects**: 5 pre-1.0 crates (`embedded-hal-bus`, `embedded-can`,
`embedded-io`, `embedded-io-async`, `embedded-io-adapters`).

## Why

The maintainer asked to evaluate bumping the pre-1.0 crates to 1.0
after the soundness audit cleared in
[007](./007-bus-soundness-audit.md). A 1.0 declaration is a
maintainer commitment to API stability, not a mechanical version
bump. This doc surfaces the per-crate readiness picture and the
strategic considerations rather than rubber-stamping.

## Approach

For each pre-1.0 crate:

1. Read the CHANGELOG and the recent release dates.
2. Skim the public API surface for known gaps (TODOs, missing
   adapters, items marked "unstable" in upstream tracking).
3. Cross-reference against test coverage and the soundness audit.
4. Decide: ready, hold, or not ready, with reasons.

## Per-crate assessment

### `embedded-can` 0.4.1 — READY

- Last release: 2022-09-28 (3.5 years stable).
- API churn: zero. The only "Unreleased" changes are
  `core::error::Error` integration (Rust 1.81+) and `defmt` 0.3 ->
  1.0. Neither is API-shape breaking.
- Surface: `Frame`, `Id` / `StandardId` / `ExtendedId`,
  `blocking::Can`, `nb::Can`. Established and well-understood.
- Tests: `id.rs` unit tests plus an 11-test conformance suite
  (patch 005). Coverage is solid.
- Soundness: no `unsafe`, no concurrency primitives.
- Verdict: ready. Bumping to 1.0 is the right signal that this trait
  is stable.

### `embedded-hal-bus` 0.3.0 — HOLD

- Last release: 2025-01-21 (3 months ago at time of audit).
- API churn: high. Added `AtomicDevice` and `RcDevice` in 0.3 (both
  for I2C and SPI). MSRV jump in the same release.
- Soundness: a real Send-bound bug was just fixed in
  [007](./007-bus-soundness-audit.md). The unsafe-impl story is now
  sound but freshly so. No track record yet for the fix.
- Tests + miri: 13 device tests pass under miri. Loom is deferred
  (see [000](./000-bench-baseline.md), task 18).
- Verdict: hold for one more release cycle. The bus crate is in
  active design territory and a 1.0 promise is premature. The
  panic-poisoning behavior of `AtomicCell` (documented in 007) is the
  kind of contract that a 1.0 release freezes; we may want an
  RAII-guard alternative before freezing.

### `embedded-io` 0.7.1 — HOLD

- Last release: 2025-09-30 (~7 months ago).
- API churn: 0.7.0 was a notable breaking release. Added a hard
  `core::error::Error` bound on the `Error` trait, bumped MSRV,
  added `VecDeque<u8>` impls, specialized `read_exact` /
  `write_all`. 0.7.1 followed 1 week later with a behavioral tweak
  (relaxed `ReadReady` / `WriteReady` to not require `Read` /
  `Write`).
- Soundness: no `unsafe`. Concrete impls hand off to
  `copy_from_slice` / `extend_from_slice`.
- Tests: 32 tests in our harness (blanket + conformance + impls +
  defaults). Coverage on `lib.rs` is 75% after the targeted push
  (see CONTRIBUTING.md).
- Verdict: hold. 0.7 is too new to commit to permanence. The fact
  that 0.7.0 -> 0.7.1 happened a week later because of an API-shape
  concern (`ReadReady` parent trait requirement) shows the surface
  is not fully settled.

### `embedded-io-async` 0.7.0 — HOLD

- Tracks `embedded-io` lockstep. Same release date.
- Constraint: cannot 1.0 before `embedded-io` does. The trait
  surfaces are linked, and a 1.0 async crate depending on a 0.x
  sync crate would lock the dep graph in an awkward way.
- Verdict: hold. Re-evaluate when `embedded-io` is ready.

### `embedded-io-adapters` 0.7.0 — NOT READY

- Last release: 2025-09-30, with 0.7 = update to the new
  `embedded-io` 0.7 surface.
- Known gaps: explicit TODO comments in source for missing adapters:
  - `ToTokio` (in `tokio_1.rs:106`). "tricky because tokio::io is
    stateless while we're stateful".
  - `ToFutures` (in `futures_03.rs:83`). Same problem.
- Verdict: not ready. Bumping to 1.0 with TODO-marked gaps in the
  public API surface would freeze in deficiencies. Wait until either
  (a) the adapters are built or (b) a deliberate decision is made
  that the gap is permanent.

## Strategic considerations

### Fork vs upstream version trajectory

This is a fork of `rust-embedded/embedded-hal`. Bumping crates to
1.0 here means:

- If only path-deps consumed (the current setup, via
  `[patch.crates-io] embedded-hal = { path = "third_party/embedded-hal/embedded-hal" }`
  in the PID monorepo): version numbers are local to the build.
  Bumping is symbolic; it changes only the `version` field that
  downstream `Cargo.toml`s see.
- If published to crates.io: requires a different crate name (e.g.
  `embedded-io-pid`). Otherwise the fork would squat upstream's
  next major version.

The honest answer for the published case: **do not bump to 1.0 here**
even if a crate is ready, until upstream does. A fork that
unilaterally claims "1.0" creates ecosystem confusion.

### What 1.0 actually buys

- Signal of API stability to downstream consumers.
- Forces breaking changes through a 2.0 cycle (more deliberate).
- Eligible for inclusion in conservative dependency policies (some
  shops require >= 1.0 deps).

### What 1.0 costs

- Locks current API shape. Every future break is a major version.
- Forces dependent crates to coordinate when they break.
- Does not compose well with active design territory (e.g. the bus
  crate).

## Recommendation

| Crate | Verdict | Recommendation |
|---|---|---|
| `embedded-can` 0.4.1 -> 1.0 | READY | Bump if desired. Only crate that is a clear yes. Hold if planning to publish under the upstream name (do not squat). |
| `embedded-hal-bus` 0.3.0 -> 1.0 | HOLD | Wait one more release cycle; let the [007](./007-bus-soundness-audit.md) fix bake. |
| `embedded-io` 0.7.1 -> 1.0 | HOLD | 0.7 is too new (Sept 2025). Re-evaluate in 6 months. |
| `embedded-io-async` 0.7.0 -> 1.0 | HOLD | Linked to `embedded-io`. |
| `embedded-io-adapters` 0.7.0 -> 1.0 | NOT READY | Has TODO-marked API gaps. Either build the missing adapters or document the gap as permanent before bumping. |

The audit found one clean yes (`embedded-can`) and four crates with
concrete reasons to wait. The 1.0 declaration was a worthwhile
question to ask; the answer is mostly "not yet, here's why".

## Notes (post-patch baseline)

No code changes in this patch. Assessment only. No bench impact.
Reference baseline: [006](./006-edition-2024-migration.md).

## Next steps

1. Maintainer decision per crate. Each "ready" or "hold" verdict
   above is a recommendation, not a decision. For this fork
   specifically, the answer also depends on whether you intend to
   publish.
2. If bumping `embedded-can`: update `embedded-can/Cargo.toml`
   `version = "0.4.1"` -> `"1.0.0"`. No inter-crate dep updates
   needed; no other workspace crate depends on `embedded-can`.
3. If holding all five: file the holds as tracking items so a future
   maintainer revisits in 6 months, not 6 years.
4. Upstream the [007](./007-bus-soundness-audit.md) fix.
   Independent of any 1.0 decision, the soundness fix should be
   reported to `rust-embedded/embedded-hal` so the published 0.3.0
   gets a yanked version plus 0.3.1.
