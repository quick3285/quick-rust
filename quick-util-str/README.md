# quick-util-str

Stateless string helpers for server-side development: case conversion, counting, truncation, masking, whitespace cleanup, splitting, joining, display width, small formatting utilities, and random string generation.

String helpers are total — edge cases return documented fallbacks instead of panicking. Random helpers come in two flavours: `random` / `random_digit` are infallible pseudo-random (seeded SplitMix64), and `secure_random` / `secure_random_digit` read the operating system random source and return `RandomError` when it is unavailable.

## Install

```toml
[dependencies]
quick-util-str = { path = "quick-util-str" }
```

## Quick start

```rust
use quick_util_str::{
    display_width, format_byte_size, format_thousands, mask, pad_start,
    random, random_digit, replace_placeholders, secure_random, to_snake_case,
    truncate_with_ellipsis,
};

to_snake_case("HTTPRequest");                          // "http_request"
truncate_with_ellipsis("服务端开发组件库", 6, "...");    // "服务端..."
mask("13800138000", 3, 4);                             // "138****8000"
display_width("中文abc");                               // 7
pad_start("42", 5, '0');                               // "00042"
format_thousands(1234567);                             // "1,234,567"
format_byte_size(1536);                                // "1.5 KB"
replace_placeholders("Hello {name}", &[("name", "world")]); // "Hello world"

random(16);              // pseudo-random, e.g. "kQ3v9XpLm2Rt7WaB" (A-Z, a-z, 0-9)
random_digit(6);         // pseudo-random, e.g. "048213" (0-9)
secure_random(16)?;      // OS random source (tokens), Result<String, RandomError>
secure_random_digit(6)?; // OS random source (codes)
```

## Behavior notes

- **ASCII-only case conversion.** `to_snake_case`, `to_kebab_case`, `to_camel_case`, and friends map `A`–`Z` / `a`–`z` only; non-ASCII characters are left unchanged and lengths never change. Use the standard library when full Unicode case mapping is needed.
- **Character counts are Unicode scalar values.** Truncation and counting do not treat combining marks or ZWJ emoji sequences as one grapheme cluster.
- **Display width counts wide (CJK) characters as 2**, control characters as 0, via `unicode-width`.
- **Truncation with ellipsis** counts the ellipsis toward the limit; if the ellipsis itself does not fit, it is truncated.
- **Whitespace helpers** also treat invisible characters (zero-width, BOM, bidi, control) as removable where documented.
- **Random strings**: `random` / `random_digit` are pseudo-random (SplitMix64, seeded once from the OS random source with a time/process/address/counter fallback), infallible, and **not** cryptographically secure — use them for IDs, mocks, and tests. `secure_random` / `secure_random_digit` read the OS random source (`getrandom`) on every call and return `RandomError` on failure. Both families use unbiased selection, take `len` as the character count, return an empty string for `len == 0`, and `random` / `secure_random` use `A-Z`, `a-z`, `0-9` (ASCII only).

## API

Full function tables by module: [index.md](index.md)
