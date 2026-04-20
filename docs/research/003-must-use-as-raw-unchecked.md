# 003 — `#[must_use]` on `embedded_can::Id::as_raw_unchecked`

**Date**: 2026-04-20
**Status**: done
**Affects**: `embedded-can`
**Risk**: none. Additive lint annotation, no runtime change.

## Why

`Id::as_raw_unchecked` returns a `u32` that, per its own doc, should
only be used "if the raw numerical value is required and the
distinction between standard ID and extended ID is irrelevant". The
function exists for callers who want the raw bits.

If a caller invokes `as_raw_unchecked()` and discards the result,
that is almost certainly a bug. The function has no side effects.
Discarding the return makes the call dead.

`#[must_use]` instructs the compiler to warn when the return is
unused. The right safety net for a function whose sole purpose is
producing a value.

## Approach

1. Pedantic clippy flagged `as_raw_unchecked` as a `must_use_candidate`.
2. Read the function: pure, no side effects, returns `u32`.
3. Verified the sibling functions (`StandardId::as_raw`,
   `ExtendedId::as_raw`). Both already carry `#[must_use]`. The gap
   was an inconsistency.
4. Added `#[must_use]` between the existing `#[inline]` and the
   function signature.

## Findings

Single line change in `embedded-can/src/id.rs`:

```rust
#[inline]
#[must_use]              // <- new
pub const fn as_raw_unchecked(&self) -> u32 {
```

## Implications

- Callers who do not want the value (none expected) get a compile
  warning they can address with `let _ = ...;`.
- Callers using the value normally are unaffected.
- API surface unchanged. The attribute is hint metadata.

## Notes (post-patch baseline)

No runtime impact. Benchmarks not re-run. Reference baseline:
[000-bench-baseline.md](./000-bench-baseline.md).

## Reproduction

```bash
# Before:
cargo clippy -p embedded-can --lib --all-features -- \
    -W clippy::pedantic -W clippy::nursery 2>&1 | grep -c "must_use"   # 1

# After:
cargo clippy -p embedded-can --lib --all-features -- \
    -W clippy::pedantic -W clippy::nursery 2>&1 | grep -c "must_use"   # 0
```
