### Changed (breaking): `ServerConfig::state_memory_limit` is removed (#89)

The field and its builder method were declared but never read: nothing measured or limited the memory of a connection's state. Remove the field or the `.state_memory_limit(..)` call if your app sets it. Application state is the application's to bound; rwire bounds what it owns per connection (symbol table, event rate, session cache).
