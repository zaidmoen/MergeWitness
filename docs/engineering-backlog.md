# Engineering backlog

| Next | Acceptance evidence |
| --- | --- |
| Extend structural merge fixtures | Five generated conflict cases now report concrete Git paths. Versioned structural evidence now round-trips separately from behavioral witnesses. The [portability check](structural-replay-portability.md) covers three Git versions on Linux. A dedicated CI experiment exchanges built-in witnesses between Linux and macOS. Next, add a versioned corpus for controlled edits and clearly separate behavioral results from structural evidence. Arbitrary repository simulation remains unsupported. |
| Isolated application adapter | Demonstrate network denial, disposable files, no host mounts or inherited credentials, enforced ceilings, and cleanup before any arbitrary branch runs. |
| Replay and minimization | Versioned warehouse and checkout witnesses reproduce exact observations. The versioned verify-builtins report fixes five cases with expected and observed classifications. Next, add a bounded minimization experiment on the warehouse event sequence and compare it to exhaustive subsequence search at a small fixed bound. |
| Evaluate Causal Divergence Search | Compare against exhaustive and seeded random baselines on identical synthetic workloads. Treat novelty and improved efficiency as hypotheses until measured. |

## References

- [Git merge-base](https://git-scm.com/docs/git-merge-base): a pair of tips can have multiple equally good merge bases.
- [Git rev-parse](https://git-scm.com/docs/git-rev-parse): verify input resolves to a commit and place untrusted revision names after the end of options.

## Synthetic baseline

The built-in warehouse fixture has versioned JSON evidence and exact deterministic replay. The original demo models four policies directly. The optional Git mode performs a clean merge in a generated temporary history, then interprets the flags read from the four commits. Neither mode executes commit code. Minimize across ordered traces and document the scope of guarantees before claiming minimality.

The checkout fixture adds a separate nonnegative-total invariant. It shares the four-world classification rule, not the warehouse witness schema. Replay uses [strict serde fields](https://serde.rs/container-attrs.html#deny_unknown_fields) and recomputes only the built-in case.
