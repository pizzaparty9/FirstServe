//! Spreadsheet in, spreadsheet out.
//!
//! Staff send payroll hours and attendance reports to the office as CSV, and
//! bring existing classes, rosters and lessons in from Excel or Google Sheets.
//! Everything here works on plain [`AppData`], so the screens only have to call
//! one function and show the result. Imports are always parsed into a preview
//! first: a row is only written when it is valid and not already in the app.

use crate::model::*;
use chrono::{DateTime, Duration, Local, NaiveDate};
use std::collections::{HashMap, HashSet};

/// Header row for the classes and rosters spreadsheet. `venue` is optional and
/// sits last; when it is blank the class uses the coach's usual venue.
/// `calendar_year` is optional too and is only a label: every class repeats on
/// its weekdays with no start or end date.
pub const CLASS_HEADERS: [&str; 8] = [
    "class_name",
    "coach",
    "days_of_week",
    "start_time",
    "end_time",
    "calendar_year",
    "students",
    "venue",
];

/// Header row for the private lessons spreadsheet.
pub const LESSON_HEADERS: [&str; 10] = [
    "date",
    "start_time",
    "end_time",
    "coach",
    "player_name",
    "contact",
    "status",
    "paid",
    "attendance",
    "note",
];

// ---------------------------------------------------------------- previews

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RowLevel {
    Ready,
    Warning,
    Error,
}

/// One line of a spreadsheet, already read and checked.
#[derive(Clone, Debug)]
pub struct PreviewRow<T> {
    /// The line in the file, counting the header as line 1.
    pub line: usize,
    /// A short human description, so a coach can recognise the row.
    pub summary: String,
    /// The parsed record. None when the row cannot be imported.
    pub value: Option<T>,
    /// A note that does not stop the import, such as an ignored column.
    pub notice: Option<String>,
    /// A problem that stops this row only.
    pub error: Option<String>,
    /// True when the record is already in FirstServe (or appeared earlier in
    /// the same file). Duplicates are shown but never imported again.
    pub duplicate: bool,
}

impl<T> PreviewRow<T> {
    pub fn level(&self) -> RowLevel {
        if self.error.is_some() {
            RowLevel::Error
        } else if self.duplicate || self.notice.is_some() {
            RowLevel::Warning
        } else {
            RowLevel::Ready
        }
    }

    /// Only a completely clean, new row is written.
    pub fn can_import(&self) -> bool {
        self.value.is_some() && self.error.is_none() && !self.duplicate
    }

    pub fn message(&self) -> &str {
        if let Some(error) = &self.error {
            error
        } else if self.duplicate {
            "Already in FirstServe, so this row will be skipped"
        } else if let Some(notice) = &self.notice {
            notice
        } else {
            "Ready to import"
        }
    }
}

/// A whole parsed spreadsheet, ready to show before anything is saved.
#[derive(Clone, Debug, Default)]
pub struct ImportPreview<T> {
    /// The file the rows came from, for the heading under the list.
    pub file: String,
    /// True when the rows are the built-in example, not a real file. They can
    /// be looked at, but never written to FirstServe by accident.
    pub sample: bool,
    /// Set when the header row itself is wrong, so no row can be read.
    pub header_problem: Option<String>,
    pub rows: Vec<PreviewRow<T>>,
}

impl<T> ImportPreview<T> {
    pub fn new() -> Self {
        ImportPreview {
            file: String::new(),
            sample: false,
            header_problem: None,
            rows: Vec::new(),
        }
    }

    pub fn ready(&self) -> usize {
        if self.sample {
            return 0;
        }
        self.rows.iter().filter(|row| row.can_import()).count()
    }

    pub fn errors(&self) -> usize {
        self.rows
            .iter()
            .filter(|row| row.error.is_some())
            .count()
    }

    pub fn warnings(&self) -> usize {
        self.rows
            .iter()
            .filter(|row| row.error.is_none() && (row.duplicate || row.notice.is_some()))
            .count()
    }

    pub fn duplicates(&self) -> usize {
        self.rows.iter().filter(|row| row.duplicate).count()
    }
}

// ---------------------------------------------------------------- importing

/// One class and its roster, read from a spreadsheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClassImport {
    pub class_name: String,
    pub coach_id: String,
    pub venue: String,
    pub days: Vec<u8>,
    pub start: u32,
    pub end: u32,
    pub calendar_year: String,
    pub students: Vec<String>,
}

/// One private lesson, read from a spreadsheet.
#[derive(Clone, Debug)]
pub struct LessonImport {
    pub date: String,
    pub start: u32,
    pub duration: u32,
    pub coach_id: String,
    pub player_name: String,
    pub contact: String,
    pub status: String,
    pub paid: bool,
    pub attendance: AttendanceStatus,
    pub note: String,
}

/// Read the classes and rosters spreadsheet. Nothing is changed; every line is
/// checked and described first.
pub fn parse_classes_csv(text: &str, data: &AppData) -> ImportPreview<ClassImport> {
    let mut preview = ImportPreview::new();
    let text = strip_bom(text);
    let mut reader = csv::ReaderBuilder::new()
        .flexible(true)
        .trim(csv::Trim::All)
        .from_reader(text.as_bytes());
    let headers = match reader.headers() {
        Ok(headers) => headers.clone(),
        Err(err) => {
            preview.header_problem = Some(format!("The file could not be read: {err}"));
            return preview;
        }
    };
    let cols = columns(&headers);
    let missing: Vec<&str> = ["class_name", "days_of_week", "start_time", "end_time"]
        .into_iter()
        .filter(|name| !cols.contains_key(*name))
        .collect();
    if !missing.is_empty() {
        preview.header_problem = Some(format!(
            "This file is missing the column{} {}. Download the template to see the right header row.",
            if missing.len() == 1 { "" } else { "s" },
            missing.join(", ")
        ));
        return preview;
    }

    // Classes already in the app are duplicates, so exporting and re-importing
    // the same sheet never doubles the timetable.
    let mut seen: HashSet<String> = HashSet::new();
    for rule in &data.busy_rules {
        if rule.kind == BusyKind::Class {
            seen.insert(class_key(
                &rule.label,
                &rule.coach_id,
                rule.start,
                rule.end,
                &rule.days,
                &rule.calendar_year,
            ));
        }
    }

    for (index, result) in reader.records().enumerate() {
        let fallback_line = index + 2;
        let record = match result {
            Ok(record) => record,
            Err(err) => {
                preview.rows.push(PreviewRow {
                    line: err.position().map(|p| p.line() as usize).unwrap_or(fallback_line),
                    summary: "(unreadable line)".into(),
                    value: None,
                    notice: None,
                    error: Some(format!("This line could not be read: {err}")),
                    duplicate: false,
                });
                continue;
            }
        };
        if record.iter().all(|field| field.trim().is_empty()) {
            continue;
        }
        let line = record
            .position()
            .map(|p| p.line() as usize)
            .unwrap_or(fallback_line);

        let name = cell(&record, &cols, &["class_name", "class", "name"]);
        let coach_text = cell(&record, &cols, &["coach", "coach_name"]);
        let venue_text = cell(&record, &cols, &["venue", "location", "gym"]);
        let days_text = cell(&record, &cols, &["days_of_week", "days", "weekdays"]);
        let start_text = cell(&record, &cols, &["start_time", "start"]);
        let end_text = cell(&record, &cols, &["end_time", "end"]);
        let students_text = cell(&record, &cols, &["students", "roster"]);
        let calendar_year =
            cell(&record, &cols, &["calendar_year", "school_year", "year"]).trim().to_string();
        let start_date_text =
            cell(&record, &cols, &["start_date", "first_date", "term_start"]).trim().to_string();
        let end_date_text =
            cell(&record, &cols, &["end_date", "last_date", "term_end"]).trim().to_string();

        let mut errors: Vec<String> = Vec::new();
        let mut notices: Vec<String> = Vec::new();

        if name.is_empty() {
            errors.push("Class name is missing".into());
        }
        let (coach_id, _) = match resolve_coach(data, &coach_text) {
            Ok(pair) => pair,
            Err(why) => {
                errors.push(why);
                (String::new(), coach_text.clone())
            }
        };
        let days = match parse_days(&days_text) {
            Some(days) if !days.is_empty() => days,
            _ => {
                errors.push(format!(
                    "Days \"{}\" could not be read (use Mon, Wed, Fri)",
                    days_text
                ));
                Vec::new()
            }
        };
        let start = match parse_time_cell(&start_text) {
            Some(value) => value,
            None => {
                errors.push(format!(
                    "Start time \"{}\" could not be read (use 6:00 PM or 18:00)",
                    start_text
                ));
                0
            }
        };
        let end = match parse_time_cell(&end_text) {
            Some(value) => value,
            None => {
                errors.push(format!(
                    "End time \"{}\" could not be read (use 8:00 PM or 20:00)",
                    end_text
                ));
                0
            }
        };
        if end <= start && !start_text.is_empty() && !end_text.is_empty() {
            errors.push("End time must be after the start time".into());
        }

        // A recurring class has no start or end date. If an older sheet still
        // carries those columns they are checked, then explained in the preview
        // instead of being stored as a term the app cannot honour.
        let mut term_dates: Vec<NaiveDate> = Vec::new();
        for (label, text) in [("Start date", &start_date_text), ("End date", &end_date_text)] {
            if text.is_empty() {
                continue;
            }
            match parse_date_cell(text) {
                Some(date) => term_dates.push(date),
                None => errors.push(format!(
                    "{label} \"{text}\" could not be read (use 2026-11-02 or 11/2/2026)"
                )),
            }
        }
        if term_dates.len() == 2 {
            if term_dates[0] > term_dates[1] {
                errors.push("End date must be on or after the start date".into());
            } else {
                notices.push(
                    "This class repeats every listed weekday; the term dates are a note only"
                        .into(),
                );
            }
        } else if !term_dates.is_empty() {
            notices.push(
                "This class repeats every listed weekday; the term dates are a note only".into(),
            );
        }
        let students = split_students(&students_text);
        let venue = if !venue_text.is_empty() {
            venue_text
        } else if !coach_id.is_empty() {
            data.coach(&coach_id).map(|c| c.venue.clone()).unwrap_or_default()
        } else {
            data.coaches
                .first()
                .map(|c| c.venue.clone())
                .unwrap_or_default()
        };

        let mut duplicate = false;
        if errors.is_empty() {
            let key = class_key(&name, &coach_id, start, end, &days, &calendar_year);
            if seen.contains(&key) {
                duplicate = true;
            } else {
                seen.insert(key);
            }
        }

        let mut summary = format!(
            "{} · {} {}-{}",
            if name.is_empty() { "(no name)" } else { &name },
            days_label(&days),
            if start_text.is_empty() {
                "?".to_string()
            } else {
                fmt_time(start)
            },
            if end_text.is_empty() {
                "?".to_string()
            } else {
                fmt_time(end)
            }
        );
        if !calendar_year.is_empty() {
            summary.push_str(&format!(" · {calendar_year}"));
        }
        if !students.is_empty() {
            summary.push_str(&format!(
                " · {} student{}",
                students.len(),
                if students.len() == 1 { "" } else { "s" }
            ));
        }

        let value = if errors.is_empty() {
            Some(ClassImport {
                class_name: name,
                coach_id,
                venue,
                days,
                start,
                end,
                calendar_year,
                students,
            })
        } else {
            None
        };

        preview.rows.push(PreviewRow {
            line,
            summary,
            value,
            notice: if notices.is_empty() {
                None
            } else {
                Some(notices.join(" · "))
            },
            error: if errors.is_empty() {
                None
            } else {
                Some(errors.join(" · "))
            },
            duplicate,
        });
    }
    preview
}

