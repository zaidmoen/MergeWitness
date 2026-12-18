# Structural witness portability

On Debian Linux (x86-64), the same MergeWitness build generated and replayed
all five built-in structural fixtures across Git **2.39.5**, **2.47.3**, and
**2.56.1**. All six ordered producer/consumer pairs passed for each fixture:
**30 cross-version replays**. This is measured compatibility for these
versions and fixtures, not a guarantee for every Git release or OS.

## Reproduce

Build the CLI once, then pass directories containing trusted Git binaries:

```sh
cargo build --locked
bash scripts/check-structural-replay.sh target/debug/mergewitness \
  /absolute/path/to/git-a/bin /absolute/path/to/git-b/bin
```

With two directories this exercises ten replays across both directions; a
third adds twenty. Each producing command writes a new witness in a temporary
directory; each consuming command verifies the exact three commit IDs and
canonical conflict paths. The script exits nonzero on a failed generation or
replay and removes its temporary files. It requires Bash and does not take a
repository or invoke code from a Git branch.

## What is held constant

The CLI creates disposable SHA-1 repositories with no templates, fixed author
identity and dates, C locale, disabled signing, and no system or user Git
config. It enables merge rename detection and reads the NUL-separated output
of [`git merge-tree --write-tree --name-only -z --no-messages`](https://git-scm.com/docs/git-merge-tree/2.39.0).
It does not compare Git's human-readable messages or the transient merge-tree
object ID. Behavior remains unknown. Witness schema v1 is unchanged and does
not record the producer Git version; the experiment records versions separately.
