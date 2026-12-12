# Execution boundary

The current milestone reads commit IDs and diff path names with Git. It does not
invoke a shell, external diff helpers, text conversion, project build scripts,
application tests, or user-provided programs. Use it on a local repository you
are authorized to inspect; Git parsing is not a general security sandbox.

The built-in warehouse demo runs compiled data-only transitions and replays only
its own bounded JSON format. It accepts no scripts or external URLs.

A future execution adapter must not inherit host credentials, mount the host
workspace, reach internal or production services, or access other projects.
Use disposable storage, denied-by-default networking, resource limits and
timeouts, an explicit environment allowlist, and independent boundary tests.
Repository-owned deterministic fixtures may be evaluated before that adapter
exists; arbitrary branch execution remains unsupported.
