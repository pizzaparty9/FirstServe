//! The front-desk helper.
//!
//! Three ways to answer, all from the same chat box:
//! - On this PC: plain built-in answers read from the saved desk. No internet,
//!   account or key, and nothing leaves the computer.
//! - Self-hosted: an Ollama, LM Studio or other OpenAI-compatible model on the
//!   gym's own network.
//! - Paid AI: an OpenAI-compatible service such as OpenAI, OpenRouter or Groq.
//!
//! The helper is deliberately read-only. It can answer questions and draft a
//! message the person copies, but it never changes a booking, payment or
//! setting by itself.

use crate::model::{
    date_key, fmt_money, fmt_time, parse_date, AiAccess, AiMode, AiSettings, AppData, Booking,
    MakeupStatus, Slot,
};
#[cfg(test)]
use crate::model::today;
use chrono::{Datelike, Duration as CDuration, NaiveDate};
use serde_json::{json, Value};
use std::time::Duration;

/// The example questions shown in an empty chat. The label is the button; the
/// prompt is what the helper receives.
pub const SUGGESTIONS: [(&str, &str); 5] = [
    ("What needs attention?", "What needs attention today?"),
    ("Who is booked today?", "Who is booked today?"),
    ("What is still unpaid?", "What money is still due today?"),
    ("Open times tomorrow", "What times are open tomorrow?"),
    (
        "Draft a reminder",
        "Draft a short payment reminder for the next unpaid lesson.",
    ),
];

/// One line in the conversation. The chat lives in memory only: it is never
/// written to the desk file or a backup.
#[derive(Clone, Debug, PartialEq)]
pub struct ChatLine {
    pub from_user: bool,
    pub text: String,
}

impl ChatLine {
    pub fn you(text: impl Into<String>) -> Self {
        ChatLine {
            from_user: true,
            text: text.into(),
        }
    }

    pub fn helper(text: impl Into<String>) -> Self {
        ChatLine {
            from_user: false,
            text: text.into(),
        }
    }
}

/// The greeting on a fresh chat. It explains the three modes in one plain
/// paragraph, so the first screen is useful even before anything is connected.
pub fn greeting() -> String {
    "Hi — I'm your desk helper. Ask me about today's lessons, waiting requests, money still due, open times or low stock. I can also draft a text or email for a parent.\n\nOn this PC I answer from your saved desk with no internet. Connect a self-hosted or paid AI below when you want a model to write longer replies.".to_string()
}

/// The address the chat request goes to. A base such as
/// `http://localhost:11434` gets `/v1/chat/completions`; a base already ending
/// in `/v1`, `/api` or a full chat path is respected. Ollama's native `/api/chat`
/// and the OpenAI-compatible path both accept the same small JSON body.
pub fn chat_url(base: &str) -> String {
    let base = base.trim().trim_end_matches('/');
    if base.is_empty() {
        return String::new();
    }
    if base.ends_with("/chat/completions") || base.ends_with("/api/chat") {
        base.to_string()
    } else if base.ends_with("/v1") {
        format!("{base}/chat/completions")
    } else if base.ends_with("/api") {
        format!("{base}/chat")
    } else {
        format!("{base}/v1/chat/completions")
    }
}

/// A short, safe rendering of a service's error body.
fn clip(text: &str, limit: usize) -> String {
    let cleaned = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if cleaned.chars().count() <= limit {
        cleaned
    } else {
        let mut out: String = cleaned.chars().take(limit).collect();
        out.push('…');
        out
    }
}

fn person(booking: &Booking, include_names: bool) -> String {
    if !include_names {
        return "a student".to_string();
    }
    let child = booking.child.trim();
    if !child.is_empty() {
        child.to_string()
    } else if !booking.parent.trim().is_empty() {
        booking.parent.trim().to_string()
    } else {
        "a student".to_string()
    }
}

fn day_label(date: &str) -> String {
    parse_date(date)
        .map(|d| d.format("%a %b %d").to_string())
        .unwrap_or_else(|| date.to_string())
}

fn slot_line(slot: &Slot, data: &AppData) -> String {
    format!(
        "{} {} with {}",
        day_label(&slot.date),
        fmt_time(slot.start),
        data.coach_name(&slot.coach_id)
    )
}

/// A coach's name for the helper, or a neutral word when the gym switched the
/// coaches area off.
fn coach_label(data: &AppData, id: &str, allow: bool) -> String {
    if allow {
        data.coach_name(id)
    } else {
        "a coach".to_string()
    }
}

