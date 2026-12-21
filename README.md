# MergeWitness

**Git merges code. MergeWitness verifies behavior.**

MergeWitness is an early-stage project for reproducible behavioral merge evidence.
The CLI inspects Git history and emits a **structural-only** report. A separate
built-in demo detects one deterministic conflict in a synthetic model. It can
run directly or evaluate data from a generated Git history. Neither mode runs
arbitrary branch code or verifies behavior in repositories passed to `analyze`.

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

### Include a real Git merge in the synthetic fixture

With Git 2.34+ (the [`ort` strategy](https://git-scm.com/docs/git-merge#_merge_strategies)):

```sh
cargo run --locked -- demo --git --witness dispatch-git.witness
cargo run --locked -- replay dispatch-git.witness
```

This mode creates a fresh temporary repository with two inert policy files,
changes a different file on each branch, and performs a clean two-parent merge.
The compiled model reads those files from BASE, LEFT, RIGHT and MERGED. The
version 2 witness includes all four full commit IDs, the disjoint changed paths
and the observations. Replay rebuilds the same history and rejects an altered
ID or observation. A clean merge still produces two dispatches in this fixture;
this is not verification of a real application or arbitrary checkout.

### Replay a checkout rule interaction

```sh
cargo run --locked -- demo-checkout --witness checkout.json
cargo run --locked -- replay-checkout checkout.json
```

The fixture uses a 1,000-cent cart. The left variant adds a 600-cent
campaign discount; the right variant adds a 500-cent loyalty discount.
Each rule checks the original subtotal. BASE, LEFT and RIGHT have totals
of 1,000, 400 and 500 cents respectively; MERGED totals −100 cents and
violates the nonnegative-total invariant. The versioned JSON is replayed
against the fixed compiled model, not interpreted as executable input.
Replay returns 0 for reproduction, 2 for a mismatch and 1 for bad or
unsupported evidence. This is a second synthetic model, not a real
checkout, Git merge, payment, or security test. Warehouse and structural
replay are unchanged.

### Check the built-in behavior corpus

```sh
cargo run --locked -- verify-builtins
```

The command reruns five fixed in-memory cases and prints a versioned JSON
report with the expected and observed classification of each. It includes
merge-only failures, a failure present before the merge, and controls with
no observed merged violation. Exit 0 means expectations matched, not
that every simulated version was free of defects. Exit 2 means a
classification changed. This does not accept a repo or custom code;
structural reports and witness replay remain separate commands.

### Inspect a conflicting merge

With Git supporting [`merge-tree --write-tree`](https://git-scm.com/docs/git-merge-tree):

```sh
cargo run --locked -- demo-conflict
cargo run --locked -- demo-conflict --case delete-modify
cargo run --locked -- demo-conflict --case rename-rename
cargo run --locked -- demo-conflict --case add-add
cargo run --locked -- demo-conflict --case rename-delete --witness conflict.json
cargo run --locked -- replay-conflict conflict.json
```

By default both generated tips edit the same line in `retry.txt`. In
`delete-modify` one removes the file while the other edits it; in
`rename-rename` each moves the same file to a different name. In `add-add`,
both add different content at a single new path. In `rename-delete`, one
moves the file and the other removes it; Git reports the renamed path. The
report includes the selected fixture, three commit IDs and Git's conflicted
paths, with
`status: structural_conflict` and `behavior: unknown`. There is no merged
commit or behavioral witness. This is a successful structural report (CLI
exit 0), unlike a Git command failure (CLI exit 1). Git can write temporary
merge objects, but only in the generated repository; no user checkout is
opened by this command.

`--witness` saves this versioned structural report without overwriting an
existing file. `replay-conflict` rebuilds only the selected built-in fixture
and checks its case, exact commit IDs, canonical conflicted paths and status.
It returns 0 if reproduced, 2 for a mismatch, or 1 for invalid/unsupported
evidence or a Git error. The separate `replay` command remains for behavioral
witnesses. Structural replay never reads recorded paths or passes recorded
commit IDs to Git.

See the [cross-version replay experiment](docs/structural-replay-portability.md)
for tested Git releases and reproduction steps.

See the [engineering backlog](docs/engineering-backlog.md) and
[execution boundary](docs/execution-boundary.md).
