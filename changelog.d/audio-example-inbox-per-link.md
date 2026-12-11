### Fixed: the audio example routes each page's commands to its own link

`examples/audio` kept a single process-wide inbox that every new audio link overwrote, so "Play a tone", "Stop" and the replay from one page reached the last connected page instead (#67). Each page connection now names its own stream, and its commands go to the audio task of that stream only; a link's entry is removed when its task ends or is aborted. The `rwire-audio` crate is unchanged.
