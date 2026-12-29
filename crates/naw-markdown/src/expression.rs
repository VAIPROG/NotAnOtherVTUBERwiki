//! Bounded arithmetic for MediaWiki parser functions. No scripting or lookups.
use std::cmp::Ordering;

pub(super) fn evaluate(input: &str) -> Option<f64> {
    if input.len() > 2048 || !input.is_ascii() {
        return None;
    }
    let mut parser = Parser(input.trim());
    let value = parser.expression(0, 0)?;
    parser.0.trim().is_empty().then_some(value)
}

struct Parser<'a>(&'a str);

impl Parser<'_> {
    fn take(&mut self, token: &str) -> bool {
        self.0 = self.0.trim_start();
        if let Some(rest) = self.0.strip_prefix(token) {
            self.0 = rest;
            true
        } else {
            false
        }
    }

    fn number(&mut self) -> Option<f64> {
        let len = self
            .0
            .bytes()
            .take_while(|b| b.is_ascii_digit() || *b == b'.')
            .count();
        let (num, rest) = self.0.split_at(len);
        self.0 = rest;
        num.parse::<f64>().ok().filter(|v| v.is_finite())
    }

    // Precedence climbing keeps flat sums iterative. Bound recursion separately.
    fn expression(&mut self, min: u8, depth: u8) -> Option<f64> {
        if depth >= 32 {
            return None;
        }
        let mut left = if self.take("(") {
            let value = self.expression(0, depth + 1)?;
            if !self.take(")") {
                return None;
            }
            value
        } else if self.take("-") {
            -self.expression(4, depth + 1)?
        } else if self.take("+") {
            self.expression(4, depth + 1)?
        } else {
            self.number()?
        };
        const OPS: &[(&str, u8)] = &[
            ("<=", 1),
            (">=", 1),
            ("<>", 1),
            ("!=", 1),
            ("=", 1),
            ("<", 1),
            (">", 1),
            ("+", 2),
            ("-", 2),
            ("*", 3),
            ("/", 3),
        ];
        while let Some(&(op, prec)) = OPS.iter().find(|(op, p)| *p >= min && self.take(op)) {
            left = apply(op, left, self.expression(prec + 1, depth + 1)?)?;
        }
        Some(left)
    }
}

fn apply(op: &str, a: f64, b: f64) -> Option<f64> {
    let result = match op {
        "+" => a + b,
        "-" => a - b,
        "*" => a * b,
        "/" => a / b,
        "=" => f64::from(a.partial_cmp(&b) == Some(Ordering::Equal)),
        "<>" | "!=" => f64::from(a.partial_cmp(&b) != Some(Ordering::Equal)),
        "<" => f64::from(a < b),
        ">" => f64::from(a > b),
        "<=" => f64::from(a <= b),
        ">=" => f64::from(a >= b),
        _ => return None,
    };
    result.is_finite().then_some(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn precedence_and_comparisons() {
        for (input, want) in [
            ("10-2*3", 4.),
            ("8/4/2", 1.),
            ("-(2+3)*.5", -2.5),
            ("1<>2", 1.),
            ("2>=3", 0.),
            ("5=1+4", 1.),
            ("1+2 <= 4", 1.),
        ] {
            assert_eq!(evaluate(input), Some(want), "{input}");
        }
    }

    #[test]
    fn malformed_or_over_budget() {
        for bad in [
            "", "1/0", "0/0", "1 +", "2()", "(4", "1 2", "0.0.1", "NaN", "x", "é", "3!", "2|3",
        ] {
            assert_eq!(evaluate(bad), None, "{bad}");
        }
        assert!(evaluate(&format!("{}1", "-".repeat(60))).is_none());
        assert!(evaluate(&"0".repeat(2049)).is_none());
    }
}