/// A compact picture of the desk for an online model. When `include_names` is
/// off, player and parent names are replaced with "a student". `access` is the
/// gym's own set of checkboxes: an unticked area is left out completely.
pub fn desk_context(
    data: &AppData,
    day: NaiveDate,
    include_names: bool,
    access: &AiAccess,
) -> String {
    let today_key = date_key(day);
    let weekday = day.weekday().num_days_from_monday() as usize;
    let mut out = String::new();
    out.push_str(&format!(
        "Date: {} ({today_key}).\n",
        day.format("%A, %B %d, %Y")
    ));
    out.push_str(&format!("Gym: {}.\n", data.brand.gym_name.trim()));
    for (allowed, label) in [
        (access.schedule, "Schedule"),
        (access.bookings, "Bookings"),
        (access.money, "Money"),
        (access.supplies, "Shop and supplies"),
        (access.team, "Coaches and time clock"),
    ] {
        if !allowed {
            out.push_str(&format!(
                "{label} access: switched off for the helper.\n"
            ));
        }
    }

    if access.schedule {
        out.push_str(&format!("Coaches: {}.\n", data.coaches.len()));
        let venues: Vec<String> = data
            .coaches
            .iter()
            .map(|coach| coach.venue.trim().to_string())
            .filter(|venue| !venue.is_empty())
            .collect();
        let mut venues = venues;
        venues.sort_by_key(|v| v.to_lowercase());
        venues.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
        if !venues.is_empty() {
            out.push_str(&format!("Venues: {}.\n", venues.join(", ")));
        }

        // Group classes that repeat today.
        let classes: Vec<&crate::model::BusyRule> = data
            .busy_rules
            .iter()
            .filter(|rule| !rule.is_busy_block() && rule.applies_on(weekday))
            .collect();
        out.push_str(&format!("Group classes today: {}.\n", classes.len()));
        for rule in classes.iter().take(10) {
            let coach = if rule.coach_id.trim().is_empty() {
                "whole venue".to_string()
            } else {
                coach_label(data, &rule.coach_id, access.team)
            };
            out.push_str(&format!(
                "- {} {}-{} at {} with {} ({} students on the roster)\n",
                rule.title(),
                fmt_time(rule.start),
                fmt_time(rule.end),
                if rule.location.trim().is_empty() {
                    "the venue"
                } else {
                    rule.location.trim()
                },
                coach,
                rule.roster.len()
            ));
        }
    }

    if access.bookings {
        // Today's private lessons, in time order.
        let mut lessons: Vec<(&Booking, &Slot)> = data
            .bookings
            .iter()
            .filter(|booking| !booking.is_pending())
            .filter_map(|booking| {
                data.slot(&booking.slot_id)
                    .filter(|slot| slot.date == today_key)
                    .map(|slot| (booking, slot))
            })
            .collect();
        lessons.sort_by_key(|(_, slot)| slot.start);
        if access.money {
            let due: u32 = lessons
                .iter()
                .map(|(booking, slot)| booking.due_charge_cents(slot.price_cents))
                .sum();
            out.push_str(&format!(
                "Private lessons today: {} ({} still due).\n",
                lessons.len(),
                fmt_money(due)
            ));
        } else {
            out.push_str(&format!(
                "Private lessons today: {} (money details not shared).\n",
                lessons.len()
            ));
        }
        for (booking, slot) in lessons.iter().take(15) {
            let pay = if !access.money {
                "payment status not shared".to_string()
            } else if booking.due_charge_cents(slot.price_cents) == 0 {
                "paid".to_string()
            } else {
                format!(
                    "{} still due",
                    fmt_money(booking.due_charge_cents(slot.price_cents))
                )
            };
            out.push_str(&format!(
                "- {} {} with {} ({})\n",
                fmt_time(slot.start),
                person(booking, include_names),
                coach_label(data, &booking.coach_id, access.team),
                pay
            ));
        }

        // Waiting requests, the front desk's first job.
        let pending = data.pending_bookings();
        out.push_str(&format!("Waiting requests: {}.\n", pending.len()));
        for booking in pending.iter().take(10) {
            if let Some(slot) = data.slot(&booking.slot_id) {
                out.push_str(&format!(
                    "- {} {} — {} with {}\n",
                    day_label(&slot.date),
                    fmt_time(slot.start),
                    person(booking, include_names),
                    coach_label(data, &booking.coach_id, access.team)
                ));
            }
        }
    }

    if access.schedule {
        // The next open times, so "what is free?" is answered from real slots.
        let end = day + CDuration::days(7);
        let end_key = date_key(end);
        let mut open: Vec<&Slot> = data
            .slots
            .iter()
            .filter(|slot| {
                slot.date.as_str() >= today_key.as_str()
                    && slot.date.as_str() <= end_key.as_str()
                    && data.slot_is_open(slot)
            })
            .collect();
        open.sort_by_key(|slot| (slot.date.clone(), slot.start));
        out.push_str(&format!(
            "Open times in the next 7 days: {}.\n",
            open.len()
        ));
        for slot in open.iter().take(8) {
            out.push_str(&format!(
                "- {} with {}\n",
                slot_line(slot, data),
                if access.money {
                    fmt_money(slot.price_cents)
                } else {
                    "price not shared".to_string()
                }
            ));
        }
    }

    if access.supplies {
        let low_items = data.shop_low_stock();
        let low_supplies = data.low_supplies();
        out.push_str(&format!(
            "Low shop stock: {} item(s). Low gym supplies: {} item(s).\n",
            low_items.len(),
            low_supplies.len()
        ));
        if !low_items.is_empty() {
            let names: Vec<String> = low_items
                .iter()
                .take(6)
                .map(|item| format!("{} ({} left)", item.name.trim(), item.stock_qty))
                .collect();
            out.push_str(&format!("- Shop: {}\n", names.join(", ")));
        }
        if !low_supplies.is_empty() {
            let names: Vec<String> = low_supplies
                .iter()
                .take(6)
                .map(|item| {
                    format!(
                        "{} ({:.0} {} left)",
                        item.name.trim(),
                        item.quantity_on_hand,
                        item.unit.trim()
                    )
                })
                .collect();
            out.push_str(&format!("- Supplies: {}\n", names.join(", ")));
        }
    }

    if access.bookings {
        let available_makeups = data
            .makeups
            .iter()
            .filter(|entry| entry.status == MakeupStatus::Available)
            .count();
        let soon = day + CDuration::days(3);
        let soon_key = date_key(soon);
        let expiring = data
            .makeups
            .iter()
            .filter(|entry| {
                entry.status == MakeupStatus::Available
                    && !entry.deadline_date.is_empty()
                    && entry.deadline_date.as_str() <= soon_key.as_str()
            })
            .count();
        out.push_str(&format!(
            "Makeup credits available: {} ({} expire within 3 days).\n",
            available_makeups, expiring
        ));
    }

    if access.team {
        let missing: Vec<String> = data
            .coaches
            .iter()
            .filter(|coach| data.day_has_missing_clock_out(&coach.id, &today_key))
            .map(|coach| coach.name.clone())
            .collect();
        out.push_str(&format!(
            "Missing clock-outs today: {}{}.\n",
            missing.len(),
            if missing.is_empty() {
                String::new()
            } else {
                format!(" ({})", missing.join(", "))
            }
        ));
    }
    out
}

