### Changed: the chat demos name their agent "assistant"

The design-system chat demos, the component docs and their snippets show "assistant is typing…" and "Message the assistant…" where they named a downstream app's agent (#138). No API change.

### Removed: `apps/llama-modnitor` leaves the workspace

The rwire monitor app is gone from the workspace, with its workspace member, its
gitignore entries and its entries in the free-CSS budget (#138). It lives in its own
repository, [arte-fact/llama-monitor](https://github.com/arte-fact/llama-monitor);
its host sensing was moved there first (arte-fact/llama-monitor#3). No published crate
changes.
