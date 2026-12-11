### Fixed: the login cookie is `Secure` over HTTPS (#90)

The `rwire_auth` cookie set by `Server::auth` (login and logout) now carries `Secure` when the request arrives over HTTPS: the proxy's `X-Forwarded-Proto: https`, or `ServerConfig::secure_cookies`. That is the rule the session cookie already followed. Over plain HTTP it stays off.