fn lesson_list(
    data: &AppData,
    day: NaiveDate,
    include_names: bool,
    access: &AiAccess,
) -> String {
    if !access.bookings {
        return "Bookings access is switched off for the helper. Tick Bookings in the Connection card to let it read lessons again.".to_string();
    }
    let key = date_key(day);
    let mut rows: Vec<(&Booking, &Slot)> = data
        .bookings
        .iter()
        .filter(|booking| !booking.is_pending())
        .filter_map(|booking| {
            data.slot(&booking.slot_id)
                .filter(|slot| slot.date == key)
                .map(|slot| (booking, slot))
        })
        .collect();
    rows.sort_by_key(|(_, slot)| slot.start);
    if rows.is_empty() {
        return "No private lessons are booked for that day.".to_string();
    }
    let mut out = format!("{} private lesson(s):\n", rows.len());
    for (booking, slot) in rows {
        let due = booking.due_charge_cents(slot.price_cents);
        out.push_str(&format!(
            "- {} — {} with {}{}\n",
            fmt_time(slot.start),
            person(booking, include_names),
            coach_label(data, &booking.coach_id, access.team),
            if !access.money {
                ", payment status not shared".to_string()
            } else if due == 0 {
                ", paid".to_string()
            } else {
                format!(", {} still due", fmt_money(due))
            }
        ));
    }
    out
}

fn open_times_answer(
    data: &AppData,
    from: NaiveDate,
    to: NaiveDate,
    access: &AiAccess,
) -> String {
    if !access.schedule {
        return "Schedule access is switched off for the helper. Tick Schedule in the Connection card to let it read open times again.".to_string();
    }
    let from_key = date_key(from);
    let to_key = date_key(to);
    let mut open: Vec<&Slot> = data
        .slots
        .iter()
        .filter(|slot| {
            slot.date.as_str() >= from_key.as_str()
                && slot.date.as_str() <= to_key.as_str()
                && data.slot_is_open(slot)
        })
        .collect();
    open.sort_by_key(|slot| (slot.date.clone(), slot.start));
    if open.is_empty() {
        return "No open times in that range. Add hours under Schedule, or check that no class, time off or closure covers them.".to_string();
    }
    let mut out = format!("{} open time(s):\n", open.len());
    for slot in open.iter().take(12) {
        out.push_str(&format!(
            "- {} — {}\n",
            slot_line(slot, data),
            if access.money {
                fmt_money(slot.price_cents)
            } else {
                "price not shared".to_string()
            }
        ));
    }
    if open.len() > 12 {
        out.push_str(&format!("…and {} more.\n", open.len() - 12));
    }
    out
}

fn due_today(data: &AppData, day: NaiveDate, access: &AiAccess) -> (u32, Vec<String>) {
    let key = date_key(day);
    let mut rows: Vec<(&Booking, &Slot)> = data
        .bookings
        .iter()
        .filter(|booking| !booking.is_pending())
        .filter_map(|booking| {
            data.slot(&booking.slot_id)
                .filter(|slot| slot.date == key)
                .map(|slot| (booking, slot))
        })
        .collect();
    rows.sort_by_key(|(_, slot)| slot.start);
    let mut total = 0;
    let mut lines = Vec::new();
    for (booking, slot) in rows {
        let due = booking.due_charge_cents(slot.price_cents);
        if due > 0 {
            total += due;
            lines.push(format!(
                "{} — {} with {}: {}",
                fmt_time(slot.start),
                person(booking, true),
                coach_label(data, &booking.coach_id, access.team),
                fmt_money(due)
            ));
        }
    }
    (total, lines)
}

