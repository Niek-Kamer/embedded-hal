# 005 — Cosmetic cleanup batch

**Date**: 2026-04-20
**Status**: done
**Affects**: `embedded-hal-bus`, `embedded-io`, `embedded-io-async`
**Risk**: none. Style and exhaustive-match clarifications.

## Why

Bundled the small style fixes from the pedantic-audit triage list
into one focused patch instead of trickling them in. Each fix
either improves future-proofing (exhaustive matches that catch new
variants) or doc consistency (proper code-formatting of trait
names).

Skipped: stylistic preferences where the lint's suggested rewrite is
arguably worse than the original. Example:
`match value { false => Low, true => High }` reads better than
`if value { High } else { Low }` for the boolean-to-enum mapping in
`PinState::from(bool)`. The symmetric form makes the 1:1 mapping
obvious.

## Approach

For each lint surfaced by the audit, decided per-site whether the
suggested rewrite improves the code. Bundled the keepers into one
edit pass.

## Findings

### Fixed (5 sites)

**1. `embedded-hal-bus/src/spi/atomic.rs` — exhaustive `AtomicError` match**

`AtomicError` has two variants today: `Busy` and `Other(T)`. The
`Error` impl matched `Other(e)` and `_`. If a third variant is added
later, it would silently fall through into `ErrorKind::Other`. Made
the match exhaustive:

```rust
// Before
match self {
    AtomicError::Other(e) => e.kind(),
    _ => ErrorKind::Other,
}

// After
match self {
    AtomicError::Other(e) => e.kind(),
    AtomicError::Busy => ErrorKind::Other,
}
```

Same fix in `embedded-hal-bus/src/i2c/atomic.rs`. Added a parallel
comment in both files so the next maintainer sees the intent.

**2. `embedded-hal-bus/src/spi/mod.rs` — merge identical match arms**

```rust
// Before
match value {
    DeviceError::Spi(e) => e,
    DeviceError::Cs(e) => e,
}

// After
match value {
    DeviceError::Spi(e) | DeviceError::Cs(e) => e,
}
```

The two arms have byte-identical bodies and the bindings have the
same type (`Infallible`).

**3. Doc backticks in `embedded-io` and `embedded-io-async`**

Both `vec_deque.rs` files had a doc comment:

```rust
/// BufRead is implemented for `VecDeque<u8>` by ...
```

`BufRead` is a type identifier and should be in backticks:

```rust
/// `BufRead` is implemented for `VecDeque<u8>` by ...
```

Trivial doc-formatting consistency.

### Skipped (deliberate)

| Site | Lint | Reason |
|---|---|---|
| `embedded-hal/src/digital.rs:96` | `match` on bool | The symmetric `match value { false => Low, true => High }` reads better than the `if`/`else` rewrite. |
| `embedded-hal-bus/src/spi/exclusive.rs:128` | match-for-destructuring single | The `match self.bus.flush().await { Err(e) => Err(e), Ok(()) => { ... } }` form is clearer than an `if let Err(e) = ...` rewrite, which would force nesting the success path. |
| `embedded-io/src/impls/vec_deque.rs:36` | match-for-destructuring single | The nested `split_at_mut_checked` / `split_at_checked` matches are easier to follow than `if let` chains for code dealing with `(front, back)` bifurcations. |
| `embedded-io-adapters/src/std.rs:221` | passed by value not consumed | `pub fn to_std_error<T>(err: T)` is public API. Changing to `&T` is a breaking change. The `T` is a small `Error` value; the caller probably wanted to move it. |

## Implications

- The exhaustive-match changes make adding a new `AtomicError`
  variant a hard compile error. That is the point. Silent `_`
  fallthrough was a future-bug magnet.
- The merged arm in `From<DeviceError<Infallible, Infallible>> for
  Infallible` produces byte-identical generated code.
- Doc backticks render as inline code in cargo doc output.

## Notes (post-patch baseline)

No runtime impact. Benchmarks not re-run. Reference baseline:
[000-bench-baseline.md](./000-bench-baseline.md).

Verified: full workspace `cargo test` passes (37 test-result-ok
lines). `cargo clippy --workspace --all-targets --all-features
-- -D warnings` clean.

## Reproduction

```bash
# Sites fixed (5):
# - embedded-hal-bus/src/spi/atomic.rs:108-115 (AtomicError exhaustive)
# - embedded-hal-bus/src/i2c/atomic.rs:99-106  (AtomicError exhaustive)
# - embedded-hal-bus/src/spi/mod.rs:67-72       (DeviceError merged arms)
# - embedded-io/src/impls/vec_deque.rs:53       (BufRead backticks)
# - embedded-io-async/src/impls/vec_deque.rs:46 (BufRead backticks)
```

## Next steps

The pedantic-audit triage list is exhausted. Remaining categories
are intentionally not touched:

- ~140 `module_name_repetitions` warnings. Workspace style choice,
  already in the allow-list.
- ~190 `missing_errors_doc` warnings. Workspace style choice.
- ~25 `uninhabited_references` warnings. Std uses the same idiom;
  see 002.
- 11 `future_not_send` warnings. Async-trait limitation; see 002.
- A handful of `match` style preferences listed above as skipped.

The audit cycle is closed. Next investigation should pick a
different angle: (a) the `embedded-io-adapters` tokio path for
back-compat or API improvements, (b) `embedded-hal-bus` unsafe
soundness review, or (c) cold-path inefficiencies (error formatting,
panic paths).
