# 007 — `embedded-hal-bus` unsafe soundness audit

**Date**: 2026-04-20
**Status**: done. One real soundness bug found and fixed, plus
documentation and safety-comment improvements.
**Affects**: `embedded-hal-bus`
**Risk**: the fix removes an unsoundness escape hatch. Behavior of
correctly-typed code is unchanged.

## Why

Miri runs on the bus crate's tests in CI
([Phase 3](./000-bench-baseline.md)) and has not detected UB in any
scenario we exercise. But miri only catches UB in the code paths it
executes. A deliberate read of the `unsafe` blocks and `unsafe impl`s,
checking each safety claim against the type system, was overdue.

This audit is also a prerequisite for the upcoming pre-1.0 -> 1.0
declaration discussion. Bumping to 1.0 means committing to API
stability and soundness; we should not ship unsoundness with a 1.0
stamp on it.

## Approach

1. `grep -n unsafe embedded-hal-bus/src/**/*.rs` to inventory.
2. For each site: trace the safety invariant, verify it holds, check
   whether the contract is documented.
3. Where the invariant was wrong, fix it.
4. Where the invariant was right but undocumented, add a `// SAFETY:`
   comment.

## Inventory (5 sites)

```
util.rs:21          unsafe impl<BUS: Send> Send for AtomicCell<BUS> {}
util.rs:23          unsafe impl<BUS: Send> Sync for AtomicCell<BUS> {}
i2c/atomic.rs:105   unsafe impl<T> Send for AtomicDevice<'_, T> {}        <- BUG
i2c/atomic.rs:131   let result = f(unsafe { &mut *self.bus.bus.get() });
spi/atomic.rs:146   let bus = unsafe { &mut *self.bus.bus.get() };
```

## Findings

### `i2c/atomic.rs:105` — soundness bug, fixed

Original code:

```rust
unsafe impl<T> Send for AtomicDevice<'_, T> {}
```

Problem: the impl forces `Send` for any `T`, with no bound.
Auto-derive would have correctly required `T: Send` transitively.
`AtomicDevice<'_, T>` contains `&AtomicCell<T>`, which requires
`AtomicCell<T>: Sync`, which (per `util.rs`) requires `T: Send`.

The bogus impl overrides that check. With `T: !Send`, a user can:

1. Construct `AtomicCell<T>` on thread A.
2. Borrow it as `AtomicDevice<'_, T>` on thread A.
3. `tokio::spawn` the device to thread B (compiles thanks to the
   bogus `Send`).
4. On thread B, lock the cell to obtain `&mut T`.
5. Use `T` on thread B. UB if `T` was relying on thread-locality
   (e.g. an embassy-style task-bound resource).

This is a real exploitable unsoundness in safe code.

The parallel `spi::AtomicDevice<'_, BUS, CS, D>` does **not** have
this bug. It carries no explicit `unsafe impl Send` and relies on
auto-derive, which correctly requires `BUS: Send + CS: Send + D: Send`
via the field types.

Fix: delete the bogus `unsafe impl` in `i2c/atomic.rs`. Auto-derive
takes over and correctly requires `T: Send`. Replaced the line with
a multi-line comment explaining why the impl is intentionally
absent, so a future contributor does not "re-add" it thinking it
was missing.

### `util.rs:21,23` — `Send`/`Sync` for `AtomicCell` are sound

```rust
unsafe impl<BUS: Send> Send for AtomicCell<BUS> {}
unsafe impl<BUS: Send> Sync for AtomicCell<BUS> {}
```

- `Send` with `BUS: Send`. Trivial. Sending the cell to another
  thread sends its `UnsafeCell<BUS>` (Send iff BUS is Send) and its
  `AtomicBool` (always Send).
- `Sync` with `BUS: Send` (note: not `Sync`). Correct. Sharing
  `&AtomicCell<BUS>` across threads gives multiple parties potential
  access to the inner `BUS`, gated by the `AtomicBool` lock. At any
  instant only one thread holds the lock and has `&mut BUS`. Locking
  is essentially "transferring ownership of `BUS` from the previous
  locker to the current locker". `Send` is the right bound, not
  `Sync`. We never have two `&mut BUS` simultaneously, and we never
  have two `&BUS` either since the cell hands out `&mut`.

No change.

### `i2c/atomic.rs:131` and `spi/atomic.rs:146` — undocumented unsafe deref

```rust
let bus = unsafe { &mut *self.bus.bus.get() };
```

Safety argument: we just did
`compare_exchange(false, true, SeqCst, SeqCst)` on `self.bus.busy`.
Any other thread that reads `busy == true` fails its own CAS and
will not enter this region. SeqCst gives us the happens-before edge:
anyone observing our `store(true)` sees nothing later than it. So we
have exclusive access to `*self.bus.bus.get()` until we
`store(false)`.

