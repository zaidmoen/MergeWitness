# Engineering backlog

| Next | Acceptance evidence |
| --- | --- |
| Link an owned Git fixture to execution | Use a disposable synthetic history with a clean merge. Record the exact four commit IDs and compare observable outcomes without executing arbitrary branch code. |
| Non-destructive merge simulation | Git integration reports clean versus textual conflict from a disposable repo; no user index, worktree, refs, or object store changes. |
| Isolated application adapter | Demonstrate network denial, disposable files, no host mounts or inherited credentials, enforced ceilings, and cleanup before any arbitrary branch runs. |
| Replay and minimization | Version witness records; replay exact observations; minimize ordered schedules with explicitly bounded guarantees. |
| Evaluate Causal Divergence Search | Compare against exhaustive and seeded random baselines on identical synthetic workloads. Treat novelty and improved efficiency as hypotheses until measured. |

## References

- [Git merge-base](https://git-scm.com/docs/git-merge-base): a pair of tips can have multiple equally good merge bases.
- [Git rev-parse](https://git-scm.com/docs/git-rev-parse): verify input resolves to a commit and place untrusted revision names after the end of options.

## Synthetic baseline

The built-in warehouse fixture has versioned JSON evidence and exact deterministic replay. Its four policies model separate changes; they are not executions of four Git commits. Minimize across ordered traces and document the scope of guarantees before claiming minimality.
