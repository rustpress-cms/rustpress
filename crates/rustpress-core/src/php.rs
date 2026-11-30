//! PHP's casts of strings, as WordPress code relies on them.

/// `(int) $string` (and `intval( $string )`) of PHP 8: white space (` \t\n\r\v\f`) is skipped, then the longest
/// numeric prefix counts. A prefix with a fraction or an exponent is read as a float and truncated (`"1e3"` is 1000),
/// an integer that does not fit saturates, and a string without a leading number is 0.
pub fn int_cast(text: &str) -> i64 {
    let text = text.trim_start_matches([' ', '\t', '\n', '\r', '\x0B', '\x0C']);
    let bytes = text.as_bytes();
    let mut end = 0;
    if matches!(bytes.first(), Some(b'-' | b'+')) {
        end = 1;
    }
    let int_start = end;
    while bytes.get(end).is_some_and(u8::is_ascii_digit) {
        end += 1;
    }
    let mut int_end = end;
    let mut float = false;
    let mut digits = int_end > int_start;
    if bytes.get(end) == Some(&b'.') {
        let mut after = end + 1;
        while bytes.get(after).is_some_and(u8::is_ascii_digit) {
            after += 1;
        }
        if digits || after > end + 1 {
            digits = true;
            float = after > end + 1 || int_end > int_start;
            end = after;
        }
    }
    if !digits {
        return 0;
    }
    if matches!(bytes.get(end), Some(b'e' | b'E')) {
        let mut at = end + 1;
        if matches!(bytes.get(at), Some(b'-' | b'+')) {
            at += 1;
        }
        let exp_start = at;
        while bytes.get(at).is_some_and(u8::is_ascii_digit) {
            at += 1;
        }
        if at > exp_start {
            float = true;
            end = at;
        }
    }
    if float {
        let value = text[..end].parse::<f64>().unwrap_or(0.0);
        if !value.is_finite() {
            return 0;
        }
        // Saturating, as a float beyond the range of an integer is in PHP on 64-bit systems.
        return value.trunc() as i64;
    }
    if int_end == int_start {
        int_end = end;
    }
    let negative = bytes.first() == Some(&b'-');
    match text[int_start..int_end].parse::<i64>() {
        Ok(n) => {
            if negative {
                -n
            } else {
                n
            }
        }
        Err(_) if negative => i64::MIN,
        Err(_) => i64::MAX,
    }
}

/// `absint( $string )`: `abs( (int) $string )`.
pub fn absint(text: &str) -> u64 {
    int_cast(text).unsigned_abs()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `(int) $s` of PHP 8.3 for each input (`php -r 'var_dump((int) $s);'`).
    #[test]
    fn strings_are_cast_like_php() {
        let cases: Vec<(String, i64)> =
            serde_json::from_str(include_str!("php_int_golden.json")).expect("valid JSON");
        for (input, expected) in cases {
            assert_eq!(int_cast(&input), expected, "{input:?}");
        }
    }
}
