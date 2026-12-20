# Test certificates

Two self-signed certificates (ECDSA P-256) with their keys, for `tests/transport.rs`: the test's
own TLS server shows one, and a device that pinned the other must refuse it. Made with `openssl`
for these tests only; they protect nothing and are used nowhere else.
