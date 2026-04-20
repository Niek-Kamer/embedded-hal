# 011 — Drop the `defmt-03` back-compat feature workspace-wide

**Date**: 2026-04-20
**Status**: done. Breaking change for `embedded-hal`,
`embedded-hal-async`, `embedded-hal-bus`.
**Affects**: 3 crates' `Cargo.toml`, 5 source files, `deny.toml`,
`test.yml`, 3 READMEs, `CONTRIBUTING.md`, 3 CHANGELOGs.

## Why

`cargo outdated` reports the workspace's `defmt-03 = { package =
"defmt", version = "0.3" }` line as "behind" defmt 1.0.1. The report
is correct in form but misleading in intent: that line is pinned to
0.3 deliberately, as a back-compat path for downstream crates still
on `defmt 0.3`.

The maintainer decision was to drop the back-compat. Reasons:

- `defmt 1.0` shipped mid-2025. Downstream crates have had time to
  migrate.
- The dual-version setup carries cost at every `defmt::Format`
  derive site: `cfg(any(feature = "defmt-03", feature = "defmt"))`
  instead of `cfg(feature = "defmt")`.
- `deny.toml` carries an explicit `skip` for `defmt@0.3` to bypass
  the duplicate-version gate. Removing the back-compat removes the
  exception.
- `embedded-can`, `embedded-io`, `embedded-io-async` already migrated
  to defmt 1.0 only (per their CHANGELOGs). The remaining three
  crates were stragglers.

## Scope correction during the work

Initial reading of "drop `defmt-03`" was "remove a feature". On
inspection, only `embedded-hal` had a parallel `defmt` 1.0 feature.
`embedded-hal-async` and `embedded-hal-bus` had `defmt-03` only.
A literal removal would have left those two crates with no defmt
support at all.

Corrected reading: **migrate to defmt 1.0**. For each affected crate:

- Drop the `defmt-03` feature and dep.
- Add a `defmt` feature backed by `defmt = "1"` where the crate did
  not already have one.

Result: every workspace crate offers a single `defmt` feature
backed by `defmt 1.0`.

## Changes

### Source files

| File | Change |
|---|---|
| `embedded-hal/src/lib.rs` | Remove the `use defmt_03 as defmt;` re-export. |
| `embedded-hal/src/spi.rs` | 6 cfg-gate rewrites + `use crate::defmt;` removal. |
| `embedded-hal/src/i2c.rs` | 4 cfg-gate rewrites + `use crate::defmt;` removal. |
| `embedded-hal/src/digital.rs` | 3 cfg-gate rewrites + `use crate::defmt;` removal. |
| `embedded-hal/src/pwm.rs` | 2 cfg-gate rewrites + `use crate::defmt;` removal. |
| `embedded-hal-bus/src/lib.rs` | Remove the `use defmt_03 as defmt;` re-export. |
| `embedded-hal-bus/src/spi/mod.rs` | 3 cfg-gate rewrites + `use crate::defmt;` removal. |

The cfg-gate rewrite pattern was:

```rust
// before
#[cfg(any(feature = "defmt-03", feature = "defmt"))]
#[cfg_attr(any(feature = "defmt-03", feature = "defmt"), derive(defmt::Format))]

