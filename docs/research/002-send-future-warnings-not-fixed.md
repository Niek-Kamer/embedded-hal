# 002 — `Send` future warnings (clippy::future_not_send)

**Date**: 2026-04-20
**Status**: done. Negative result; no source change.
**Affects**: `embedded-hal-async`, `embedded-hal-bus`
**Risk**: deliberately not addressed. Documented for the next maintainer.

## Why investigate

The pedantic + nursery clippy run surfaces 11
`clippy::future_not_send` warnings across the async surface:

- `embedded-hal-async/src/spi.rs`: 5 warnings (default impls in
  `impl<T: SpiBus<Word>> SpiBus<Word> for &mut T` and the
  `SpiDevice` equivalent).
- `embedded-hal-bus/src/spi/exclusive.rs:118` plus 5 more in the
  other variants (RefCell/Mutex/CS/Atomic/Rc). Concrete impls of
  `AsyncSpiDevice::transaction` for the device wrappers.

The lint name is alarming. If real, downstream users running
`tokio::spawn(async move { dev.write(...).await })` on a multi-thread
runtime would hit "future cannot be sent between threads" with no
clean workaround.

## Approach

1. Inspected each flagged site. All are `async fn` bodies that
   `.await` another `async fn` from a generic trait (e.g.
   `BUS::write`).
2. Read the warning message: "the future is not Send because it
   awaits another future which is not Send."
3. Checked whether the trait imposes `Send` bounds. It does not.
   `embedded_hal_async::spi::SpiBus<Word>` and `SpiDevice<Word>` do
   not require their futures to be `Send`.
4. Verified the trade-off the trait makes: it intentionally allows
   non-Send implementations because firmware-side use cases are
   often single-threaded, and a `Send` bound would force `Mutex`
   guards / `Arc` / etc. that have no place in a single-task
   embassy executor.

## Findings

### These warnings are not bugs

Clippy is technically correct: the futures returned by these methods
are not statically Send. But:

1. **The trait does not promise Send.** Default impls and concrete
   impls inherit whatever Send-ness their bus / delay / CS-pin types
   have. They cannot promise more than the trait does.
2. **A "fix" via `+ Send` bounds would be a breaking change.** Adding
   `where BUS: SpiBus<Word> + Send` to every default impl forces
   every downstream HAL crate's bus type to also be Send. That
   excludes legitimate single-threaded firmware uses.
3. **The standard library's async traits work the same way.**
   `core::future::Future` is not Send-by-default for the same reason.
   Async-trait crates (e.g. `async-trait`) historically used
   `Pin<Box<dyn Future + Send>>` to coerce futures Send, paying a
   heap allocation per call. The native async-fn-in-trait approach
   that `embedded-hal-async` uses traded that allocation for
   needing-to-prove-Send-at-the-call-site.

### What downstream users actually see

A user who writes:

```rust
async fn use_bus<B: SpiDevice<u8> + Send>(b: B) -> ... {
    tokio::spawn(async move {
        b.write(&[0xAA]).await
    });
}
```

...where `B::write`'s future is Send (because B and its internals
are Send) sees this compile. The compiler infers Send-ness at the
concrete type level. The clippy warning fires only because the
trait method body, viewed in isolation with `T` generic, cannot be
proven Send abstractly.

### What a real fix would require

To statically promise Send, the workspace would need Return Type
Notation (RTN) syntax in the trait:

```rust
pub trait SpiBus<Word: Copy + 'static = u8>: ErrorType
where
    Self::write(..): Send,
    Self::read(..): Send,
    // ...
{
    // ...
}
```

RTN became stable in Rust 1.85 (current MSRV). Adopting it would be
a deliberate API decision with:

- Breaking change for non-Send impls. Firmware that returns `!Send`
  futures would no longer satisfy the trait.
- A narrowing of who can implement the trait. Send-only.
- A need for parallel `SpiBusLocal` / `SpiBusSend` traits if the
  workspace wants to support both flavors. Doubles the trait
  surface.

That is an API design conversation upstream should have, not a
refactor to slip in under "code quality". Out of scope for this
patch.

## Implications

- Do not allow `clippy::future_not_send` to block CI. The warning
  is informational on this codebase. Suppressing it via
  `#[allow(...)]` at every call site adds noise without value.
  Suppressing at crate level hides genuinely useful info if a
  future change introduces a real Send issue.
- Do not add `+ Send` bounds piecemeal in default impls. The trait
  has to promise Send for the bound to mean anything. Adding it in
  just the default impls is incoherent.
- Future work: if upstream embedded-hal moves to RTN-based Send
  promises, this fork should follow. Track via the upstream issue
  tracker rather than re-investigating here.

## Notes (post-patch baseline)

No source changes. No bench impact. Reference baseline:
[000-bench-baseline.md](./000-bench-baseline.md).

## Reproduction

```bash
cargo clippy -p embedded-hal-async --lib --all-features -- \
    -W clippy::pedantic -W clippy::nursery 2>&1 \
    | grep -c "future cannot be sent"   # 5

cargo clippy -p embedded-hal-bus --lib --all-features -- \
    -W clippy::pedantic -W clippy::nursery 2>&1 \
    | grep -c "future cannot be sent"   # 6
```

These counts stay non-zero until either (a) the trait promises Send
via RTN, a deliberate API change, or (b) clippy's nursery lint
becomes smarter about async-trait method bodies. Do not "fix" by
adding allows.

## Next steps

Continue down the audit:

- `must_use` candidate in `embedded-can` (1). Quick win. Patch 003.
- `Eq`-from-`PartialEq` derive in `embedded-io-adapters` (1).
  Patch 004.
- Cosmetic batch (doc backticks, wildcard match arms, identical
  match arms). Patch 005. Low priority.