/// Read the private lessons spreadsheet. Nothing is changed; every line is
/// checked and described first.
pub fn parse_lessons_csv(text: &str, data: &AppData) -> ImportPreview<LessonImport> {
    let mut preview = ImportPreview::new();
    let text = strip_bom(text);
    let mut reader = csv::ReaderBuilder::new()
        .flexible(true)
        .trim(csv::Trim::All)
        .from_reader(text.as_bytes());
    let headers = match reader.headers() {
        Ok(headers) => headers.clone(),
        Err(err) => {
            preview.header_problem = Some(format!("The file could not be read: {err}"));
            return preview;
        }
    };
    let cols = columns(&headers);
    let missing: Vec<&str> = ["date", "start_time", "end_time", "player_name"]
        .into_iter()
        .filter(|name| !cols.contains_key(*name))
        .collect();
    if !missing.is_empty() {
        preview.header_problem = Some(format!(
            "This file is missing the column{} {}. Download the template to see the right header row.",
            if missing.len() == 1 { "" } else { "s" },
            missing.join(", ")
        ));
        return preview;
    }

    let mut seen: HashSet<String> = HashSet::new();
    for slot in &data.slots {
        if slot.booking.is_some() {
            seen.insert(slot_key(&slot.coach_id, &slot.date, slot.start));
        }
    }

    for (index, result) in reader.records().enumerate() {
        let fallback_line = index + 2;
        let record = match result {
            Ok(record) => record,
            Err(err) => {
                preview.rows.push(PreviewRow {
                    line: err.position().map(|p| p.line() as usize).unwrap_or(fallback_line),
                    summary: "(unreadable line)".into(),
                    value: None,
                    notice: None,
                    error: Some(format!("This line could not be read: {err}")),
                    duplicate: false,
                });
                continue;
            }
        };
        if record.iter().all(|field| field.trim().is_empty()) {
            continue;
        }
        let line = record
            .position()
            .map(|p| p.line() as usize)
            .unwrap_or(fallback_line);

        let date_text = cell(&record, &cols, &["date", "lesson_date"]);
        let start_text = cell(&record, &cols, &["start_time", "start"]);
        let end_text = cell(&record, &cols, &["end_time", "end"]);
        let coach_text = cell(&record, &cols, &["coach", "coach_name"]);
        let player = cell(
            &record,
            &cols,
            &["player_name", "player", "parent", "parent_name", "name"],
        );
        let contact = cell(
            &record,
            &cols,
            &[
                "contact",
                "email_phone",
                "email_or_phone",
                "email_and_phone",
                "email",
                "phone",
            ],
        );
        let status_text = cell(&record, &cols, &["status"]);
        let paid_text = cell(&record, &cols, &["paid", "payment"]);
        let attendance_text = cell(&record, &cols, &["attendance", "checked_in"]);
        let note = cell(&record, &cols, &["note", "notes"]);

        let mut errors: Vec<String> = Vec::new();
        let mut notices: Vec<String> = Vec::new();

        let date = match parse_date_cell(&date_text) {
            Some(date) => Some(date),
            None => {
                errors.push(format!(
                    "Date \"{}\" could not be read (use 2026-11-05)",
                    date_text
                ));
                None
            }
        };
        let start = match parse_time_cell(&start_text) {
            Some(value) => value,
            None => {
                errors.push(format!(
                    "Start time \"{}\" could not be read (use 5:30 PM or 17:30)",
                    start_text
                ));
                0
            }
        };
        let end = match parse_time_cell(&end_text) {
            Some(value) => value,
            None => {
                errors.push(format!(
                    "End time \"{}\" could not be read (use 6:30 PM or 18:30)",
                    end_text
                ));
                0
            }
        };
        if end <= start && !start_text.is_empty() && !end_text.is_empty() {
            errors.push("End time must be after the start time".into());
        }
        if player.is_empty() {
            errors.push("Player name is missing".into());
        }
        let (coach_id, coach_name) = if coach_text.trim().is_empty() {
            errors.push("Coach is missing: every private lesson needs a coach".into());
            (String::new(), String::new())
        } else {
            match resolve_coach(data, &coach_text) {
                Ok(pair) => pair,
                Err(why) => {
                    errors.push(why);
                    (String::new(), coach_text.clone())
                }
            }
        };
        let status = match status_text.to_lowercase().as_str() {
            "" | "confirmed" | "booked" | "accepted" => "confirmed".to_string(),
            "pending" | "waiting" | "requested" => "pending".to_string(),
            "cancelled" | "canceled" => {
                errors.push("Cancelled lessons are not imported; add them by hand if needed".into());
                "confirmed".to_string()
            }
            other => {
                errors.push(format!(
                    "Status \"{}\" is not confirmed or pending",
                    other
                ));
                "confirmed".to_string()
            }
        };
        let paid = match parse_bool(&paid_text) {
            Ok(value) => value,
            Err(_) => {
                if !paid_text.is_empty() {
                    notices.push(format!("Paid \"{}\" was read as No", paid_text));
                }
                false
            }
        };
        let attendance = parse_attendance(&attendance_text).unwrap_or_else(|| {
            if !attendance_text.is_empty() {
                errors.push(format!(
                    "Attendance \"{}\" is not Present, Late, Absent, No show or Excused",
                    attendance_text
                ));
            }
            AttendanceStatus::Unmarked
        });

        let mut duplicate = false;
        if errors.is_empty() {
            if let Some(day) = date {
                let key = slot_key(&coach_id, &date_key(day), start);
                if seen.contains(&key) {
                    duplicate = true;
                } else {
                    seen.insert(key);
                }
            }
        }

        let summary = match date {
            Some(day) => format!(
                "{} · {}–{} · {} · {}",
                fmt_day_short(day),
                fmt_time(start),
                fmt_time(end),
                if player.is_empty() { "(no name)" } else { &player },
                if coach_name.is_empty() {
                    "no coach".to_string()
                } else {
                    coach_name.clone()
                }
            ),
            None => format!(
                "{} · {} · {}",
                if date_text.is_empty() { "(no date)" } else { &date_text },
                if player.is_empty() { "(no name)" } else { &player },
                start_text
            ),
        };

        let value = if errors.is_empty() {
            date.map(|day| LessonImport {
                date: date_key(day),
                start,
                duration: end.saturating_sub(start),
                coach_id,
                player_name: player,
                contact,
                status,
                paid,
                attendance,
                note,
            })
        } else {
            None
        };

        preview.rows.push(PreviewRow {
            line,
            summary,
            value,
            notice: if notices.is_empty() {
                None
            } else {
                Some(notices.join(" · "))
            },
            error: if errors.is_empty() {
                None
            } else {
                Some(errors.join(" · "))
            },
            duplicate,
        });
    }
    preview
}

/// Write every clean class row. Returns (classes added, open times removed).
pub fn apply_class_import(data: &mut AppData, rows: &[PreviewRow<ClassImport>]) -> (usize, usize) {
    let mut imported = 0;
    for row in rows.iter().filter(|row| row.can_import()) {
        let Some(item) = &row.value else {
            continue;
        };
        let mut roster = Vec::new();
        for name in &item.students {
            let id = data.new_id("student");
            roster.push(ClassStudent {
                id,
                name: name.clone(),
                note: String::new(),
                emergency_contact: None,
                waiver_signed: false,
            });
        }
        let location = if !item.venue.is_empty() {
            item.venue.clone()
        } else if !item.coach_id.is_empty() {
            data.coach(&item.coach_id)
                .map(|coach| coach.venue.clone())
                .unwrap_or_default()
        } else {
            data.coaches
                .first()
                .map(|coach| coach.venue.clone())
                .unwrap_or_default()
        };
        let tint = (data.busy_rules.len() % 6) as u8;
        let id = data.new_id("class");
        data.busy_rules.push(BusyRule {
            id,
            location,
            zone: String::new(),
            start: item.start,
            end: item.end,
            days: item.days.clone(),
            label: item.class_name.clone(),
            tint,
            coach_id: item.coach_id.clone(),
            calendar_year: item.calendar_year.clone(),
            kind: BusyKind::Class,
            roster,
            sessions: Vec::new(),
            assigned_coaches: Vec::new(),
            capacity_override: None,
            allow_over_capacity: false,
            capacity_note: String::new(),
        });
        imported += 1;
    }
    let removed = if imported > 0 {
        data.apply_busy_rules()
    } else {
        0
    };
    (imported, removed)
}

