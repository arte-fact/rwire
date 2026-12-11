### Docs: the skill, the runtime README and the deploy notes match the code

Counted in the tree (#54): the catalogue holds 70 records — 65 components and five guide pages —
and `lib.rs` has 73 `pub use` lines, so `skills/rwire` no longer quotes a README "90+" that is
gone. The vendored runtime assets are six, `a11y` included (`runtime/sync.mjs:12-19`), and
`runtime/README.md` now lists it as an extension the core serves. The nested-region fix is
`b1af31b` (PR #33), not `9e629f1` (PR #34). The process line reads "up to four open PRs at a
time, each stating its merge order", which is what `ETAT.md` says. `deploy/README.md` no longer
tells the owner to run a manual `sites` job: it has been automatic since #128.