fn draft_reminder(data: &AppData, day: NaiveDate, access: &AiAccess) -> String {
    if !access.bookings {
        return "Bookings access is switched off for the helper, so I cannot pick a lesson to remind anyone about. Tick Bookings in the Connection card first.".to_string();
    }
    if !access.money {
        return "Money access is switched off for the helper, so I cannot see an amount or draft a payment reminder. Tick Money in the Connection card first.".to_string();
    }
    // Prefer an unpaid lesson today, then the next unpaid one after today.
    let key = date_key(day);
    let mut candidates: Vec<(&Booking, &Slot)> = data
        .bookings
        .iter()
        .filter(|booking| !booking.is_pending())
        .filter_map(|booking| {
            data.slot(&booking.slot_id).map(|slot| (booking, slot))
        })
        .filter(|(booking, slot)| {
            slot.date.as_str() >= key.as_str()
                && booking.due_charge_cents(slot.price_cents) > 0
        })
        .collect();
    candidates.sort_by_key(|(_, slot)| (slot.date.clone(), slot.start));
    let Some((booking, slot)) = candidates.first() else {
        return "There is no unpaid lesson right now, so there is nothing to remind anyone about.".to_string();
    };
    let parent = if booking.parent.trim().is_empty() {
        "there"
    } else {
        booking.parent.trim()
    };
    let child = if booking.child.trim().is_empty() {
        "your player"
    } else {
        booking.child.trim()
    };
    let coach = data.coach(&booking.coach_id);
    let pay = coach
        .and_then(|coach| {
            if !coach.venmo.trim().is_empty() {
                Some(format!("Venmo @{}", coach.venmo.trim()))
            } else if !coach.paypal.trim().is_empty() {
                Some(format!("PayPal {}", coach.paypal.trim()))
            } else {
                None
            }
        })
        .unwrap_or_else(|| "the payment link on your booking page".to_string());
    format!(
        "Hi {parent}, this is the front desk at {gym}. A friendly reminder that {amount} is still due for {child}'s lesson on {day} at {time} with {coach}. You can pay with {pay}. Thank you!",
        gym = data.brand.gym_name.trim(),
        amount = fmt_money(booking.due_charge_cents(slot.price_cents)),
        day = day_label(&slot.date),
        time = fmt_time(slot.start),
        coach = coach_label(data, &booking.coach_id, access.team),
    )
}

