# 000 — Bench baseline + critical_section investigation

**Date**: 2026-04-20
**Status**: done
**Related**: `embedded-hal-bus/benches/devices.rs`,
`embedded-io/benches/impls.rs`

## Why

Two prerequisites before touching production code in pursuit of "make
it faster":

1. A measurement baseline so future changes can be compared against
   it.
2. Confidence that the bench harness itself produces trustworthy
   numbers.

The standing rule going forward: **don't get slower**. Wins are
welcome but not required.

## Approach

1. Wrote two criterion bench suites:
   - `embedded-hal-bus/benches/devices.rs`. Per-variant wrapper
     overhead measured against a no-op `SpiBus` and no-op CS pin so
     timings reflect the wrapper, not the bus.
   - `embedded-io/benches/impls.rs`. Hot byte-shuffling on `&[u8]`,
     `Vec<u8>`, `VecDeque<u8>` across sizes 16/256/4096 B.
2. Ran both suites on Linux x86_64.
3. Investigated an apparent instability in
   `critical_section/transaction` that produced no time line in the
   first full-suite run.

## Findings

### Bench results (ns / call)

| Variant | Per call | 1000-batch (per call) |
|---|---|---|
| `Exclusive` | 264 ps | 268 ps |
| `RefCell` | 267 ps | 271 ps |
| `Rc` | 283 ps | — |
| `Atomic` | 7.20 ns | 7.18 ns |
| `Mutex` (std) | 7.72 ns | 7.20 ns |
| `CriticalSection` (std backend) | 8.21 ns | 8.21 ns |

| Op / size | 16 B | 256 B | 4096 B |
|---|---|---|---|
| `&[u8]::read` | 1.10 ns | 1.10 ns | 1.10 ns |
| `&[u8]::fill_buf+consume` | 175 ps | 176 ps | 177 ps |
| `Vec::write_all` | 9.96 ns | 9.76 ns | 18.4 ns |
| `VecDeque::read` | 10.3 ns | 17.0 ns | 36.0 ns |
| `VecDeque::write` | 10.1 ns | 10.0 ns | 22.0 ns |

### Synchronisation cost ranking

The single-threaded variants (`Exclusive`, `RefCell`, `Rc`) all sit
at 260-285 ps — function-call cost. Cross-thread safety jumps to
the 7-8 ns range:

- `Atomic` 7.20 ns. One `AtomicBool::compare_exchange` plus
  `UnsafeCell` access. Lower than `Mutex` because the
  contention-free fast path stays in user space.
- `Mutex` (std) 7.72 ns. `pthread_mutex_lock`/`unlock` fast path on
  Linux. Glibc's adaptive futex stays user-space when uncontended.
- `CriticalSection` (std backend) 8.21 ns. Pays for the CS layer
  plus the std-backend `Mutex` underneath.

### Byte-shuffling cost ranking

- `&[u8]::read` is size-independent at 1.10 ns across 16-4096 B.
  The optimizer collapses the `copy_from_slice` short path. Already
  optimal.
- `&[u8]::fill_buf+consume` at 175 ps is essentially a no-op. No
  allocation, no copy, just slice manipulation. No room to improve.
- `Vec::write_all` scales gently with payload size (9.7 to 18.4 ns
  over 16 to 4096 B) because `Vec::extend_from_slice` plus amortized
  capacity arithmetic dominates.
- `VecDeque::read` scales linearly with size (10 to 36 ns).
  `as_slices` plus `drain`. Linear is the floor.

### CriticalSection investigation

The "missing number" was a display artifact, not a measurement
problem.

The first full-suite run filtered output through:

```
grep -E '^(exclusive|refcell|critical|mutex|atomic|rc|batch_1000)'
```

Criterion prints short-named benches as `<name>  time: [...]` on a
single line, but for longer names like `critical_section/transaction`
the name and time print on **separate lines** (the time line is
indented 24 spaces with no leading bench name). The grep regex
anchored at `^(...)` matched the name line and dropped the time
line.

Re-running the bench in isolation produced a stable number:

```
critical_section/transaction
                        time:   [8.2096 ns 8.2143 ns 8.2191 ns]
                        change: [−0.7993% −0.5932% −0.4023%] (p = 0.00 < 0.05)
                        Change within noise threshold.
Found 9 outliers among 100 measurements (9.00%)
  9 (9.00%) high mild
```

The 9% outliers (all "high mild") are typical for a benchmark
touching a pthread mutex on Linux. Occasional preemption appears as
upper-tail samples. Median is rock-solid at 8.21 ns.

## Implications

1. No optimization opportunity in the wrapper layer. Single-threaded
   variants are at function-call-cost. Thread-safe variants are at
   lock-primitive cost. There's no fat to trim.
2. No optimization opportunity in the byte impls. They are already
   `memcpy`/`extend_from_slice` underneath, fully inlined.
3. The CS std backend is the most expensive variant (8.2 ns). For
   single-core embedded targets, the
   `single-core-critical-section` backend would skip the mutex
   layer entirely and cost just the interrupt-disable cycle. Worth
   flagging in user-facing docs.
4. The bench framework choice is sound. Criterion's measurement
   floor sat below 200 ps in our setup, so the slow path
   (Mutex/Atomic/CS) is well above the noise floor. Per-call
   overhead at the 250-280 ps level for the cheap variants pushes
   against the floor; that is why we also measure 1000-call
   batches, which converge to numbers matching the per-call timing
   once amortized.

## Next steps

- Begin the optimization phase. Each meaningful change gets its own
  `NNN-*.md` here, with the same Why/Approach/Findings/Implications
  shape.
- The CS std-backend cost is real but documented; no source change
  warranted.
- When the workspace eventually moves to edition 2024, re-run the
  full bench suite with `--baseline pre-edition-2024` to verify
  zero regression.
- All patches go into a "Notes (post-patch baseline)" section with
  their corresponding bench numbers after each patch.

## Reproduction

Both bench suites and how to run them are documented in
[`CONTRIBUTING.md`](../../CONTRIBUTING.md#benchmarks). Numbers above
are from a single run on Linux 6.18 / x86_64 with `cargo bench` on
stable Rust 1.94. Absolute numbers will vary between machines.
**Relative ranking and order-of-magnitude separation are what
matter.**
