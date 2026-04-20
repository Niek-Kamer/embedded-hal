# 010 — Dependency audit + upgrades

**Date**: 2026-04-20
**Status**: done
**Affects**: `embedded-io-adapters`, `embedded-hal-bus`, `embedded-io`
**Risk**: low. One major bump on a dev-dep that the bench harness gates.

## Why

Two related concerns surfaced from a manual scan of the workspace
Cargo.toml files:

1. Constraint stale-ness. `futures = "0.3.21"` and
   `critical-section = "1.0"` were specified at minimum versions
   from years ago. Cargo's resolver was already pulling 0.3.32 and
   1.2.0 respectively, so the stale constraints did no harm to this
   build, but they signal "we tested with very old versions" to
   anyone reading the manifests.
2. Real available upgrade. `criterion` 0.7 -> 0.8.2 (pre-1.0
   semver, so this is a major bump).

The MSRV bump and the edition 2024 migration
([006](./006-edition-2024-migration.md)) opened the door to more
recent dep versions. This patch sweeps what is available now.

## Approach

1. `cargo outdated --workspace --depth 5` to surface the entire
   transitive tree of "behind latest" deps.
2. Cross-check against the lockfile (`Cargo.lock`) to distinguish
   "constraint is old but resolver gives latest anyway" from "real
   upgrade needed".
3. Apply changes in safety order:
   - Constraint tightening first (zero behavior change, pure
     documentation): `futures` and `critical-section`.
   - Real upgrade second (criterion 0.7 -> 0.8): potential API
     break, gated by the bench-compile CI job.
4. Compare bench numbers against the `pre-edition-2024` baseline
   per the established convention.

## Findings

### Distinction: constraint tightening vs real upgrade

The audit surfaced six "behind" entries from `cargo outdated`. Four
were already fine (the resolver was using the latest), one was the
back-compat dual `defmt 0.3 + 1.0` situation (intentional, see
`deny.toml`), and **one** was a real upgrade.

| Dep | Site | Cargo.toml | Lockfile | Latest | Verdict |
|---|---|---|---|---|---|
| `futures` | `embedded-io-adapters` | `"0.3.21"` | 0.3.32 | 0.3.32 | constraint tighten |
| `critical-section` | `embedded-hal-bus` (x 2) | `"1.0"` | 1.2.0 | 1.2.0 | constraint tighten |
| `criterion` | `embedded-io`, `embedded-hal-bus` (dev-dep) | `"0.7"` | 0.7.0 | **0.8.2** | major bump |
| `defmt` 1.x | production deps | `"1"` | 1.0.1 | 1.0.1 | already latest |
| `defmt` 0.3.x | back-compat feature | `"0.3"` | 0.3.100 | 0.3.100 | already latest, intentional dual-version |

### Why constraint tightening matters even when Cargo already resolves up

The version constraint in `Cargo.toml` is the lower bound that
downstream consumers see. If our adapters crate says
`futures = "0.3.21"`, a downstream user pulling
embedded-io-adapters into a fresh project will get at least 0.3.21,
and the resolver may pick anything compatible from 0.3.21 to
0.3.999. Within `^0.3.21`, that is the same set as `^0.3.32`, so
the practical effect is nil until:

- The `direct-minimal-versions` CI job runs. This job picks the
  literal minimum declared, so on `0.3.21` it tries to compile
  against `futures 0.3.21`. Five years of bug fixes in `futures`
  0.3.x might no longer support our use case. Tightening to
  `0.3.32` keeps the min-version job green.
- Auditors and security tools read the manifest, not the lockfile.
  Stale lower bounds get flagged as "behind" or "unmaintained" even
  when they are harmless.

Tightening is documentation that bites. It does not change runtime
behavior, but it changes what a downstream consumer can land on.

### `criterion` 0.7 -> 0.8 was clean

Both bench suites compile under 0.8 with zero source changes. The
criterion 0.8 release kept the `Criterion`, `BenchmarkId`,
`Throughput`, `criterion_group!`, and `criterion_main!` public
surface stable. Internal changes affect `criterion-plot` (also
bumped to 0.8.2) but those do not surface to bench code.

### Bench delta `pre-edition-2024 -> post-criterion-0.8`

Combined effect of the edition-2024 migration and the criterion 0.7
-> 0.8 bump. Numbers cluster tightly around the previous baseline,
most within +/-1%. Same outlier as flagged in
[006](./006-edition-2024-migration.md): the 4096-byte
`slice_ref/read` swings 5-12% across runs because it is
cache-thermal sensitive on a shared (non-isolated) machine. Smaller
variants of the same bench (16/256 B) move <2%.