/// A plain answer built only from the saved desk. Used by the on-PC mode and
/// as a fallback when an online service cannot be reached. `access` keeps the
/// same privacy checkboxes as an online model, so unticking an area hides it
/// everywhere.
pub fn local_answer(
    question: &str,
    data: &AppData,
    day: NaiveDate,
    access: &AiAccess,
) -> String {
    let q = question.to_lowercase();
    let today_key = date_key(day);
    let tomorrow = day + CDuration::days(1);

    if q.contains("draft") || q.contains("remind") || q.contains("write a text") {
        return draft_reminder(data, day, access);
    }

    if q.contains("attention")
        || q.contains("problem")
        || q.contains("wrong")
        || q.contains("important")
    {
        let pending = if access.bookings {
            data.pending_bookings()
        } else {
            Vec::new()
        };
        let missing: Vec<String> = if access.team {
            data.coaches
                .iter()
                .filter(|coach| data.day_has_missing_clock_out(&coach.id, &today_key))
                .map(|coach| coach.name.clone())
                .collect()
        } else {
            Vec::new()
        };
        let low_items = if access.supplies {
            data.shop_low_stock()
        } else {
            Vec::new()
        };
        let low_supplies = if access.supplies {
            data.low_supplies()
        } else {
            Vec::new()
        };
        let soon_key = date_key(day + CDuration::days(3));
        let expiring = if access.bookings {
            data.makeups
                .iter()
                .filter(|entry| {
                    entry.status == MakeupStatus::Available
                        && !entry.deadline_date.is_empty()
                        && entry.deadline_date.as_str() <= soon_key.as_str()
                })
                .count()
        } else {
            0
        };
        let due = if access.money && access.bookings {
            due_today(data, day, access).0
        } else {
            0
        };
        if !access.bookings && !access.money && !access.supplies && !access.team && !access.schedule
        {
            return "No desk areas are shared with the helper right now. Tick the areas you want it to read in the Connection card.".to_string();
        }
        let mut out = String::from("Needs attention today:\n");
        if access.bookings {
            out.push_str(&format!(
                "- {} waiting request(s) to accept or decline.\n",
                pending.len()
            ));
        }
        if access.money && due > 0 {
            out.push_str(&format!(
                "- {} still due from today's lessons.\n",
                fmt_money(due)
            ));
        }
        if access.team {
            if missing.is_empty() {
                out.push_str("- Every coach has a clock-out.\n");
            } else {
                out.push_str(&format!("- Missing clock-out: {}.\n", missing.join(", ")));
            }
        }
        if !low_items.is_empty() {
            out.push_str(&format!("- {} shop item(s) low.\n", low_items.len()));
        }
        if !low_supplies.is_empty() {
            out.push_str(&format!("- {} gym supply item(s) low.\n", low_supplies.len()));
        }
        if expiring > 0 {
            out.push_str(&format!(
                "- {expiring} makeup credit(s) expire within 3 days.\n"
            ));
        }
        if pending.is_empty()
            && due == 0
            && missing.is_empty()
            && low_items.is_empty()
            && low_supplies.is_empty()
            && expiring == 0
        {
            out.push_str("\nNothing is waiting. The desk is clear for now.");
        }
        return out;
    }

    if q.contains("waiting")
        || q.contains("request")
        || q.contains("approve")
        || q.contains("pending")
    {
        if !access.bookings {
            return "Bookings access is switched off for the helper. Tick Bookings in the Connection card to let it read waiting requests again.".to_string();
        }
        let pending = data.pending_bookings();
        if pending.is_empty() {
            return "No requests are waiting right now.".to_string();
        }
        let mut out = format!("{} request(s) waiting:\n", pending.len());
        for booking in pending.iter().take(12) {
            if let Some(slot) = data.slot(&booking.slot_id) {
                out.push_str(&format!(
                    "- {} at {} — {} with {}\n",
                    day_label(&slot.date),
                    fmt_time(slot.start),
                    person(booking, true),
                    coach_label(data, &booking.coach_id, access.team)
                ));
            }
        }
        out.push_str("\nOpen Front desk to accept or decline them.");
        return out;
    }

    if q.contains("unpaid")
        || q.contains("due")
        || q.contains("owe")
        || q.contains("money")
        || q.contains("payment")
        || q.contains("paid")
    {
        if !access.money {
            return "Money access is switched off for the helper. Tick Money in the Connection card to let it read amounts again.".to_string();
        }
        if !access.bookings {
            return "Bookings access is switched off for the helper, so it cannot see which lesson is unpaid. Tick Bookings in the Connection card first.".to_string();
        }
        let (total, lines) = due_today(data, day, access);
        if total == 0 {
            return "Nothing is still due from today's lessons. Every booked lesson is marked paid.".to_string();
        }
        let mut out = format!("{} still due today:\n", fmt_money(total));
        for line in lines.iter().take(12) {
            out.push_str(&format!("- {line}\n"));
        }
        out.push_str("\nOpen Bookings & payments to mark a lesson paid.");
        return out;
    }

    if q.contains("open")
        || q.contains("available")
        || q.contains("free")
        || q.contains("times")
        || q.contains("slot")
    {
        if !access.schedule {
            return "Schedule access is switched off for the helper. Tick Schedule in the Connection card to let it read open times again.".to_string();
        }
        if q.contains("tomorrow") {
            return open_times_answer(data, tomorrow, tomorrow, access);
        }
        if q.contains("today") {
            return open_times_answer(data, day, day, access);
        }
        return open_times_answer(data, day, day + CDuration::days(7), access);
    }

    if q.contains("class") || q.contains("roster") {
        if !access.schedule {
            return "Schedule access is switched off for the helper. Tick Schedule in the Connection card to let it read classes again.".to_string();
        }
        let weekday = day.weekday().num_days_from_monday() as usize;
        let classes: Vec<&crate::model::BusyRule> = data
            .busy_rules
            .iter()
            .filter(|rule| !rule.is_busy_block() && rule.applies_on(weekday))
            .collect();
        if classes.is_empty() {
            return "No group classes repeat today.".to_string();
        }
        let mut out = format!("{} class(es) today:\n", classes.len());
        for rule in classes {
            out.push_str(&format!(
                "- {} {}-{} at {} with {} ({} students)\n",
                rule.title(),
                fmt_time(rule.start),
                fmt_time(rule.end),
                if rule.location.trim().is_empty() {
                    "the venue"
                } else {
                    rule.location.trim()
                },
                if rule.coach_id.trim().is_empty() {
                    "the whole venue".to_string()
                } else {
                    coach_label(data, &rule.coach_id, access.team)
                },
                rule.roster.len()
            ));
        }
        return out;
    }

    if q.contains("stock")
        || q.contains("supply")
        || q.contains("supplies")
        || q.contains("reorder")
        || q.contains("shop")
    {
        if !access.supplies {
            return "Shop and supplies access is switched off for the helper. Tick that box in the Connection card to let it read stock again.".to_string();
        }
        let low_items = data.shop_low_stock();
        let low_supplies = data.low_supplies();
        if low_items.is_empty() && low_supplies.is_empty() {
            return "Nothing is low. The shop and the supply room are both stocked.".to_string();
        }
        let mut out = String::from("Time to reorder:\n");
        for item in low_items.iter().take(10) {
            out.push_str(&format!(
                "- Shop: {} — {} left\n",
                item.name.trim(),
                item.stock_qty
            ));
        }
        for item in low_supplies.iter().take(10) {
            out.push_str(&format!(
                "- Supplies: {} — {:.0} {} left\n",
                item.name.trim(),
                item.quantity_on_hand,
                item.unit.trim()
            ));
        }
        return out;
    }

    if q.contains("booked")
        || q.contains("schedule")
        || q.contains("lesson")
        || q.contains("who")
        || q.contains("today")
    {
        if !access.bookings && !access.schedule {
            return "Bookings and schedule access are both switched off for the helper. Tick them in the Connection card to let it read the day again.".to_string();
        }
        let mut out = if access.bookings {
            lesson_list(data, day, true, access)
        } else {
            "Private lessons are not shared with the helper.".to_string()
        };
        if access.schedule {
            let weekday = day.weekday().num_days_from_monday() as usize;
            let classes: Vec<&crate::model::BusyRule> = data
                .busy_rules
                .iter()
                .filter(|rule| !rule.is_busy_block() && rule.applies_on(weekday))
                .collect();
            if !classes.is_empty() {
                out.push_str(&format!(
                    "\nPlus {} group class(es) today.\n",
                    classes.len()
                ));
            }
        }
        return out;
    }

    if q.contains("help") || q.contains("what can") || q.contains("how do") {
        let mut areas = Vec::new();
        if access.schedule {
            areas.push("open times and classes");
        }
        if access.bookings {
            areas.push("bookings and waiting requests");
        }
        if access.money {
            areas.push("money still due");
        }
        if access.supplies {
            areas.push("low stock");
        }
        if access.team {
            areas.push("coaches and clock-outs");
        }
        return format!(
            "I can answer questions about what you have ticked in the Connection card: {}. I can also draft a payment reminder you can copy when bookings and money are both ticked.\n\nI only read the desk. I never change a booking, payment or setting — you stay in control of every tap.",
            if areas.is_empty() {
                "nothing yet".to_string()
            } else {
                areas.join(", ")
            }
        );
    }

    // A friendly default: the day at a glance, with only the ticked areas.
    if !access.bookings && !access.schedule && !access.money && !access.supplies && !access.team {
        return "No desk areas are shared with the helper right now. Tick the areas you want it to read in the Connection card.".to_string();
    }
    let due = if access.money && access.bookings {
        due_today(data, day, access).0
    } else {
        0
    };
    let pending = if access.bookings {
        data.pending_bookings().len()
    } else {
        0
    };
    let lessons = if access.bookings {
        lesson_list(data, day, true, access)
    } else {
        "Private lessons are not shared with the helper.".to_string()
    };
    let classes = if access.schedule {
        let weekday = day.weekday().num_days_from_monday() as usize;
        data.busy_rules
            .iter()
            .filter(|rule| !rule.is_busy_block() && rule.applies_on(weekday))
            .count()
    } else {
        0
    };
    format!(
        "Here is today at a glance:\n- {lessons}\n- {pending} waiting request(s).\n- {} class(es) today.\n- {} still due.\n\nAsk me about waiting requests, unpaid lessons, open times, classes or stock.",
        classes,
        if access.money {
            fmt_money(due)
        } else {
            "money details not shared".to_string()
        }
    )
}

