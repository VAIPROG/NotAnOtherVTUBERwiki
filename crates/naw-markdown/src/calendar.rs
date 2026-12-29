//! A bounded UTC subset of MediaWiki date formatting.
use time::{
    Date, Duration, OffsetDateTime, PrimitiveDateTime, UtcOffset,
    format_description::well_known::Rfc3339, macros::format_description,
};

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

pub(crate) fn resolve(input: &str, clock: &mut Option<OffsetDateTime>) -> Option<OffsetDateTime> {
    // SQLx enables time's large-dates feature. The wiki supports four-digit
    // years even when a dependency enables a wider range.
    resolve_inner(input, clock).filter(|at| (1..=9999).contains(&at.year()))
}

fn resolve_inner(input: &str, clock: &mut Option<OffsetDateTime>) -> Option<OffsetDateTime> {
    if input.len() > 80 {
        return None;
    }
    if let Some(date) = parse(input) {
        return Some(date);
    }
    let mut now = || *clock.get_or_insert_with(OffsetDateTime::now_utc);
    let lower = input.to_ascii_lowercase();
    match lower.as_str() {
        "" | "now" => Some(now()),
        "today" | "tomorrow" | "yesterday" => {
            let day = now().date();
            let date = match lower.as_str() {
                "tomorrow" => day.next_day()?,
                "yesterday" => day.previous_day()?,
                _ => day,
            };
            Some(date.midnight().assume_utc())
        }
        _ => {
            let (base, offset) = lower.split_at(lower.rfind(['+', '-'])?);
            let (count, unit) = offset.split_once(' ')?;
            let n = count.parse::<i64>().ok()?;
            let seconds = match unit.trim() {
                "second" | "seconds" => 1,
                "minute" | "minutes" => 60,
                "hour" | "hours" => 3600,
                "day" | "days" => 86400,
                "week" | "weeks" => 604800,
                _ => return None,
            };
            let date = match base.trim() {
                "" | "now" => now(),
                other => parse(other)?,
            };
            date.checked_add(Duration::seconds(n.checked_mul(seconds)?))
        }
    }
}

fn parse(input: &str) -> Option<OffsetDateTime> {
    if let Some(epoch) = input.strip_prefix('@') {
        return OffsetDateTime::from_unix_timestamp(epoch.parse().ok()?).ok();
    }
    if let Ok(date) = OffsetDateTime::parse(input, &Rfc3339) {
        return date.checked_to_offset(UtcOffset::UTC);
    }
    for fmt in [
        format_description!("[year]-[month]-[day] [hour]:[minute]:[second]"),
        format_description!("[year]-[month]-[day] [hour]:[minute]"),
        format_description!("[year][month][day][hour][minute][second]"),
    ] {
        if let Ok(date) = PrimitiveDateTime::parse(input, fmt) {
            return Some(date.assume_utc());
        }
    }
    Some(
        Date::parse(input, format_description!("[year]-[month]-[day]"))
            .ok()?
            .midnight()
            .assume_utc(),
    )
}

pub(crate) fn format(date: OffsetDateTime, pattern: &str, lang: &str) -> Option<String> {
    if pattern.len() > 128 || !(1..=9999).contains(&date.year()) {
        return None;
    }
    let ru = match lang.split('-').next()? {
        "ru" => true,
        "en" => false,
        _ => return None,
    };
    let month = date.month() as usize - 1;
    let weekday = date.weekday().number_days_from_monday() as usize;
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
                    out.push_str(&date.month().to_string());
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
        let hour12 = (date.hour() + 11) % 12 + 1;
        let part = match token {
            'Y' => format!("{:04}", date.year()),
            'y' => format!("{:02}", date.year() % 100),
            'o' => format!("{:04}", date.to_iso_week_date().0),
            'W' => format!("{:02}", date.iso_week()),
            'm' => format!("{:02}", month + 1),
            'n' => (month + 1).to_string(),
            'd' => format!("{:02}", date.day()),
            'j' => date.day().to_string(),
            'N' => (weekday + 1).to_string(),
            'w' => date.weekday().number_days_from_sunday().to_string(),
            'H' => format!("{:02}", date.hour()),
            'G' => date.hour().to_string(),
            'g' => hour12.to_string(),
            'h' => format!("{hour12:02}"),
            'i' => format!("{:02}", date.minute()),
            's' => format!("{:02}", date.second()),
            'a' => if date.hour() < 12 { "am" } else { "pm" }.to_owned(),
            'A' => if date.hour() < 12 { "AM" } else { "PM" }.to_owned(),
            'U' => date.unix_timestamp().to_string(),
            'c' => date
                .format(format_description!(
                    "[year]-[month]-[day]T[hour]:[minute]:[second]+00:00"
                ))
                .ok()?,
            'O' => "+0000".to_owned(),
            'P' => "+00:00".to_owned(),
            'F' if !ru => date.month().to_string(),
            'M' if !ru => date.month().to_string()[..3].to_owned(),
            'l' if !ru => date.weekday().to_string(),
            'D' if !ru => date.weekday().to_string()[..3].to_owned(),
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
        out.push_str(&part);
    }
    (!quoted).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utc_conversion_keeps_iso_week_and_clock_boundaries() {
        let date = parse("2021-01-01T01:00:00+01:00").unwrap();
        assert_eq!(
            format(date, "o-W N w h:i A g a O P", "en").as_deref(),
            Some("2020-53 5 5 12:00 AM 12 am +0000 +00:00")
        );
        assert_eq!(
            format(date, "D M l F", "en").as_deref(),
            Some("Fri Jan Friday January")
        );
        assert_eq!(
            format(date, "j xg Y", "ru").as_deref(),
            Some("1 января 2021")
        );
        assert!(resolve("9999-12-31 +1 day", &mut None).is_none());
    }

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