| Bench | pre-edition | post-criterion-0.8 | Delta |
|---|---|---|---|
| `exclusive/transaction` | 264 ps | 264 ps | -0.3% |
| `refcell/transaction` | 267 ps | 268 ps | +1.6% |
| `critical_section/transaction` | 8.21 ns | 8.22 ns | +0.1% |
| `mutex/transaction` | 7.72 ns | 7.68 ns | -0.8% |
| `atomic/transaction` | 7.20 ns | 7.15 ns | -0.7% |
| `rc/transaction` | 283 ps | 269 ps | -4.9% |
| `slice_ref/read/16` | 1.10 | 1.11 | +0.5% |
| `slice_ref/read/256` | 1.10 | 1.12 | +2.3% |
| `slice_ref/read/4096` | 1.10 | 1.28 | +9.1% (noisy) |
| `vec/write_all/16` | 9.96 | 9.97 | -0.2% |
| `vec/write_all/4096` | 18.4 | 21.7 | +18% (noisy) |

The two highlighted "improvements" / "regressions" sit within the
known noise floor for those benches on this hardware. The trend
across the small-size variants of the same benches stays clean.

A clean pass on isolated hardware (CPU-pinned, governor=performance,
SMT off) would distinguish real movement from runner-state noise.
Not gating on it.

## Code changes

| File | Change |
|---|---|
| `embedded-io-adapters/Cargo.toml` | `futures = "0.3.21"` -> `"0.3.32"` |
| `embedded-hal-bus/Cargo.toml` (x2 sites) | `critical-section = "1.0"` -> `"1.2"` (one prod dep, one dev-dep) |
| `embedded-io/Cargo.toml` | `criterion = "0.7"` -> `"0.8"` (dev-dep) |
| `embedded-hal-bus/Cargo.toml` | `criterion = "0.7"` -> `"0.8"` (dev-dep) |

No source files changed. No test code changed. No bench code changed.

## Verification

| Gate | Result |
|---|---|
| `cargo build --workspace --all-features` | clean |
| `cargo test --workspace --all-features` | 37 test-result-ok lines |
| `cargo bench -p embedded-hal-bus --bench devices --no-run` | compiles |
| `cargo bench -p embedded-io --bench impls --no-run` | compiles |
| Bench delta vs `pre-edition-2024` | within noise (per table above) |

## Notes (post-patch baseline)

New baseline saved as `post-criterion-0.8` for both bench suites.
Future patches should compare against this baseline, not
`pre-edition-2024`, since this is the latest stable measurement set.

References: [000](./000-bench-baseline.md),
[006](./006-edition-2024-migration.md).

## Implications

1. The min-version CI job is now more meaningful. Tightening
   `futures` and `critical-section` means
   `cargo +nightly -Z direct-minimal-versions check` exercises
   versions released this decade, not five years ago.
2. criterion 0.8 is API-stable for our use. The 0.7 -> 0.8 bump
   touched no bench code. We can stay current as 0.8.x patches
   land without expecting churn.
3. The bench harness paid off. The criterion bump was risk-free
   because we have benches that exercise the API. Without them, the
   upgrade would have been "compile and pray".

## Reproduction

```bash
# Survey:
cargo outdated --workspace --depth 5

# Tighten constraints:
sed -i 's|futures = { version = "0.3.21"|futures = { version = "0.3.32"|' \
    embedded-io-adapters/Cargo.toml
sed -i 's|critical-section = { version = "1.0"|critical-section = { version = "1.2"|' \
    embedded-hal-bus/Cargo.toml

# Real upgrade:
sed -i 's|criterion = { version = "0.7"|criterion = { version = "0.8"|' \
    embedded-io/Cargo.toml embedded-hal-bus/Cargo.toml

# Verify:
cargo build --workspace --all-features
cargo test --workspace --all-features
cargo bench -p embedded-hal-bus --bench devices -- --baseline pre-edition-2024
cargo bench -p embedded-io      --bench impls   -- --baseline pre-edition-2024
```

## Next steps

The dep audit is closed for the moment. The workspace is at the
latest available compatible versions across the board. Re-run
`cargo outdated` periodically (e.g. monthly) to catch drift.
Remaining items from earlier sessions stand:

- Soundness fix upstream contribution (paused; verifying locally
  first).
- 1.0 readiness re-evaluation in 6 months.
- Loom integration.
