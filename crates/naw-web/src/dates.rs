//! Shared presentation formats. Keep database instants in UTC and preserve
//! the RFC 3339 wire format of public API dates and pagination cursors.
use time::{OffsetDateTime, format_description::well_known::Rfc3339, macros::format_description};

pub fn rfc3339(at: OffsetDateTime) -> String {
    at.format(&Rfc3339).expect("RFC 3339 timestamp")
}

pub fn clock(at: OffsetDateTime) -> String {
    at.format(format_description!("[hour]:[minute]"))
        .expect("known date format")
}

pub fn stamp(at: OffsetDateTime) -> String {
    at.format(format_description!(
        "[year]-[month]-[day] [hour]:[minute] UTC"
    ))
    .expect("known date format")
}

pub fn precise(at: OffsetDateTime) -> String {
    at.format(format_description!(
        "[year]-[month]-[day] [hour]:[minute]:[second] UTC"
    ))
    .expect("known date format")
}

pub fn minute(at: OffsetDateTime) -> String {
    at.format(format_description!("[year]-[month]-[day] [hour]:[minute]"))
        .expect("known date format")
}

pub fn hour(at: OffsetDateTime) -> String {
    at.format(format_description!("[day].[month] [hour]:00"))
        .expect("known date format")
}

pub fn short(at: OffsetDateTime) -> String {
    at.format(format_description!("[day].[month] [hour]:[minute] UTC"))
        .expect("known date format")
}

pub fn short_precise(at: OffsetDateTime) -> String {
    at.format(format_description!(
        "[day].[month] [hour]:[minute]:[second] UTC"
    ))
    .expect("known date format")
}
