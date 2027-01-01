# Module Index

Crate: `quick-util-str`  
Role: stateless string utilities for server-side development.  
Conventions: exported at the crate root. String helpers are total (no panics) and return documented fallbacks on edge cases. `random` / `random_digit` are infallible pseudo-random; `secure_random` / `secure_random_digit` read the OS random source and return `RandomError` when it is unavailable. Case conversion is ASCII-only.

## Source layout

| File | Responsibility |
| --- | --- |
| `src/lib.rs` | Crate entry, module declarations, root re-exports |
| `src/case.rs` | ASCII case conversion and naming-style conversion |
| `src/count.rs` | Character/word/line counting, reversal, chunking |
| `src/format.rs` | Placeholder replacement, thousands separators, byte-size formatting |
| `src/join.rs` | Joining, prefix/suffix helpers, ASCII case-insensitive checks |
| `src/mask.rs` | Masking sensitive text |
| `src/random.rs` | Pseudo-random strings (`random` / `random_digit`) and OS-random strings (`secure_random` / `secure_random_digit`, `RandomError`) |
| `src/split.rs` | Splitting helpers returning `Vec<&str>` |
| `src/truncate.rs` | Character-safe and width-aware truncation |
| `src/whitespace.rs` | Trimming, invisible-character cleanup, blank-line cleanup |
| `src/width.rs` | Terminal display width and padding |
| `src/test_support.rs` | Test helpers only (`cfg(test)`) |

## Public API

### case

| Function | Purpose |
| --- | --- |
| `to_snake_case(value)` | Convert to `snake_case` |
| `to_kebab_case(value)` | Convert to `kebab-case` |
| `to_screaming_snake_case(value)` | Convert to `SCREAMING_SNAKE_CASE` |
| `to_pascal_case(value)` | Convert to `PascalCase` |
| `to_camel_case(value)` | Convert to `camelCase` |
| `capitalize(value)` | Uppercase first ASCII letter |
| `uncapitalize(value)` | Lowercase first ASCII letter |
| `to_title_case(value)` | Uppercase first ASCII letter of each word |

ASCII-only: non-ASCII characters are left unchanged and lengths never change.

### count

| Function | Purpose |
| --- | --- |
| `char_count(value)` | Count Unicode scalar values |
| `word_count(value)` | Count whitespace-separated words |
| `line_count(value)` | Count lines using `str::lines` semantics |
| `reverse_chars(value)` | Reverse by character |
| `chunk_by_chars(value, size)` | Split into chunks of at most `size` characters |

### format

| Function | Purpose |
| --- | --- |
| `replace_placeholders(value, placeholders)` | Replace `{name}` placeholders in one pass |
| `format_thousands(value)` | Format integer with `,` separators |
| `format_thousands_with(value, separator)` | Format integer with a custom separator |
| `format_byte_size(value)` | Format bytes with 1024-based units |

### join

| Function | Purpose |
| --- | --- |
| `join(parts, separator)` | Join all parts |
| `join_non_empty(parts, separator)` | Join non-empty parts |
| `ensure_prefix(value, prefix)` | Prepend prefix if missing |
| `ensure_suffix(value, suffix)` | Append suffix if missing |
| `starts_with_ignore_case(value, prefix)` | ASCII case-insensitive prefix check |
| `ends_with_ignore_case(value, suffix)` | ASCII case-insensitive suffix check |
| `strip_prefix_ignore_case(value, prefix)` | ASCII case-insensitive prefix removal |
| `strip_suffix_ignore_case(value, suffix)` | ASCII case-insensitive suffix removal |

### mask

| Function | Purpose |
| --- | --- |
| `mask(value, keep_start, keep_end)` | Mask middle with `*`, keeping character edges |
| `mask_with(value, keep_start, keep_end, mask_char)` | Same with custom mask character |
| `mask_all(value)` | Replace every character with `*` |
| `mask_all_with(value, mask_char)` | Replace every character with custom mask character |
| `mask_by_width(value, keep_start_width, keep_end_width)` | Mask by display-width columns |

### random

| Function | Purpose |
| --- | --- |
| `random(len) -> String` | `len` pseudo-random ASCII alphanumeric chars (`A-Z`, `a-z`, `0-9`); infallible, not for secrets |
| `random_digit(len) -> String` | `len` pseudo-random ASCII digits (`0-9`); infallible, not for secrets |
| `secure_random(len) -> Result<String, RandomError>` | `len` OS-random ASCII alphanumeric chars (`A-Z`, `a-z`, `0-9`) |
| `secure_random_digit(len) -> Result<String, RandomError>` | `len` OS-random ASCII digits (`0-9`) |

### split

| Function | Purpose |
| --- | --- |
| `split(value, separator)` | Split on every separator occurrence; empty separator returns `[value]` |
| `split_once(value, separator)` | Split at first occurrence; empty separator returns `None` |
| `rsplit_once(value, separator)` | Split at last occurrence; empty separator returns `None` |
| `split_non_empty(value, separator)` | Split and drop empty pieces |
| `split_whitespace(value)` | Split on whitespace runs |

### truncate

| Function | Purpose |
| --- | --- |
| `take_prefix(value, char_count)` | First N characters |
| `take_suffix(value, char_count)` | Last N characters |
| `truncate_with_ellipsis(value, max_chars, ellipsis)` | Character-limited truncation with ellipsis |
| `truncate_middle(value, max_chars, ellipsis)` | Keep head and tail, ellipsis in the middle |
| `take_lines(value, max_lines)` | First N lines |
| `take_last_lines(value, max_lines)` | Last N lines |
| `truncate_to_width(value, max_width)` | Display-width-limited truncation |
| `truncate_to_width_with_ellipsis(value, max_width, ellipsis)` | Display-width truncation with ellipsis |

### whitespace

| Function | Purpose |
| --- | --- |
| `trim(value)` | Trim whitespace and invisible characters at both ends |
| `trim_start(value)` | Trim leading whitespace and invisible characters |
| `trim_end(value)` | Trim trailing whitespace and invisible characters |
| `is_blank(value)` | True if empty or only whitespace/invisible characters |
| `collapse_whitespace(value)` | Trim and collapse internal whitespace runs to one space |
| `normalize_newlines(value)` | Convert `\r\n` and `\r` to `\n` |
| `remove_blank_lines(value)` | Remove empty or whitespace-only lines |
| `collapse_blank_lines(value)` | Collapse runs of blank lines into one |
| `strip_invisible(value)` | Remove control, zero-width, BOM, and bidi characters |

### width

| Function | Purpose |
| --- | --- |
| `display_width(value)` | Terminal display width (CJK counts as 2) |
| `pad_start(value, target_width, fill)` | Left-pad to display width |
| `pad_end(value, target_width, fill)` | Right-pad to display width |
