//! General-purpose parsing and formatting helpers.

use crate::constants::{ELREF_ID_PREFIX, ELREF_NEXT, ELREF_PREVIOUS, LAYOUT_UNION_START};
use crate::errors::{Error, Result};
use crate::types::{layoutref_split, layoutref_token_len};
use std::num::ParseIntError;
use std::str::FromStr;

/// Return a 'minimal' representation of the given number
pub fn fstr(x: f32) -> String {
    if x.abs() < 0.0001 {
        // Handle very small negative values to avoid '-0'
        return "0".to_string();
    }
    if x == (x as i32) as f32 {
        return (x as i32).to_string();
    }
    let result = format!("{x:.3}");
    // Remove trailing 0s and then trailing '.' if it exists.
    // Note: this assumes `result` is a well-formatted f32, and always
    // contains a '.' - otherwise '1000' would become '1'...
    result.trim_end_matches('0').trim_end_matches('.').into()
}

/// Parse a string to an f32
pub fn parse_float(s: impl AsRef<str>) -> Result<f32> {
    let s = s.as_ref();
    s.trim()
        .parse::<f32>()
        .map_err(|_| Error::ParseFloat(s.into()))
}

/// Parse a string to an integer
pub fn parse_int<N: FromStr<Err = ParseIntError>>(s: impl AsRef<str>) -> Result<N> {
    let s = s.as_ref();
    s.trim().parse::<N>().map_err(|_| Error::ParseInt(s.into()))
}

/// Parse a string to a bool
pub fn parse_bool(s: impl AsRef<str>) -> Result<bool> {
    let s = s.as_ref();
    s.trim()
        .parse::<bool>()
        .map_err(|_| Error::ParseBool(s.into()))
}

/// Parse a string such as "32.5mm" into a value (32.5) and unit ("mm")
pub fn split_unit(s: &str) -> Result<(f32, String)> {
    let mut value = String::new();
    let mut unit = String::new();
    let mut got_value = false;
    for ch in s.trim().chars() {
        if ch.is_ascii_digit() || ch == '.' || ch == '-' {
            if got_value {
                return Err(Error::Parse(format!(
                    "invalid character in numeric value: '{ch}'"
                )));
            }
            value.push(ch);
        } else {
            if value.is_empty() {
                return Err(Error::Parse(format!(
                    "'{s}' does not start with numeric value"
                )));
            }
            got_value = true;
            unit.push(ch);
        }
    }
    Ok((parse_float(&value)?, unit))
}

/// Returns iterator over whitespace-or-comma separated values
pub fn attr_split(input: &str) -> impl Iterator<Item = String> + '_ {
    input
        .split_whitespace()
        .flat_map(|v| v.split(','))
        .filter(|&v| !v.is_empty())
        .map(|v| v.to_string())
}

/// Returns iterator *cycling* over whitespace-or-comma separated values,
/// keeping `[...]` layout unions intact.
pub fn attr_split_cycle(input: &str) -> impl Iterator<Item = String> + '_ {
    let x: Vec<String> = layoutref_split(input).collect();
    x.into_iter().cycle()
}