/// Write every clean lesson row. Returns how many lessons were added.
pub fn apply_lesson_import(data: &mut AppData, rows: &[PreviewRow<LessonImport>]) -> usize {
    let mut imported = 0;
    for row in rows.iter().filter(|row| row.can_import()) {
        let Some(item) = &row.value else {
            continue;
        };
        let Some(coach) = data.coach(&item.coach_id).cloned() else {
            continue;
        };
        // Use an open time the coach already has at that minute, so the
        // imported lesson fills the timetable instead of duplicating it.
        let existing = data
            .slots
            .iter()
            .find(|slot| {
                slot.coach_id == item.coach_id
                    && slot.date == item.date
                    && slot.start == item.start
                    && slot.booking.is_none()
            })
            .map(|slot| slot.id.clone());
        let slot_id = match existing {
            Some(id) => {
                if let Some(slot) = data.slots.iter_mut().find(|slot| slot.id == id) {
                    slot.duration = item.duration;
                    slot.price_cents = price_for_minutes(coach.rate_cents, item.duration);
                    slot.auto = false;
                }
                id
            }
            None => {
                let id = data.new_id("s");
                data.slots.push(Slot {
                    id: id.clone(),
                    coach_id: item.coach_id.clone(),
                    date: item.date.clone(),
                    start: item.start,
                    duration: item.duration,
                    price_cents: price_for_minutes(coach.rate_cents, item.duration),
                    location: coach.venue.clone(),
                    notes: String::new(),
                    booking: None,
                    auto: false,
                });
                id
            }
        };
        let booking_id = data.new_id("b");
        if let Some(slot) = data.slots.iter_mut().find(|slot| slot.id == slot_id) {
            slot.booking = Some(booking_id.clone());
        }
        let (phone, email) = if item.contact.contains('@') {
            (String::new(), item.contact.clone())
        } else {
            (item.contact.clone(), String::new())
        };
        let gym_fee_cents = data.gym_fee_for_coach(&item.coach_id);
        data.bookings.push(Booking {
            id: booking_id,
            slot_id,
            coach_id: item.coach_id.clone(),
            parent: item.player_name.clone(),
            child: String::new(),
            phone,
            email,
            note: item.note.clone(),
            created: now_stamp(),
            paid: item.paid,
            method: if item.paid {
                "imported".into()
            } else {
                String::new()
            },
            gym_fee_cents,
            gym_paid: false,
            status: item.status.clone(),
            email_status: String::new(),
            attendance: if item.attendance.is_marked() {
                Some(item.attendance)
            } else {
                None
            },
            attendance_note: None,
            no_show_fee_cents: 0,
            emergency_contact: None,
            waiver_signed: false,
            reminded: String::new(),
        });
        imported += 1;
    }
    imported
}

// ---------------------------------------------------------------- exporting

/// Payroll rows: one line per coach per worked day, plus a total row.
pub fn timeclock_daily_csv(
    data: &AppData,
    from: &str,
    to: &str,
    coach: Option<&str>,
    now: DateTime<Local>,
) -> String {
    let mut writer = csv_writer();
    let _ = writer.write_record([
        "Coach",
        "Date",
        "Worked Hours",
        "Break Minutes",
        "Lunch Minutes",
        "Missing Clock-Out Flag",
    ]);
    let (Some(from_date), Some(to_date)) = (parse_date(from), parse_date(to)) else {
        return finish(writer);
    };
    let mut total_worked = 0i64;
    let mut total_break = 0i64;
    let mut total_lunch = 0i64;
    let mut missing_days = 0;
    for person in coaches_for(data, coach) {
        for day in days_between(from_date, to_date) {
            let key = date_key(day);
            let totals = data.day_totals_at(&person.id, &key, now);
            // One row per day the coach actually punched. A forgotten
            // clock-out would otherwise make every later day look like a
            // 24-hour shift, which is wrong on a pay slip.
            if data.day_punches(&person.id, &key).is_empty() {
                continue;
            }
            let missing = data.day_has_missing_clock_out(&person.id, &key);
            if missing {
                missing_days += 1;
            }
            total_worked += totals.worked_secs;
            total_break += totals.break_secs;
            total_lunch += totals.lunch_secs;
            let _ = writer.write_record([
                person.name.as_str(),
                key.as_str(),
                &hours_decimal(totals.worked_secs),
                &minutes_whole(totals.break_secs),
                &minutes_whole(totals.lunch_secs),
                if missing { "Yes" } else { "No" },
            ]);
        }
    }
    let period = format!("{} to {}", from, to);
    let _ = writer.write_record([
        "TOTAL",
        period.as_str(),
        &hours_decimal(total_worked),
        &minutes_whole(total_break),
        &minutes_whole(total_lunch),
        &format!("{} day(s) missing", missing_days),
    ]);
    finish(writer)
}

/// Every punch in the range, oldest first, for the office's detail filing.
pub fn timeclock_punches_csv(
    data: &AppData,
    from: &str,
    to: &str,
    coach: Option<&str>,
) -> String {
    let mut writer = csv_writer();
    let _ = writer.write_record(["Coach", "Date", "Punch Type", "Time", "Note"]);
    for person in coaches_for(data, coach) {
        for punch in data.coach_punches(&person.id) {
            if punch.date.as_str() < from || punch.date.as_str() > to {
                continue;
            }
            let time = punch.timestamp.format("%H:%M").to_string();
            let _ = writer.write_record([
                person.name.as_str(),
                punch.date.as_str(),
                punch.kind.label(),
                time.as_str(),
                punch.note.as_deref().unwrap_or(""),
            ]);
        }
    }
    finish(writer)
}

/// Every class roster line for every class date in the range. Unmarked
/// students are written as Absent so the office sheet always has a full
/// roster. Set `include_zero_checkins` to also list class dates where nobody
/// has been checked in; otherwise those dates are skipped as future or empty
/// sessions.
pub fn class_attendance_csv(
    data: &AppData,
    from: &str,
    to: &str,
    coach: Option<&str>,
    include_zero_checkins: bool,
) -> String {
    let mut writer = csv_writer();
    let _ = writer.write_record([
        "Class Name",
        "Coach",
        "Session Date",
        "Student Name",
        "Status",
        "Note",
        "Attendee Type",
    ]);
    let (Some(from_date), Some(to_date)) = (parse_date(from), parse_date(to)) else {
        return finish(writer);
    };
    for rule in &data.busy_rules {
        if rule.kind != BusyKind::Class {
            continue;
        }
        if let Some(wanted) = coach {
            if rule.coach_id != wanted {
                continue;
            }
        }
        let coach_label = if rule.coach_id.is_empty() {
            "Whole venue".to_string()
        } else {
            data.coach_name(&rule.coach_id)
        };
        for day in days_between(from_date, to_date) {
            if !rule.applies_on(weekday_index(day)) {
                continue;
            }
            let key = date_key(day);
            let (checked_in, _total) = rule.attendance_summary(&key);
            let drop_ins = rule
                .session_for_date(&key)
                .map(|session| session.drop_ins.clone())
                .unwrap_or_default();
            if !include_zero_checkins && checked_in == 0 && drop_ins.is_empty() {
                continue;
            }
            for student in &rule.roster {
                let marked = rule.attendance(&key, &student.id);
                let status = if marked == AttendanceStatus::Unmarked {
                    AttendanceStatus::Absent
                } else {
                    marked
                };
                let note = rule
                    .session_for_date(&key)
                    .and_then(|session| session.entry(&student.id))
                    .map(|entry| entry.note.clone())
                    .unwrap_or_default();
                let _ = writer.write_record([
                    rule.title().as_str(),
                    coach_label.as_str(),
                    key.as_str(),
                    student.name.as_str(),
                    status.label(),
                    note.as_str(),
                    "Roster",
                ]);
            }
            for drop in &drop_ins {
                let status = if drop.status == AttendanceStatus::Unmarked {
                    AttendanceStatus::Absent
                } else {
                    drop.status
                };
                let _ = writer.write_record([
                    rule.title().as_str(),
                    coach_label.as_str(),
                    key.as_str(),
                    drop.name.as_str(),
                    status.label(),
                    drop.note.as_str(),
                    "Drop-in",
                ]);
            }
        }
    }
    finish(writer)
}

/// Every missed regular class and makeup credit, for the front desk to work
/// through or hand to a family.
pub fn makeups_csv(data: &AppData) -> String {
    let mut writer = csv_writer();
    let _ = writer.write_record([
        "Student",
        "Class",
        "Coach",
        "Missed Date",
        "Window Days",
        "Deadline",
        "Status",
        "Scheduled Date",
        "Makeup Details",
        "Allowed Days",
        "Note",
        "Source",
    ]);
    let today_key = date_key(today());
    for entry in data.makeups_sorted() {
        let status = entry.status_on(&today_key);
        let _ = writer.write_record([
            entry.display_name().as_str(),
            entry.class_name.as_str(),
            entry.coach.as_str(),
            entry.missed_date.as_str(),
            entry.window_days.to_string().as_str(),
            entry.deadline_date.as_str(),
            status.label(),
            entry.scheduled_date.as_str(),
            entry.scheduled_note.as_str(),
            entry.allowed_days.as_str(),
            entry.note.as_str(),
            if entry.auto_created {
                "Class absence"
            } else {
                "Added by front desk"
            },
        ]);
    }
    finish(writer)
}

/// Every private lesson in the range, with attendance and payment state.
pub fn private_lessons_csv(data: &AppData, from: &str, to: &str, coach: Option<&str>) -> String {
    let mut writer = csv_writer();
    let _ = writer.write_record([
        "Date",
        "Start Time",
        "End Time",
        "Coach",
        "Player Name",
        "Email/Phone",
        "Status",
        "Paid",
        "Attendance",
        "Note",
    ]);
    let mut rows: Vec<(&Slot, &Booking)> = data
        .bookings
        .iter()
        .filter_map(|booking| {
            let slot = data.slot(&booking.slot_id)?;
            if slot.date.as_str() < from || slot.date.as_str() > to {
                return None;
            }
            if let Some(wanted) = coach {
                if booking.coach_id != wanted {
                    return None;
                }
            }
            Some((slot, booking))
        })
        .collect();
    rows.sort_by_key(|(slot, _)| slot_sort_key(slot));
    for (slot, booking) in rows {
        let contact = if !booking.email.is_empty() {
            booking.email.clone()
        } else {
            booking.phone.clone()
        };
        let mut note = booking.note.clone();
        if let Some(attendance_note) = &booking.attendance_note {
            if !attendance_note.is_empty() {
                if !note.is_empty() {
                    note.push_str(" · ");
                }
                note.push_str(attendance_note);
            }
        }
        let status = if booking.is_pending() {
            "Pending"
        } else {
            "Confirmed"
        };
        let attendance = booking
            .attendance
            .map(|value| value.label().to_string())
            .unwrap_or_else(|| "Not marked".to_string());
        let start = fmt_time(slot.start);
        let end = fmt_time(slot.start + slot.duration);
        let _ = writer.write_record([
            slot.date.as_str(),
            start.as_str(),
            end.as_str(),
            data.coach_name(&booking.coach_id).as_str(),
            booking.parent.as_str(),
            contact.as_str(),
            status,
            if booking.paid { "Yes" } else { "No" },
            attendance.as_str(),
            note.as_str(),
        ]);
    }
    finish(writer)
}

/// Every class and its roster, in the same shape the importer reads. This is
/// both a backup of the timetable and a worked example of the import format.
pub fn classes_csv(data: &AppData) -> String {
    let mut writer = csv_writer();
    let _ = writer.write_record(CLASS_HEADERS);
    for rule in &data.busy_rules {
        if rule.kind != BusyKind::Class {
            continue;
        }
        let coach_name = if rule.coach_id.is_empty() {
            String::new()
        } else {
            data.coach_name(&rule.coach_id)
        };
        let students = rule
            .roster
            .iter()
            .map(|student| student.name.clone())
            .collect::<Vec<_>>()
            .join(";");
        let _ = writer.write_record([
            rule.title().as_str(),
            coach_name.as_str(),
            days_label(&rule.days).as_str(),
            fmt_time(rule.start).as_str(),
            fmt_time(rule.end).as_str(),
            rule.calendar_year.as_str(),
            students.as_str(),
            rule.location.as_str(),
        ]);
    }
    finish(writer)
}

