# Execution boundary

The current milestone reads commit IDs and diff path names with Git. It does not
invoke a shell, external diff helpers, text conversion, project build scripts,
application tests, or user-provided programs. Use it on a local repository you
are authorized to inspect; Git parsing is not a general security sandbox.

The built-in warehouse demo runs compiled data-only transitions and replays only
its own bounded JSON format. It accepts no scripts or external URLs. The
optional Git fixture creates its own fresh temporary repository with an empty
Git template and no inherited Git configuration. It reads two inert flags
from four generated commits, never code or paths from a target repository.
The separate conflict fixture also uses a generated repository only;
`merge-tree --write-tree` may write objects inside it, but produces no
merged commit or behavioral verdict. Neither fixture provides an execution
sandbox for other Git repositories.

A future execution adapter must not inherit host credentials, mount the host
workspace, reach internal or production services, or access other projects.
Use disposable storage, denied-by-default networking, resource limits and
timeouts, an explicit environment allowlist, and independent boundary tests.
Repository-owned deterministic fixtures may be evaluated before that adapter
exists; arbitrary branch execution remains unsupported.
