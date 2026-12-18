//! One-tap calendar handoff for accepted lessons.
//!
//! The app cannot sign into a coach's Google account, so it builds the same
//! event two ways: a Google Calendar link that opens pre-filled, and a
//! standard `.ics` file that Apple and Android calendars understand.

use crate::model::*;
use chrono::{Local, NaiveDate};

/// Local (floating) calendar stamp: 2026-11-27 + 15:00 -> 20261127T150000.
pub fn stamp(date: &str, minutes: u32) -> Option<String> {
    parse_date(date)?;
    Some(format!(
        "{}T{:02}{:02}00",
        date.replace('-', ""),
        (minutes / 60) % 24,
        minutes % 60
    ))
}

fn title(data: &AppData, booking: &Booking) -> String {
    let coach = data.coach(&booking.coach_id);
    let sport = coach.map(|c| c.sport.as_str()).unwrap_or("sports");
    let who = if booking.child.trim().is_empty() {
        booking.parent.trim().to_string()
    } else {
        booking.child.trim().to_string()
    };
    if who.is_empty() {
        format!("Private {} lesson", sport)
    } else {
        format!("Private {} lesson — {}", sport, who)
    }
}

fn when_text(slot: &Slot) -> String {
    let day = parse_date(&slot.date)
        .map(fmt_day_long)
        .unwrap_or_else(|| slot.date.clone());
    format!(
        "{} · {} – {}",
        day,
        fmt_time(slot.start),
        fmt_time(slot.start + slot.duration)
    )
}

fn details(data: &AppData, booking: &Booking, slot: &Slot) -> String {
    let coach = data.coach(&booking.coach_id);
    let mut lines = Vec::new();
    if !booking.child.trim().is_empty() {
        lines.push(format!("Player: {}", booking.child.trim()));
    }
    if !booking.parent.trim().is_empty() {
        lines.push(format!("Parent: {}", booking.parent.trim()));
    }
    if let Some(c) = coach {
        lines.push(format!("Coach: {}", c.name));
        if !c.phone.trim().is_empty() {
            lines.push(format!("Coach phone: {}", c.phone));
        }
    }
    if slot.price_cents > 0 {
        lines.push(format!("Lesson fee: {}", fmt_money(slot.price_cents)));
    }
    lines.push(String::new());
    lines.push("Booked with FirstServe. First come, first served.".to_string());
    lines.join("\n")
}

fn location(data: &AppData, booking: &Booking, slot: &Slot) -> String {
    if !slot.location.trim().is_empty() {
        return slot.location.trim().to_string();
    }
    data.coach(&booking.coach_id)
        .map(|c| c.venue.clone())
        .unwrap_or_default()
}

/// Google Calendar's "create event" page, pre-filled and ready to save.
pub fn google_url(data: &AppData, booking: &Booking) -> Option<String> {
    let slot = data.slot(&booking.slot_id)?;
    let start = stamp(&slot.date, slot.start)?;
    let end = stamp(&slot.date, slot.start + slot.duration)?;
    Some(format!(
        "https://calendar.google.com/calendar/render?action=TEMPLATE&text={}&dates={}/{}&details={}&location={}&sf=true&output=xml",
        crate::server::url_encode(&title(data, booking)),
        start,
        end,
        crate::server::url_encode(&details(data, booking, slot)),
        crate::server::url_encode(&location(data, booking, slot)),
    ))
}

fn ics_escape(input: &str) -> String {
    input
        .replace('\\', "\\\\")
        .replace(';', "\\;")
        .replace(',', "\\,")
        .replace("\r\n", "\\n")
        .replace('\n', "\\n")
}

/// Fold a content line at 73 characters so calendar apps read long text.
fn fold(line: &str) -> String {
    if line.chars().count() <= 73 {
        return line.to_string();
    }
    let mut out = String::new();
    let mut count = 0;
    for ch in line.chars() {
        if count == 73 {
            out.push_str("\r\n ");
            count = 1;
        } else {
            count += 1;
        }
        out.push(ch);
    }
    out
}