/// An empty sheet with two example lines a coach can overwrite. The coach and
/// venue come from this desk, so pressing "Preview example" shows clean rows.
pub fn classes_template(data: &AppData) -> String {
    let coach = data
        .coaches
        .first()
        .map(|coach| coach.name.clone())
        .unwrap_or_default();
    let venue = data
        .coaches
        .first()
        .map(|coach| coach.venue.clone())
        .unwrap_or_else(|| "Riverside Gym".into());
    let mut writer = csv_writer();
    let _ = writer.write_record(CLASS_HEADERS);
    let _ = writer.write_record([
        "Boys class",
        coach.as_str(),
        "Mon, Wed",
        "6:00 PM",
        "8:00 PM",
        "2026-2027",
        "Sam Lee; Jo Park",
        venue.as_str(),
    ]);
    let _ = writer.write_record([
        "Girls class",
        "",
        "Tue, Thu",
        "5:00 PM",
        "6:30 PM",
        "",
        "Mia Chen; Ana Ruiz",
        venue.as_str(),
    ]);
    finish(writer)
}

/// An empty private-lesson sheet with two example lines for the coming days.
pub fn lessons_template(data: &AppData) -> String {
    let coach = data
        .coaches
        .first()
        .map(|coach| coach.name.clone())
        .unwrap_or_default();
    let first = date_key(today() + Duration::days(1));
    let second = date_key(today() + Duration::days(2));
    let mut writer = csv_writer();
    let _ = writer.write_record(LESSON_HEADERS);
    let _ = writer.write_record([
        first.as_str(),
        "5:30 PM",
        "6:30 PM",
        coach.as_str(),
        "Mia Chen",
        "555-0100",
        "confirmed",
        "no",
        "",
        "First lesson",
    ]);
    let _ = writer.write_record([
        second.as_str(),
        "9:00 AM",
        "10:00 AM",
        coach.as_str(),
        "Sam Lee",
        "sam@example.com",
        "pending",
        "no",
        "",
        "",
    ]);
    finish(writer)
}

// ---------------------------------------------------------------- helpers

fn strip_bom(text: &str) -> &str {
    text.trim_start_matches('\u{feff}')
}

fn csv_writer() -> csv::Writer<Vec<u8>> {
    csv::WriterBuilder::new().from_writer(Vec::new())
}

/// CSV text with a byte-order mark, so Excel reads accented names correctly.
fn finish(writer: csv::Writer<Vec<u8>>) -> String {
    let bytes = writer.into_inner().unwrap_or_default();
    let body = String::from_utf8_lossy(&bytes).to_string();
    format!("\u{feff}{body}")
}

fn columns(headers: &csv::StringRecord) -> HashMap<String, usize> {
    let mut map = HashMap::new();
    for (index, header) in headers.iter().enumerate() {
        let key = normalise_header(header);
        if !key.is_empty() {
            map.entry(key).or_insert(index);
        }
    }
    map
}

fn normalise_header(header: &str) -> String {
    header
        .trim()
        .trim_start_matches('\u{feff}')
        .to_lowercase()
        .chars()
        .map(|c| if c == ' ' || c == '-' || c == '/' { '_' } else { c })
        .filter(|c| *c != '"')
        .collect()
}

fn cell(record: &csv::StringRecord, cols: &HashMap<String, usize>, names: &[&str]) -> String {
    for name in names {
        if let Some(index) = cols.get(*name) {
            if let Some(value) = record.get(*index) {
                return value.trim().to_string();
            }
        }
    }
    String::new()
}

fn resolve_coach(data: &AppData, text: &str) -> Result<(String, String), String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok((String::new(), "Whole venue".to_string()));
    }
    if let Some(coach) = data
        .coaches
        .iter()
        .find(|coach| coach.id.eq_ignore_ascii_case(text) || coach.name.eq_ignore_ascii_case(text))
    {
        return Ok((coach.id.clone(), coach.name.clone()));
    }
    Err(format!(
        "Coach \"{}\" is not on the Coaches list{}",
        text,
        if data.coaches.is_empty() {
            ". Add a coach on the Coaches tab first"
        } else {
            " (leave blank for a whole-venue class)"
        }
    ))
}

/// "Mon, Wed" / "Monday; Wednesday" / "1,3" -> weekday numbers, Monday = 0.
fn parse_days(text: &str) -> Option<Vec<u8>> {
    let mut days: Vec<u8> = Vec::new();
    let cleaned = text
        .replace([';', '/', '|', '&'], ",")
        .replace(" and ", ",");
    for token in cleaned.split(|c: char| c == ',' || c.is_whitespace()) {
        let token = token.trim().trim_end_matches('.').to_lowercase();
        if token.is_empty() {
            continue;
        }
        let day = match token.as_str() {
            "mon" | "monday" | "mo" => 0,
            "tue" | "tues" | "tuesday" | "tu" => 1,
            "wed" | "weds" | "wednesday" | "we" => 2,
            "thu" | "thur" | "thurs" | "thursday" | "th" => 3,
            "fri" | "friday" | "fr" => 4,
            "sat" | "saturday" | "sa" => 5,
            "sun" | "sunday" | "su" => 6,
            "1" => 0,
            "2" => 1,
            "3" => 2,
            "4" => 3,
            "5" => 4,
            "6" => 5,
            "7" | "0" => 6,
            _ => return None,
        };
        if !days.contains(&day) {
            days.push(day);
        }
    }
    days.sort_unstable();
    if days.is_empty() {
        None
    } else {
        Some(days)
    }
}

fn days_label(days: &[u8]) -> String {
    if days.is_empty() {
        return "No days".to_string();
    }
    days.iter()
        .map(|day| WEEKDAYS_SHORT[(*day as usize).min(6)])
        .collect::<Vec<_>>()
        .join(", ")
}

/// "6:00 PM", "18:00", "18:00:00" or "6:00:00 PM" -> minutes after midnight.
fn parse_time_cell(text: &str) -> Option<u32> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    if !text.contains(':') {
        return parse_time_input(text);
    }
    let lower = text.to_lowercase();
    let (body, suffix) = if lower.ends_with("am") {
        (&text[..text.len() - 2], " AM")
    } else if lower.ends_with("pm") {
        (&text[..text.len() - 2], " PM")
    } else {
        (text, "")
    };
    let mut parts = body.trim().split(':');
    let hour = parts.next()?.trim();
    let minute = parts.next().unwrap_or("0").trim();
    parse_time_input(&format!("{}:{}{}", hour, minute, suffix))
}

/// ISO first (the template's shape), then the usual US spreadsheet forms.
fn parse_date_cell(text: &str) -> Option<NaiveDate> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    for format in [
        "%Y-%m-%d",
        "%m/%d/%Y",
        "%m/%d/%y",
        "%Y/%m/%d",
        "%b %d, %Y",
        "%B %d, %Y",
    ] {
        if let Ok(date) = NaiveDate::parse_from_str(text, format) {
            return Some(date);
        }
    }
    None
}

fn parse_bool(text: &str) -> Result<bool, ()> {
    match text.trim().to_lowercase().as_str() {
        "" | "no" | "n" | "false" | "0" | "unpaid" => Ok(false),
        "yes" | "y" | "true" | "1" | "paid" | "x" => Ok(true),
        _ => Err(()),
    }
}

fn parse_attendance(text: &str) -> Option<AttendanceStatus> {
    match text.trim().to_lowercase().as_str() {
        "" | "not marked" | "unmarked" | "-" => Some(AttendanceStatus::Unmarked),
        "present" | "p" => Some(AttendanceStatus::Present),
        "late" | "l" => Some(AttendanceStatus::Late),
        "absent" | "a" => Some(AttendanceStatus::Absent),
        "no show" | "no-show" | "noshow" | "ns" => Some(AttendanceStatus::NoShow),
        "excused" | "excused absence" | "e" => Some(AttendanceStatus::Excused),
        _ => None,
    }
}

fn split_students(text: &str) -> Vec<String> {
    text.split([';', ','])
        .map(|name| name.trim().to_string())
        .filter(|name| !name.is_empty())
        .collect()
}

fn class_key(
    label: &str,
    coach_id: &str,
    start: u32,
    end: u32,
    days: &[u8],
    calendar_year: &str,
) -> String {
    let mut days = days.to_vec();
    days.sort_unstable();
    format!(
        "{}|{}|{}|{}|{:?}|{}",
        label.trim().to_lowercase(),
        coach_id,
        start,
        end,
        days,
        calendar_year.trim().to_lowercase()
    )
}

fn slot_key(coach_id: &str, date: &str, start: u32) -> String {
    format!("{}|{}|{}", coach_id, date, start)
}

fn hours_decimal(secs: i64) -> String {
    format!("{:.2}", secs.max(0) as f64 / 3600.0)
}

fn minutes_whole(secs: i64) -> String {
    format!("{}", secs.max(0) / 60)
}

fn coaches_for<'a>(data: &'a AppData, coach: Option<&str>) -> Vec<&'a Coach> {
    data.coaches
        .iter()
        .filter(|person| coach.map(|id| id.is_empty() || person.id == id).unwrap_or(true))
        .collect()
}

fn days_between(from: NaiveDate, to: NaiveDate) -> Vec<NaiveDate> {
    let mut days = Vec::new();
    let mut day = from;
    let mut guard = 0;
    while day <= to && guard < 400 {
        days.push(day);
        day += Duration::days(1);
        guard += 1;
    }
    days
}

// ------------------------------------------------- skill sheets & reimbursements

/// Export every sheet and skill, one row per skill. The sheet columns repeat so
/// a spreadsheet filter can sort by sport, level or station.
pub fn skill_sheets_csv(data: &AppData) -> String {
    let mut writer = csv_writer();
    let _ = writer.write_record([
        "sheet_id",
        "sheet_title",
        "sport_or_program",
        "level",
        "next_level",
        "skill_id",
        "skill",
        "station_or_area",
        "notes",
    ]);
    for sheet in &data.skill_sheets {
        for skill in &sheet.skills {
            let _ = writer.write_record([
                &sheet.id,
                &sheet.title,
                &sheet.sport_or_program,
                &sheet.level_label,
                sheet.next_level_suggestion.as_deref().unwrap_or(""),
                &skill.id,
                &skill.name,
                &skill.station_or_area,
                &skill.notes,
            ]);
        }
    }
    finish(writer)
}

