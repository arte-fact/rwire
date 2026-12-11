# Downstream projects

Projects outside this repository that depend on rwire. Each rwire change is checked
against them, and after a release each one gets an update MR or issue (#46).

The apps and examples inside this workspace (`apps/*`, `examples/*`) are not listed here:
`cargo test --workspace` already covers them.

## Inventory

The inventory of downstream projects (pins, owners) is kept in the team's internal notes.

## Procedure, for each rwire change

1. **Check.** For every project in the inventory whose pin the change would reach, build
   it against the change without committing anything there: in a scratch copy, add a
   `[patch]` that points its rwire crates at the change's worktree, then run its own
   checks.

   The `[patch]` source key must match the project's dependency URL **exactly**;
   otherwise Cargo ignores the patch without a warning (it prints `Patch … was not
   used`) and builds the pinned rev.

   - A project that depends on `https://github.com/arte-fact/rwire` (no `.git`):

     ```toml
     [patch."https://github.com/arte-fact/rwire"]
     rwire = { path = "/path/to/rwire-worktree/libs/rwire" }
     rwire-components = { path = "/path/to/rwire-worktree/libs/rwire-components" }
     # …one line per rwire crate the project uses
     ```

   - A project that depends on `https://github.com/arte-fact/rwire.git` (with `.git`)
     needs `[patch."https://github.com/arte-fact/rwire.git"]`. If it already has a
     `[patch]` section for that URL, edit its paths instead of adding a second one.
   - A project that depends on a mirror or a fork of rwire needs that URL as the key,
     exactly as its `Cargo.toml` writes it.
   - A project that depends on rwire by `path` needs no `[patch]`: it builds with the
     change once the rwire checkout it points at is on the change's branch.

   The patch changes `Cargo.lock`, so drop `--locked` in the scratch copy: when a
   project's own build or test commands use `--locked`, run them without it.

   ```bash
   cargo check             # then the project's own test command, without --locked
   ```

2. **State the impact in the PR.** Every rwire PR has a "Downstream impact" section: each
   affected project, whether it builds and passes its tests against the change, and what
   it has to change (API renames, behaviour). "None" when the change cannot reach them
   (docs, tests, internal refactors).

3. **After a release** (a merge that projects should move to), open one MR or issue per
   project in its own repository: the new rev, the changelog fragments it brings, and the
   migration steps. That project's team handles it. Never push to another project's main.