/// A downloadable calendar file for Apple Calendar and Android.
pub fn ics(data: &AppData, booking: &Booking) -> Option<String> {
    let slot = data.slot(&booking.slot_id)?;
    let start = stamp(&slot.date, slot.start)?;
    let end = stamp(&slot.date, slot.start + slot.duration)?;
    let now = Local::now().format("%Y%m%dT%H%M%SZ").to_string();
    let mut lines = vec![
        "BEGIN:VCALENDAR".to_string(),
        "VERSION:2.0".to_string(),
        "PRODID:-//FirstServe//Lesson Booking//EN".to_string(),
        "CALSCALE:GREGORIAN".to_string(),
        "METHOD:PUBLISH".to_string(),
        "BEGIN:VEVENT".to_string(),
        format!("UID:firstserve-{}@localhost", booking.id),
        format!("DTSTAMP:{}", now),
        format!("DTSTART:{}", start),
        format!("DTEND:{}", end),
        format!("SUMMARY:{}", ics_escape(&title(data, booking))),
        format!("DESCRIPTION:{}", ics_escape(&details(data, booking, slot))),
        format!("LOCATION:{}", ics_escape(&location(data, booking, slot))),
        "STATUS:CONFIRMED".to_string(),
        "TRANSP:OPAQUE".to_string(),
        "BEGIN:VALARM".to_string(),
        "TRIGGER:-PT60M".to_string(),
        "ACTION:DISPLAY".to_string(),
        "DESCRIPTION:Lesson reminder".to_string(),
        "END:VALARM".to_string(),
        "END:VEVENT".to_string(),
        "END:VCALENDAR".to_string(),
    ];
    let body: Vec<String> = lines.drain(..).map(|l| fold(&l)).collect();
    Some(format!("{}\r\n", body.join("\r\n")))
}

/// A safe file name such as firstserve-lesson-2026-11-27.ics.
pub fn file_name(booking: &Booking, slot: &Slot) -> String {
    let day = NaiveDate::parse_from_str(&slot.date, "%Y-%m-%d")
        .map(|d| d.format("%Y-%m-%d").to_string())
        .unwrap_or_else(|_| slot.date.clone());
    format!("firstserve-lesson-{}-{}.ics", day, booking.id)
}

/// The friendly one-line summary used in the app and on the phone page.
pub fn when_line(slot: &Slot) -> String {
    when_text(slot)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn first_confirmed() -> (AppData, Booking) {
        let data = seed();
        let booking = data
            .bookings
            .iter()
            .find(|b| !b.is_pending())
            .cloned()
            .expect("seed has an accepted lesson");
        (data, booking)
    }

    #[test]
    fn a_lesson_becomes_a_google_calendar_link() {
        let (data, booking) = first_confirmed();
        let url = google_url(&data, &booking).expect("link");
        assert!(url.starts_with("https://calendar.google.com/calendar/render?action=TEMPLATE"));
        assert!(url.contains("dates="));
        assert!(url.contains("Private%20Tennis%20lesson") || url.contains("Private%20Basketball%20lesson"));
    }

    #[test]
    fn a_lesson_becomes_a_valid_calendar_file() {
        let (data, booking) = first_confirmed();
        let ics = ics(&data, &booking).expect("file");
        assert!(ics.starts_with("BEGIN:VCALENDAR"));
        assert!(ics.contains("BEGIN:VEVENT"));
        assert!(ics.contains("DTSTART:"));
        assert!(ics.contains("END:VCALENDAR"));
        let start = ics
            .lines()
            .find(|l| l.starts_with("DTSTART:"))
            .expect("start line");
        assert_eq!(start.trim_start_matches("DTSTART:").len(), 15);
    }

    #[test]
    fn long_text_is_folded_and_commas_are_escaped() {
        assert!(fold(&"x".repeat(160)).contains("\r\n "));
        assert_eq!(ics_escape("Riverside Gym, Court 2"), "Riverside Gym\\, Court 2");
    }
}
