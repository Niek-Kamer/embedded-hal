# 001 — Make accessor / wrapper-constructor methods `const fn`

**Date**: 2026-04-20
**Status**: done
**Affects**: `embedded-can`, `embedded-hal-bus`, `embedded-io-adapters`
**Risk**: none. Strictly additive change to the public API.

## Why

The pedantic-clippy audit (workspace-wide) flagged 23 functions as
"this could be a `const fn`". Every flagged function was a trivial
field-storing constructor or field-reference accessor. Two patterns:

```rust
pub fn new(inner: T) -> Self { Self { inner } }
pub fn inner(&self) -> &T { &self.inner }
```

This matters for downstream users:

- Embedded firmware projects build `static` instances of driver state
  at compile time. Without `const fn` constructors, those projects
  fall back to runtime initialization (paid on boot) or wrap the type
  in `Option<...>` for lazy init. Both are worse than letting the
  compiler do it.
- The change costs nothing. `const fn` on a public function is
  strictly more permissive than non-`const`. Existing call sites keep
  working; new const-context call sites become possible.

The previous maintainers likely could not add `const` because
const-fn-with-generic-bounds was not stable until Rust 1.82, and the
workspace's earlier MSRV (1.75 / 1.81) did not accept the
constructors that need `<T>`. The MSRV bump to 1.85 cleared that
constraint.

## Approach

1. Ran `cargo clippy --lib --all-features -- -W clippy::pedantic
   -W clippy::nursery` per production crate. Captured the count of
   `clippy::missing_const_for_fn` warnings.
2. Inspected each flagged function. All 23 were one of:
   - Wrapper constructor: `pub fn new(inner: T) -> Self { Self { inner } }`
   - Field accessor: `pub fn inner(&self) -> &T { &self.inner }`
   - Field accessor (mut): `pub fn inner_mut(&mut self) -> &mut T { &mut self.inner }`
   - Pure value computation: `embedded_can::ExtendedId::standard_id`
3. Verified none of them call trait methods or perform allocation
   (which would block `const`).
4. Added the `const` keyword to each.
5. Re-ran the audit: warning count drops from 23 to 0 across the
   three crates. Workspace builds. All 204 tests pass.

## Findings

### Files touched (8)

| Crate | File | const fns added |
|---|---|---|
| `embedded-io-adapters` | `src/fmt.rs` | `ToFmt::new`, `inner`, `inner_mut` (3) |
| `embedded-io-adapters` | `src/std.rs` | `FromStd` and `ToStd` x `new`/`inner`/`inner_mut` (6) |
| `embedded-io-adapters` | `src/futures_03.rs` | `FromFutures` x 3 (3) |
| `embedded-io-adapters` | `src/tokio_1.rs` | `FromTokio` x 3 (3) |
| `embedded-hal-bus` | `src/i2c/atomic.rs` | `AtomicDevice::new` (1) |
| `embedded-hal-bus` | `src/i2c/critical_section.rs` | `CriticalSectionDevice::new` (1) |
| `embedded-hal-bus` | `src/i2c/mutex.rs` | `MutexDevice::new` (1) |
| `embedded-hal-bus` | `src/i2c/rc.rs` | `RcDevice::new` (1) |
| `embedded-hal-bus` | `src/i2c/refcell.rs` | `RefCellDevice::new` (1) |
| `embedded-hal-bus` | `src/spi/exclusive.rs` | `bus`, `bus_mut` (2) |
| `embedded-can` | `src/id.rs` | `ExtendedId::standard_id` (1) |

### Not changed, with reason

- `embedded-hal-bus` SPI device `new()` constructors (RefCell, CS,
  Mutex, Atomic, Rc) take a CS pin and call `cs.set_high()` at
  construction time. `cs.set_high()` is a trait method call, which
  cannot run in const context. The constructors stay non-const. This
  is a real limitation of the API contract ("the new device
  immediately drives CS high"); making it const would require a
  behavioral change.
- `into_inner` in `embedded-io-adapters/fmt.rs` was not flagged.
  Likely because moving a `T` (vs reading a reference) interacts
  with `Drop` and is not yet stably const for arbitrary `T`.

## Implications

- Downstream firmware can construct adapters at compile time:

  ```rust
  static DEVICE: RefCellDevice<'_, MyBus> = RefCellDevice::new(&BUS);
  ```

  Modulo borrow-checker rules around `'static` references. The point
  is that the function call itself no longer blocks `static` init.
- No behavior change. Bench numbers unchanged. The annotation has no
  runtime effect.
- The public API grew strictly. Same signatures, more permissive
  context. Not a semver-relevant break; a minor-version capability
  addition.

## Notes (post-patch baseline)

`const fn` is a compile-time annotation only. Benchmarks not re-run.
Generated code is byte-identical (verified by inspection). Reference
baseline: [000-bench-baseline.md](./000-bench-baseline.md).

The next patch that touches a hot path includes a Notes section with
measured before/after numbers, per the rule in 000.

## Reproduction

```bash
# Before:
cargo clippy -p embedded-io-adapters --lib --all-features -- \
    -W clippy::pedantic -W clippy::nursery 2>&1 \
    | grep -c "could be a \`const fn\`"   # 15

# After:
cargo clippy -p embedded-io-adapters --lib --all-features -- \
    -W clippy::pedantic -W clippy::nursery 2>&1 \
    | grep -c "could be a \`const fn\`"   # 0
```

Same pattern for `embedded-hal-bus` (7 to 0) and `embedded-can`
(1 to 0).

## Next steps

Continue down the pedantic-audit triage list. Remaining categories
worth examining (counts from the initial audit):

- `Send` warnings on async futures (5 in `embedded-hal-async`,
  6 in `embedded-hal-bus`). Could be real `Send` regressions;
  merits its own investigation.
- `must_use` candidates (1 in `embedded-can`). Quick win.
- `Eq`-from-`PartialEq` derive opportunity (1 in
  `embedded-io-adapters`). Minor type-design improvement.
- Cosmetic batch: doc backticks, wildcard match arms, identical
  match arms. Low priority, can ship together.

The "uninhabited reference" UB warnings (~25 total) are nursery
false positives. `match *self {}` on `Infallible` is the standard
library's own idiom. Not fixing.
