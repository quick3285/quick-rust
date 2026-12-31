# quick-util-str

Stateless string helpers for server-side development: case conversion, counting, truncation, masking, whitespace cleanup, splitting, joining, display width, and small formatting utilities.

Every function is total — edge cases return documented fallbacks instead of panicking. There is no error type to handle.

## Install

```toml
[dependencies]
quick-util-str = { path = "quick-util-str" }
```

## Quick start

```rust
use quick_util_str::{
    display_width, format_byte_size, format_thousands, mask, pad_start,
    replace_placeholders, to_snake_case, truncate_with_ellipsis,
};

to_snake_case("HTTPRequest");                          // "http_request"
truncate_with_ellipsis("服务端开发组件库", 6, "...");    // "服务端..."
mask("13800138000", 3, 4);                             // "138****8000"
display_width("中文abc");                               // 7
pad_start("42", 5, '0');                               // "00042"
format_thousands(1234567);                             // "1,234,567"
format_byte_size(1536);                                // "1.5 KB"
replace_placeholders("Hello {name}", &[("name", "world")]); // "Hello world"
```

## Behavior notes

- **ASCII-only case conversion.** `to_snake_case`, `to_kebab_case`, `to_camel_case`, and friends map `A`–`Z` / `a`–`z` only; non-ASCII characters are left unchanged and lengths never change. Use the standard library when full Unicode case mapping is needed.
- **Character counts are Unicode scalar values.** Truncation and counting do not treat combining marks or ZWJ emoji sequences as one grapheme cluster.
- **Display width counts wide (CJK) characters as 2**, control characters as 0, via `unicode-width`.
- **Truncation with ellipsis** counts the ellipsis toward the limit; if the ellipsis itself does not fit, it is truncated.
- **Whitespace helpers** also treat invisible characters (zero-width, BOM, bidi, control) as removable where documented.

## API

Full function tables by module: [index.md](index.md)