/// Export each tick as it appears on each sheet. A shared skill therefore shows
/// on every sheet, which is exactly what the coach sees on screen.
pub fn skill_progress_csv(data: &AppData) -> String {
    let mut writer = csv_writer();
    let _ = writer.write_record([
        "student",
        "sheet_title",
        "sport_or_program",
        "level",
        "skill",
        "status",
        "note",
        "updated_date",
    ]);
    for assignment in &data.student_sheets {
        let Some(sheet) = data.skill_sheet(&assignment.sheet_id) else {
            continue;
        };
        for skill in &sheet.skills {
            let progress = data.skill_progress(&assignment.student_name, &skill.name);
            let status = progress
                .map(|row| row.status.label())
                .unwrap_or(SkillStatus::NeedsWork.label());
            let _ = writer.write_record([
                &assignment.student_name,
                &sheet.title,
                &sheet.sport_or_program,
                &sheet.level_label,
                &skill.name,
                status,
                progress.and_then(|row| row.note.clone()).as_deref().unwrap_or(""),
                progress.and_then(|row| row.updated_date.clone()).as_deref().unwrap_or(""),
            ]);
        }
    }
    finish(writer)
}

pub fn rotations_csv(data: &AppData) -> String {
    let mut writer = csv_writer();
    let _ = writer.write_record([
        "rotation_id",
        "rotation_title",
        "class_or_program",
        "slot_label",
        "station_or_area",
        "duration_minutes",
        "coach_or_group_note",
    ]);
    for rotation in &data.rotation_schedules {
        if rotation.slots.is_empty() {
            let _ = writer.write_record([
                &rotation.id,
                &rotation.title,
                &rotation.class_or_program_note,
                "",
                "",
                "",
                "",
            ]);
            continue;
        }
        for slot in &rotation.slots {
            let duration = slot
                .duration_minutes
                .map(|value| value.to_string())
                .unwrap_or_default();
            let _ = writer.write_record([
                &rotation.id,
                &rotation.title,
                &rotation.class_or_program_note,
                &slot.label,
                &slot.station_or_area,
                &duration,
                slot.coach_or_group_note.as_deref().unwrap_or(""),
            ]);
        }
    }
    finish(writer)
}

