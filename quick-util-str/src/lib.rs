//! String utilities for server-side development.
//!
//! String helpers are total: edge cases are handled by documented fallbacks,
//! never by panics. The random string helpers are the exception to the error-free style:
//! [`random`] / [`random_digit`] are infallible pseudo-random helpers, while
//! [`secure_random`] / [`secure_random_digit`] read the operating system random
//! source and return [`RandomError`] when it is unavailable. Truncation and width functions count Unicode scalar
//! values; combining marks and ZWJ emoji sequences are not treated as one
//! grapheme cluster. Case conversion applies ASCII mapping only and leaves
//! non-ASCII characters unchanged.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod case;
mod count;
mod format;
mod join;
mod mask;
mod random;
mod split;
mod truncate;
mod whitespace;
mod width;

#[cfg(test)]
mod test_support;

pub use case::{
    capitalize, to_camel_case, to_kebab_case, to_pascal_case, to_screaming_snake_case,
    to_snake_case, to_title_case, uncapitalize,
};
pub use count::{char_count, chunk_by_chars, line_count, reverse_chars, word_count};
pub use format::{format_byte_size, format_thousands, format_thousands_with, replace_placeholders};
pub use join::{
    ends_with_ignore_case, ensure_prefix, ensure_suffix, join, join_non_empty,
    starts_with_ignore_case, strip_prefix_ignore_case, strip_suffix_ignore_case,
};
pub use mask::{mask, mask_all, mask_all_with, mask_by_width, mask_with};
pub use random::{RandomError, random, random_digit, secure_random, secure_random_digit};
pub use split::{rsplit_once, split, split_non_empty, split_once, split_whitespace};
pub use truncate::{
    take_last_lines, take_lines, take_prefix, take_suffix, truncate_middle, truncate_to_width,
    truncate_to_width_with_ellipsis, truncate_with_ellipsis,
};
pub use whitespace::{
    collapse_blank_lines, collapse_whitespace, is_blank, normalize_newlines, remove_blank_lines,
    strip_invisible, trim, trim_end, trim_start,
};
pub use width::{display_width, pad_end, pad_start};
