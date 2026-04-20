# Research notes

Maintainer notes for this fork. Each file captures the **why**,
**approach**, **findings**, and **implications** of a specific
investigation or change. Intended to outlive any one contributor's
memory of why a decision was made.

## Conventions

- One file per investigation, named `NNN-short-slug.md`.
- Numbering is monotonic. Numbers are never reused.
- Every file should answer: what question was I trying to answer,
  what did I do, what did I learn, what does that imply going
  forward.
- Negative results matter. "We tried X and it did not help" is worth
  writing down so the next person does not repeat it.
- Per-change optimization notes follow the same template; one file
  per meaningful change.
- After any patch that could affect runtime, add a "Notes
  (post-patch baseline)" section with bench numbers, or a clear
  statement that the patch has no runtime effect and benches were
  not re-run. Reference the prior baseline.

## Index

| # | Title | Status |
|---|---|---|
| 000 | [Bench baseline + critical_section investigation](./000-bench-baseline.md) | done |
| 001 | [Make accessor / wrapper-constructor methods `const fn`](./001-const-fn-accessors.md) | done |
| 002 | [`Send` future warnings, investigated, not a bug](./002-send-future-warnings-not-fixed.md) | done (negative) |
| 003 | [`#[must_use]` on `Id::as_raw_unchecked`](./003-must-use-as-raw-unchecked.md) | done |
| 004 | [Derive `Eq` alongside `PartialEq` on `ToFmt`](./004-derive-eq-on-tofmt.md) | done |
| 005 | [Cosmetic cleanup batch](./005-cosmetic-cleanup-batch.md) | done |
| 006 | [Edition 2024 migration](./006-edition-2024-migration.md) | done |
| 007 | [`embedded-hal-bus` soundness audit + Send-bound fix](./007-bus-soundness-audit.md) | done (1 bug fixed) |
| 008 | [Pre-1.0 -> 1.0 readiness assessment](./008-pre-1-0-readiness-assessment.md) | done (1 ready, 4 hold) |
| 009 | [Optimization opportunity analysis](./009-optimization-analysis.md) | done (negative; nothing material) |
| 010 | [Dependency audit + upgrades (criterion 0.7->0.8, constraint tightening)](./010-dependency-audit-and-upgrades.md) | done |
| 011 | [Drop `defmt-03` back-compat: migrate workspace to defmt 1.0 only](./011-drop-defmt-03.md) | done (BREAKING) |

## Status legend

- **draft**: still being investigated.
- **done**: conclusions reached, no follow-up needed.
- **followup**: conclusions reached, follow-up tracked elsewhere.
- **superseded**: replaced by a later investigation; see linked file.

## Style

These notes follow a "pragmatic senior developer" tone:

- No emojis.
- Short declarative sentences, active voice.
- **Bold for technical constraints**, not for emphasis.
- Code blocks for command examples and code excerpts.
- Tables when comparing numbers or options.
- Honest about trade-offs. State what was rejected and why, not just
  what was accepted.

## Tracking note

These notes live in the public fork's `docs/research/` directory but
are maintainer-internal. To keep them out of the public repo, either
gitignore this directory or move it under
`/home/definiek/Workspace/PID/private/`. The symlink at
`/home/definiek/Workspace/PID/private/pid/third_party/embedded-hal`
points at the public checkout, so files written via either path land
in the same place.
