# MergeWitness

**Git merges code. MergeWitness verifies behavior.**

MergeWitness is an early-stage project for reproducible behavioral merge evidence.
The current CLI inspects Git history and emits a **structural-only** report. It
does not create a merge, run branch code, or classify behavioral conflicts.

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

```sh
cargo test --locked
```

See the [engineering backlog](docs/engineering-backlog.md) and
[execution boundary](docs/execution-boundary.md).
