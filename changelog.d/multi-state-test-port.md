### Fixed: the multi-state pattern test takes a free port

`tests/multi_state_pattern.rs` bound the fixed port 19201, which `tests/nested_regions_update.rs` also uses and a local server may hold; the test then hung on the wrong listener. It now asks the OS for a free port.
