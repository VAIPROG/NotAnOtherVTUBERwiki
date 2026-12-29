//! A bounded UTC subset of MediaWiki date formatting.
use chrono::{DateTime, Datelike, NaiveDate, NaiveDateTime, Utc};

pub(crate) fn magic(word: &str) -> Option<&'static str> {
    let key = word
        .strip_prefix("CURRENT")
        .or_else(|| word.strip_prefix("LOCAL"))?;
    Some(match key {
        "YEAR" => "Y",
        "MONTH" => "m",
        "MONTH1" => "n",
        "MONTHNAME" => "F",
        "MONTHNAMEGEN" => "xg",
        "MONTHABBREV" => "M",
        "DAY" => "j",
        "DAY2" => "d",
        "DAYNAME" => "l",
        "DOW" => "w",
        "WEEK" => "W",
        "TIME" => "H:i",
        "HOUR" => "H",
        "TIMESTAMP" => "YmdHis",
        _ => return None,
    })
}

pub(crate) fn resolve(input: &str, clock: &mut Option<DateTime<Utc>>) -> Option<DateTime<Utc>> {
    if input.len() > 80 {
        return None;
    }
    if let Some(date) = parse(input) {
        return Some(date);
    }
    let mut now = || *clock.get_or_insert_with(Utc::now);
    let lower = input.to_ascii_lowercase();
    match lower.as_str() {
        "" | "now" => Some(now()),
        "today" | "tomorrow" | "yesterday" => {
            let day = now().date_naive();
            let date = match lower.as_str() {
                "tomorrow" => day.succ_opt()?,
                "yesterday" => day.pred_opt()?,
                _ => day,
            };
            Some(date.and_hms_opt(0, 0, 0)?.and_utc())
        }
        _ => {
            let (base, offset) = match lower.rfind(['+', '-']) {
                Some(i) => lower.split_at(i),
                None => return None,
            };
            let (count, unit) = offset.split_once(' ')?;
            let n = count.parse::<i64>().ok()?;
            let delta = match unit.trim() {
                "second" | "seconds" => chrono::TimeDelta::try_seconds(n)?,
                "minute" | "minutes" => chrono::TimeDelta::try_minutes(n)?,
                "hour" | "hours" => chrono::TimeDelta::try_hours(n)?,
                "day" | "days" => chrono::TimeDelta::try_days(n)?,
                "week" | "weeks" => chrono::TimeDelta::try_weeks(n)?,
                _ => return None,
            };
            let date = match base.trim() {
                "" | "now" => now(),
                other => parse(other)?,
            };
            date.checked_add_signed(delta)
        }
    }
}

fn parse(input: &str) -> Option<DateTime<Utc>> {
    if let Some(epoch) = input.strip_prefix('@') {
        return DateTime::from_timestamp(epoch.parse().ok()?, 0);
    }
    if let Ok(date) = DateTime::parse_from_rfc3339(input) {
        return Some(date.with_timezone(&Utc));
    }
    for fmt in ["%Y-%m-%d %H:%M:%S", "%Y-%m-%d %H:%M", "%Y%m%d%H%M%S"] {
        if let Ok(date) = NaiveDateTime::parse_from_str(input, fmt) {
            return Some(date.and_utc());
        }
    }
    NaiveDate::parse_from_str(input, "%Y-%m-%d")
        .ok()?
        .and_hms_opt(0, 0, 0)
        .map(|d| d.and_utc())
}

pub(crate) fn format(date: DateTime<Utc>, pattern: &str, lang: &str) -> Option<String> {
    if pattern.len() > 128 || !(1..=9999).contains(&date.year()) {
        return None;
    }
    let ru = match lang.split('-').next()? {
        "ru" => true,
        "en" => false,
        _ => return None,
    };
    let month = date.month0() as usize;
    let weekday = date.weekday().num_days_from_monday() as usize;
    let mut out = String::new();
    let mut chars = pattern.chars().peekable();
    let mut quoted = false;
    while let Some(c) = chars.next() {
        if c == '\\' {
            out.push(chars.next()?);
            continue;
        }
        if c == '"' {
            quoted = !quoted;
            continue;
        }
        if quoted {
            out.push(c);
            continue;
        }
        let token = match c {
            'x' if chars.peek() == Some(&'g') => {
                chars.next();
                if !ru {
                    out.push_str(&date.format("%B").to_string());
                    continue;
                }
                out.push_str(
                    [
                        "января",
                        "февраля",
                        "марта",
                        "апреля",
                        "мая",
                        "июня",
                        "июля",
                        "августа",
                        "сентября",
                        "октября",
                        "ноября",
                        "декабря",
                    ][month],
                );
                continue;
            }
            _ => c,
        };
        let fmt = match token {
            'Y' => "%Y",
            'y' => "%y",
            'o' => "%G",
            'W' => "%V",
            'm' => "%m",
            'n' => "%-m",
            'd' => "%d",
            'j' => "%-d",
            'N' => "%u",
            'w' => "%w",
            'H' => "%H",
            'G' => "%-H",
            'g' => "%-I",
            'h' => "%I",
            'i' => "%M",
            's' => "%S",
            'a' => "%P",
            'A' => "%p",
            'U' => "%s",
            'c' => "%Y-%m-%dT%H:%M:%S+00:00",
            'O' => "%z",
            'P' => "%:z",
            'F' if !ru => "%B",
            'M' if !ru => "%b",
            'l' if !ru => "%A",
            'D' if !ru => "%a",
            _ => {
                let literal = match token {
                    'F' => [
                        "январь",
                        "февраль",
                        "март",
                        "апрель",
                        "май",
                        "июнь",
                        "июль",
                        "август",
                        "сентябрь",
                        "октябрь",
                        "ноябрь",
                        "декабрь",
                    ][month],
                    'M' => [
                        "янв", "фев", "мар", "апр", "май", "июн", "июл", "авг", "сен", "окт",
                        "ноя", "дек",
                    ][month],
                    'l' => [
                        "понедельник",
                        "вторник",
                        "среда",
                        "четверг",
                        "пятница",
                        "суббота",
                        "воскресенье",
                    ][weekday],
                    'D' => ["пн", "вт", "ср", "чт", "пт", "сб", "вс"][weekday],
                    'T' => "UTC",
                    _ => {
                        out.push(c);
                        continue;
                    }
                };
                out.push_str(literal);
                continue;
            }
        };
        out.push_str(&date.format(fmt).to_string());
    }
    (!quoted).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_dates_use_one_utc_clock_and_checked_math() {
        let mut clock = parse("2024-02-28 23:30");
        for (input, expected) in [
            ("tomorrow", "2024-02-29 00:00"),
            ("+1 hour", "2024-02-29 00:30"),
            ("2024-03-01 -1 day", "2024-02-29 00:00"),
        ] {
            let date = resolve(input, &mut clock).expect("date");
            assert_eq!(format(date, "Y-m-d H:i", "en").as_deref(), Some(expected));
        }
        assert!(resolve("+9223372036854775807 weeks", &mut clock).is_none());
        assert!(resolve("2024-02-30", &mut clock).is_none());
        let mut fixed = None;
        let d = resolve("20240229010203", &mut fixed).expect("compact");
        assert!(fixed.is_none());
        assert_eq!(
            format(d, r#"Y-m-d"T"H:i:sP"#, "en").as_deref(),
            Some("2024-02-29T01:02:03+00:00")
        );
    }
}