pub fn split_compound_attr(value: &str) -> (String, String) {
    // wh="10" -> width="10", height="10"
    // wh="10 20" -> width="10", height="20"
    // wh="#thing" -> width="#thing", height="#thing"
    // wh="#thing 50%" -> width="#thing 50%", height="#thing 50%"
    // wh="#thing 10 20" -> width="#thing 10", height="#thing 20"
    // TODO: because ELREF_NEXT is (currently) '+' and SVG numbers
    // may start with a '+', we need to ensure we don't inadvertently
    // consider '+10' as an elref.
    // "starts with '+' and second char is not digit or doesn't exist"
    let is_elref_next = value.starts_with(ELREF_NEXT)
        && value
            .chars()
            .nth(1)
            .map(|c| !c.is_ascii_digit())
            .unwrap_or(true);
    if value.starts_with([ELREF_ID_PREFIX, ELREF_PREVIOUS, LAYOUT_UNION_START]) || is_elref_next {
        let (prefix, rest) = value.split_at(layoutref_token_len(value));
        if let Some(remain) = rest.strip_prefix(char::is_whitespace) {
            let mut parts = attr_split_cycle(remain);
            let x = if let Some(dx) = parts.next() {
                format!("{prefix} {dx}")
            } else {
                prefix.to_string()
            };
            let y = if let Some(dy) = parts.next() {
                format!("{prefix} {dy}")
            } else {
                prefix.to_string()
            };
            (x, y)
        } else {
            (value.to_owned(), value.to_owned())
        }
    } else {
        let mut parts = attr_split_cycle(value);
        let x = parts.next().unwrap_or_default();
        let y = parts.next().unwrap_or_default();
        (x, y)
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn test_split_unit() {
        assert_eq!(split_unit("1.5mm").unwrap(), (1.5, "mm".to_string()));
        assert_eq!(split_unit("123in").unwrap(), (123., "in".to_string()));
        assert_eq!(split_unit("123.5").unwrap(), (123.5, "".to_string()));
        assert!(split_unit("123.5.1").is_err());
        assert!(split_unit("in").is_err());
        assert!(split_unit("123in0").is_err());
        assert!(split_unit("in0").is_err());
    }

    #[test]
    fn test_spread_attr() {
        let (w, h) = split_compound_attr("10");
        assert_eq!(w, "10");
        assert_eq!(h, "10");
        let (w, h) = split_compound_attr("10 20");
        assert_eq!(w, "10");
        assert_eq!(h, "20");
        let (w, h) = split_compound_attr("#thing");
        assert_eq!(w, "#thing");
        assert_eq!(h, "#thing");
        let (w, h) = split_compound_attr("#thing 50%");
        assert_eq!(w, "#thing 50%");
        assert_eq!(h, "#thing 50%");
        let (w, h) = split_compound_attr("#thing 10 20");
        assert_eq!(w, "#thing 10");
        assert_eq!(h, "#thing 20");

        let (x, y) = split_compound_attr("^a@tl");
        assert_eq!(x, "^a@tl");
        assert_eq!(y, "^a@tl");
        let (x, y) = split_compound_attr("^a@tl 5");
        assert_eq!(x, "^a@tl 5");
        assert_eq!(y, "^a@tl 5");
        let (x, y) = split_compound_attr("^a@tl 5 7%");
        assert_eq!(x, "^a@tl 5");
        assert_eq!(y, "^a@tl 7%");
    }

    #[test]
    fn test_split_compound_attr_union() {
        let (x, y) = split_compound_attr("[#a #b]");
        assert_eq!((x.as_str(), y.as_str()), ("[#a #b]", "[#a #b]"));
        let (x, y) = split_compound_attr("[#a #b]@r 1 2");
        assert_eq!((x.as_str(), y.as_str()), ("[#a #b]@r 1", "[#a #b]@r 2"));
        let (x, y) = split_compound_attr("2 [#a #b]");
        assert_eq!((x.as_str(), y.as_str()), ("2", "[#a #b]"));
    }

    #[test]
    fn test_fstr() {
        assert_eq!(fstr(1.0), "1");
        assert_eq!(fstr(-100.0), "-100");
        assert_eq!(fstr(1.2345678), "1.235");
        assert_eq!(fstr(-1.2345678), "-1.235");
        assert_eq!(fstr(91.0004), "91");
        // Large-ish integers (up to 24 bit mantissa) should be fine
        assert_eq!(fstr(12345678.0), "12345678");
        assert_eq!(fstr(12340000.0), "12340000");
    }

    #[test]
    fn test_strp() {
        assert_eq!(parse_float("1").ok(), Some(1.));
        assert_eq!(parse_float("100").ok(), Some(100.));
        assert_eq!(parse_float("-100").ok(), Some(-100.));
        assert_eq!(parse_float("-0.00123").ok(), Some(-0.00123));
        assert_eq!(parse_float("1234567.8").ok(), Some(1234567.8));
    }

    #[test]
    fn test_attr_split() {
        let mut parts = attr_split("0 1.5 23");
        assert_eq!(parts.next(), Some(String::from("0")));
        assert_eq!(parts.next(), Some(String::from("1.5")));
        assert_eq!(parts.next(), Some(String::from("23")));
        assert_eq!(parts.next(), None);

        let mut parts = attr_split("0, 1.5, 23");
        assert_eq!(parts.next(), Some(String::from("0")));
        assert_eq!(parts.next(), Some(String::from("1.5")));
        assert_eq!(parts.next(), Some(String::from("23")));
        assert_eq!(parts.next(), None);
    }

    #[test]
    fn test_attr_split_cycle() {
        let mut parts = attr_split_cycle("0 1.5 23");
        assert_eq!(parts.next(), Some(String::from("0")));
        assert_eq!(parts.next(), Some(String::from("1.5")));
        assert_eq!(parts.next(), Some(String::from("23")));
        assert_eq!(parts.next(), Some(String::from("0")));
        assert_eq!(parts.next(), Some(String::from("1.5")));
        assert_eq!(parts.next(), Some(String::from("23")));
        assert_eq!(parts.next(), Some(String::from("0")));
        assert_eq!(parts.next(), Some(String::from("1.5")));
        assert_eq!(parts.next(), Some(String::from("23")));
    }
}
