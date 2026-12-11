### Fixed: rwire-audio closes the link's input and bounds its task when the page connection closes

When the page connection that issued an audio ticket closed first, the link was dropped without closing its input queue or aborting the task started by `serve_audio`'s `on_audio`: a task waiting on `AudioInput::recv` waited forever. The cleanup now runs on every exit path of the link (#32).
