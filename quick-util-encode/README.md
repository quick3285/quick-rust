# quick-util-encode

Stateless encoding and decoding helpers for server-side development: Base64 (standard and URL-safe), hexadecimal, URL percent encoding, and HTML escaping.

All functions are total: invalid input is reported through `EncodeError` (implements `std::error::Error`), never by panicking.

## Install

```toml
[dependencies]
quick-util-encode = { path = "quick-util-encode" }
```

## Quick start

```rust
use quick_util_encode::{
    base64_decode, base64_encode, hex_decode, hex_encode, html_escape,
    html_unescape, url_decode, url_encode,
};

base64_encode(b"hello");            // "aGVsbG8="
base64_decode("aGVsbG8=")?;         // b"hello"
hex_encode(&[0xde, 0xad]);          // "dead"
hex_decode("DEAD")?;                // [0xde, 0xad]
url_encode("a b&c");                // "a%20b%26c"
url_decode("a%20b%26c")?;           // "a b&c"
html_escape("<a>");                 // "&lt;a&gt;"
html_unescape("&lt;a&gt;");         // "<a>"
```

## Behavior notes

- **Base64 decoders** accept canonical input with or without padding; malformed padding, whitespace, and characters outside the alphabet return `EncodeError::InvalidBase64`. `base64_url_encode` / `base64_url_decode` use the URL-safe alphabet and produce padded output.
- **Hex decoding** accepts both cases and rejects odd lengths (`OddHexLength`) and non-hex characters (`InvalidHexCharacter { position }`).
- **URL encoding** keeps RFC 3986 unreserved characters as-is and encodes spaces as `%20`, not `+`. `url_decode` leaves `+` as a literal plus and returns `InvalidPercentEncoding { position }` on malformed `%` escapes.
- **HTML escaping** converts `&`, `<`, `>`, `"`, and `'` (apostrophe as `&#39;`). Unescaping resolves a fixed set of common named entities plus decimal and hex numeric entities in one pass; unknown or malformed entities are kept unchanged.

## API

Full type and function tables: [index.md](index.md)
