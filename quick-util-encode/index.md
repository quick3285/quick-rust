# Module Index

Crate: `quick-util-encode`  
Role: stateless encoding and decoding utilities for server-side development.  
Conventions: decoding errors are reported through `EncodeError` (implements `std::error::Error`); functions never panic.

## Source layout

| File | Responsibility |
| --- | --- |
| `src/lib.rs` | Crate entry, module declarations, root re-exports |
| `src/error.rs` | `EncodeError` definition |
| `src/base64_codec.rs` | Base64 standard and URL-safe encoding/decoding |
| `src/hex.rs` | Hexadecimal encoding/decoding |
| `src/url.rs` | Percent-encoding for URL components |
| `src/html.rs` | HTML escaping and unescaping |
| `src/test_support.rs` | Test helpers only (`cfg(test)`) |

## Public API

### error

| Type | Purpose |
| --- | --- |
| `EncodeError::InvalidBase64` | Input is not valid Base64 |
| `EncodeError::OddHexLength` | Hex input has an odd number of characters |
| `EncodeError::InvalidHexCharacter { position }` | Non-hex character at byte offset |
| `EncodeError::InvalidPercentEncoding { position }` | Malformed `%` escape at byte offset |
| `EncodeError::InvalidUtf8` | Decoded bytes are not valid UTF-8 |

### base64

| Function | Purpose |
| --- | --- |
| `base64_encode(bytes)` | Standard Base64 with padding |
| `base64_decode(value)` | Decode standard Base64; padding optional |
| `base64_url_encode(bytes)` | URL-safe Base64 with padding |
| `base64_url_decode(value)` | Decode URL-safe Base64; padding optional |

Decoders accept canonical input with or without padding; malformed padding, whitespace, and characters outside the alphabet are rejected.

### hex

| Function | Purpose |
| --- | --- |
| `hex_encode(bytes)` | Lowercase hexadecimal |
| `hex_encode_upper(bytes)` | Uppercase hexadecimal |
| `hex_decode(value)` | Decode hex, accepting both cases; rejects odd length and invalid characters |

### url

| Function | Purpose |
| --- | --- |
| `url_encode(value)` | Percent-encode a URL component; RFC 3986 unreserved characters stay as-is, spaces become `%20` |
| `url_decode(value)` | Decode `%XX` escapes; `+` stays a literal plus; rejects malformed escapes and invalid UTF-8 |

### html

| Function | Purpose |
| --- | --- |
| `html_escape(value)` | Escape `&`, `<`, `>`, `"`, `'` (apostrophe as `&#39;`) |
| `html_unescape(value)` | Decode common named entities (`amp`, `lt`, `gt`, `quot`, `apos`, `nbsp`, `copy`, `reg`, `hellip`, `mdash`, `ndash`, `lsquo`, `rsquo`, `ldquo`, `rdquo`, `bull`, `middot`, `times`, `deg`) and decimal/hex numeric entities in one pass; unknown or malformed entities are kept unchanged |
