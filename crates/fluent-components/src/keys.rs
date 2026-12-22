//! How a key's character is written, in key caps and in what assistive
//! technology is told.

/// `key` in capitals, as it is printed on the key. A character whose capital
/// is more than one, such as `ß`, stays as typed: `SS` would name two keys.
pub(crate) fn uppercase_key_char(key: char) -> char {
    let mut upper = key.to_uppercase();
    match (upper.next(), upper.next()) {
        (Some(single), None) => single,
        _ => key,
    }
}