pub fn expenses_csv(data: &AppData) -> String {
    let mut writer = csv_writer();
    let _ = writer.write_record([
        "expense_id",
        "date",
        "coach",
        "kind",
        "description",
        "miles",
        "rate_per_mile",
        "amount",
        "status",
        "note",
    ]);
    for expense in &data.expenses {
        let _ = writer.write_record([
            &expense.id,
            &expense.date,
            &data.coach_name(&expense.coach_id),
            expense.kind.label(),
            &expense.description,
            &if expense.kind == ExpenseKind::Mileage {
                format!("{:.1}", expense.miles)
            } else {
                String::new()
            },
            &if expense.kind == ExpenseKind::Mileage {
                expense.rate_cents_per_mile.to_string()
            } else {
                String::new()
            },
            &format!("{:.2}", expense.total_cents() as f64 / 100.0),
            expense.status.label(),
            &expense.note,
        ]);
    }
    finish(writer)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkillSheetImport {
    pub sheet_id: String,
    pub sheet_title: String,
    pub sport: String,
    pub level: String,
    pub next_level: String,
    pub skill_name: String,
    pub station: String,
    pub notes: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkillProgressImport {
    pub student: String,
    pub skill: String,
    pub status: SkillStatus,
    pub note: String,
    pub updated_date: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RotationImport {
    pub rotation_id: String,
    pub rotation_title: String,
    pub class_note: String,
    pub slot_label: String,
    pub station: String,
    pub duration: Option<u32>,
    pub group_note: String,
}

#[derive(Clone, Debug)]
pub struct ExpenseImport {
    pub expense_id: String,
    pub date: String,
    pub coach_id: String,
    pub kind: ExpenseKind,
    pub description: String,
    pub miles: f64,
    pub rate: u32,
    pub amount_cents: u32,
    pub status: ExpenseStatus,
    pub note: String,
}

fn read_records(text: &str) -> Result<(HashMap<String, usize>, Vec<csv::StringRecord>), String> {
    let text = strip_bom(text);
    let mut reader = csv::ReaderBuilder::new()
        .flexible(true)
        .trim(csv::Trim::All)
        .from_reader(text.as_bytes());
    let headers = reader
        .headers()
        .map_err(|err| format!("Could not read the column names: {err}"))?
        .clone();
    if headers.iter().all(|header| header.trim().is_empty()) {
        return Err("The first line needs column names, such as sheet_title and skill.".into());
    }
    let cols = columns(&headers);
    let records = reader.records().filter_map(|row| row.ok()).collect();
    Ok((cols, records))
}

pub fn parse_skill_sheets_csv(text: &str) -> ImportPreview<SkillSheetImport> {
    let mut preview = ImportPreview::new();
    let (cols, records) = match read_records(text) {
        Ok(pair) => pair,
        Err(problem) => {
            preview.header_problem = Some(problem);
            return preview;
        }
    };
    for (index, record) in records.iter().enumerate() {
        let title = cell(record, &cols, &["sheet_title", "sheet", "title"]);
        let skill_name = cell(record, &cols, &["skill", "skill_name"]);
        let mut error = None;
        if title.is_empty() {
            error = Some("Add a sheet_title, for example Gymnastics Basics".into());
        } else if skill_name.is_empty() {
            error = Some("Add a skill name".into());
        }
        let value = if error.is_none() {
            Some(SkillSheetImport {
                sheet_id: cell(record, &cols, &["sheet_id", "id"]),
                sheet_title: title.clone(),
                sport: cell(record, &cols, &["sport_or_program", "sport", "program"]),
                level: cell(record, &cols, &["level", "level_label"]),
                next_level: cell(record, &cols, &["next_level", "next_level_suggestion"]),
                skill_name: skill_name.clone(),
                station: cell(record, &cols, &["station_or_area", "station", "area"]),
                notes: cell(record, &cols, &["notes", "note"]),
            })
        } else {
            None
        };
        preview.rows.push(PreviewRow {
            line: index + 2,
            summary: format!("{title} · {skill_name}"),
            value,
            notice: None,
            error,
            duplicate: false,
        });
    }
    preview
}

pub fn apply_skill_sheets_import(
    data: &mut AppData,
    rows: &[PreviewRow<SkillSheetImport>],
) -> (usize, usize) {
    let mut sheets = 0usize;
    let mut skills = 0usize;
    for row in rows.iter().filter(|row| row.can_import()) {
        let Some(value) = &row.value else {
            continue;
        };
        let existing = data
            .skill_sheets
            .iter()
            .position(|sheet| {
                (!value.sheet_id.is_empty() && sheet.id == value.sheet_id)
                    || (canonical_key(&sheet.title) == canonical_key(&value.sheet_title)
                        && canonical_key(&sheet.sport_or_program) == canonical_key(&value.sport))
            });
        let index = match existing {
            Some(index) => index,
            None => {
                let id = data.new_id("sheet-");
                data.skill_sheets.push(SkillSheet {
                    id,
                    title: value.sheet_title.clone(),
                    sport_or_program: value.sport.clone(),
                    level_label: value.level.clone(),
                    next_level_suggestion: if value.next_level.is_empty() {
                        None
                    } else {
                        Some(value.next_level.clone())
                    },
                    skills: Vec::new(),
                });
                sheets += 1;
                data.skill_sheets.len() - 1
            }
        };
        let has_skill = data.skill_sheets[index]
            .skills
            .iter()
            .any(|skill| skill_key(&skill.name) == skill_key(&value.skill_name));
        let new_skill_id = if has_skill {
            None
        } else {
            Some(data.new_id("skill-"))
        };
        let sheet = &mut data.skill_sheets[index];
        if canonical_key(&sheet.sport_or_program).is_empty() {
            sheet.sport_or_program = value.sport.clone();
        }
        if canonical_key(&sheet.level_label).is_empty() {
            sheet.level_label = value.level.clone();
        }
        if sheet.next_level_suggestion.is_none() && !value.next_level.is_empty() {
            sheet.next_level_suggestion = Some(value.next_level.clone());
        }
        if let Some(id) = new_skill_id {
            sheet.skills.push(SkillDefinition {
                id,
                name: value.skill_name.clone(),
                station_or_area: value.station.clone(),
                notes: value.notes.clone(),
            });
            skills += 1;
        }
    }
    (sheets, skills)
}

pub fn parse_skill_progress_csv(text: &str) -> ImportPreview<SkillProgressImport> {
    let mut preview = ImportPreview::new();
    let (cols, records) = match read_records(text) {
        Ok(pair) => pair,
        Err(problem) => {
            preview.header_problem = Some(problem);
            return preview;
        }
    };
    for (index, record) in records.iter().enumerate() {
        let student = cell(record, &cols, &["student", "student_name", "kid"]);
        let skill = cell(record, &cols, &["skill", "skill_name"]);
        let status_text = cell(record, &cols, &["status", "rating"]);
        let mut error = None;
        let status = if status_text.is_empty() {
            Some(SkillStatus::NeedsWork)
        } else {
            SkillStatus::from_label(&status_text)
        };
        if student.is_empty() {
            error = Some("Add a student name".into());
        } else if skill.is_empty() {
            error = Some("Add a skill name".into());
        } else if status.is_none() {
            error = Some("Use Needs Work, Almost There or Mastery".into());
        }
        let value = if error.is_none() {
            Some(SkillProgressImport {
                student: student.clone(),
                skill: skill.clone(),
                status: status.unwrap_or_default(),
                note: cell(record, &cols, &["note", "notes"]),
                updated_date: cell(record, &cols, &["updated_date", "date"]),
            })
        } else {
            None
        };
        preview.rows.push(PreviewRow {
            line: index + 2,
            summary: format!("{student} · {skill} · {status_text}"),
            value,
            notice: None,
            error,
            duplicate: false,
        });
    }
    preview
}

pub fn apply_skill_progress_import(
    data: &mut AppData,
    rows: &[PreviewRow<SkillProgressImport>],
) -> usize {
    let today = Local::now().format("%Y-%m-%d").to_string();
    let mut changed = 0usize;
    for row in rows.iter().filter(|row| row.can_import()) {
        let Some(value) = &row.value else {
            continue;
        };
        let date = if value.updated_date.is_empty() {
            today.clone()
        } else {
            value.updated_date.clone()
        };
        if data.set_skill_status(
            &value.student,
            &value.skill,
            value.status,
            Some(value.note.clone()),
            &date,
        ) {
            changed += 1;
        }
    }
    changed
}

pub fn parse_rotations_csv(text: &str) -> ImportPreview<RotationImport> {
    let mut preview = ImportPreview::new();
    let (cols, records) = match read_records(text) {
        Ok(pair) => pair,
        Err(problem) => {
            preview.header_problem = Some(problem);
            return preview;
        }
    };
    for (index, record) in records.iter().enumerate() {
        let title = cell(record, &cols, &["rotation_title", "rotation", "title"]);
        let label = cell(record, &cols, &["slot_label", "slot", "label"]);
        let mut error = None;
        if title.is_empty() {
            error = Some("Add a rotation_title".into());
        }
        let value = if error.is_none() {
            Some(RotationImport {
                rotation_id: cell(record, &cols, &["rotation_id", "id"]),
                rotation_title: title.clone(),
                class_note: cell(record, &cols, &["class_or_program", "class_or_program_note", "class"]),
                slot_label: label.clone(),
                station: cell(record, &cols, &["station_or_area", "station", "area"]),
                duration: cell(record, &cols, &["duration_minutes", "minutes", "duration"])
                    .parse()
                    .ok(),
                group_note: cell(record, &cols, &["coach_or_group_note", "group_note", "note"]),
            })
        } else {
            None
        };
        preview.rows.push(PreviewRow {
            line: index + 2,
            summary: format!("{title} · {label}"),
            value,
            notice: None,
            error,
            duplicate: false,
        });
    }
    preview
}

pub fn apply_rotations_import(
    data: &mut AppData,
    rows: &[PreviewRow<RotationImport>],
) -> (usize, usize) {
    let mut rotations = 0usize;
    let mut slots = 0usize;
    for row in rows.iter().filter(|row| row.can_import()) {
        let Some(value) = &row.value else {
            continue;
        };
        let existing = data.rotation_schedules.iter().position(|rotation| {
            (!value.rotation_id.is_empty() && rotation.id == value.rotation_id)
                || canonical_key(&rotation.title) == canonical_key(&value.rotation_title)
        });
        let index = match existing {
            Some(index) => index,
            None => {
                let id = data.new_id("rotation-");
                data.rotation_schedules.push(RotationSchedule {
                    id,
                    title: value.rotation_title.clone(),
                    class_or_program_note: value.class_note.clone(),
                    class_id: String::new(),
                    slots: Vec::new(),
                });
                rotations += 1;
                data.rotation_schedules.len() - 1
            }
        };
        if value.slot_label.is_empty() {
            continue;
        }
        let has_slot = data.rotation_schedules[index]
            .slots
            .iter()
            .any(|slot| skill_key(&slot.label) == skill_key(&value.slot_label));
        if has_slot {
            continue;
        }
        let id = data.new_id("slot-");
        let rotation = &mut data.rotation_schedules[index];
        rotation.slots.push(RotationSlot {
            id,
            label: value.slot_label.clone(),
            station_or_area: value.station.clone(),
            duration_minutes: value.duration,
            coach_or_group_note: if value.group_note.is_empty() {
                None
            } else {
                Some(value.group_note.clone())
            },
        });
        slots += 1;
    }
    (rotations, slots)
}

pub fn parse_expenses_csv(text: &str, data: &AppData) -> ImportPreview<ExpenseImport> {
    let mut preview = ImportPreview::new();
    let (cols, records) = match read_records(text) {
        Ok(pair) => pair,
        Err(problem) => {
            preview.header_problem = Some(problem);
            return preview;
        }
    };
    for (index, record) in records.iter().enumerate() {
        let coach_text = cell(record, &cols, &["coach", "coach_name", "coach_id"]);
        let kind_text = cell(record, &cols, &["kind", "type"]);
        let description = cell(record, &cols, &["description", "what"]);
        let amount_text = cell(record, &cols, &["amount", "total"]);
        let miles_text = cell(record, &cols, &["miles", "mileage"]);
        let mut error = None;
        let coach_result = resolve_coach(data, &coach_text);
        let kind = if kind_text.is_empty() {
            Some(ExpenseKind::Other)
        } else {
            ExpenseKind::from_label(&kind_text)
        };
        let miles: f64 = if miles_text.is_empty() {
            0.0
        } else {
            miles_text.parse().unwrap_or(0.0)
        };
        let amount = if amount_text.is_empty() {
            0
        } else {
            parse_money(&amount_text).unwrap_or(0)
        };
        if let Err(message) = &coach_result {
            error = Some(message.clone());
        } else if kind.is_none() {
            error = Some("Use Meals, Mileage, Lodging, Parking, Supplies or Other".into());
        } else if description.is_empty() {
            error = Some("Add a description".into());
        } else if kind == Some(ExpenseKind::Mileage) && miles <= 0.0 {
            error = Some("Add the miles driven".into());
        } else if kind != Some(ExpenseKind::Mileage) && amount == 0 {
            error = Some("Add the amount spent".into());
        }
        let value = if error.is_none() {
            let (coach_id, _) = coach_result.clone().unwrap_or_default();
            let status_text = cell(record, &cols, &["status"]);
            Some(ExpenseImport {
                expense_id: cell(record, &cols, &["expense_id", "id"]),
                date: cell(record, &cols, &["date"]),
                coach_id,
                kind: kind.unwrap_or_default(),
                description: description.clone(),
                miles,
                rate: cell(record, &cols, &["rate_per_mile", "rate"])
                    .parse()
                    .unwrap_or(data.mileage_rate_cents),
                amount_cents: amount,
                status: ExpenseStatus::from_label(&status_text).unwrap_or_default(),
                note: cell(record, &cols, &["note", "notes"]),
            })
        } else {
            None
        };
        preview.rows.push(PreviewRow {
            line: index + 2,
            summary: format!("{} · {}", coach_text, description),
            value,
            notice: None,
            error,
            duplicate: false,
        });
    }
    preview
}

pub fn apply_expenses_import(data: &mut AppData, rows: &[PreviewRow<ExpenseImport>]) -> usize {
    let mut added = 0usize;
    for row in rows.iter().filter(|row| row.can_import()) {
        let Some(value) = &row.value else {
            continue;
        };
        let id = if value.expense_id.is_empty() {
            data.new_id("expense-")
        } else {
            value.expense_id.clone()
        };
        if data.expenses.iter().any(|expense| expense.id == id) {
            continue;
        }
        data.expenses.push(Expense {
            id,
            coach_id: value.coach_id.clone(),
            date: value.date.clone(),
            kind: value.kind,
            description: value.description.clone(),
            amount_cents: value.amount_cents,
            miles: value.miles,
            rate_cents_per_mile: value.rate,
            status: value.status,
            note: value.note.clone(),
        });
        added += 1;
    }
    added
}

// ---------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Datelike, TimeZone};

    fn test_data() -> AppData {
        let mut data = AppData::default();
        data.coaches.push(Coach {
            is_team_coach: false,
            team_meet_fee_cents: 0,
            team_meet_payout_cents: 0,
            id: "coach-alex".into(),
            name: "Alex Rivera".into(),
            sport: "Tennis".into(),
            venue: "Riverside Gym".into(),
            phone: "555-0101".into(),
            rate_cents: 4500,
            venmo: String::new(),
            paypal: String::new(),
            venmo_qr: String::new(),
            paypal_qr: String::new(),
            accent: 0,
            notify_email: String::new(),
            photo: String::new(),
            tagline: String::new(),
            schooling: String::new(),
            likes: String::new(),
            dislikes: String::new(),
            fun_fact: String::new(),
        });
        data
    }

    fn class(label: &str, days: Vec<u8>, roster: &[&str]) -> BusyRule {
        BusyRule {
            id: format!("class-{}", label.to_lowercase().replace(' ', "-")),
            location: "Riverside Gym".into(),
            zone: String::new(),
            start: 18 * 60,
            end: 20 * 60,
            days,
            label: label.into(),
            tint: 1,
            coach_id: "coach-alex".into(),
            calendar_year: String::new(),
            kind: BusyKind::Class,
            roster: roster
                .iter()
                .map(|name| ClassStudent {
                    id: format!("student-{}", name.to_lowercase().replace(' ', "-")),
                    name: (*name).into(),
                    note: String::new(),
                    emergency_contact: None,
                    waiver_signed: true,
                })
                .collect(),
            sessions: Vec::new(),
            assigned_coaches: Vec::new(),
            capacity_override: None,
            allow_over_capacity: false,
            capacity_note: String::new(),
        }
    }

    fn punch(date: &str, hour: u32, minute: u32, kind: PunchKind) -> TimePunch {
        let day = parse_date(date).unwrap();
        TimePunch {
            id: format!("p-{}-{}-{}", date, hour, minute),
            coach_id: "coach-alex".into(),
            date: date.into(),
            timestamp: Local
                .with_ymd_and_hms(day.year(), day.month(), day.day(), hour, minute, 0)
                .unwrap(),
            kind,
            note: None,
        }
    }

    fn read(text: &str) -> Vec<csv::StringRecord> {
        let text = strip_bom(text);
        let mut reader = csv::ReaderBuilder::new()
            .flexible(true)
            .has_headers(false)
            .from_reader(text.as_bytes());
        reader.records().filter_map(Result::ok).collect()
    }

    #[test]
    fn class_csv_round_trips_with_roster() {
        let mut source = test_data();
        source
            .busy_rules
            .push(class("Boys class", vec![0, 2], &["Sam Lee", "Jo Park"]));
        source.busy_rules.last_mut().unwrap().calendar_year = "2026-2027".into();
        let text = classes_csv(&source);
        assert!(text.contains("class_name"));
        assert!(text.contains("2026-2027"));

        let mut target = test_data();
        let preview = parse_classes_csv(&text, &target);
        assert_eq!(preview.rows.len(), 1);
        assert_eq!(preview.ready(), 1);
        assert_eq!(preview.errors(), 0);
        let row = preview.rows[0].value.as_ref().expect("parsed row");
        assert_eq!(row.class_name, "Boys class");
        assert_eq!(row.days, vec![0, 2]);
        assert_eq!(row.students, vec!["Sam Lee", "Jo Park"]);
        assert_eq!(row.coach_id, "coach-alex");
        assert_eq!(row.calendar_year, "2026-2027");

        let (added, _) = apply_class_import(&mut target, &preview.rows);
        assert_eq!(added, 1);
        assert_eq!(target.busy_rules.len(), 1);
        assert_eq!(target.busy_rules[0].roster.len(), 2);
        assert_eq!(target.busy_rules[0].roster[0].name, "Sam Lee");
        assert_eq!(target.busy_rules[0].calendar_year, "2026-2027");
    }

    #[test]
    fn class_import_refuses_bad_rows_and_duplicates() {
        let mut data = test_data();
        data.busy_rules
            .push(class("Boys class", vec![0, 2], &["Sam Lee"]));
        let text = "class_name,coach,days_of_week,start_time,end_time,students\n\
                    Boys class,Alex Rivera,\"Mon, Wed\",6:00 PM,8:00 PM,Sam Lee\n\
                    ,Alex Rivera,Mon,5:00 PM,6:00 PM,\n\
                    Girls class,Alex Rivera,Fri,9:00 AM,nonsense,Mia Chen\n\
                    Girls class,Nobody,Fri,9:00 AM,10:00 AM,Mia Chen\n\
                    Girls class,Alex Rivera,Mon,9:00 AM,10:00 AM,Mia Chen\n";
        let preview = parse_classes_csv(text, &data);
        assert_eq!(preview.rows.len(), 5);
        assert_eq!(preview.ready(), 1);
        assert_eq!(preview.errors(), 3);
        assert_eq!(preview.duplicates(), 1);
        assert!(!preview.rows[0].can_import());
        assert!(preview.rows[1].error.is_some());
        assert!(preview.rows[2].error.is_some());
        assert!(preview.rows[3].error.is_some());
        assert!(preview.rows[4].can_import());

        let before = data.busy_rules.len();
        let (added, _) = apply_class_import(&mut data, &preview.rows);
        assert_eq!(added, 1);
        assert_eq!(data.busy_rules.len(), before + 1);
    }

    #[test]
    fn class_import_reports_a_wrong_header_row() {
        let data = test_data();
        let preview = parse_classes_csv("name,start\nBoys class,6pm", &data);
        assert!(preview.header_problem.is_some());
        assert!(preview.rows.is_empty());
    }

    #[test]
    fn class_import_accepts_date_range_columns_with_a_notice() {
        let data = test_data();
        let text = "class_name,coach,days_of_week,start_time,end_time,start_date,end_date,students\n\
                    Boys class,Alex Rivera,Mon/Wed,6:00 PM,8:00 PM,2026-11-02,2026-12-18,Sam Lee\n";
        let preview = parse_classes_csv(text, &data);
        assert_eq!(preview.ready(), 1);
        let row = &preview.rows[0];
        assert!(row.notice.is_some());
        assert!(row.can_import());
    }

    #[test]
    fn private_lesson_csv_round_trips() {
        let mut source = test_data();
        source
            .add_manual_booking(
                "coach-alex",
                "2026-11-05",
                17 * 60 + 30,
                60,
                4500,
                "Mia Chen",
                "",
                "555-0100",
                "",
                false,
            )
            .expect("booking added");
        source
            .bookings
            .first_mut()
            .unwrap()
            .set_attendance(AttendanceStatus::Present);
        let text = private_lessons_csv(&source, "2026-11-01", "2026-11-30", None);
        assert!(text.contains("Player Name"));
        let rows = read(&text);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1].get(5).unwrap(), "555-0100");
        assert_eq!(rows[1].get(8).unwrap(), "Present");

        let mut target = test_data();
        let preview = parse_lessons_csv(&text, &target);
        assert_eq!(preview.ready(), 1);
        assert_eq!(preview.errors(), 0);
        let row = preview.rows[0].value.as_ref().expect("lesson row");
        assert_eq!(row.date, "2026-11-05");
        assert_eq!(row.start, 17 * 60 + 30);
        assert_eq!(row.duration, 60);
        assert_eq!(row.player_name, "Mia Chen");
        assert_eq!(row.contact, "555-0100");
        assert_eq!(row.attendance, AttendanceStatus::Present);

        assert_eq!(apply_lesson_import(&mut target, &preview.rows), 1);
        assert_eq!(target.bookings.len(), 1);
        assert_eq!(target.bookings[0].parent, "Mia Chen");
        assert_eq!(target.bookings[0].phone, "555-0100");
        let slot = target.slot(&target.bookings[0].slot_id).expect("slot");
        assert_eq!(slot.date, "2026-11-05");
        assert_eq!(slot.start, 17 * 60 + 30);
        assert_eq!(slot.duration, 60);
        assert_eq!(target.coach_shift_state("coach-alex"), CoachShiftState::OffShift);
    }

    #[test]
    fn private_lesson_import_refuses_bad_rows_and_duplicates() {
        let mut data = test_data();
        data.add_manual_booking(
            "coach-alex",
            "2026-11-05",
            17 * 60,
            60,
            4500,
            "Mia Chen",
            "",
            "",
            "",
            false,
        )
        .unwrap();
        let text = "date,start_time,end_time,coach,player_name,contact,status,paid,attendance,note\n\
                    2026-11-05,5:00 PM,6:00 PM,Alex Rivera,Mia Chen,,\n\
                    2026-13-40,5:00 PM,6:00 PM,Alex Rivera,Broken,\n\
                    2026-11-07,5:00 PM,4:00 PM,Alex Rivera,Backwards,,\n\
                    ,5:00 PM,6:00 PM,Alex Rivera,No date,,\n\
                    2026-11-08,9:00 AM,10:00 AM,Alex Rivera,Sam Lee,sam@example.com,confirmed,yes,present,Good\n";
        let preview = parse_lessons_csv(text, &data);
        assert_eq!(preview.rows.len(), 5);
        assert_eq!(preview.duplicates(), 1);
        assert_eq!(preview.errors(), 3);
        assert_eq!(preview.ready(), 1);
        assert!(preview.rows[0].duplicate);
        assert!(preview.rows[1].error.is_some());
        assert!(preview.rows[2].error.is_some());
        assert!(preview.rows[3].error.is_some());
        assert!(preview.rows[4].can_import());
        let row = preview.rows[4].value.as_ref().unwrap();
        assert!(row.paid);
        assert_eq!(row.attendance, AttendanceStatus::Present);
        assert_eq!(row.contact, "sam@example.com");

        assert_eq!(apply_lesson_import(&mut data, &preview.rows), 1);
        assert_eq!(data.bookings.len(), 2);
    }

    #[test]
    fn private_lesson_import_accepts_us_dates_and_12_hour_times() {
        let data = test_data();
        let text = "date,start_time,end_time,coach,player_name\n\
                    12/3/2026,5:30 PM,6:30 PM,Alex Rivera,Mia Chen\n";
        let preview = parse_lessons_csv(text, &data);
        assert_eq!(preview.ready(), 1);
        let row = preview.rows[0].value.as_ref().unwrap();
        assert_eq!(row.date, "2026-12-03");
        assert_eq!(row.start, 17 * 60 + 30);
        assert_eq!(row.duration, 60);
    }

    #[test]
    fn timeclock_reports_carry_hours_breaks_and_the_missing_flag() {
        let mut data = test_data();
        data.punches
            .push(punch("2026-11-03", 9, 0, PunchKind::ClockIn));
        data.punches
            .push(punch("2026-11-03", 12, 0, PunchKind::BreakStart));
        data.punches
            .push(punch("2026-11-03", 12, 30, PunchKind::BreakEnd));
        data.punches
            .push(punch("2026-11-03", 17, 0, PunchKind::ClockOut));
        // A forgotten clock-out on another day.
        data.punches
            .push(punch("2026-11-04", 9, 0, PunchKind::ClockIn));
        let now = Local
            .with_ymd_and_hms(2026, 11, 30, 18, 0, 0)
            .unwrap();

        let daily = timeclock_daily_csv(&data, "2026-11-01", "2026-11-07", None, now);
        let rows = read(&daily);
        assert_eq!(rows[0].get(0).unwrap(), "Coach");
        assert_eq!(rows[0].get(5).unwrap(), "Missing Clock-Out Flag");
        // Header, the worked day, the open day, then the total row.
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[1].get(0).unwrap(), "Alex Rivera");
        assert_eq!(rows[1].get(1).unwrap(), "2026-11-03");
        assert_eq!(rows[1].get(2).unwrap(), "7.50");
        assert_eq!(rows[1].get(3).unwrap(), "30");
        assert_eq!(rows[1].get(4).unwrap(), "0");
        assert_eq!(rows[1].get(5).unwrap(), "No");
        assert_eq!(rows[2].get(5).unwrap(), "Yes");
        assert_eq!(rows[3].get(0).unwrap(), "TOTAL");

        let punches = timeclock_punches_csv(&data, "2026-11-01", "2026-11-07", None);
        let rows = read(&punches);
        assert_eq!(rows.len(), 6);
        assert_eq!(rows[1].get(2).unwrap(), "Clock in");
        assert_eq!(rows[1].get(3).unwrap(), "09:00");
        assert_eq!(rows[2].get(2).unwrap(), "Break start");
    }

    #[test]
    fn timeclock_export_can_be_limited_to_one_coach() {
        let mut data = test_data();
        data.coaches.push(Coach {
            is_team_coach: false,
            team_meet_fee_cents: 0,
            team_meet_payout_cents: 0,
            id: "coach-riley".into(),
            name: "Riley Fox".into(),
            sport: "Tennis".into(),
            venue: "Riverside Gym".into(),
            ..test_data().coaches[0].clone()
        });
        data.punches
            .push(punch("2026-11-03", 9, 0, PunchKind::ClockIn));
        data.punches
            .push(punch("2026-11-03", 17, 0, PunchKind::ClockOut));
        let now = Local.with_ymd_and_hms(2026, 11, 30, 18, 0, 0).unwrap();
        let all = timeclock_daily_csv(&data, "2026-11-01", "2026-11-07", None, now);
        let one = timeclock_daily_csv(&data, "2026-11-01", "2026-11-07", Some("coach-riley"), now);
        assert_eq!(read(&all).len(), 3);
        assert_eq!(read(&one).len(), 2);
        assert!(!read(&one).iter().any(|row| row.get(0) == Some("Alex Rivera")));
    }

    #[test]
    fn class_attendance_export_lists_each_roster_line_once_per_class_date() {
        let mut data = test_data();
        data.busy_rules
            .push(class("Boys class", vec![0], &["Sam Lee", "Jo Park"]));
        let date = "2026-11-02"; // a Monday
        let rule = data.busy_rules.first_mut().unwrap();
        rule.set_attendance(date, "student-sam-lee", AttendanceStatus::Present);
        rule.set_attendance_note(date, "student-sam-lee", "Came early");

        let text = class_attendance_csv(&data, "2026-11-02", "2026-11-02", None, true);
        let rows = read(&text);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].get(0).unwrap(), "Class Name");
        assert_eq!(rows[1].get(0).unwrap(), "Boys class");
        assert_eq!(rows[1].get(2).unwrap(), "2026-11-02");
        assert_eq!(rows[1].get(4).unwrap(), "Present");
        assert_eq!(rows[1].get(5).unwrap(), "Came early");
        assert_eq!(rows[2].get(4).unwrap(), "Absent");

        // Without the zero-check-in toggle, a later class date with nobody
        // checked in is skipped; with it, the full roster is written.
        let skipped = class_attendance_csv(&data, "2026-11-09", "2026-11-09", None, false);
        assert_eq!(read(&skipped).len(), 1);
        let listed = class_attendance_csv(&data, "2026-11-09", "2026-11-09", None, true);
        assert_eq!(read(&listed).len(), 3);

        // A Tuesday has no class, so only the header comes back.
        let empty = class_attendance_csv(&data, "2026-11-03", "2026-11-03", None, true);
        assert_eq!(read(&empty).len(), 1);
    }

    #[test]
    fn makeup_export_lists_every_credit_with_its_status() {
        let mut data = test_data();
        data.makeups.push(MakeupEntry {
            id: "makeup-1".into(),
            student_id: "student-sam-lee".into(),
            student_name: "Sam Lee".into(),
            class_id: "class-boys-class".into(),
            class_name: "Boys class".into(),
            coach_id: "coach-alex".into(),
            coach: "Alex Rivera".into(),
            missed_date: "2026-11-02".into(),
            window_days: 14,
            deadline_date: "2099-01-01".into(),
            allowed_days: "Sat mornings".into(),
            note: "Called ahead".into(),
            status: MakeupStatus::Scheduled,
            scheduled_date: "2026-11-07".into(),
            scheduled_note: "Court 2".into(),
            auto_created: true,
        });
        let text = makeups_csv(&data);
        let rows = read(&text);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].get(0).unwrap(), "Student");
        assert_eq!(rows[1].get(0).unwrap(), "Sam Lee");
        assert_eq!(rows[1].get(1).unwrap(), "Boys class");
        assert_eq!(rows[1].get(3).unwrap(), "2026-11-02");
        assert_eq!(rows[1].get(6).unwrap(), "Scheduled");
        assert_eq!(rows[1].get(7).unwrap(), "2026-11-07");
        assert_eq!(rows[1].get(11).unwrap(), "Class absence");
    }

    #[test]
    fn private_lesson_export_skips_other_dates_and_coaches() {
        let mut data = test_data();
        data.add_manual_booking(
            "coach-alex",
            "2026-11-05",
            17 * 60,
            60,
            4500,
            "Mia Chen",
            "",
            "",
            "",
            false,
        )
        .unwrap();
        data.add_manual_booking(
            "coach-alex",
            "2026-12-05",
            17 * 60,
            60,
            4500,
            "Other month",
            "",
            "",
            "",
            false,
        )
        .unwrap();
        let text = private_lessons_csv(&data, "2026-11-01", "2026-11-30", None);
        assert_eq!(read(&text).len(), 2);
        let none = private_lessons_csv(&data, "2026-11-01", "2026-11-30", Some("coach-nobody"));
        assert_eq!(read(&none).len(), 1);
    }

    #[test]
    fn templates_parse_as_spreadsheets_with_the_expected_headers() {
        let data = test_data();
        let class_rows = read(&classes_template(&data));
        assert_eq!(class_rows.len(), 3);
        assert_eq!(class_rows[0].get(0).unwrap(), "class_name");

        let lesson_rows = read(&lessons_template(&data));
        assert_eq!(lesson_rows.len(), 3);
        assert_eq!(lesson_rows[0].get(0).unwrap(), "date");

        let classes = parse_classes_csv(&classes_template(&data), &data);
        assert!(classes.header_problem.is_none());
        assert_eq!(classes.ready(), 2);
        let lessons = parse_lessons_csv(&lessons_template(&data), &data);
        assert!(lessons.header_problem.is_none());
        assert_eq!(lessons.ready(), 2);
    }

    #[test]
    fn templates_still_import_before_any_coach_is_added() {
        let data = AppData::default();
        let classes = parse_classes_csv(&classes_template(&data), &data);
        assert_eq!(classes.ready(), 2);
        let value = classes.rows[0].value.as_ref().unwrap();
        assert!(value.coach_id.is_empty());
        assert_eq!(value.venue, "Riverside Gym");

        // A private lesson needs a coach, so the example explains that instead
        // of quietly importing a lesson nobody owns.
        let lessons = parse_lessons_csv(&lessons_template(&data), &data);
        assert_eq!(lessons.ready(), 0);
        assert_eq!(lessons.errors(), 2);
        assert!(lessons.rows[0].message().contains("Coach is missing"));
    }

    #[test]
    fn malformed_quotes_and_short_lines_do_not_panic() {
        let data = test_data();
        let text = "date,start_time,end_time,coach,player_name\n\
                    2026-11-05,5:00 PM\n\
                    2026-11-05,5:00 PM,6:00 PM,Alex Rivera,\"Mia Chen\n";
        let preview = parse_lessons_csv(text, &data);
        // The short line is refused with a readable reason. The unclosed quote
        // may swallow the rest of the file; either way the reader returns a
        // usable preview instead of panicking.
        assert!(preview.rows.iter().any(|row| row.level() == RowLevel::Error));
        assert!(preview.rows.iter().any(|row| row.error.is_some()));
    }

    fn skill_data() -> AppData {
        let mut data = AppData::default();
        data.skill_sheets.push(SkillSheet {
            id: "sheet-gym".into(),
            title: "Gymnastics Basics".into(),
            sport_or_program: "Gymnastics".into(),
            level_label: "Level 1".into(),
            next_level_suggestion: Some("Level 2".into()),
            skills: vec![
                SkillDefinition {
                    id: "skill-roll".into(),
                    name: "Forward roll".into(),
                    station_or_area: "Floor".into(),
                    notes: "Chin tucked".into(),
                },
                SkillDefinition {
                    id: "skill-balance".into(),
                    name: "Beam balance".into(),
                    station_or_area: "Beam".into(),
                    notes: String::new(),
                },
            ],
        });
        data
    }

    #[test]
    fn skill_sheet_csv_round_trips_without_duplicating_skills() {
        let data = skill_data();
        let csv = skill_sheets_csv(&data);
        assert!(csv.contains("Forward roll"));
        assert!(csv.contains("Beam balance"));

        let mut target = AppData::default();
        let preview = parse_skill_sheets_csv(&csv);
        assert!(preview.header_problem.is_none());
        assert_eq!(preview.ready(), 2);
        let (sheets, skills) = apply_skill_sheets_import(&mut target, &preview.rows);
        assert_eq!((sheets, skills), (1, 2));
        assert_eq!(target.skill_sheets[0].next_level_suggestion.as_deref(), Some("Level 2"));

        // Importing the same file again on the same sheet adds nothing.
        let preview = parse_skill_sheets_csv(&csv);
        let (sheets, skills) = apply_skill_sheets_import(&mut target, &preview.rows);
        assert_eq!((sheets, skills), (0, 0));
        assert_eq!(target.skill_sheets[0].skills.len(), 2);
    }

    #[test]
    fn skill_progress_csv_exports_and_updates_ticks() {
        let mut data = skill_data();
        data.assign_sheet("Mia Chen", "sheet-gym");
        data.set_skill_status(
            "Mia Chen",
            "Forward roll",
            SkillStatus::Mastery,
            Some("landed it".into()),
            "2026-05-18",
        );
        let csv = skill_progress_csv(&data);
        assert!(csv.contains("Mia Chen"));
        assert!(csv.contains("Mastery"));
        assert!(csv.contains("Almost" ) == false);

        let mut target = skill_data();
        target.assign_sheet("Mia Chen", "sheet-gym");
        let preview = parse_skill_progress_csv(&csv);
        assert!(preview.header_problem.is_none());
        assert_eq!(preview.ready(), 2);
        let changed = apply_skill_progress_import(&mut target, &preview.rows);
        assert_eq!(changed, 2);
        assert_eq!(
            target.skill_status_for("mia chen", "forward roll"),
            SkillStatus::Mastery
        );
        // "Needs Work" rows still count as a valid import, so a coach can
        // reset a tick from a spreadsheet.
        assert_eq!(
            target.skill_status_for("Mia Chen", "Beam balance"),
            SkillStatus::NeedsWork
        );
    }

    #[test]
    fn rotation_csv_round_trips_slots_and_minutes() {
        let mut data = AppData::default();
        data.add_starter_rotation().expect("starter rotation");
        let csv = rotations_csv(&data);
        assert!(csv.contains("Five-station rotation"));
        assert!(csv.contains("Station A"));

        let mut target = AppData::default();
        let preview = parse_rotations_csv(&csv);
        assert_eq!(preview.ready(), 5);
        let (rotations, slots) = apply_rotations_import(&mut target, &preview.rows);
        assert_eq!((rotations, slots), (1, 5));
        let rotation = &target.rotation_schedules[0];
        assert!(!rotation.id.is_empty());
        assert_eq!(rotation.slots.len(), 5);
        assert_eq!(rotation.slots[1].duration_minutes, Some(10));

        let preview = parse_rotations_csv(&csv);
        let (rotations, slots) = apply_rotations_import(&mut target, &preview.rows);
        assert_eq!((rotations, slots), (0, 0));
    }

    #[test]
    fn expense_csv_round_trips_mileage_and_status() {
        let mut data = test_data();
        let coach_id = data.coaches[0].id.clone();
        data.expenses.push(Expense {
            id: "exp-1".into(),
            coach_id: coach_id.clone(),
            date: "2026-05-18".into(),
            kind: ExpenseKind::Mileage,
            description: "Fuel to the away meet".into(),
            amount_cents: 0,
            miles: 40.0,
            rate_cents_per_mile: 67,
            status: ExpenseStatus::Approved,
            note: "Highway miles".into(),
        });
        let csv = expenses_csv(&data);
        assert!(csv.contains("Fuel to the away meet"));
        assert!(csv.contains("40.0"));

        let mut target = test_data();
        let preview = parse_expenses_csv(&csv, &target);
        assert!(preview.header_problem.is_none());
        assert_eq!(preview.ready(), 1);
        let added = apply_expenses_import(&mut target, &preview.rows);
        assert_eq!(added, 1);
        let expense = &target.expenses[0];
        assert_eq!(expense.coach_id, target.coaches[0].id);
        assert_eq!(expense.kind, ExpenseKind::Mileage);
        assert_eq!(expense.miles, 40.0);
        assert_eq!(expense.rate_cents_per_mile, 67);
        assert_eq!(expense.status, ExpenseStatus::Approved);
        assert_eq!(expense.total_cents(), 2680);
        // The same file imported twice does not double the claim.
        let preview = parse_expenses_csv(&csv, &target);
        assert_eq!(apply_expenses_import(&mut target, &preview.rows), 0);
    }
}