The reasoning is correct but was undocumented. Added a `// SAFETY:`
comment at both call sites. Also flagged the panic-poisoning caveat
inline (see next finding) so a future reader maintains both
invariants together.

### Panic poisoning — documentation gap, documented

If the closure passed to `lock` (or the `transaction` body in the
SPI version) panics, `self.bus.busy.store(false, SeqCst)` never
runs. The cell stays in `busy = true` forever; every subsequent
transaction returns `AtomicError::Busy`.

`std::sync::Mutex` solves this with poisoning plus a recoverable
`PoisonError`. `AtomicCell` has no equivalent. Two choices:

1. Wrap the unsafe deref in an RAII guard that resets `busy` on
   `Drop`, so unwinding releases the lock automatically.
2. Document the trade-off and tell users who care about panic
   recovery to use `MutexDevice` (which inherits
   `std::sync::Mutex`'s poisoning behavior, with all that entails).

This audit chose option 2. Reasons:

- The crate is `no_std`-first. Most consumers compile with
  `panic = "abort"` (the embedded default), where panics terminate
  the program; lock recovery is irrelevant.
- An RAII guard adds runtime overhead. The `Drop` impl runs on every
  transaction, not just panicking ones. Bench numbers
  ([006](./006-edition-2024-migration.md)) show 7.2 ns per atomic
  transaction; a `Drop`-based guard could measurably add to that.
- The "use `MutexDevice` if you want poison recovery" answer is
  correct and already tested.

Added the trade-off to the `AtomicCell` doc comment.

If a future maintainer decides RAII is the right call, the change is
contained to the lock function. The public API does not move.

## Code changes

| File | Change |
|---|---|
| `embedded-hal-bus/src/i2c/atomic.rs` | Removed bogus `unsafe impl<T> Send`. Added explanatory comment. Added `// SAFETY:` to the unsafe deref. |
| `embedded-hal-bus/src/spi/atomic.rs` | Added `// SAFETY:` to the unsafe deref. |
| `embedded-hal-bus/src/util.rs` | Added `# Panic safety` section to `AtomicCell` doc. |

## Verification

- `cargo build --workspace --all-features`. Clean.
- `cargo test --workspace --all-features`. 37 test-result-ok lines.
- `cargo +nightly miri test -p embedded-hal-bus --features std --tests`.
  13/13 pass; no UB detected in any test scenario.

The fix is strictly tightening. Code that already used `T: Send`
types (the only actually-sound usage) is unaffected. Code that was
unsoundly relying on the bogus `Send` impl no longer compiles, which
is the desired outcome.

## Notes (post-patch baseline)

No runtime impact. The only generated-code change is removing one
auto-derive override; the lock fast path is byte-identical.
Benchmarks not re-run.

Reference baseline:
[006-edition-2024-migration.md](./006-edition-2024-migration.md).

## Implications

1. Real soundness bug fixed in `i2c/atomic.rs`. Should be reported
   upstream. It exists in the published `embedded-hal-bus 0.3.0` on
   crates.io and would warrant a security advisory if `T: !Send` use
   patterns are common in the wild. Action items:
   - File a RustSec advisory for `embedded-hal-bus < (next-version)`.
   - Open an upstream issue / PR with the fix.
2. The audit clears the way for the 1.0 declaration. The bus crate's
   safety story is now sound and documented. Other audits (e.g. on
   the device wrappers' `Drop` behavior, panic safety in
   `RefCellDevice` borrow misuse) could still surface follow-ups,
   but the unsafe core is reviewed.
3. A negative compile-fail test ("`AtomicDevice<'_, NotSendT>: !Send`")
   would be welcome but is non-trivial. It requires synthesizing a
   non-Send type that impls `I2c`, which is heavy. The absence of
   the bogus impl is the fix; the next pedantic-audit pass will
   catch any regression.

## Reproduction

```bash
# Before this patch:
grep -n "unsafe impl" embedded-hal-bus/src/i2c/atomic.rs
# 105: unsafe impl<T> Send for AtomicDevice<'_, T> {}

# A test that demonstrates the unsoundness (illustrative; not a real
# test in the repo because synthesizing the NotSend I2c impl is heavy):
#
#   struct NotSend(*const u8);
#   unsafe impl !Send for NotSend {}
#   // ... impl I2c for NotSend ...
#   let cell = AtomicCell::new(NotSend(core::ptr::null()));
#   let dev = AtomicDevice::new(&cell);
#   fn assert_send<T: Send>(_: T) {}
#   assert_send(dev);   // compiled before the fix (BUG); rejected after.

# After this patch:
grep -n "unsafe impl" embedded-hal-bus/src/i2c/atomic.rs
# (no output for the buggy line; only the explanatory comment remains)
```

## Next steps

- File upstream issue / PR with the soundness fix.
- Consider a RustSec advisory.
- Proceed to the 1.0-declaration review (the second half of this work
  session).
