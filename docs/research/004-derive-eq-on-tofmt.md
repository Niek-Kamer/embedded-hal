# 004 — Derive `Eq` alongside `PartialEq` on `ToFmt`

**Date**: 2026-04-20
**Status**: done
**Affects**: `embedded-io-adapters`
**Risk**: none. Strictly additive on the auto-derived bound.

## Why

`ToFmt<T>` derived `Clone, Default, PartialEq, Debug` but not `Eq`.
Pedantic clippy flagged this as `derive_partial_eq_without_eq`.

Whether `ToFmt<T>` supports `Eq` depends entirely on `T`. When
`T: Eq`, the derive macro generates a valid `Eq` impl for
`ToFmt<T>`. When `T: !Eq`, the derive macro generates nothing
(the bound is not satisfied) and the user cannot use `==` for total
equality. Same outcome as not deriving it.

Adding `Eq` to the derive list is strictly additive:

- Users with `T: Eq` gain `Eq` on `ToFmt<T>` (e.g. for use as
  `HashMap` keys, `BTreeSet` elements).
- Users with `T: !Eq` are unaffected.

## Approach

1. Pedantic clippy flagged the derive list at `fmt.rs:4`.
2. Verified that `ToFmt<T>` is a transparent wrapper. Its `PartialEq`
   impl is structural (`self.inner == other.inner`).
3. Added `Eq` to the derive list.

## Findings

Single change in `embedded-io-adapters/src/fmt.rs`:

```rust
#[derive(Clone, Default, PartialEq, Eq, Debug)]    // <- added Eq
pub struct ToFmt<T: ?Sized> {
    inner: T,
}
```

## Implications

The sibling adapter wrappers (`FromStd<T>`, `ToStd<T>`, `FromTokio<T>`,
`FromFutures<T>`) only derive `Clone`, not `PartialEq`. Adding
`PartialEq + Eq` to those would also be safe but is a separate
decision: those types hold I/O state, and equality comparison on
them is not a likely user pattern. Left alone.

## Notes (post-patch baseline)

No runtime impact. Benchmarks not re-run. Reference baseline:
[000-bench-baseline.md](./000-bench-baseline.md).

## Reproduction

```bash
cargo clippy -p embedded-io-adapters --lib --all-features -- \
    -W clippy::pedantic -W clippy::nursery 2>&1 | grep -c "deriving \`PartialEq\`"
# Before: 1, after: 0
```
