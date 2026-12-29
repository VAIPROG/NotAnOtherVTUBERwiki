//! Decimal strings stay strings, including long identifiers and trailing zeroes.
pub(super) fn format(input: &str, mode: &str, lang: &str) -> Option<String> {
    if input.len() > 256 || input.is_empty() {
        return None;
    }
    let ru = lang.split('-').next() == Some("ru");
    let (group, point) = if ru { ('\u{a0}', ',') } else { (',', '.') };
    let reverse = mode.eq_ignore_ascii_case("R");
    let plain = mode.eq_ignore_ascii_case("NOSEP");
    if !(mode.is_empty() || reverse || plain) {
        return None;
    }
    let (sign, body) = if input.starts_with(['-', '+']) {
        input.split_at(1)
    } else {
        ("", input)
    };
    let (whole, fraction) = match body.split_once(if reverse { point } else { '.' }) {
        Some((whole, frac)) if digits(frac) => (whole, Some(frac)),
        Some(_) => return None,
        None => (body, None),
    };
    let mut out = sign.to_owned();
    if reverse {
        let mut groups = whole.split(|c| c == group || (ru && matches!(c, ' ' | '\u{202f}')));
        let first = groups.next()?;
        if !digits(first) {
            return None;
        }
        out.push_str(first);
        for part in groups {
            if first.len() > 3 || part.len() != 3 || !digits(part) {
                return None;
            }
            out.push_str(part);
        }
    } else {
        if !digits(whole) {
            return None;
        }
        for (i, c) in whole.chars().enumerate() {
            if !plain && i > 0 && (whole.len() - i).is_multiple_of(3) {
                out.push(group);
            }
            out.push(c);
        }
    }
    if let Some(frac) = fraction {
        out.push(if reverse { '.' } else { point });
        out.push_str(frac);
    }
    Some(out)
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn decimals_round_trip_without_float_rounding() {
        for lang in ["ru", "en"] {
            let raw = "-12345678901234567890.050";
            let shown = format(raw, "", lang).expect("number");
            assert_eq!(format(&shown, "R", lang).as_deref(), Some(raw));
        }
        assert_eq!(format("1234.00", "NOSEP", "ru").as_deref(), Some("1234,00"));
        assert_eq!(format("12 345,6", "R", "ru").as_deref(), Some("12345.6"));
        for bad in ["NaN", "1,23", "-", "1.2.3", "1,2345", "1e100"] {
            assert!(format(bad, "R", "en").is_none());
        }
    }
}