/// Send one question to the chosen AI service and return its reply.
///
/// `history` is the earlier conversation as (from_user, text), oldest first.
/// `context` is the compact desk summary built by [`desk_context`].
pub fn send_chat(
    settings: &AiSettings,
    context: &str,
    history: &[(bool, String)],
    question: &str,
) -> Result<String, String> {
    if !settings.ready() {
        return Err("The helper still needs its connection details.".to_string());
    }
    let url = chat_url(&settings.base_url);
    if url.is_empty() {
        return Err("Add the web address of your AI service first.".to_string());
    }
    let system = format!(
        "You are the front desk helper inside FirstServe, a private sports lesson booking desk. \
Answer briefly and plainly for a front desk worker who does not code. Use only the desk summary \
below. Never invent a booking, a name, a time or an amount. If something is not in the summary, \
say you cannot see it and point to the screen where it lives. The gym chooses which areas you may \
read; never ask for a hidden area or claim to see it. You are read-only: never say you changed a \
booking, payment or setting. When asked to draft a text or email, write it ready to copy, with a \
short greeting and sign-off. Keep replies under 140 words and use short lines.\n\n\
DESK SUMMARY (live when the question was sent):\n{context}"
    );
    let mut messages: Vec<Value> = vec![json!({"role": "system", "content": system})];
    for (from_user, text) in history.iter().rev().take(8).rev() {
        messages.push(json!({
            "role": if *from_user { "user" } else { "assistant" },
            "content": text,
        }));
    }
    messages.push(json!({"role": "user", "content": question}));
    let body = json!({
        "model": settings.model.trim(),
        "messages": messages,
        "temperature": 0.2,
        "max_tokens": 450,
        "stream": false,
    });

    let mut request = ureq::post(&url)
        .timeout(Duration::from_secs(60))
        .set("Content-Type", "application/json");
    if !settings.api_key.trim().is_empty() {
        request = request.set(
            "Authorization",
            &format!("Bearer {}", settings.api_key.trim()),
        );
    }
    let response = request.send_string(&body.to_string());
    let text = match response {
        Ok(response) => response
            .into_string()
            .map_err(|err| format!("The AI service answered but the reply could not be read: {err}"))?,
        Err(ureq::Error::Status(code, response)) => {
            let detail = response.into_string().unwrap_or_default();
            let friendly = match code {
                401 => "The API key was not accepted. Check the key and try again.",
                403 => "This key is not allowed to use that model.",
                404 => "The address or model name was not found. Check both in the connection card.",
                408 | 504 => "The AI service took too long to answer.",
                429 => "The AI service is busy or the account is out of credit. Try again in a moment.",
                500..=599 => "The AI service had a problem on its side. Try again in a moment.",
                _ => "The AI service refused the request.",
            };
            let detail = clip(&detail, 220);
            return Err(if detail.is_empty() {
                format!("{friendly} ({code})")
            } else {
                format!("{friendly} ({code}) {detail}")
            });
        }
        Err(ureq::Error::Transport(err)) => {
            return Err(format!(
                "Could not reach {}. Is the service running and is this computer online? ({err})",
                settings.service_name()
            ))
        }
    };

    let value: Value = serde_json::from_str(&text).map_err(|_| {
        format!(
            "The AI service sent something the desk could not read. First part: {}",
            clip(&text, 200)
        )
    })?;
    // OpenAI-compatible reply.
    if let Some(content) = value.pointer("/choices/0/message/content") {
        if let Some(text) = content.as_str() {
            if !text.trim().is_empty() {
                return Ok(text.trim().to_string());
            }
        }
        if let Some(parts) = content.as_array() {
            let joined: String = parts
                .iter()
                .filter_map(|part| part.get("text").and_then(Value::as_str))
                .collect::<Vec<_>>()
                .join("");
            if !joined.trim().is_empty() {
                return Ok(joined.trim().to_string());
            }
        }
    }
    // Ollama's native reply.
    if let Some(text) = value.pointer("/message/content").and_then(Value::as_str) {
        if !text.trim().is_empty() {
            return Ok(text.trim().to_string());
        }
    }
    if let Some(error) = value
        .pointer("/error/message")
        .and_then(Value::as_str)
        .or_else(|| value.get("error").and_then(Value::as_str))
    {
        return Err(clip(error, 240));
    }
    Err(format!(
        "The AI service answered without any text. First part: {}",
        clip(&text, 200)
    ))
}

