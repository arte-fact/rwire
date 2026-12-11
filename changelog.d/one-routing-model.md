### Changed: the docs recommend one routing model

The router guide, and the agent skill with it, now recommend `Router` + `outlet()` by default and keep `on_route` + a root re-render as the exception for a page that one renderer owns entirely, whose route is a field of its state (#100). The guide also says what a `Router` without an `outlet()` does today: `run()` refuses to start (`ROUTER_WITHOUT_OUTLET`), rather than freezing the page.
