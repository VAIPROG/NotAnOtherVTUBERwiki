//! Plain-text helpers for installations without custom JavaScript modules.
use super::Call;
use naw_core::html::escape;
use time::Date;

fn day(value: &str) -> Option<Date> {
    let date = Date::parse(
        value.trim(),
        time::macros::format_description!("[year]-[month]-[day]"),
    )
    .ok()?;
    (1..=9999).contains(&date.year()).then_some(date)
}

fn years(start: Date, end: Date) -> Option<i32> {
    if start > end {
        return None;
    }
    // A February 29 anniversary in a non-leap year falls on March 1.
    Some(
        end.year()
            - start.year()
            - i32::from((end.month(), end.day()) < (start.month(), start.day())),
    )
}

fn plain(value: &str) -> String {
    escape(&value.split_whitespace().collect::<Vec<_>>().join(" "))
}

fn card(title: &str, body: &str, label: &str) -> Option<String> {
    if title.trim().is_empty() || body.trim().is_empty() {
        return None;
    }
    let label = if label.trim().is_empty() {
        String::new()
    } else {
        format!("<small>{}</small>", plain(label))
    };
    Some(format!(
        "\n<div class=\"wiki-card\">{label}<p><strong>{}</strong></p><p>{}</p></div>\n",
        plain(title),
        plain(body)
    ))
}

fn calendar(events: &str, month: Option<&str>, title: &str) -> Option<String> {
    let filter = match month {
        Some(v) => Some(day(&format!("{v}-01"))?),
        None => None,
    };
    let mut items = Vec::new();
    for line in events.lines().filter(|line| !line.trim().is_empty()) {
        let (when, what) = line.split_once('|')?;
        let date = day(when)?;
        if what.trim().is_empty() {
            return None;
        }
        if filter.is_none_or(|m| (m.year(), m.month()) == (date.year(), date.month())) {
            items.push((date, plain(what)));
        }
    }
    items.sort_by_key(|item| item.0);
    let mut out = String::from("\n<div class=\"wiki-card\">");
    if !title.is_empty() {
        out.push_str(&format!("<strong>{}</strong>", plain(title)));
    }
    out.push_str("<ul>");
    for (date, event) in items {
        out.push_str(&format!("<li><strong>{date}</strong> · {event}</li>"));
    }
    out.push_str("</ul></div>\n");
    Some(out)
}

pub(super) fn render(call: &Call, today: &str) -> Option<Result<String, ()>> {
    let get = |key: &str| {
        call.args
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    };
    let keys = |allowed: &[&str]| call.args.iter().all(|(k, _)| allowed.contains(&k.as_str()));
    let result = match (call.module.as_str(), call.function.as_str()) {
        ("card", "show") if keys(&["title", "body", "label"]) => card(
            get("title").unwrap_or_default(),
            get("body").unwrap_or_default(),
            get("label").unwrap_or_default(),
        ),
        ("calendar", "events") if keys(&["events", "month", "title"]) => get("events")
            .and_then(|events| calendar(events, get("month"), get("title").unwrap_or_default())),
        ("age", "years") if keys(&["date", "as_of"]) => get("date")
            .and_then(day)
            .and_then(|d| years(d, day(get("as_of").unwrap_or(today))?))
            .map(|n| n.to_string()),
        ("card", "show") | ("calendar", "events") | ("age", "years") => None,
        _ => return None,
    };
    Some(result.ok_or(()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn age_counts_completed_anniversaries() {
        let start = day("2000-02-29").expect("leap day");
        for (end, want) in [
            ("2023-02-28", Some(22)),
            ("2023-03-01", Some(23)),
            ("2024-02-29", Some(24)),
            ("1999-01-01", None),
        ] {
            assert_eq!(years(start, day(end).expect("date")), want);
        }
    }
    #[test]
    fn events_are_sorted_stable_filtered_and_escaped() {
        let output = calendar(
            "2024-02-29 | end\n2024-03-01 | hidden\n2024-02-01 | <x>\n2024-02-01 | next",
            Some("2024-02"),
            "Dates",
        )
        .expect("calendar");
        assert!(!output.contains("hidden"));
        assert!(
            output.find("&lt;x&gt;").expect("escaped") < output.find("next").expect("same day")
        );
        assert!(output.find("next").expect("first") < output.find("end").expect("last"));
        assert!(calendar("2023-02-29 | invalid", None, "").is_none());
        let html = naw_markdown::render_html(&card("<script>", "body", "tag").expect("card"));
        assert!(
            html.contains("wiki-card") && html.contains("&lt;script&gt;"),
            "{html}"
        );
    }
}