/// Ask the service for one tiny reply, so a person can prove the connection
/// works before trusting it with a real question.
pub fn test_connection(settings: &AiSettings) -> Result<String, String> {
    let reply = send_chat(
        settings,
        "This is a connection test. No desk data is needed.",
        &[],
        "Reply with exactly one word: ready",
    )?;
    Ok(clip(&reply, 80))
}

/// Where the helper is and what it can see, in one plain line for the screen.
pub fn mode_line(settings: &AiSettings) -> String {
    let shared = settings.access.count();
    let areas = format!("{shared} of 5 desk areas shared.");
    match settings.mode {
        AiMode::Offline => format!(
            "On this PC - no internet, no account, nothing sent anywhere. {areas}"
        ),
        AiMode::SelfHosted => format!(
            "Self-hosted at {} using {}. {areas}",
            settings.service_name(),
            settings.model.trim()
        ),
        AiMode::Paid => format!(
            "Paid AI at {} using {}. {areas}",
            settings.service_name(),
            settings.model.trim()
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> AppData {
        let day = today();
        let tomorrow = day + CDuration::days(1);
        serde_json::from_value(json!({
            "brand": {"gym_name": "Riverside Gym"},
            "coaches": [
                {"id": "c1", "name": "Coach Riley", "sport": "Tennis", "venue": "Riverside", "rate_cents": 4500}
            ],
            "slots": [
                {"id": "s1", "coach_id": "c1", "date": date_key(day), "start": 600, "duration": 60, "price_cents": 4500},
                {"id": "s2", "coach_id": "c1", "date": date_key(day), "start": 660, "duration": 60, "price_cents": 4500},
                {"id": "s3", "coach_id": "c1", "date": date_key(tomorrow), "start": 540, "duration": 60, "price_cents": 4500}
            ],
            "bookings": [
                {"id": "b1", "slot_id": "s1", "coach_id": "c1", "parent": "Pat Blake", "child": "Ava Blake", "status": "confirmed", "gym_fee_cents": 1500},
                {"id": "b2", "slot_id": "s2", "coach_id": "c1", "parent": "Sam Lee", "child": "Jordan Lee", "status": "pending"}
            ]
        }))
        .expect("sample desk loads")
    }

    #[test]
    fn chat_address_handles_the_common_services() {
        assert_eq!(
            chat_url("http://localhost:11434"),
            "http://localhost:11434/v1/chat/completions"
        );
        assert_eq!(
            chat_url("http://localhost:1234/v1/"),
            "http://localhost:1234/v1/chat/completions"
        );
        assert_eq!(
            chat_url("https://api.openai.com/v1"),
            "https://api.openai.com/v1/chat/completions"
        );
        assert_eq!(
            chat_url("http://localhost:11434/api"),
            "http://localhost:11434/api/chat"
        );
        assert_eq!(
            chat_url("https://example.com/v1/chat/completions"),
            "https://example.com/v1/chat/completions"
        );
        assert_eq!(chat_url(""), "");
    }

    #[test]
    fn local_answers_read_the_saved_desk() {
        let data = sample();
        let day = today();
        let booked = local_answer("Who is booked today?", &data, day, &AiAccess::default());
        assert!(booked.contains("Ava Blake"), "{booked}");
        assert!(booked.contains("10:00 AM"), "{booked}");
        assert!(!booked.contains("Jordan Lee"), "pending is not a booking yet");

        let waiting = local_answer("What is waiting?", &data, day, &AiAccess::default());
        assert!(waiting.contains("Jordan Lee"), "{waiting}");
        assert!(waiting.contains("11:00 AM"), "{waiting}");

        let due = local_answer("What is still unpaid?", &data, day, &AiAccess::default());
        assert!(due.contains("$60"), "lesson plus gym fee: {due}");

        let open = local_answer("What times are open tomorrow?", &data, day, &AiAccess::default());
        assert!(open.contains(&day_label(&date_key(day + CDuration::days(1)))), "{open}");
        assert!(open.contains("9:00 AM"), "{open}");

        let draft = local_answer("Draft a payment reminder", &data, day, &AiAccess::default());
        assert!(draft.contains("Pat Blake"), "{draft}");
        assert!(draft.contains("$60"), "{draft}");
    }

    #[test]
    fn context_hides_names_until_the_person_allows_them() {
        let data = sample();
        let day = today();
        let private = desk_context(&data, day, false, &AiAccess::default());
        assert!(!private.contains("Ava Blake"), "{private}");
        assert!(!private.contains("Pat Blake"), "{private}");
        assert!(private.contains("Coach Riley"));
        assert!(private.contains("a student"));

        let shared = desk_context(&data, day, true, &AiAccess::default());
        assert!(shared.contains("Ava Blake"), "{shared}");
    }

    #[test]
    fn unticked_areas_are_hidden_from_the_helper() {
        let data = sample();
        let day = today();
        let mut access = AiAccess::default();
        access.bookings = false;
        let booked = local_answer("Who is booked today?", &data, day, &access);
        assert!(
            booked.contains("not shared") || booked.contains("switched off"),
            "{booked}"
        );
        assert!(!booked.contains("Ava Blake"), "{booked}");

        let mut money_off = AiAccess::default();
        money_off.money = false;
        let due = local_answer("What is still unpaid?", &data, day, &money_off);
        assert!(due.contains("Money access is switched off"), "{due}");
        assert!(!due.contains("$60"), "{due}");

        let context = desk_context(&data, day, true, &access);
        assert!(
            context.contains("Bookings access: switched off"),
            "{context}"
        );
        assert!(!context.contains("Ava Blake"), "{context}");
        assert!(context.contains("Coach Riley"), "{context}");
    }

    #[test]
    fn a_new_helper_starts_offline_and_ready() {
        let settings = AiSettings::default();
        assert_eq!(settings.mode, AiMode::Offline);
        assert!(settings.ready());
        assert!(!settings.include_names);
        let paid = AiSettings {
            mode: AiMode::Paid,
            ..AiSettings::default()
        };
        assert!(!paid.ready(), "a paid service needs a key");
    }

    #[test]
    fn an_older_desk_opens_with_the_helper_offline_and_on() {
        // A desk saved before this screen existed has neither an "ai" block nor
        // the feature switch. It must open on the safe on-PC mode, with the
        // helper visible, and keep every existing record.
        let mut value = serde_json::to_value(AppData::default()).expect("desk saves");
        let map = value.as_object_mut().expect("desk is an object");
        let coaches_before = map
            .get("coaches")
            .and_then(Value::as_array)
            .map(Vec::len)
            .unwrap_or(0);
        map.remove("ai");
        if let Some(features) = map.get_mut("features").and_then(Value::as_object_mut) {
            features.remove("ai_assistant");
        }
        let loaded: AppData = serde_json::from_value(value).expect("older desk loads");
        assert_eq!(loaded.ai.mode, AiMode::Offline);
        assert!(loaded.ai.ready());
        assert!(loaded.ai.api_key.is_empty());
        assert!(!loaded.ai.include_names);
        assert!(loaded.feature_on("ai_assistant"));
        assert_eq!(loaded.coaches.len(), coaches_before);
    }

    #[test]
    fn helper_connection_and_privacy_survive_save_and_reload() {
        let mut data = sample();
        data.ai = AiSettings {
            mode: AiMode::Paid,
            base_url: "https://api.openai.com/v1".to_string(),
            model: "gpt-4o-mini".to_string(),
            api_key: "sk-test-only".to_string(),
            include_names: true,
            access: AiAccess::default(),
        };
        let text = serde_json::to_string(&data).expect("desk saves");
        let back: AppData = serde_json::from_str(&text).expect("desk reloads");
        assert_eq!(back.ai, data.ai);
        assert!(back.ai.ready());
    }
}

