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

   The `[patch]` source key must name the same repository as the project's dependency.
   Otherwise Cargo only warns that the patch was not used in the crate graph, and builds
   the pinned rev; check for that warning.

   - A project that depends on `https://github.com/arte-fact/rwire`:

     ```toml
     [patch."https://github.com/arte-fact/rwire"]
     rwire = { path = "/path/to/rwire-worktree/libs/rwire" }
     rwire-components = { path = "/path/to/rwire-worktree/libs/rwire-components" }
     # …one line per rwire crate the project uses
     ```

   - A project that already has a `[patch]` section for rwire: edit its paths instead of
     adding a second one.
   - A project that depends on a mirror or a fork of rwire (another host or repository)
     needs that URL as the key, as its `Cargo.toml` writes it.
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