// after
#[cfg(feature = "defmt")]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
```

### Cargo.toml deltas

| Crate | Before | After |
|---|---|---|
| `embedded-hal` | `defmt-03` and `defmt` features (both deps) | `defmt` only |
| `embedded-hal-async` | `defmt-03` only | `defmt` only (newly added) |
| `embedded-hal-bus` | `defmt-03` only | `defmt` only (newly added) |

### Meta files

- `deny.toml`: removed the `defmt@0.3` entry from `bans.skip`. The
  duplicate-version gate now passes without exceptions.
- `.github/workflows/test.yml`: changed `--features async,defmt-03,…`
  to `--features async,defmt,…`.
- `embedded-hal/README.md`, `embedded-hal-async/README.md`,
  `embedded-hal-bus/README.md`: replaced the `**defmt-03**` bullet
  with `**defmt**` (defmt 1.0).
- `CONTRIBUTING.md`: changed "zero non-justified duplicates" to
  "zero duplicates".
- CHANGELOGs for the three affected crates: added "**BREAKING**:
  removed the `defmt-03` Cargo feature" under [Unreleased].

## Surprise during the cleanup

Removing `use defmt_03 as defmt;` from `lib.rs` triggered two
follow-on errors:

1. Clippy flagged the now-redundant `use defmt;` (the rename was
   the only reason that import existed).
2. Build failed on every `use crate::defmt;` in the per-module
   files — they were pulling the lib.rs re-export into module scope.

The whole chain existed because `defmt-03 = { package = "defmt" }`
renamed the local crate to `defmt-03`, while derive macros emit
`defmt::Format` paths that need to resolve. Once the rename was
gone (the dependency is now named `defmt` directly), both the
re-export and the per-module pulls became dead. Removed all of them.

Net source delta: ~10 fewer lines.

## Verification

| Gate | Result |
|---|---|
| `cargo build --workspace --all-features` | clean |
| `cargo test --workspace --all-features` | 37 test-result-ok lines |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | clean |
| `cargo deny check` | advisories ok, bans ok, licenses ok, sources ok |
| `cargo outdated --workspace --depth 5` | "All dependencies are up to date, yay!" |
| Bench compile (both suites) | clean |

First time `cargo outdated` reports the workspace as fully current.
The only previously documented non-current dep was the intentional
`defmt 0.3 + 1.0` dual; that is now gone.

## Notes (post-patch baseline)

This patch changes feature flags, cfg gates, and dep declarations.
Compiled output for builds without the `defmt` feature is
byte-identical to before. With `defmt` enabled, output now uses
`defmt 1.0` derives instead of `defmt 0.3`. Benchmarks are run
without the `defmt` feature, so measurement is unaffected.

Reference baseline:
[010-dependency-audit-and-upgrades.md](./010-dependency-audit-and-upgrades.md)
(`post-criterion-0.8`).

## Implications

1. Breaking change for downstream consumers that selected the
   `defmt-03` feature. Migration is one Cargo.toml line: rename the
   feature from `defmt-03` to `defmt` and ensure their `defmt` dep
   is on `1.0+`.
2. The workspace is now "all dependencies up to date". The
   intentional dual-version setup was the last documented
   non-current dep. Future drift will surface clearly.
3. Version-bump implications: this is semver-relevant for all three
   affected crates. For pre-1.0 (`embedded-hal-bus 0.3.0`), the
   next release should be `0.4.0`. For 1.0 crates, removing a
   feature is strictly a `2.0`-worthy break. Whether to bump
   aggressively or sit on "1.0.x with a CHANGELOG breaking-change
   entry" is a maintainer call. Out of scope for this patch.
4. Forking deviation from upstream. Upstream
   `rust-embedded/embedded-hal` still has `defmt-03`. Anyone
   merging upstream commits will hit conflicts on the affected
   `Cargo.toml` and cfg-gate sites. Resolution is "keep ours"
   (defmt 1.0).

## Reproduction

```bash
# Inventory:
grep -rn "defmt-03\|defmt_03" .

# Source cfg sweep (per file, repeat for spi.rs, i2c.rs, digital.rs, pwm.rs):
sed -i 's|#\[cfg(any(feature = "defmt-03", feature = "defmt"))\]|#[cfg(feature = "defmt")]|g' \
    embedded-hal/src/*.rs

# Cargo.toml: drop defmt-03 entries, add defmt 1.0 where missing.
# (manual; see the diff)

# deny.toml: remove the skip = [{ crate = "defmt@0.3", … }] entry.

# Verify:
cargo build --workspace --all-features
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo deny check
cargo outdated --workspace --depth 5
```

## Next steps

The dep audit and cleanup cycle is closed:

- [010](./010-dependency-audit-and-upgrades.md) covered version
  constraint tightening and the `criterion 0.7 -> 0.8` upgrade.
- 011 (this patch) covers dropping `defmt-03`.

Workspace state: all deps current, zero duplicates, no skip
exceptions. Outstanding items from earlier sessions remain:

- Soundness fix upstream contribution
  ([007](./007-bus-soundness-audit.md)). Materials prepared at
  `/tmp/upstream-prep/`. Paused on user instruction pending local
  verification.
- 1.0 readiness re-evaluation in 6 months
  ([008](./008-pre-1-0-readiness-assessment.md)).
- Loom integration ([000](./000-bench-baseline.md), task 18).
- Version bumps to reflect the breaking change in this patch.
