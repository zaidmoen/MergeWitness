# MergeWitness

**Git merges code. MergeWitness verifies behavior.**

MergeWitness is an early-stage project for reproducible behavioral merge evidence.
The CLI inspects Git history and emits a **structural-only** report. A separate
built-in demo detects one deterministic conflict in a synthetic model; it is
not connected to branch analysis and never executes arbitrary branch code.

## Try it

Requires Rust and a local Git repository.

```sh
cargo run --locked -- analyze --repo /path/to/repo --left feature/a --right feature/b
```

The CLI resolves both tips and their unique best common ancestor to full commit
IDs. It lists changed paths on each side and their intersection in versioned JSON.
For an intentionally selected common ancestor, pass `--base <ref>`; the tool
verifies it is an ancestor of both tips and labels it as explicit. It refuses to
guess a base when multiple best ancestors exist, or when none is visible.

A shared path is a review cue, not a conflict. Disjoint paths are not evidence of
safety. Paths are compared without rename detection; non-UTF-8 paths are refused
rather than silently altered. Nothing checks out or updates the target repo.

## Replay a synthetic conflict

```sh
cargo run --locked -- demo --witness dispatch.witness
cargo run --locked -- replay dispatch.witness
cargo test --locked
```

The left variant retries a timed-out warehouse dispatch; the right variant uses
attempt-scoped deduplication. The fixture accepts the initial dispatch but loses
its reply. Both standalone variants and BASE dispatch once; combining the two
changes dispatches twice and violates the invariant. The evidence contains the
events and observations for all four variants, with no real warehouse data.

`replay` returns 0 for an exact conflict reproduction, 2 for a mismatch and
1 for unreadable or unsupported evidence. This establishes a failure for one
built-in model and trace only, not a Git merge or proof about real branches.

See the [engineering backlog](docs/engineering-backlog.md) and
[execution boundary](docs/execution-boundary.md).
