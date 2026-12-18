use crate::shortcuts::KeybindConfig;
use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, TimeZone, Timelike};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
pub const MONTHS_LONG: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
pub const WEEKDAYS_LONG: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];
pub const WEEKDAYS_SHORT: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

pub const ACCENTS: [(u8, u8, u8); 6] = [
    (30, 92, 69),
    (37, 99, 128),
    (166, 88, 61),
    (120, 82, 138),
    (176, 107, 30),
    (64, 84, 54),
];

#[derive(Serialize, Deserialize, Clone)]
pub struct Coach {
    pub id: String,
    pub name: String,
    pub sport: String,
    pub venue: String,
    #[serde(default)]
    pub phone: String,
    pub rate_cents: u32,
    #[serde(default)]
    pub venmo: String,
    #[serde(default)]
    pub paypal: String,
    /// Picture of the coach's own Venmo QR code (screenshot from the Venmo app).
    /// Shown beside the family booking code so parents can scan and pay.
    #[serde(default)]
    pub venmo_qr: String,
    /// Optional picture of the coach's own PayPal QR code. The wall uses this
    /// when there is no Venmo picture, so every coach has a pay code on display.
    #[serde(default)]
    pub paypal_qr: String,
    #[serde(default)]
    pub accent: usize,
    #[serde(default)]
    pub notify_email: String,
    /// Local photo file shown on the coaches wall.
    #[serde(default)]
    pub photo: String,
    /// The short line under the coach's name on their about-me page.
    #[serde(default)]
    pub tagline: String,
    /// Schooling and training, shown on the about-me page. Line breaks are kept.
    #[serde(default)]
    pub schooling: String,
    /// What the coach likes, shown on the about-me page.
    #[serde(default)]
    pub likes: String,
    /// What the coach dislikes, shown on the about-me page.
    #[serde(default)]
    pub dislikes: String,
    /// A light, personal note parents can read on the about-me page.
    #[serde(default)]
    pub fun_fact: String,
    /// True when this coach also runs a competitive team. Meet fees and team
    /// payouts are only shown for team coaches.
    #[serde(default)]
    pub is_team_coach: bool,
    /// What the coach charges per team meet, in cents. Only meaningful when
    /// `is_team_coach` is true.
    #[serde(default)]
    pub team_meet_fee_cents: u32,
    /// What the coach is paid for a team meet, in cents. Kept separate from the
    /// lesson rate so team pay and private lesson pay never get mixed up.
    #[serde(default)]
    pub team_meet_payout_cents: u32,
}

/// A gym, court or field that hosts lessons. Some gyms charge their own
/// facility fee on top of the coach's lesson price. That fee is paid to the
/// gym, so every booking tracks the two payments separately.
#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Gym {
    #[serde(default)]
    pub id: String,
    /// Matches the coach's venue by name, ignoring capitals and spaces.
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub fee_cents: u32,
    /// Where the gym wants its fee paid. Empty means it is collected in person.
    #[serde(default)]
    pub venmo: String,
    #[serde(default)]
    pub paypal: String,
    #[serde(default)]
    pub note: String,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Slot {
    pub id: String,
    pub coach_id: String,
    pub date: String,
    pub start: u32,
    pub duration: u32,
    pub price_cents: u32,
    #[serde(default)]
    pub location: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub booking: Option<String>,
    /// True when the app created this time from the coach's default open
    /// hours, rather than the coach adding it by hand. Auto times follow the
    /// default hours and disappear when a class, busy block or time off
    /// covers them; manual times are left exactly where the coach put them.
    #[serde(default)]
    pub auto: bool,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Booking {
    pub id: String,
    pub slot_id: String,
    pub coach_id: String,
    pub parent: String,
    #[serde(default)]
    pub child: String,
    #[serde(default)]
    pub phone: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub created: String,
    #[serde(default)]
    pub paid: bool,
    #[serde(default)]
    pub method: String,
    /// The gym's fee for this lesson, kept exactly as it was when the parent
    /// booked so a later fee change does not rewrite past lessons.
    #[serde(default)]
    pub gym_fee_cents: u32,
    /// True once the gym's separate fee has been collected.
    #[serde(default)]
    pub gym_paid: bool,
    /// pending = held for the coach to accept, confirmed = officially booked.
    #[serde(default = "default_status")]
    pub status: String,
    #[serde(default)]
    pub email_status: String,
    /// How the player checked in for this private lesson. Keeping it optional
    /// means old saved lessons simply show as not taken yet.
    #[serde(default)]
    pub attendance: Option<AttendanceStatus>,
    /// A short coach note such as "left early" or "car trouble".
    #[serde(default)]
    pub attendance_note: Option<String>,
    /// What the coach chose to charge when the player did not show. A missed
    /// private lesson is free by default; this is only used while the lesson
    /// is marked No show, so changing it later cannot rewrite a normal lesson.
    #[serde(default)]
    pub no_show_fee_cents: u32,
    /// Who to call if something happens during a private lesson. Optional and
    /// blank on older saved lessons.
    #[serde(default)]
    pub emergency_contact: Option<String>,
    /// True once a signed waiver is on file for this player. Older lessons
    /// default to false so a missing waiver is caught at check-in.
    #[serde(default)]
    pub waiver_signed: bool,
    /// The day the family was reminded about this lesson, as YYYY-MM-DD.
    /// Blank means nobody has been reminded yet. A moved lesson clears it,
    /// because the old date no longer applies.
    #[serde(default)]
    pub reminded: String,
}

fn default_status() -> String {
    "confirmed".to_string()
}

impl Booking {
    pub fn is_pending(&self) -> bool {
        self.status == "pending"
    }

    /// The check-in status, or None when no one has marked this lesson yet.
    pub fn attendance_status(&self) -> Option<AttendanceStatus> {
        self.attendance
    }

    pub fn set_attendance(&mut self, status: AttendanceStatus) {
        self.attendance = Some(status);
    }

    /// Clear both the status and the note so the lesson reads as untaken again.
    pub fn clear_attendance(&mut self) {
        self.attendance = None;
        self.attendance_note = None;
    }

    /// True once the family has been reminded about this lesson.
    pub fn is_reminded(&self) -> bool {
        !self.reminded.trim().is_empty()
    }

    /// The day the reminder went out, ready for a short label, or None.
    pub fn reminded_day(&self) -> Option<NaiveDate> {
        parse_date(self.reminded.trim())
    }

    pub fn has_attendance(&self) -> bool {
        self.attendance.is_some()
    }

    pub fn is_no_show(&self) -> bool {
        self.attendance == Some(AttendanceStatus::NoShow)
    }

    /// The coach's part of the bill. A missed lesson costs nothing unless the
    /// coach chose a no-show fee; a lesson that happened costs its usual price.
    pub fn lesson_charge_cents(&self, slot_price_cents: u32) -> u32 {
        if self.is_no_show() {
            self.no_show_fee_cents
        } else {
            slot_price_cents
        }
    }

    /// The gym's part of the bill. A missed lesson never owes the gym fee,
    /// because the court was not used for a lesson.
    pub fn gym_charge_cents(&self) -> u32 {
        if self.is_no_show() {
            0
        } else {
            self.gym_fee_cents
        }
    }

    pub fn total_charge_cents(&self, slot_price_cents: u32) -> u32 {
        self.lesson_charge_cents(slot_price_cents)
            .saturating_add(self.gym_charge_cents())
    }

    /// Money already collected. A no-show fee follows the coach paid tick just
    /// like a normal lesson fee.
    pub fn paid_charge_cents(&self, slot_price_cents: u32) -> u32 {
        let mut paid = 0;
        if self.paid {
            paid += self.lesson_charge_cents(slot_price_cents);
        }
        if self.gym_charge_cents() > 0 && self.gym_paid {
            paid += self.gym_charge_cents();
        }
        paid
    }

    pub fn due_charge_cents(&self, slot_price_cents: u32) -> u32 {
        self.total_charge_cents(slot_price_cents)
            .saturating_sub(self.paid_charge_cents(slot_price_cents))
    }

    /// The short code a parent can type on the phone page to find this lesson
    /// again. It is built from the booking id, so it never changes and old
    /// bookings need no migration. No 0/O/1/I, so it is easy to read out loud.
    pub fn code(&self) -> String {
        short_booking_code(&self.id)
    }
}

/// Turn a booking id into a six-character code such as "K7M-2QP".
pub fn short_booking_code(seed: &str) -> String {
    const ALPHABET: &[u8] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in seed.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    // Mix the bits so short ids like "b1" and "b2" land far apart.
    h ^= h >> 33;
    h = h.wrapping_mul(0xff51_afd7_ed55_8ccd);
    h ^= h >> 29;
    let mut out = String::new();
    for i in 0..6 {
        let idx = ((h >> (i * 5)) & 31) as usize;
        out.push(ALPHABET[idx] as char);
    }
    format!("{}-{}", &out[..3], &out[3..])
}

/// Compare codes without capitals, spaces or the dash, so "k7m2qp" works.
pub fn normalize_code(input: &str) -> String {
    input
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_uppercase()
}

/// Who called the lesson off. The front desk can always cancel; a family may
/// only cancel while the coach's online cutoff is still open.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum CancelledBy {
    #[default]
    Parent,
    Coach,
}

impl CancelledBy {
    pub fn label(self) -> &'static str {
        match self {
            CancelledBy::Parent => "Family",
            CancelledBy::Coach => "Coach",
        }
    }
}

/// A lesson that was called off, kept so the coach can see late cancellations
/// after the booking itself has left the diary. The lesson details are copied
/// at the moment of cancelling, so the row still reads correctly later.
#[derive(Serialize, Deserialize, Clone, Default)]
pub struct CancelledLesson {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub booking_id: String,
    #[serde(default)]
    pub coach_id: String,
    #[serde(default)]
    pub parent: String,
    #[serde(default)]
    pub child: String,
    #[serde(default)]
    pub phone: String,
    /// The lesson's own day and start, not the moment it was cancelled.
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub start: u32,
    #[serde(default)]
    pub duration: u32,
    #[serde(default)]
    pub price_cents: u32,
    #[serde(default)]
    pub by: CancelledBy,
    /// True when the lesson was already inside the coach's cutoff window.
    #[serde(default)]
    pub late: bool,
    /// A short reason the family typed, when they gave one.
    #[serde(default)]
    pub reason: String,
    /// The moment the cancellation was saved, as YYYY-MM-DD HH:MM.
    #[serde(default)]
    pub when: String,
}

/// How the front desk's computer announces a new "I'm on my way" from a
/// family. Chirp is the gentle default, Beep is firmer, Off is silent for a
/// quiet office. The choice is saved with the desk.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PagerSound {
    Chirp,
    Beep,
    Off,
}

impl Default for PagerSound {
    fn default() -> Self {
        PagerSound::Chirp
    }
}

impl PagerSound {
    pub fn label(self) -> &'static str {
        match self {
            PagerSound::Chirp => "Chirp",
            PagerSound::Beep => "Beep",
            PagerSound::Off => "Silent",
        }
    }
}

/// The desk's own radio preferences. Defaults keep the feature useful without
/// anyone opening a settings screen, and an older saved desk simply receives
/// these values when it upgrades.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct PagerSettings {
    #[serde(default)]
    pub desk_sound: PagerSound,
    /// When on, the parent's phone gives a short buzz as the button is tapped
    /// and again when the desk answers.
    #[serde(default = "default_true")]
    pub phone_vibrate: bool,
    /// The number or web link the Call buttons open: a phone number, a
    /// `tel:` link, or a meeting link such as FaceTime, Zoom or Google Meet.
    /// Empty means the Call buttons only ring the other screen and show the
    /// number from the coach's profile.
    #[serde(default)]
    pub call_link: String,
    /// The number or link the red Call 911 buttons open. Empty means the local
    /// emergency number 911, so the button is useful out of the box. A gym
    /// outside the US can save its own number here.
    #[serde(default)]
    pub emergency_number: String,
}

impl Default for PagerSettings {
    fn default() -> Self {
        PagerSettings {
            desk_sound: PagerSound::Chirp,
            phone_vibrate: true,
            call_link: String::new(),
            emergency_number: String::new(),
        }
    }
}

/// Trim a saved phone number or meeting link into something that is safe to
/// open. Returns None for text that is neither, so a typo never becomes a
/// broken dialer or a surprising web page.
fn clean_phone_or_link(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    let lower = raw.to_ascii_lowercase();
    if lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("tel:")
        || lower.starts_with("sms:")
    {
        return Some(raw.to_string());
    }
    let digits = raw.chars().filter(|c| c.is_ascii_digit()).count();
    if digits >= 7 {
        let plus = if raw.starts_with('+') { "+" } else { "" };
        let number: String = raw
            .chars()
            .filter(|c| c.is_ascii_digit() || *c == ' ' || *c == '-' || *c == '(' || *c == ')')
            .collect();
        return Some(format!("tel:{plus}{}", number.trim()));
    }
    None
}

impl PagerSettings {
    /// The saved call link, trimmed and only kept when it looks like a phone
    /// number or a web address. Anything else is ignored rather than opened.
    pub fn clean_call_link(&self) -> Option<String> {
        clean_phone_or_link(&self.call_link)
    }

    /// What the red Call 911 buttons open. The gym's own number when one is
    /// saved, otherwise the local emergency number 911. It is always a usable
    /// link, so an injury never waits on a blank setting. Short emergency
    /// codes such as 911, 112, 999, 000 or 111 are accepted too, even though
    /// they are shorter than an ordinary phone number.
    pub fn emergency_link(&self) -> String {
        let raw = self.emergency_number.trim();
        if raw.is_empty() {
            return "tel:911".to_string();
        }
        let lower = raw.to_ascii_lowercase();
        if lower.starts_with("tel:") || lower.starts_with("http://") || lower.starts_with("https://") {
            return raw.to_string();
        }
        let only_number_chars = raw.chars().all(|c| {
            c.is_ascii_digit() || c == ' ' || c == '-' || c == '(' || c == ')' || c == '+'
        });
        let digits = raw.chars().filter(|c| c.is_ascii_digit()).count();
        if only_number_chars && (2..=15).contains(&digits) {
            let plus = if raw.starts_with('+') { "+" } else { "" };
            let number: String = raw
                .chars()
                .filter(|c| c.is_ascii_digit() || *c == ' ' || *c == '-' || *c == '(' || *c == ')')
                .collect();
            return format!("tel:{}{}", plus, number.trim());
        }
        clean_phone_or_link(raw).unwrap_or_else(|| "tel:911".to_string())
    }

    /// "911" or the saved emergency number, for button labels.
    pub fn emergency_label(&self) -> String {
        let raw = self.emergency_number.trim();
        if raw.is_empty() {
            "911".to_string()
        } else {
            raw.trim_start_matches("tel:").chars().take(18).collect()
        }
    }
}

/// One radio message. A family's "I'm on my way" (kind `on_way`), a walkie
/// page from the desk to a coach (kind `desk_page`), a page from a coach back
/// to the desk (kind `coach_page`), a ringing call (kind `call_ring`), the
/// coach's answer to a page (kind `coach_reply`), or an injury call (kind
/// `emergency`). The record keeps the lesson details copied at the moment it
/// was sent, so the desk can still read it after a reschedule.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct PagerCall {
    #[serde(default)]
    pub id: String,
    /// on_way, desk_page, coach_page, call_ring or coach_reply.
    #[serde(default)]
    pub kind: String,
    /// desk or coach: who started this call. Older rows leave it empty.
    #[serde(default)]
    pub from: String,
    #[serde(default)]
    pub booking_id: String,
    #[serde(default)]
    pub coach_id: String,
    #[serde(default)]
    pub parent: String,
    #[serde(default)]
    pub child: String,
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub start: u32,
    /// The note or walkie phrase the sender chose.
    #[serde(default)]
    pub note: String,
    /// new, answered or done.
    #[serde(default)]
    pub status: String,
    /// The desk's or coach's answer back to the sender.
    #[serde(default)]
    pub reply: String,
    /// desk or coach.
    #[serde(default)]
    pub replied_by: String,
    #[serde(default)]
    pub created: String,
    #[serde(default)]
    pub replied_at: String,
}

impl PagerCall {
    pub fn is_open(&self) -> bool {
        self.status != "done"
    }

    /// "3:42 PM" from the saved YYYY-MM-DD HH:MM stamp.
    pub fn sent_label(&self) -> String {
        self.created
            .split_once(' ')
            .map(|(_, time)| time.to_string())
            .unwrap_or_else(|| self.created.clone())
    }

    pub fn replied_label(&self) -> String {
        self.replied_at
            .split_once(' ')
            .map(|(_, time)| time.to_string())
            .unwrap_or_else(|| self.replied_at.clone())
    }
}

/// Walkie-talkie phrases the desk can tap in answer to a family's "I'm on my
/// way". Short on purpose, so they read like a radio call on a small phone.
pub const PAGER_QUICK_REPLIES: [&str; 5] = [
    "On my way out",
    "Meet me at the front desk",
    "Your court is ready",
    "Give me five minutes",
    "Go ahead and start",
];

/// Walkie phrases the desk can send to a coach's phone to ask them to come or
/// call. The coach answers with one of the short replies below.
pub const PAGER_PAGE_PRESETS: [&str; 5] = [
    "Front desk needs you",
    "A parent is asking for you",
    "Your lesson is here",
    "Please call the front desk",
    "Stop by the desk when free",
];

pub const PAGER_COACH_REPLIES: [&str; 4] = [
    "Coming now",
    "Five minutes",
    "Already on the floor",
    "Send them to me",
];

/// Phrases a coach on the floor taps to page the front desk from their phone.
pub const PAGER_COACH_TO_DESK: [&str; 5] = [
    "Need you at my court",
    "A parent is asking for me",
    "Running five minutes late",
    "Can someone cover for me?",
    "Please call me",
];

/// One-tap answers the desk sends back to a coach who paged it.
pub const PAGER_DESK_TO_COACH_REPLIES: [&str; 4] = [
    "On my way",
    "Calling you now",
    "Give me two minutes",
    "Come to the front desk",
];

/// What a coach can tap when the desk rings their phone.
pub const PAGER_COACH_RING_REPLIES: [&str; 2] = ["Coming now", "Can't talk right now"];

/// One-tap answers the desk can send back to a coach's injury call. They are
/// deliberately short: the person answering is walking, not reading a form.
pub const PAGER_EMERGENCY_REPLIES: [&str; 3] = [
    "Help is coming",
    "On my way to you",
    "Calling 911 now",
];

/// A busy desk only needs the recent radio traffic; older rows fall off.
const MAX_PAGER_CALLS: usize = 120;

#[derive(Serialize, Deserialize, Clone)]
pub struct Block {
    pub id: String,
    pub coach_id: String,
    /// When set, this closure covers every coach at that venue, not just the
    /// coach who added it. Empty means the coach's own time off, which keeps
    /// old saved data working.
    #[serde(default)]
    pub venue: String,
    /// The first day of the closure.
    pub date: String,
    /// The last day of the closure. Empty means one day only, which keeps old
    /// saved data working.
    #[serde(default)]
    pub until: String,
    pub start: u32,
    pub end: u32,
    #[serde(default)]
    pub reason: String,
}

impl Block {
    /// The last date this closure covers. A one-day block ends where it starts.
    pub fn last_date(&self) -> &str {
        if self.until.trim().is_empty() {
            &self.date
        } else {
            &self.until
        }
    }

    /// True when this closure covers the given day, including both ends.
    pub fn covers(&self, date: &str) -> bool {
        date >= self.date.as_str() && date <= self.last_date()
    }

    /// "Nov 27" for one day, "Nov 27 – Nov 29" for a run of days.
    pub fn day_label(&self) -> String {
        let first = parse_date(&self.date)
            .map(fmt_day_short)
            .unwrap_or_else(|| self.date.clone());
        if self.until.trim().is_empty() || self.until == self.date {
            return first;
        }
        let last = parse_date(&self.until)
            .map(fmt_day_short)
            .unwrap_or_else(|| self.until.clone());
        format!("{} – {}", first, last)
    }
}

/// What a recurring busy window is for. A class is a named group lesson that
/// shows as a colored block; a busy block is plain blocked time such as a day
/// job or school pickup. Both stop private lessons, but only classes count as
/// classes on the sheet and in the list.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum BusyKind {
    #[default]
    Class,
    Busy,
}

/// Who is using the desk computer right now. A gym can hand the same PC to the
/// owner, a front desk worker or a coach, so each role gets a different slice
/// of the desk. This is a local switch, not a passworded account.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum DeskRole {
    /// Full access to coaches, settings, money and every schedule.
    #[default]
    Owner,
    /// Runs the day, maintains every coach's class schedule, and has free
    /// range over settings and coach profiles. It can open every screen and
    /// simply lands on the all-coaches class board. Still a local switch, not
    /// a passworded account.
    FrontDesk,
    /// Sees only their own week, classes, bookings and phone links.
    Coach,
    /// Boys team roster, meet readiness and skill review.
    BoysTeamDirector,
    /// Girls team roster, meet readiness and skill review.
    GirlsTeamDirector,
    /// High-level operations snapshot and season notes.
    RecDirector,
    /// Incident log, hazards and athlete safety flags.
    HealthSafety,
    /// Balances, payments, credits, refunds and filtered exports.
    Billing,
    /// Read-only roll-up for the board.
    Board,
}

impl DeskRole {
    pub const ALL: [DeskRole; 9] = [
        DeskRole::Owner,
        DeskRole::FrontDesk,
        DeskRole::Coach,
        DeskRole::BoysTeamDirector,
        DeskRole::GirlsTeamDirector,
        DeskRole::RecDirector,
        DeskRole::HealthSafety,
        DeskRole::Billing,
        DeskRole::Board,
    ];

    pub fn label(self) -> &'static str {
        match self {
            DeskRole::Owner => "Owner / manager",
            DeskRole::FrontDesk => "Front desk",
            DeskRole::Coach => "Coach",
            DeskRole::BoysTeamDirector => "Boys team director",
            DeskRole::GirlsTeamDirector => "Girls team director",
            DeskRole::RecDirector => "Rec director",
            DeskRole::HealthSafety => "Health & safety",
            DeskRole::Billing => "Billing",
            DeskRole::Board => "Board of directors",
        }
    }

    /// A shorter name for the narrow top-bar switch.
    pub fn short_label(self) -> &'static str {
        match self {
            DeskRole::Owner => "Owner",
            DeskRole::FrontDesk => "Front desk",
            DeskRole::Coach => "Coach",
            DeskRole::BoysTeamDirector => "Boys team",
            DeskRole::GirlsTeamDirector => "Girls team",
            DeskRole::RecDirector => "Rec director",
            DeskRole::HealthSafety => "Health & safety",
            DeskRole::Billing => "Billing",
            DeskRole::Board => "Board",
        }
    }

    /// One plain sentence so a person knows what the role is for.
    pub fn hint(self) -> &'static str {
        match self {
            DeskRole::Owner => {
                "Everything: coaches, classes, money, reports, wall and settings."
            }
            DeskRole::FrontDesk => {
                "Everything the owner can use, opening on the day's work with full live control."
            }
            DeskRole::Coach => "Your own week, classes, bookings and phone links.",
            DeskRole::BoysTeamDirector => {
                "Boys team roster and meets, skill sign-off, and a clean department view."
            }
            DeskRole::GirlsTeamDirector => {
                "Girls team roster and meets, skill sign-off, and a clean department view."
            }
            DeskRole::RecDirector => {
                "Operations snapshot, season notes and routine phone/QR oversight."
            }
            DeskRole::HealthSafety => {
                "Incidents, hazards and athlete safety flags, without the desk clutter."
            }
            DeskRole::Billing => {
                "Balances, payments, credits, refunds, fees and billing exports."
            }
            DeskRole::Board => {
                "A high-level roll-up: bookings, attendance, money, safety and supplies."
            }
        }
    }

    /// The department view this role opens on.
    pub fn department(self) -> Option<Department> {
        match self {
            DeskRole::BoysTeamDirector => Some(Department::BoysTeam),
            DeskRole::GirlsTeamDirector => Some(Department::GirlsTeam),
            DeskRole::RecDirector => Some(Department::RecDirector),
            DeskRole::HealthSafety => Some(Department::HealthSafety),
            DeskRole::Billing => Some(Department::Billing),
            DeskRole::Board => Some(Department::Board),
            DeskRole::FrontDesk => Some(Department::FrontDesk),
            DeskRole::Coach => Some(Department::Coaches),
            DeskRole::Owner => None,
        }
    }

    /// Read the role from a command-line word such as `front` or `coach`.
    /// Spaces, underscores and hyphens are treated the same, so "front desk"
    /// and "front-desk" both work.
    pub fn from_key(value: &str) -> Option<Self> {
        let key = role_key(value);
        match key.as_str() {
            "owner" | "manager" | "admin" | "all" => Some(DeskRole::Owner),
            "front" | "front-desk" | "frontdesk" | "desk" | "staff" => {
                Some(DeskRole::FrontDesk)
            }
            "coach" | "coaches" => Some(DeskRole::Coach),
            "boys" | "boys-team" | "boys-director" => Some(DeskRole::BoysTeamDirector),
            "girls" | "girls-team" | "girls-director" => Some(DeskRole::GirlsTeamDirector),
            "rec" | "rec-director" | "director" => Some(DeskRole::RecDirector),
            "safety" | "health" | "health-safety" => Some(DeskRole::HealthSafety),
            "billing" | "accounts" => Some(DeskRole::Billing),
            "board" | "board-of-directors" => Some(DeskRole::Board),
            _ => None,
        }
    }

}

/// Same spelling rules as `DeskRole::from_key`: case, spaces, underscores and
/// hyphens do not matter, so a role typed as "East Team" still matches
/// "east-team".
fn role_key(value: &str) -> String {
    value.trim().to_lowercase().replace(['_', ' '], "-")
}

/// The screen a role the gym added opens on when the desk switches to it.
/// It is a short saved word rather than a screen number, so a later upgrade
/// can move screens around without breaking a saved role.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum RoleHome {
    #[default]
    Departments,
    Classes,
    Schedule,
    FrontDesk,
    Coaches,
    Attendance,
    Bookings,
    Reports,
    Share,
}

impl RoleHome {
    pub const ALL: [RoleHome; 9] = [
        RoleHome::Departments,
        RoleHome::Classes,
        RoleHome::Schedule,
        RoleHome::FrontDesk,
        RoleHome::Coaches,
        RoleHome::Attendance,
        RoleHome::Bookings,
        RoleHome::Reports,
        RoleHome::Share,
    ];

    pub fn label(self) -> &'static str {
        match self {
            RoleHome::Departments => "Departments",
            RoleHome::Classes => "Classes & rosters",
            RoleHome::Schedule => "Calendar / week",
            RoleHome::FrontDesk => "Front desk",
            RoleHome::Coaches => "Coaches",
            RoleHome::Attendance => "Attendance",
            RoleHome::Bookings => "Bookings & payments",
            RoleHome::Reports => "CSV & backups",
            RoleHome::Share => "Share & pay",
        }
    }

    /// A short reason so a person knows why they would pick this screen.
    pub fn hint(self) -> &'static str {
        match self {
            RoleHome::Departments => "Their own department snapshot and queue.",
            RoleHome::Classes => "The all-coaches class board.",
            RoleHome::Schedule => "A week of lessons and time off.",
            RoleHome::FrontDesk => "The live check-in and approval desk.",
            RoleHome::Coaches => "Coach profiles, venues and pay rates.",
            RoleHome::Attendance => "Check-ins for today's lessons and classes.",
            RoleHome::Bookings => "Lesson requests, payments and details.",
            RoleHome::Reports => "Spreadsheet exports and backups.",
            RoleHome::Share => "The parent link and payment QR codes.",
        }
    }
}

/// A job the gym added itself, such as a second team director, a meet-day
/// helper or a front desk lead. Instead of inventing permissions screen by
/// screen, it follows one of the built-in roles for access and gets its own
/// name, one-line purpose and landing screen. That keeps every saved role
/// readable and every future screen covered.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct CustomRole {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    /// The few words that fit in the top-bar switch.
    #[serde(default)]
    pub short: String,
    /// One plain sentence about what this person does.
    #[serde(default)]
    pub purpose: String,
    /// Which built-in role supplies the screens this role may open.
    #[serde(default)]
    pub base: DeskRole,
    /// Where the desk lands when this role takes over.
    #[serde(default)]
    pub home: RoleHome,
    /// For a departments landing, which department view opens first.
    #[serde(default)]
    pub department: Option<Department>,
    /// The day it was added, in the desk's plain date format.
    #[serde(default)]
    pub created_at: String,
}

/// Keep a very long list from turning the switch into a phone book. A big gym
/// with 24 named jobs is already far past what one screen can show cleanly.
pub const MAX_CUSTOM_ROLES: usize = 24;

impl CustomRole {
    /// True when a command-line word or a search box entry names this role.
    /// The saved id always matches; the name and short name are matched with
    /// the same forgiving spelling rules as the built-in roles.
    pub fn matches_key(&self, value: &str) -> bool {
        let key = role_key(value);
        if key.is_empty() {
            return false;
        }
        self.id.eq_ignore_ascii_case(value.trim())
            || role_key(&self.name) == key
            || role_key(&self.short) == key
    }

    /// The label of the built-in role whose screens this job may open.
    pub fn base_label(&self) -> &'static str {
        self.base.label()
    }

    /// A clean phrase for the screen, for example "Departs on Departments".
    pub fn home_label(&self) -> &'static str {
        self.home.label()
    }

    /// The top-bar name, falling back to the full name for an old or hand-made
    /// file that left the short name blank.
    pub fn switch_label(&self) -> &str {
        let short = self.short.trim();
        if short.is_empty() {
            self.name.trim()
        } else {
            short
        }
    }
}

/// A short top-bar name built from the full role name when the person leaves
/// the short box empty.
fn default_role_short(name: &str) -> String {
    let mut short: String = name.trim().chars().take(22).collect();
    while short.ends_with(' ') {
        short.pop();
    }
    short
}

/// One set of check-in words for both group classes and private lessons, so a
/// coach does not have to learn two different attendance screens.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum AttendanceStatus {
    /// No one has checked this person in yet. This is the default so old
    /// saved files and brand-new roster rows never look absent by accident.
    #[default]
    Unmarked,
    Present,
    Late,
    Absent,
    /// The player never arrived and did not call ahead. This is kept apart
    /// from Absent so a private lesson can say "no show" in plain words.
    NoShow,
    Excused,
}

impl AttendanceStatus {
    pub fn label(self) -> &'static str {
        match self {
            AttendanceStatus::Unmarked => "Not marked",
            AttendanceStatus::Present => "Present",
            AttendanceStatus::Late => "Late",
            AttendanceStatus::Absent => "Absent",
            AttendanceStatus::NoShow => "No show",
            AttendanceStatus::Excused => "Excused",
        }
    }

    /// Present and late both mean the player was there, which is what the
    /// "present / total" summary counts.
    pub fn is_attending(self) -> bool {
        matches!(self, AttendanceStatus::Present | AttendanceStatus::Late)
    }

    pub fn is_marked(self) -> bool {
        self != AttendanceStatus::Unmarked
    }
}

/// One event on a coach's time card. These six kinds cover a normal working
/// day: arrive, a short break, lunch, and leave.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum PunchKind {
    #[default]
    ClockIn,
    BreakStart,
    BreakEnd,
    LunchStart,
    LunchEnd,
    ClockOut,
}

impl PunchKind {
    /// The short name used in a timeline, such as "Break start".
    pub fn label(self) -> &'static str {
        match self {
            PunchKind::ClockIn => "Clock in",
            PunchKind::BreakStart => "Break start",
            PunchKind::BreakEnd => "Break end",
            PunchKind::LunchStart => "Lunch start",
            PunchKind::LunchEnd => "Lunch end",
            PunchKind::ClockOut => "Clock out",
        }
    }

    /// The button label, such as "Start Break" or "Clock Out".
    pub fn action_label(self) -> &'static str {
        match self {
            PunchKind::ClockIn => "Clock In",
            PunchKind::BreakStart => "Start Break",
            PunchKind::BreakEnd => "End Break",
            PunchKind::LunchStart => "Start Lunch",
            PunchKind::LunchEnd => "End Lunch",
            PunchKind::ClockOut => "Clock Out",
        }
    }

    /// True when this punch makes sense while the coach is in `state`.
    pub fn is_allowed_from(self, state: CoachShiftState) -> bool {
        matches!(
            (state, self),
            (CoachShiftState::OffShift, PunchKind::ClockIn)
                | (CoachShiftState::OnShift, PunchKind::BreakStart)
                | (CoachShiftState::OnShift, PunchKind::LunchStart)
                | (CoachShiftState::OnShift, PunchKind::ClockOut)
                | (CoachShiftState::OnBreak, PunchKind::BreakEnd)
                | (CoachShiftState::OnLunch, PunchKind::LunchEnd)
        )
    }

    /// The status the coach is in after this punch.
    pub fn next_state(self, _state: CoachShiftState) -> CoachShiftState {
        match self {
            PunchKind::ClockIn => CoachShiftState::OnShift,
            PunchKind::BreakStart => CoachShiftState::OnBreak,
            PunchKind::BreakEnd => CoachShiftState::OnShift,
            PunchKind::LunchStart => CoachShiftState::OnLunch,
            PunchKind::LunchEnd => CoachShiftState::OnShift,
            PunchKind::ClockOut => CoachShiftState::OffShift,
        }
    }
}

/// What a coach is doing right now, worked out from their punch history.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum CoachShiftState {
    #[default]
    OffShift,
    OnShift,
    OnBreak,
    OnLunch,
}

impl CoachShiftState {
    pub fn label(self) -> &'static str {
        match self {
            CoachShiftState::OffShift => "Off Shift",
            CoachShiftState::OnShift => "On Shift",
            CoachShiftState::OnBreak => "On Break",
            CoachShiftState::OnLunch => "On Lunch",
        }
    }

    pub fn is_active(self) -> bool {
        self != CoachShiftState::OffShift
    }
}

fn default_punch_time() -> DateTime<Local> {
    Local::now()
}

/// One clock-in, break, lunch or clock-out event for a coach.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct TimePunch {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub coach_id: String,
    /// The day of the punch as YYYY-MM-DD, kept beside the exact time so the
    /// history is easy to read and old files stay simple.
    #[serde(default)]
    pub date: String,
    #[serde(default = "default_punch_time")]
    pub timestamp: DateTime<Local>,
    #[serde(default)]
    pub kind: PunchKind,
    #[serde(default)]
    pub note: Option<String>,
}

impl TimePunch {
    /// "9:05 AM" for the timeline.
    pub fn time_label(&self) -> String {
        fmt_time(self.timestamp.hour() * 60 + self.timestamp.minute())
    }
}

/// Hours for one coach over one day or a run of days. Worked time excludes
/// breaks and lunch, which are counted separately.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShiftTotals {
    pub worked_secs: i64,
    pub break_secs: i64,
    pub lunch_secs: i64,
    /// True when the replay ended with the coach still on the clock.
    pub open: bool,
}

impl ShiftTotals {
    pub fn total_secs(&self) -> i64 {
        self.worked_secs + self.break_secs + self.lunch_secs
    }
}

/// Add one closed segment to the right bucket. Worked time is only the time
/// spent actually on shift, so breaks and lunch never inflate it.
fn add_clock_seconds(
    totals: &mut ShiftTotals,
    state: CoachShiftState,
    from: DateTime<Local>,
    to: DateTime<Local>,
) {
    if to <= from {
        return;
    }
    let secs = (to - from).num_seconds().max(0);
    match state {
        CoachShiftState::OnShift => totals.worked_secs += secs,
        CoachShiftState::OnBreak => totals.break_secs += secs,
        CoachShiftState::OnLunch => totals.lunch_secs += secs,
        CoachShiftState::OffShift => {}
    }
}

/// "7h 30m", "45m", or "0m" for an hour summary.
pub fn fmt_seconds_short(secs: i64) -> String {
    let secs = secs.max(0);
    let hours = secs / 3600;
    let minutes = (secs % 3600) / 60;
    if hours == 0 {
        format!("{}m", minutes)
    } else if minutes == 0 {
        format!("{}h", hours)
    } else {
        format!("{}h {}m", hours, minutes)
    }
}

/// "02:14:07" for a live timer that ticks every second.
pub fn fmt_clock_timer(secs: i64) -> String {
    let secs = secs.max(0);
    format!(
        "{:02}:{:02}:{:02}",
        secs / 3600,
        (secs % 3600) / 60,
        secs % 60
    )
}

/// A student on a recurring class roster. The id keeps the same person linked
/// across every date, even when two students share a first name.
#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Eq)]
pub struct ClassStudent {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    /// Optional line such as "parent picks up at 7" or "knee brace".
    #[serde(default)]
    pub note: String,
    /// Who to call if something happens during class: a name and phone in one
    /// line. Older saved rosters simply have no contact on file.
    #[serde(default)]
    pub emergency_contact: Option<String>,
    /// True once a signed waiver is on file. Older saved students default to
    /// false so the front desk sees a clear "No waiver" flag at check-in.
    #[serde(default)]
    pub waiver_signed: bool,
}

/// A one-day trial or drop-in attendee. Unlike a roster student, this person is
/// saved only on one class date and never appears on the recurring roster.
#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Eq)]
pub struct DropIn {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub status: AttendanceStatus,
    #[serde(default)]
    pub note: String,
    /// True once this trial attendee has a signed waiver on file.
    #[serde(default)]
    pub waiver_signed: bool,
}

/// One student's attendance on one class date.
#[derive(Serialize, Deserialize, Clone, Default)]
pub struct ClassAttendance {
    #[serde(default)]
    pub student_id: String,
    #[serde(default)]
    pub status: AttendanceStatus,
    #[serde(default)]
    pub note: String,
}

/// Attendance for a single occurrence of a recurring class. The roster is
/// shared by every date, while these records are kept separately per date.
#[derive(Serialize, Deserialize, Clone, Default)]
pub struct ClassSession {
    /// The class date as YYYY-MM-DD.
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub entries: Vec<ClassAttendance>,
    /// One-day trial or drop-in attendees for this date only. They never join
    /// the recurring roster and older saved files simply have none.
    #[serde(default)]
    pub drop_ins: Vec<DropIn>,
}

impl ClassSession {
    /// Make sure every roster student has a row for this date and drop rows for
    /// students who were removed from the roster.
    pub fn ensure_roster(&mut self, roster: &[ClassStudent]) {
        for student in roster {
            if !self
                .entries
                .iter()
                .any(|entry| entry.student_id == student.id)
            {
                self.entries.push(ClassAttendance {
                    student_id: student.id.clone(),
                    status: AttendanceStatus::Unmarked,
                    note: String::new(),
                });
            }
        }
        self.entries
            .retain(|entry| roster.iter().any(|student| student.id == entry.student_id));
    }

    pub fn entry(&self, student_id: &str) -> Option<&ClassAttendance> {
        self.entries
            .iter()
            .find(|entry| entry.student_id == student_id)
    }

    pub fn entry_mut(&mut self, student_id: &str) -> Option<&mut ClassAttendance> {
        self.entries
            .iter_mut()
            .find(|entry| entry.student_id == student_id)
    }
}

#[derive(Serialize, Deserialize, Clone)]
pub struct BusyRule {
    pub id: String,
    #[serde(default)]
    pub location: String,
    /// Optional floor, court, zone or station label shown on the lobby flight
    /// board and the week sheet. Blank means the venue name is used instead.
    #[serde(default)]
    pub zone: String,
    pub start: u32,
    pub end: u32,
    #[serde(default)]
    pub days: Vec<u8>,
    #[serde(default)]
    pub label: String,
    /// Palette slot for this class's block on the week sheet, so a class keeps
    /// the same color every week. Older saved files default to the first color.
    #[serde(default)]
    pub tint: u8,
    /// The coach who runs this class. Empty means the class blocks every coach
    /// at the venue, which is the usual case for a shared gym or field.
    #[serde(default)]
    pub coach_id: String,
    /// Optional school or calendar year for a recurring class, such as
    /// `2026-2027`. It is a label only: the class still repeats every listed
    /// weekday with no start or end date. Older saved files are blank.
    #[serde(default)]
    pub calendar_year: String,
    /// Class or plain busy block. Older saved files are classes.
    #[serde(default)]
    pub kind: BusyKind,
    /// Students who normally attend this class. Shared by every date.
    #[serde(default)]
    pub roster: Vec<ClassStudent>,
    /// Attendance for each date the coach has checked in, keyed by YYYY-MM-DD.
    #[serde(default)]
    pub sessions: Vec<ClassSession>,
    /// Coaches explicitly assigned to run this class. Empty means the class
    /// uses its `coach_id` when one is set, or every coach at the venue for a
    /// whole-venue class.
    #[serde(default)]
    pub assigned_coaches: Vec<String>,
    /// A student cap chosen by the front desk. None uses the 8-per-coach
    /// guideline, so most classes need no extra setting.
    #[serde(default)]
    pub capacity_override: Option<u32>,
    /// Front-desk permission to go past the capacity guideline for a larger
    /// group or a high-headcount sport. The roster is never silently capped.
    #[serde(default)]
    pub allow_over_capacity: bool,
    /// Why the front desk allowed the larger group.
    #[serde(default)]
    pub capacity_note: String,
}

/// The default class guideline: eight students for each assigned coach.
pub const CLASS_GUIDELINE_PER_COACH: usize = 8;

impl BusyRule {
    pub fn applies_on(&self, weekday: usize) -> bool {
        self.days.is_empty() || self.days.contains(&(weekday as u8))
    }

    /// The saved attendance for one class date, if the coach has opened it.
    pub fn session_for_date(&self, date: &str) -> Option<&ClassSession> {
        self.sessions.iter().find(|session| session.date == date)
    }

    /// Get the attendance for one date, creating it from the current roster if
    /// this is the first check-in on that date.
    pub fn session_mut(&mut self, date: &str) -> &mut ClassSession {
        if !self.sessions.iter().any(|session| session.date == date) {
            self.sessions.push(ClassSession {
                date: date.to_string(),
                entries: Vec::new(),
                drop_ins: Vec::new(),
            });
        }
        let index = self
            .sessions
            .iter()
            .position(|session| session.date == date)
            .unwrap_or(0);
        self.sessions[index].ensure_roster(&self.roster);
        &mut self.sessions[index]
    }

    /// A student's status for a date, or Unmarked when nothing is saved yet.
    pub fn attendance(&self, date: &str, student_id: &str) -> AttendanceStatus {
        self.session_for_date(date)
            .and_then(|session| session.entry(student_id))
            .map(|entry| entry.status)
            .unwrap_or_default()
    }

    /// Set one student's status on one date. Returns false when the student is
    /// no longer on the roster.
    pub fn set_attendance(
        &mut self,
        date: &str,
        student_id: &str,
        status: AttendanceStatus,
    ) -> bool {
        if !self
            .roster
            .iter()
            .any(|student| student.id == student_id)
        {
            return false;
        }
        let session = self.session_mut(date);
        match session.entry_mut(student_id) {
            Some(entry) => {
                entry.status = status;
                true
            }
            None => false,
        }
    }

    /// Save the short note beside one student's check-in.
    pub fn set_attendance_note(&mut self, date: &str, student_id: &str, note: &str) -> bool {
        if !self
            .roster
            .iter()
            .any(|student| student.id == student_id)
        {
            return false;
        }
        let session = self.session_mut(date);
        match session.entry_mut(student_id) {
            Some(entry) => {
                entry.note = note.to_string();
                true
            }
            None => false,
        }
    }

    /// Mark everyone on the roster present for this date. Returns how many
    /// students were changed.
    pub fn mark_all_present(&mut self, date: &str) -> usize {
        let session = self.session_mut(date);
        let mut changed = 0;
        for entry in session.entries.iter_mut() {
            if entry.status != AttendanceStatus::Present {
                entry.status = AttendanceStatus::Present;
                changed += 1;
            }
        }
        changed
    }

    /// Add a student to the shared roster and to the date being checked in.
    /// Returns the new student id, or None when the name is blank.
    pub fn add_student(&mut self, date: &str, name: &str, note: &str) -> Option<String> {
        let name = name.trim();
        if name.is_empty() {
            return None;
        }
        let mut number = self.roster.len() + 1;
        let id = loop {
            let candidate = if self.id.trim().is_empty() {
                format!("student-{number}")
            } else {
                format!("{}-student-{number}", self.id)
            };
            if !self.roster.iter().any(|student| student.id == candidate) {
                break candidate;
            }
            number += 1;
        };
        self.roster.push(ClassStudent {
            id: id.clone(),
            name: name.to_string(),
            note: note.trim().to_string(),
            emergency_contact: None,
            waiver_signed: false,
        });
        self.session_mut(date);
        Some(id)
    }

    /// Update one roster student's emergency contact. A blank value clears it.
    pub fn set_emergency_contact(&mut self, student_id: &str, contact: &str) -> bool {
        let Some(student) = self.roster.iter_mut().find(|s| s.id == student_id) else {
            return false;
        };
        let trimmed = contact.trim();
        student.emergency_contact = if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        };
        true
    }

    /// Tick or untick the signed-waiver flag for one roster student.
    pub fn set_waiver_signed(&mut self, student_id: &str, signed: bool) -> bool {
        match self.roster.iter_mut().find(|s| s.id == student_id) {
            Some(student) => {
                student.waiver_signed = signed;
                true
            }
            None => false,
        }
    }

    /// The one-day drop-ins saved for a class date.
    pub fn drop_ins_for_date(&self, date: &str) -> Vec<DropIn> {
        self.session_for_date(date)
            .map(|session| session.drop_ins.clone())
            .unwrap_or_default()
    }

    /// Add a trial or drop-in attendee to one class date only. The recurring
    /// roster is left untouched.
    pub fn add_drop_in(&mut self, date: &str, name: &str) -> Option<String> {
        let name = name.trim();
        if name.is_empty() {
            return None;
        }
        let prefix = if self.id.trim().is_empty() {
            "drop".to_string()
        } else {
            format!("{}-drop", self.id)
        };
        let session = self.session_mut(date);
        let mut number = session.drop_ins.len() + 1;
        let id = loop {
            let candidate = format!("{prefix}-{number}");
            if !session.drop_ins.iter().any(|drop| drop.id == candidate) {
                break candidate;
            }
            number += 1;
        };
        session.drop_ins.push(DropIn {
            id: id.clone(),
            name: name.to_string(),
            status: AttendanceStatus::Unmarked,
            note: String::new(),
            waiver_signed: false,
        });
        Some(id)
    }

    /// Remove a drop-in from one class date. Returns false when it is not there.
    pub fn remove_drop_in(&mut self, date: &str, drop_id: &str) -> bool {
        match self.sessions.iter_mut().find(|session| session.date == date) {
            Some(session) => {
                let before = session.drop_ins.len();
                session.drop_ins.retain(|drop| drop.id != drop_id);
                before != session.drop_ins.len()
            }
            None => false,
        }
    }

    /// Mark one drop-in present, late, absent or excused on its class date.
    pub fn set_drop_in_status(
        &mut self,
        date: &str,
        drop_id: &str,
        status: AttendanceStatus,
    ) -> bool {
        match self.sessions.iter_mut().find(|session| session.date == date) {
            Some(session) => match session.drop_ins.iter_mut().find(|drop| drop.id == drop_id) {
                Some(drop) => {
                    drop.status = status;
                    true
                }
                None => false,
            },
            None => false,
        }
    }

    /// Save the short note beside a drop-in's check-in.
    pub fn set_drop_in_note(&mut self, date: &str, drop_id: &str, note: &str) -> bool {
        match self.sessions.iter_mut().find(|session| session.date == date) {
            Some(session) => match session.drop_ins.iter_mut().find(|drop| drop.id == drop_id) {
                Some(drop) => {
                    drop.note = note.to_string();
                    true
                }
                None => false,
            },
            None => false,
        }
    }

    /// Tick or untick a one-day drop-in's signed-waiver flag.
    pub fn set_drop_in_waiver(&mut self, date: &str, drop_id: &str, signed: bool) -> bool {
        match self.sessions.iter_mut().find(|session| session.date == date) {
            Some(session) => match session.drop_ins.iter_mut().find(|drop| drop.id == drop_id) {
                Some(drop) => {
                    drop.waiver_signed = signed;
                    true
                }
                None => false,
            },
            None => false,
        }
    }

    /// Remove a student from the roster and every saved date.
    pub fn remove_student(&mut self, student_id: &str) {
        self.roster.retain(|student| student.id != student_id);
        for session in self.sessions.iter_mut() {
            session
                .entries
                .retain(|entry| entry.student_id != student_id);
        }
    }

    /// Replace the whole roster while keeping attendance for students who stay.
    /// Used by the class editor so adding or removing a name there also updates
    /// the check-in list.
    pub fn set_roster(&mut self, roster: Vec<ClassStudent>) {
        self.roster = roster;
        for session in self.sessions.iter_mut() {
            session.ensure_roster(&self.roster);
        }
    }

    /// (present, total) for one date. Late counts as present, matching how a
    /// coach thinks about who showed up. One-day drop-ins count too.
    pub fn attendance_summary(&self, date: &str) -> (usize, usize) {
        let session = self.session_for_date(date);
        let drop_ins = session.map(|s| s.drop_ins.len()).unwrap_or(0);
        let total = session
            .map(|s| s.entries.len())
            .unwrap_or(self.roster.len())
            .max(self.roster.len())
            + drop_ins;
        let present = session
            .map(|s| {
                s.entries
                    .iter()
                    .filter(|entry| entry.status.is_attending())
                    .count()
                    + s.drop_ins
                        .iter()
                        .filter(|drop| drop.status.is_attending())
                        .count()
            })
            .unwrap_or(0);
        (present, total)
    }

    pub fn is_busy_block(&self) -> bool {
        self.kind == BusyKind::Busy
    }

    /// The name to show on the sheet, the list and the phone page.
    pub fn title(&self) -> String {
        let label = self.label.trim();
        if !label.is_empty() {
            label.to_string()
        } else if self.is_busy_block() {
            "Busy time".to_string()
        } else {
            "Class".to_string()
        }
    }

    /// How many coaches count toward this class's guideline. An explicit list
    /// wins; otherwise a class run by one coach counts one, and a whole-venue
    /// class counts the coaches who teach at that venue.
    pub fn assigned_coach_count(&self, venue_coach_count: usize) -> usize {
        if !self.assigned_coaches.is_empty() {
            self.assigned_coaches.len()
        } else if !self.coach_id.trim().is_empty() {
            1
        } else {
            venue_coach_count.max(1)
        }
    }

    /// The class limit: a front-desk override when set, otherwise eight spots
    /// for each assigned coach. It is a guideline, never a blocker.
    pub fn capacity_limit(&self, venue_coach_count: usize) -> usize {
        match self.capacity_override {
            Some(limit) if limit > 0 => limit as usize,
            _ => CLASS_GUIDELINE_PER_COACH * self.assigned_coach_count(venue_coach_count),
        }
    }

    pub fn enrolled(&self) -> usize {
        self.roster.len()
    }

    /// True only when the roster is past the limit and the front desk has not
    /// allowed a larger group. The screen shows this as a warning with a clear
    /// override tick.
    pub fn is_over_capacity(&self, venue_coach_count: usize) -> bool {
        !self.allow_over_capacity && self.enrolled() > self.capacity_limit(venue_coach_count)
    }

    /// "6 / 8" for the class list and check-in card.
    pub fn capacity_label(&self, venue_coach_count: usize) -> String {
        format!(
            "{} / {}",
            self.enrolled(),
            self.capacity_limit(venue_coach_count)
        )
    }
}

/// Where a missed class stands: still available, already put on the calendar,
/// done, or past its makeup window.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum MakeupStatus {
    #[default]
    Available,
    Scheduled,
    Completed,
    Expired,
}

impl MakeupStatus {
    pub fn label(self) -> &'static str {
        match self {
            MakeupStatus::Available => "Available",
            MakeupStatus::Scheduled => "Scheduled",
            MakeupStatus::Completed => "Completed",
            MakeupStatus::Expired => "Expired",
        }
    }

    /// True while the credit can still be booked or marked done.
    pub fn is_open(self) -> bool {
        matches!(self, MakeupStatus::Available | MakeupStatus::Scheduled)
    }
}

/// The default number of days a family has to use a makeup credit.
pub const MAKEUP_WINDOW_DAYS: u32 = 14;

/// One missed regular class and the makeup credit that follows it. This is
/// kept apart from private lesson attendance and from the class roster, so the
/// office can see a missed class even after the roster changes.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct MakeupEntry {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub student_id: String,
    #[serde(default)]
    pub student_name: String,
    #[serde(default)]
    pub class_id: String,
    #[serde(default)]
    pub class_name: String,
    #[serde(default)]
    pub coach_id: String,
    /// The coach's name at the time of the absence, kept as text so an old
    /// makeup still reads correctly after a coach is renamed or removed.
    #[serde(default)]
    pub coach: String,
    #[serde(default)]
    pub missed_date: String,
    #[serde(default = "default_makeup_window")]
    pub window_days: u32,
    #[serde(default)]
    pub deadline_date: String,
    /// The days or times a makeup may be taken, such as "Sat mornings".
    #[serde(default)]
    pub allowed_days: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub status: MakeupStatus,
    /// The date the family picked for the makeup, when one is booked.
    #[serde(default)]
    pub scheduled_date: String,
    /// Details for the scheduled makeup, such as "with Coach Riley, court 2".
    #[serde(default)]
    pub scheduled_note: String,
    /// True when FirstServe created this from an Absent mark, so flipping the
    /// student back to Present can remove an unused credit.
    #[serde(default)]
    pub auto_created: bool,
}

fn default_makeup_window() -> u32 {
    MAKEUP_WINDOW_DAYS
}

impl MakeupEntry {
    /// The deadline `window_days` after a missed class. A blank or unreadable
    /// date stays blank instead of inventing a window.
    pub fn deadline_after(missed_date: &str, window_days: u32) -> String {
        parse_date(missed_date)
            .map(|day| date_key(day + Duration::days(window_days as i64)))
            .unwrap_or_default()
    }

    /// The status to show today. An available credit quietly becomes Expired
    /// once its deadline has passed, even before anyone opens the screen.
    pub fn status_on(&self, today_key: &str) -> MakeupStatus {
        if self.status == MakeupStatus::Available
            && !self.deadline_date.is_empty()
            && self.deadline_date.as_str() < today_key
        {
            MakeupStatus::Expired
        } else {
            self.status
        }
    }

    /// A one-line label for lists and exports.
    pub fn display_name(&self) -> String {
        if self.student_name.trim().is_empty() {
            "Student".to_string()
        } else {
            self.student_name.clone()
        }
    }
}

/// How FirstServe hands an email to the coach. The first four need no mail
/// server at all; Direct SMTP is the only one that sends silently on its own.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum EmailHandoffMode {
    /// Open a pre-filled Gmail compose window in the browser.
    #[default]
    GmailCompose,
    /// Open the computer's own mail app with mailto:.
    MailApp,
    /// Write an .eml draft (with attachments) and open it in the mail app.
    EmlDraft,
    /// Copy the whole message so it can be pasted into any webmail.
    Clipboard,
    /// Send directly through an SMTP account (needed for automatic alerts).
    Smtp,
}

impl EmailHandoffMode {
    pub fn label(self) -> &'static str {
        match self {
            EmailHandoffMode::GmailCompose => "Gmail in the browser",
            EmailHandoffMode::MailApp => "My mail app",
            EmailHandoffMode::EmlDraft => "Draft with attachments",
            EmailHandoffMode::Clipboard => "Copy to clipboard",
            EmailHandoffMode::Smtp => "Direct SMTP",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            EmailHandoffMode::GmailCompose => {
                "Opens Gmail already filled in. Best for a Gmail or Google Workspace account."
            }
            EmailHandoffMode::MailApp => {
                "Opens Thunderbird, Outlook, Apple Mail or whatever mail app this computer uses."
            }
            EmailHandoffMode::EmlDraft => {
                "Writes a draft file and opens it in the mail app, with flyers or lists attached."
            }
            EmailHandoffMode::Clipboard => {
                "Copies the whole message so it can be pasted into any webmail. No setup."
            }
            EmailHandoffMode::Smtp => {
                "Sends quietly through a mail account. Needed for automatic booking alerts."
            }
        }
    }

    pub fn is_smtp(self) -> bool {
        self == EmailHandoffMode::Smtp
    }
}

#[derive(Serialize, Deserialize, Clone)]
pub struct EmailSettings {
    #[serde(default)]
    pub enabled: bool,
    /// Which hand-off the coach wants. Older saved desks open on Gmail in the
    /// browser, which needs no server details.
    #[serde(default)]
    pub handoff: EmailHandoffMode,
    /// Optional reply-to so parent replies land in the right inbox.
    #[serde(default)]
    pub reply_to: String,
    #[serde(default)]
    pub host: String,
    #[serde(default = "default_smtp_port")]
    pub port: u16,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub password: String,
    #[serde(default)]
    pub from: String,
    #[serde(default)]
    pub ssl: bool,
}

fn default_smtp_port() -> u16 {
    587
}

impl Default for EmailSettings {
    fn default() -> Self {
        EmailSettings {
            enabled: false,
            handoff: EmailHandoffMode::default(),
            reply_to: String::new(),
            host: String::new(),
            port: default_smtp_port(),
            username: String::new(),
            password: String::new(),
            from: String::new(),
            ssl: false,
        }
    }
}

impl EmailSettings {
    pub fn is_configured(&self) -> bool {
        !self.host.trim().is_empty()
            && !self.username.trim().is_empty()
            && !self.password.is_empty()
            && !self.from.trim().is_empty()
    }
}

/// How the front-desk helper gets its answers. The on-PC mode needs no
/// internet, account or key. The other two send the question and a short
/// summary of the desk to the AI service the gym chose.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AiMode {
    /// Built-in answers read straight from the saved desk, on this computer.
    #[default]
    Offline,
    /// Ollama, LM Studio or another model on the gym's own network.
    SelfHosted,
    /// A paid OpenAI-compatible service such as OpenAI or OpenRouter.
    Paid,
}

impl AiMode {
    pub const ALL: [AiMode; 3] = [AiMode::Offline, AiMode::SelfHosted, AiMode::Paid];

    pub fn label(self) -> &'static str {
        match self {
            AiMode::Offline => "On this PC",
            AiMode::SelfHosted => "Self-hosted",
            AiMode::Paid => "Paid AI",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            AiMode::Offline => {
                "Answers from your saved desk with no internet, account or key. Best for quick day-to-day questions."
            }
            AiMode::SelfHosted => {
                "Use a model running on this computer or the gym's network, such as Ollama or LM Studio."
            }
            AiMode::Paid => {
                "Use a paid OpenAI-compatible service such as OpenAI, OpenRouter or Groq."
            }
        }
    }

}

/// Which parts of the desk the helper is allowed to read. Every box starts
/// ticked, so the helper is useful on day one; a gym can untick an area (for
/// example money) and the helper never sees those records again. This is a
/// transparency switch, not a security login: anyone at the shared desk can
/// change it.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct AiAccess {
    #[serde(default = "default_true")]
    pub schedule: bool,
    #[serde(default = "default_true")]
    pub bookings: bool,
    #[serde(default = "default_true")]
    pub money: bool,
    #[serde(default = "default_true")]
    pub supplies: bool,
    #[serde(default = "default_true")]
    pub team: bool,
}

impl Default for AiAccess {
    fn default() -> Self {
        AiAccess {
            schedule: true,
            bookings: true,
            money: true,
            supplies: true,
            team: true,
        }
    }
}

impl AiAccess {
    /// Every checkbox in the order the helper screen shows it: id, plain name,
    /// one line, and its value. Keeping the list here means the screen and the
    /// saved desk can never drift apart.
    pub fn rows(&self) -> [(&'static str, &'static str, &'static str, bool); 5] {
        [
            (
                "schedule",
                "Schedule and open times",
                "Classes, open times and venues.",
                self.schedule,
            ),
            (
                "bookings",
                "Bookings and waiting requests",
                "Private lessons, requests and makeup credits.",
                self.bookings,
            ),
            (
                "money",
                "Money and payments",
                "Amounts due, paid ticks and payment reminders.",
                self.money,
            ),
            (
                "supplies",
                "Shop and supplies",
                "Stock counts and low-stock lines.",
                self.supplies,
            ),
            (
                "team",
                "Coaches and time clock",
                "Coach names and missing clock-outs.",
                self.team,
            ),
        ]
    }

    pub fn set(&mut self, id: &str, on: bool) -> bool {
        let slot = match id {
            "schedule" => &mut self.schedule,
            "bookings" => &mut self.bookings,
            "money" => &mut self.money,
            "supplies" => &mut self.supplies,
            "team" => &mut self.team,
            _ => return false,
        };
        if *slot == on {
            return false;
        }
        *slot = on;
        true
    }

    pub fn count(&self) -> usize {
        [self.schedule, self.bookings, self.money, self.supplies, self.team]
            .iter()
            .filter(|on| **on)
            .count()
    }
}

/// The helper's connection and privacy choices. Every field has a default, so
/// a desk saved before the helper existed opens on the on-PC mode.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct AiSettings {
    #[serde(default)]
    pub mode: AiMode,
    /// The base address, for example http://localhost:11434 or
    /// https://api.openai.com/v1. The app adds the chat path.
    #[serde(default = "default_ai_base")]
    pub base_url: String,
    /// The model name the service expects, for example llama3.2 or gpt-4o-mini.
    #[serde(default = "default_ai_model")]
    pub model: String,
    /// Saved on this computer. Empty for a self-hosted model that needs none.
    #[serde(default)]
    pub api_key: String,
    /// Off by default: a paid service only sees counts and times, not player or
    /// parent names, until the person turns this on.
    #[serde(default)]
    pub include_names: bool,
    /// The desk areas the helper may read. Defaults to all five, so an older
    /// desk opens with the same helpful answers it had before.
    #[serde(default)]
    pub access: AiAccess,
}

fn default_ai_base() -> String {
    "http://localhost:11434".to_string()
}

fn default_ai_model() -> String {
    "llama3.2".to_string()
}

impl Default for AiSettings {
    fn default() -> Self {
        AiSettings {
            mode: AiMode::Offline,
            base_url: default_ai_base(),
            model: default_ai_model(),
            api_key: String::new(),
            include_names: false,
            access: AiAccess::default(),
        }
    }
}

impl AiSettings {
    /// Whether the chosen mode has enough details to ask a question. The on-PC
    /// mode always works because it reads the saved desk directly.
    pub fn ready(&self) -> bool {
        match self.mode {
            AiMode::Offline => true,
            AiMode::SelfHosted => {
                !self.base_url.trim().is_empty() && !self.model.trim().is_empty()
            }
            AiMode::Paid => {
                !self.base_url.trim().is_empty()
                    && !self.model.trim().is_empty()
                    && !self.api_key.trim().is_empty()
            }
        }
    }

    /// A short name for the service, used in the status pill and chat.
    pub fn service_name(&self) -> String {
        let base = self.base_url.trim();
        if base.contains("openai.com") {
            "OpenAI".to_string()
        } else if base.contains("openrouter.ai") {
            "OpenRouter".to_string()
        } else if base.contains("groq.com") {
            "Groq".to_string()
        } else if base.contains("localhost") || base.contains("127.0.0.1") {
            "this computer".to_string()
        } else if base.is_empty() {
            "your AI service".to_string()
        } else {
            base.trim_start_matches("https://")
                .trim_start_matches("http://")
                .split('/')
                .next()
                .unwrap_or("your AI service")
                .to_string()
        }
    }
}

/// A flyer or notice a gym wants to show on the coaches wall. Pictures are
/// optional: without one the wall draws a clean text poster instead.
#[derive(Serialize, Deserialize, Clone)]
pub struct Ad {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub caption: String,
    /// The gym, club or venue the notice belongs to.
    #[serde(default)]
    pub venue: String,
    /// A picture copied into the app's own folder.
    #[serde(default)]
    pub image: String,
    #[serde(default = "default_ad_seconds")]
    pub seconds: u32,
    #[serde(default = "default_true")]
    pub active: bool,
    /// Also list this flyer on the parents' download page reached by the
    /// flyers QR code on the wall. Off means it is only a wall notice.
    #[serde(default = "default_true")]
    pub flyer: bool,
}

impl Ad {
    /// A flyer is downloadable when it is switched on, marked for the flyers
    /// page, and has a picture the gym uploaded.
    pub fn downloadable(&self) -> bool {
        self.active && self.flyer && !self.image.trim().is_empty()
    }
}

fn default_ad_seconds() -> u32 {
    8
}

fn default_true() -> bool {
    true
}

/// A full-page flyer uploaded straight to the parents' phone flyers page.
/// Unlike a wall notice, it does not cycle on the lobby screen: it is a page
/// in the scrollable stack parents open from the FLYERS code.
#[derive(Serialize, Deserialize, Clone)]
pub struct Flyer {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub venue: String,
    /// A picture or PDF copied into the app's own folder.
    #[serde(default)]
    pub image: String,
    #[serde(default = "default_true")]
    pub active: bool,
    #[serde(default)]
    pub added: String,
}

impl Flyer {
    /// A flyer appears on the phone page when it is switched on and has a file.
    pub fn ready(&self) -> bool {
        self.active && !self.image.trim().is_empty()
    }

    pub fn is_pdf(&self) -> bool {
        self.image
            .rsplit_once('.')
            .map(|(_, ext)| ext.eq_ignore_ascii_case("pdf"))
            .unwrap_or(false)
    }
}

/// The coach's everyday teaching hours. When this is on, the app fills every
/// allowed day with bookable lesson times by itself, so a parent can pick any
/// free time without the coach opening slots one by one. Classes, busy blocks,
/// time off and bookings take options away from that default.
#[derive(Serialize, Deserialize, Clone)]
pub struct OpenHours {
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// First bookable minute of the day, in minutes since midnight.
    #[serde(default = "default_open_start")]
    pub start: u32,
    /// Last minute a lesson may end, in minutes since midnight.
    #[serde(default = "default_open_end")]
    pub end: u32,
    /// Lesson length used to fill each day.
    #[serde(default = "default_open_duration")]
    pub duration: u32,
    /// Weekdays that are open by default, 0 = Monday.
    #[serde(default = "default_open_days")]
    pub days: Vec<u8>,
    /// How many weeks ahead the app keeps filled.
    #[serde(default = "default_open_weeks")]
    pub weeks_ahead: u32,
}

fn default_open_start() -> u32 {
    8 * 60
}

fn default_open_end() -> u32 {
    20 * 60
}

fn default_open_duration() -> u32 {
    60
}

fn default_open_days() -> Vec<u8> {
    vec![0, 1, 2, 3, 4, 5, 6]
}

fn default_open_weeks() -> u32 {
    8
}

impl Default for OpenHours {
    fn default() -> Self {
        OpenHours {
            enabled: true,
            start: default_open_start(),
            end: default_open_end(),
            duration: default_open_duration(),
            days: default_open_days(),
            weeks_ahead: default_open_weeks(),
        }
    }
}

/// A default time the coach took off the parents' list by hand. Without this,
/// the next automatic fill would put it straight back.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct AutoOff {
    pub coach_id: String,
    pub date: String,
    pub start: u32,
}

/// Something the gym sells at the front desk: water, snacks, leotards, tape.
/// The category is free text with a few starter suggestions, so a gym is never
/// locked into one kind of shop. `size_or_note` is optional and doubles as a
/// variant name ("Child M", "Blue", "Grips - small").
#[derive(Serialize, Deserialize, Clone, Default)]
pub struct ShopItem {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub price_cents: u32,
    #[serde(default)]
    pub stock_qty: i32,
    #[serde(default = "default_low_stock")]
    pub low_stock_threshold: i32,
    #[serde(default)]
    pub size_or_note: Option<String>,
    /// Archived items stay in the sales history but leave the selling list.
    #[serde(default)]
    pub archived: bool,
}

fn default_low_stock() -> i32 {
    3
}

/// One item sold at the front desk. The item name and price are copied onto the
/// sale, so editing or removing the product later never rewrites old receipts.
#[derive(Serialize, Deserialize, Clone, Default)]
pub struct ShopSale {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub item_id: String,
    #[serde(default)]
    pub item_name: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub quantity: i32,
    #[serde(default)]
    pub unit_price_cents: u32,
    #[serde(default)]
    pub total_cents: u32,
    /// Cash, Card, Other or Booking / Account.
    #[serde(default)]
    pub payment_method: String,
    /// YYYY-MM-DD.
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub buyer_or_note: Option<String>,
}

/// Suggested shop categories. They are chips, not a fixed list: the category
/// box also accepts anything the gym types.
pub const SHOP_CATEGORY_PRESETS: [&str; 4] =
    ["Apparel / Leos", "Snacks & Drinks", "Gear", "Other"];

/// The payment choices at the desk. "Booking / Account" means the item is
/// charged to a lesson account or invoice instead of being paid right then.
pub const SHOP_PAYMENT_METHODS: [&str; 4] =
    ["Cash", "Card", "Other", "Booking / Account"];

/// Totals for one day or one date range, used by the daily summary.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShopSalesSummary {
    pub sales: usize,
    pub units: i32,
    pub gross_cents: u32,
    pub cash_cents: u32,
    pub card_cents: u32,
    pub other_cents: u32,
    pub booking_cents: u32,
}

impl ShopSalesSummary {
    /// Money charged to a booking or account rather than paid at the counter.
    #[cfg(test)]
    pub fn is_booking(&self) -> bool {
        self.booking_cents > 0
    }
}

/// The end-of-day figures a front desk reads out before locking up: the shop
/// takings split by payment, how private lessons went, and who is still on the
/// clock or missing a clock-out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DailyCloseout {
    /// YYYY-MM-DD.
    pub day: String,
    pub sales: ShopSalesSummary,
    pub lessons_booked: usize,
    pub lessons_attended: usize,
    pub lessons_no_show: usize,
    pub lessons_unmarked: usize,
    pub lessons_paid: usize,
    pub lesson_paid_cents: u32,
    pub lesson_due_cents: u32,
    pub missing_clock_outs: Vec<String>,
    pub on_shift: Vec<String>,
    /// Class and private-lesson players with no signed waiver for the day.
    pub unsigned_waivers: usize,
}

impl DailyCloseout {
    /// Plain text for the clipboard, so the numbers can be pasted into a group
    /// chat or the gym's books without retyping them.
    pub fn as_text(&self) -> String {
        let day = parse_date(&self.day)
            .map(fmt_day_long)
            .unwrap_or_else(|| self.day.clone());
        let mut out = format!("FirstServe daily closeout — {day}\n\n");
        out.push_str(&format!(
            "Shop sales: {} ({} sale{}, {} unit{})\n",
            fmt_money(self.sales.gross_cents),
            self.sales.sales,
            if self.sales.sales == 1 { "" } else { "s" },
            self.sales.units,
            if self.sales.units == 1 { "" } else { "s" }
        ));
        out.push_str(&format!(
            "  Cash {} · Card {} · Other {} · Booking/account {}\n\n",
            fmt_money(self.sales.cash_cents),
            fmt_money(self.sales.card_cents),
            fmt_money(self.sales.other_cents),
            fmt_money(self.sales.booking_cents)
        ));
        out.push_str(&format!(
            "Private lessons: {} booked\n",
            self.lessons_booked
        ));
        out.push_str(&format!(
            "  {} attended · {} no-show · {} not marked\n",
            self.lessons_attended, self.lessons_no_show, self.lessons_unmarked
        ));
        out.push_str(&format!(
            "  {} paid · {} collected · {} still due\n\n",
            self.lessons_paid,
            fmt_money(self.lesson_paid_cents),
            fmt_money(self.lesson_due_cents)
        ));
        if self.missing_clock_outs.is_empty() {
            out.push_str("Coach clock-outs: none missing.\n");
        } else {
            out.push_str(&format!(
                "Coach clock-outs missing: {}\n",
                self.missing_clock_outs.join(", ")
            ));
        }
        if self.on_shift.is_empty() {
            out.push_str("Coaches still on shift: none.\n");
        } else {
            out.push_str(&format!(
                "Coaches still on shift: {}\n",
                self.on_shift.join(", ")
            ));
        }
        if self.unsigned_waivers > 0 {
            out.push_str(&format!(
                "Unsigned waivers: {} (check before the next class).\n",
                self.unsigned_waivers
            ));
        } else {
            out.push_str("Unsigned waivers: none.\n");
        }
        out
    }
}

impl ShopItem {
    /// A sellable item that has reached its own low-stock line.
    pub fn is_low_stock(&self) -> bool {
        !self.archived && self.stock_qty <= self.low_stock_threshold
    }

    /// "Water bottle · Child M" for compact sale rows.
    pub fn display_name(&self) -> String {
        let note = self.size_or_note.as_deref().unwrap_or("").trim();
        if note.is_empty() {
            self.name.clone()
        } else {
            format!("{} · {}", self.name, note)
        }
    }
}

// -------------------------------------------------------------- consumables

/// A gym supply the staff use up: chalk, toilet paper, paper towels, cleaner.
/// These are deliberately separate from `ShopItem`, which is customer-facing
/// stock with prices. A supply is never sold at the till; it is counted and
/// restocked, and a low count only tells the front desk to buy more.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct ConsumableItem {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    /// Floor / Chalk, Restroom, Cleaning or First Aid / Other. Free text too.
    #[serde(default)]
    pub category: String,
    /// blocks, boxes, rolls, bottles, cans, packs...
    #[serde(default)]
    pub unit: String,
    #[serde(default)]
    pub quantity_on_hand: i32,
    #[serde(default = "default_supply_low")]
    pub low_threshold: i32,
    /// Optional shelf, closet or storeroom note. Blank stays blank.
    #[serde(default)]
    pub location_note: String,
    /// Optional supplier name or SKU for reordering. Blank stays blank.
    #[serde(default)]
    pub supplier_or_sku: String,
    /// YYYY-MM-DD of the last -1, +1, restock or edit.
    #[serde(default)]
    pub last_updated: String,
    /// A coach or staff member pressed "Flag low" on their phone. The front
    /// desk sees it highlighted even if the count has not crossed the line yet.
    #[serde(default)]
    pub low_reported: bool,
    #[serde(default)]
    pub low_reported_by: String,
    #[serde(default)]
    pub low_reported_at: String,
}

fn default_supply_low() -> i32 {
    2
}

/// How a supply reads at a glance. Out wins over Low, and a staff flag counts
/// as Low so a report from the floor is never lost in a list.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SupplyStatus {
    Ok,
    Low,
    Out,
}

impl SupplyStatus {
    pub fn label(self) -> &'static str {
        match self {
            SupplyStatus::Ok => "OK",
            SupplyStatus::Low => "Low",
            SupplyStatus::Out => "Out",
        }
    }
}

impl ConsumableItem {
    pub fn status(&self) -> SupplyStatus {
        if self.quantity_on_hand <= 0 {
            SupplyStatus::Out
        } else if self.quantity_on_hand <= self.low_threshold || self.low_reported {
            SupplyStatus::Low
        } else {
            SupplyStatus::Ok
        }
    }

    pub fn is_low_or_out(&self) -> bool {
        self.status() != SupplyStatus::Ok
    }

    /// "4 rolls left" for a compact row.
    pub fn count_label(&self) -> String {
        let unit = self.unit.trim();
        if unit.is_empty() {
            self.quantity_on_hand.to_string()
        } else {
            format!("{} {}", self.quantity_on_hand, unit)
        }
    }
}

/// The one-tap state a coach sets from their own phone: running late, needs a
/// substitute, or needs a zone/station swap. It is per coach and per day, so it
/// covers both a private lesson and a group class without picking one.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum SessionStatusKind {
    #[default]
    OnTime,
    Late,
    NeedSub,
    ZoneSwap,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct SessionStatus {
    #[serde(default)]
    pub coach_id: String,
    /// YYYY-MM-DD the status is about.
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub kind: SessionStatusKind,
    /// Minutes late. Ignored unless kind is Late.
    #[serde(default)]
    pub minutes: u32,
    #[serde(default)]
    pub note: String,
    /// Local date and time the coach last tapped a button.
    #[serde(default)]
    pub updated_at: String,
}

impl SessionStatus {
    /// A short headline for the lobby board, for example "Running 10 min late".
    pub fn headline(&self) -> String {
        match self.kind {
            SessionStatusKind::OnTime => "On time".to_string(),
            SessionStatusKind::Late => {
                let minutes = self.minutes.max(5);
                format!("Running {minutes} min late")
            }
            SessionStatusKind::NeedSub => "Needs a substitute".to_string(),
            SessionStatusKind::ZoneSwap => "Zone swap needed".to_string(),
        }
    }

    /// A compact board label that fits under a coach's name.
    pub fn short(&self) -> String {
        match self.kind {
            SessionStatusKind::OnTime => String::new(),
            SessionStatusKind::Late => format!("LATE {}", self.minutes.max(5)),
            SessionStatusKind::NeedSub => "NEED SUB".to_string(),
            SessionStatusKind::ZoneSwap => "ZONE SWAP".to_string(),
        }
    }
}

/// One saved shift handoff, written when the front desk changes over. The text
/// is plain language and also copied to the clipboard for a text or email.
#[derive(Serialize, Deserialize, Clone)]
pub struct ShiftHandoff {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub day: String,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub text: String,
}

// ------------------------------------------------------------ departments

/// The eight jobs a gym desk can be viewed as. The owner/manager keeps a
/// super-user view; these department views let the team look at its own work
/// without taking over the front desk. They are views, not logins.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Department {
    #[default]
    FrontDesk,
    Coaches,
    BoysTeam,
    GirlsTeam,
    RecDirector,
    HealthSafety,
    Billing,
    Board,
}

impl Department {
    pub const ALL: [Department; 8] = [
        Department::FrontDesk,
        Department::Coaches,
        Department::BoysTeam,
        Department::GirlsTeam,
        Department::RecDirector,
        Department::HealthSafety,
        Department::Billing,
        Department::Board,
    ];

    /// The departments a note can be routed to. Front desk and coaches keep
    /// their day-of work in the live screens instead of a queue.
    pub const ROUTE_TARGETS: [Department; 5] = [
        Department::Billing,
        Department::HealthSafety,
        Department::BoysTeam,
        Department::GirlsTeam,
        Department::RecDirector,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Department::FrontDesk => "Front desk",
            Department::Coaches => "Coaches",
            Department::BoysTeam => "Boys team director",
            Department::GirlsTeam => "Girls team director",
            Department::RecDirector => "Rec director",
            Department::HealthSafety => "Health & safety",
            Department::Billing => "Billing",
            Department::Board => "Board of directors",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Department::FrontDesk => "Front desk",
            Department::Coaches => "Coaches",
            Department::BoysTeam => "Boys team",
            Department::GirlsTeam => "Girls team",
            Department::RecDirector => "Rec director",
            Department::HealthSafety => "Health & safety",
            Department::Billing => "Billing",
            Department::Board => "Board",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Department::FrontDesk => {
                "Live day-of control: check-ins, approvals, payments, walk-ins and closeout."
            }
            Department::Coaches => {
                "Assigned sessions, rosters, skill updates and quick phone status taps."
            }
            Department::BoysTeam => {
                "Boys team roster and meet readiness, with skill review and sign-off."
            }
            Department::GirlsTeam => {
                "Girls team roster and meet readiness, with skill review and sign-off."
            }
            Department::RecDirector => {
                "A high-level operations snapshot, season notes and schedule oversight."
            }
            Department::HealthSafety => {
                "Incident and hazard log, plus athlete medical and return-to-play flags."
            }
            Department::Billing => {
                "Account balances, payments, credits, refunds, fees and filtered exports."
            }
            Department::Board => {
                "A clean roll-up of enrollment, attendance, money, safety and supplies."
            }
        }
    }

}

/// Open, being worked, or finished. A routed note keeps its history until a
/// department marks it done; it is never deleted by a view change.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum HandoffStatus {
    #[default]
    Open,
    InProgress,
    Done,
}

impl HandoffStatus {
    pub fn label(self) -> &'static str {
        match self {
            HandoffStatus::Open => "Open",
            HandoffStatus::InProgress => "In progress",
            HandoffStatus::Done => "Done",
        }
    }

    pub fn next(self) -> Self {
        match self {
            HandoffStatus::Open => HandoffStatus::InProgress,
            HandoffStatus::InProgress => HandoffStatus::Done,
            HandoffStatus::Done => HandoffStatus::Open,
        }
    }
}

/// One note or follow-up routed to a department. Any screen can add one; the
/// target department sees it in its own queue. The desk never has to remember
/// who was told what.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct DepartmentItem {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub department: Department,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub detail: String,
    #[serde(default)]
    pub status: HandoffStatus,
    /// Who sent it, for example "Front desk" or "Coach Riley".
    #[serde(default)]
    pub source: String,
    /// YYYY-MM-DD it is about, if any.
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub created_at: String,
}

/// A light incident or hazard entry for the health & safety department.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum IncidentSeverity {
    #[default]
    Low,
    Medium,
    High,
}

impl IncidentSeverity {
    pub fn label(self) -> &'static str {
        match self {
            IncidentSeverity::Low => "Low",
            IncidentSeverity::Medium => "Medium",
            IncidentSeverity::High => "High",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum IncidentStatus {
    #[default]
    Open,
    InReview,
    Closed,
}

impl IncidentStatus {
    pub fn label(self) -> &'static str {
        match self {
            IncidentStatus::Open => "Open",
            IncidentStatus::InReview => "In review",
            IncidentStatus::Closed => "Closed",
        }
    }

    pub fn next(self) -> Self {
        match self {
            IncidentStatus::Open => IncidentStatus::InReview,
            IncidentStatus::InReview => IncidentStatus::Closed,
            IncidentStatus::Closed => IncidentStatus::Open,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct SafetyIncident {
    #[serde(default)]
    pub id: String,
    /// YYYY-MM-DD.
    #[serde(default)]
    pub date: String,
    /// HH:MM, free text so "4:10 PM" is acceptable.
    #[serde(default)]
    pub time: String,
    #[serde(default)]
    pub zone: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub severity: IncidentSeverity,
    #[serde(default)]
    pub follow_up: IncidentStatus,
    #[serde(default)]
    pub athlete: String,
    #[serde(default)]
    pub reported_by: String,
    #[serde(default)]
    pub created_at: String,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum SafetyFlagKind {
    #[default]
    Medical,
    ReturnToPlay,
    Allergy,
    Other,
}

impl SafetyFlagKind {
    pub fn label(self) -> &'static str {
        match self {
            SafetyFlagKind::Medical => "Medical",
            SafetyFlagKind::ReturnToPlay => "Return to play",
            SafetyFlagKind::Allergy => "Allergy",
            SafetyFlagKind::Other => "Other",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            SafetyFlagKind::Medical => "MEDICAL",
            SafetyFlagKind::ReturnToPlay => "RETURN TO PLAY",
            SafetyFlagKind::Allergy => "ALLERGY",
            SafetyFlagKind::Other => "SAFETY",
        }
    }
}

/// A standing athlete safety note, matched by name across classes and private
/// lessons. Keeping it separate from the roster means a flag follows the child
/// from one class to the next.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct AthleteSafetyFlag {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub athlete: String,
    #[serde(default)]
    pub kind: SafetyFlagKind,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub active: bool,
    #[serde(default)]
    pub updated_at: String,
}

/// A credit or refund on a family account, tracked by the billing department.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum BillingAdjustmentKind {
    #[default]
    Credit,
    Refund,
}

impl BillingAdjustmentKind {
    pub fn label(self) -> &'static str {
        match self {
            BillingAdjustmentKind::Credit => "Credit",
            BillingAdjustmentKind::Refund => "Refund",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct BillingAdjustment {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub account: String,
    #[serde(default)]
    pub kind: BillingAdjustmentKind,
    #[serde(default)]
    pub amount_cents: u32,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub handled: bool,
}

impl BillingAdjustment {
    /// The sign shown beside an amount, so a credit never looks like a fee.
    pub fn signed_label(&self) -> String {
        format!("-{}", fmt_money(self.amount_cents))
    }
}

/// Which competitive program a team coach belongs to. Stored separately from
/// Coach so an older saved desk opens without a migration and every coach
/// literal does not need a new field.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum TeamProgram {
    #[default]
    Unassigned,
    Boys,
    Girls,
}

impl TeamProgram {
    pub fn label(self) -> &'static str {
        match self {
            TeamProgram::Unassigned => "No program yet",
            TeamProgram::Boys => "Boys team",
            TeamProgram::Girls => "Girls team",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct TeamProgramAssignment {
    #[serde(default)]
    pub coach_id: String,
    #[serde(default)]
    pub program: TeamProgram,
}

/// An optional buying record for a supply restock. It is a separate log so the
/// supply count stays simple and the billing view can still show spend.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct SupplyRestock {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub item_id: String,
    #[serde(default)]
    pub item_name: String,
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub quantity: i32,
    #[serde(default)]
    pub cost_cents: u32,
    #[serde(default)]
    pub note: String,
}

/// Suggested supply categories. They are chips, not a locked list: the
/// category box also accepts anything the gym types.
pub const SUPPLY_CATEGORIES: [&str; 4] =
    ["Floor / Chalk", "Restroom", "Cleaning", "First Aid / Other"];

pub struct SupplyPresetItem {
    pub name: &'static str,
    pub category: &'static str,
    pub unit: &'static str,
    pub quantity: i32,
    pub low: i32,
}

pub struct SupplyPreset {
    pub key: &'static str,
    pub name: &'static str,
    pub blurb: &'static str,
    pub items: &'static [SupplyPresetItem],
}

const GYMNASTICS_SUPPLIES: [SupplyPresetItem; 5] = [
    SupplyPresetItem { name: "Chalk block", category: "Floor / Chalk", unit: "blocks", quantity: 12, low: 4 },
    SupplyPresetItem { name: "Mat & floor disinfectant", category: "Cleaning", unit: "bottles", quantity: 4, low: 2 },
    SupplyPresetItem { name: "Paper towels", category: "Cleaning", unit: "rolls", quantity: 12, low: 4 },
    SupplyPresetItem { name: "Toilet paper", category: "Restroom", unit: "rolls", quantity: 24, low: 8 },
    SupplyPresetItem { name: "Facial tissues", category: "Restroom", unit: "boxes", quantity: 6, low: 2 },
];

const MARTIAL_ARTS_SUPPLIES: [SupplyPresetItem; 5] = [
    SupplyPresetItem { name: "Mat disinfectant", category: "Cleaning", unit: "bottles", quantity: 4, low: 2 },
    SupplyPresetItem { name: "Mop / cloth refills", category: "Cleaning", unit: "packs", quantity: 6, low: 2 },
    SupplyPresetItem { name: "Paper towels", category: "Cleaning", unit: "rolls", quantity: 12, low: 4 },
    SupplyPresetItem { name: "Toilet paper", category: "Restroom", unit: "rolls", quantity: 24, low: 8 },
    SupplyPresetItem { name: "Hand sanitizer", category: "Restroom", unit: "bottles", quantity: 6, low: 2 },
];

const CHEER_DANCE_SUPPLIES: [SupplyPresetItem; 5] = [
    SupplyPresetItem { name: "Grip / rosin aid", category: "Floor / Chalk", unit: "tubs", quantity: 4, low: 1 },
    SupplyPresetItem { name: "Floor cleaner", category: "Cleaning", unit: "bottles", quantity: 4, low: 2 },
    SupplyPresetItem { name: "Paper towels", category: "Cleaning", unit: "rolls", quantity: 12, low: 4 },
    SupplyPresetItem { name: "Toilet paper", category: "Restroom", unit: "rolls", quantity: 24, low: 8 },
    SupplyPresetItem { name: "Facial tissues", category: "Restroom", unit: "boxes", quantity: 6, low: 2 },
];

const GENERAL_GYM_SUPPLIES: [SupplyPresetItem; 5] = [
    SupplyPresetItem { name: "Paper towels", category: "Cleaning", unit: "rolls", quantity: 12, low: 4 },
    SupplyPresetItem { name: "Toilet paper", category: "Restroom", unit: "rolls", quantity: 24, low: 8 },
    SupplyPresetItem { name: "Facial tissues", category: "Restroom", unit: "boxes", quantity: 6, low: 2 },
    SupplyPresetItem { name: "Disinfectant spray", category: "Cleaning", unit: "cans", quantity: 6, low: 2 },
    SupplyPresetItem { name: "Trash bags", category: "Cleaning", unit: "boxes", quantity: 4, low: 1 },
];

/// Starter shelves for the sports a gym is most likely to run. Loading one only
/// adds names the gym does not already have, so pressing it twice is safe.
pub const SUPPLY_PRESETS: [SupplyPreset; 5] = [
    SupplyPreset {
        key: "gymnastics",
        name: "Gymnastics / Ninja",
        blurb: "Chalk, mat disinfectant, paper towels, toilet paper and tissues.",
        items: &GYMNASTICS_SUPPLIES,
    },
    SupplyPreset {
        key: "martial_arts",
        name: "Martial Arts / Mats",
        blurb: "Mat disinfectant, mop refills, towels, toilet paper and sanitizer.",
        items: &MARTIAL_ARTS_SUPPLIES,
    },
    SupplyPreset {
        key: "cheer_dance",
        name: "Cheer / Dance",
        blurb: "Grip aid, floor cleaner, paper towels, toilet paper and tissues.",
        items: &CHEER_DANCE_SUPPLIES,
    },
    SupplyPreset {
        key: "general",
        name: "General Gym / Rec",
        blurb: "Paper towels, toilet paper, tissues, disinfectant and trash bags.",
        items: &GENERAL_GYM_SUPPLIES,
    },
    SupplyPreset {
        key: "blank",
        name: "Blank / Custom Only",
        blurb: "Start empty and add only the supplies this gym actually uses.",
        items: &[],
    },
];

pub fn supply_preset(key: &str) -> Option<&'static SupplyPreset> {
    SUPPLY_PRESETS.iter().find(|preset| preset.key == key)
}

/// Out first, then Low, then a plain count. Used to keep the reorder list and
/// the Front desk panel in the order a person would act on them.
fn supply_rank(item: &ConsumableItem) -> u8 {
    match item.status() {
        SupplyStatus::Out => 0,
        SupplyStatus::Low => 1,
        SupplyStatus::Ok => 2,
    }
}

/// Optional areas a gym can switch off. Defaults are all on, so an older saved
/// desk opens exactly as it did and a gym only hides what it does not use.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct FeaturesConfig {
    #[serde(default = "default_true")]
    pub pro_shop: bool,
    #[serde(default = "default_true")]
    pub gym_fees: bool,
    #[serde(default = "default_true")]
    pub skill_sheets: bool,
    #[serde(default = "default_true")]
    pub time_clock: bool,
    #[serde(default = "default_true")]
    pub coaches_wall: bool,
    #[serde(default = "default_true")]
    pub flight_board: bool,
    #[serde(default = "default_true")]
    pub gym_ads: bool,
    #[serde(default = "default_true")]
    pub qr_portals: bool,
    #[serde(default = "default_true")]
    pub consumables_tracking: bool,
    /// Department views, the safety log and the routed handoff queue. On by
    /// default so an existing desk keeps the feature it just gained.
    #[serde(default = "default_true")]
    pub departments: bool,
    /// The front-desk AI helper. On by default; the on-PC mode needs no
    /// account, and a gym can switch the whole area off if it prefers.
    #[serde(default = "default_true")]
    pub ai_assistant: bool,
    /// The coach radio: the front desk can page a coach on the floor and see
    /// the answer. On by default, because it is a small extra beside the
    /// schedule and never changes a booking.
    #[serde(default = "default_true")]
    pub coach_pager: bool,
}

impl Default for FeaturesConfig {
    fn default() -> Self {
        FeaturesConfig {
            pro_shop: true,
            gym_fees: true,
            skill_sheets: true,
            time_clock: true,
            coaches_wall: true,
            flight_board: true,
            gym_ads: true,
            qr_portals: true,
            consumables_tracking: true,
            departments: true,
            ai_assistant: true,
            coach_pager: true,
        }
    }
}

impl FeaturesConfig {
    /// Every switch in the order Settings shows it: id, plain name, one line.
    pub fn all(&self) -> [(&'static str, &'static str, &'static str, bool); 12] {
        [
            (
                "pro_shop",
                "Pro shop",
                "Items, stock, low-stock alerts and the desk till.",
                self.pro_shop,
            ),
            (
                "gym_fees",
                "Gym fees & expenses",
                "A fee per lesson and coach reimbursement claims. Fees already set still apply.",
                self.gym_fees,
            ),
            (
                "skill_sheets",
                "Skill sheets & rotations",
                "Skill checklists, floor rotations and move-up alerts.",
                self.skill_sheets,
            ),
            (
                "time_clock",
                "Time clock & punch review",
                "Coach clock-in, breaks and missed-punch fixes.",
                self.time_clock,
            ),
            (
                "coaches_wall",
                "Coaches wall display",
                "The lobby board of coach names, codes and next times.",
                self.coaches_wall,
            ),
            (
                "flight_board",
                "Lobby flight board display",
                "The TV list of today's classes and private lessons.",
                self.flight_board,
            ),
            (
                "gym_ads",
                "Gym ads & flyers",
                "Lobby notices and the downloadable flyers shelf.",
                self.gym_ads,
            ),
            (
                "qr_portals",
                "QR self-service portals",
                "The floor-sheet QR page coaches scan for rotations.",
                self.qr_portals,
            ),
            (
                "consumables_tracking",
                "Gym supplies & consumables",
                "Chalk, restroom and cleaning supplies with low-stock alerts and a staff QR check.",
                self.consumables_tracking,
            ),
            (
                "departments",
                "Departments & safety",
                "Eight department views, the incident log, athlete safety flags and routed follow-ups.",
                self.departments,
            ),
            (
                "ai_assistant",
                "AI desk helper",
                "Ask the desk in plain words, with on-PC answers or your own self-hosted or paid AI.",
                self.ai_assistant,
            ),
            (
                "coach_pager",
                "Coach radio",
                "Page a coach on the floor to the front desk and see their answer.",
                self.coach_pager,
            ),
        ]
    }

    pub fn enabled(&self, id: &str) -> bool {
        match id {
            "pro_shop" => self.pro_shop,
            "gym_fees" => self.gym_fees,
            "skill_sheets" => self.skill_sheets,
            "time_clock" => self.time_clock,
            "coaches_wall" => self.coaches_wall,
            "flight_board" => self.flight_board,
            "gym_ads" => self.gym_ads,
            "qr_portals" => self.qr_portals,
            "consumables_tracking" => self.consumables_tracking,
            "departments" => self.departments,
            "ai_assistant" => self.ai_assistant,
            "coach_pager" => self.coach_pager,
            _ => true,
        }
    }

    /// Returns true when the id was a real switch and its value changed.
    pub fn set(&mut self, id: &str, on: bool) -> bool {
        let slot = match id {
            "pro_shop" => &mut self.pro_shop,
            "gym_fees" => &mut self.gym_fees,
            "skill_sheets" => &mut self.skill_sheets,
            "time_clock" => &mut self.time_clock,
            "coaches_wall" => &mut self.coaches_wall,
            "flight_board" => &mut self.flight_board,
            "gym_ads" => &mut self.gym_ads,
            "qr_portals" => &mut self.qr_portals,
            "consumables_tracking" => &mut self.consumables_tracking,
            "departments" => &mut self.departments,
            "ai_assistant" => &mut self.ai_assistant,
            "coach_pager" => &mut self.coach_pager,
            _ => return false,
        };
        if *slot == on {
            return false;
        }
        *slot = on;
        true
    }

    pub fn turn_everything_on(&mut self) {
        *self = FeaturesConfig::default();
    }
}

/// The surface a gym picks for the desk and its shared screens.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    /// The warm cream and white desk that FirstServe has always used.
    #[default]
    Light,
    /// A dark graphite desk for a dim lobby or a coach who prefers it.
    Dark,
}

impl ThemeMode {
    pub fn label(self) -> &'static str {
        match self {
            ThemeMode::Light => "Light",
            ThemeMode::Dark => "Dark",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            ThemeMode::Light => "Cream cards and dark ink. Best in a bright front office.",
            ThemeMode::Dark => "Dark cards and light ink. Best for a dim lobby or evening desk.",
        }
    }
}

/// One gym's name, logo and colours. Every field has a default, so a desk
/// saved before branding existed opens in the original clean theme.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct BrandConfig {
    #[serde(default = "default_brand_name")]
    pub gym_name: String,
    #[serde(default)]
    pub tagline: Option<String>,
    /// A copy of the chosen logo, normally inside the app's own pictures
    /// folder. Keeping the copy means moving or deleting the original download
    /// never breaks the desk, the wall or the parent pages.
    #[serde(default)]
    pub logo_path: Option<PathBuf>,
    #[serde(default)]
    pub theme_mode: ThemeMode,
    #[serde(default = "default_brand_primary")]
    pub primary_color: [u8; 3],
    #[serde(default = "default_brand_accent")]
    pub accent_color: [u8; 3],
    /// Apply the brand to the Coaches wall and the Lobby flight board.
    #[serde(default = "default_true")]
    pub apply_to_walls: bool,
    /// Apply the brand to QR/web portal headers, printable QR sheets, flyers
    /// and receipts.
    #[serde(default = "default_true")]
    pub apply_to_qr_and_prints: bool,
}

fn default_brand_name() -> String {
    "FirstServe".to_string()
}

pub fn default_brand_primary() -> [u8; 3] {
    [30, 92, 69]
}

pub fn default_brand_accent() -> [u8; 3] {
    [164, 96, 27]
}

impl Default for BrandConfig {
    fn default() -> Self {
        BrandConfig {
            gym_name: default_brand_name(),
            tagline: None,
            logo_path: None,
            theme_mode: ThemeMode::Light,
            primary_color: default_brand_primary(),
            accent_color: default_brand_accent(),
            apply_to_walls: true,
            apply_to_qr_and_prints: true,
        }
    }
}

impl BrandConfig {
    /// The name shown on screen. A blank box falls back to FirstServe so the
    /// top bar and the lobby board never show an empty line.
    pub fn display_name(&self) -> &str {
        let name = self.gym_name.trim();
        if name.is_empty() {
            "FirstServe"
        } else {
            name
        }
    }

    /// Two letters for a logo placeholder, so a missing or corrupted logo
    /// picture still leaves a clean mark instead of a hole.
    pub fn initials(&self) -> String {
        let mut out = String::new();
        for word in self.display_name().split_whitespace() {
            if let Some(ch) = word.chars().next() {
                if out.chars().count() < 2 {
                    out.push(ch.to_ascii_uppercase());
                }
            }
        }
        if out.is_empty() {
            out.push('F');
        }
        out
    }

    pub fn tagline_text(&self) -> Option<&str> {
        self.tagline
            .as_deref()
            .map(str::trim)
            .filter(|text| !text.is_empty())
    }

    /// The brand as it should be used on a particular surface. A switched-off
    /// wall or web/print surface falls back to the original clean theme.
    pub fn for_walls(&self) -> BrandConfig {
        if self.apply_to_walls {
            self.clone()
        } else {
            BrandConfig::default()
        }
    }

    pub fn for_web(&self) -> BrandConfig {
        if self.apply_to_qr_and_prints {
            self.clone()
        } else {
            BrandConfig::default()
        }
    }
}

/// A curated palette a coach can apply in one tap.
pub struct BrandPreset {
    pub name: &'static str,
    pub primary: [u8; 3],
    pub accent: [u8; 3],
}

pub const BRAND_PRESETS: [BrandPreset; 6] = [
    BrandPreset {
        name: "Default",
        primary: [30, 92, 69],
        accent: [164, 96, 27],
    },
    BrandPreset {
        name: "Navy & Gold",
        primary: [25, 51, 88],
        accent: [198, 158, 74],
    },
    BrandPreset {
        name: "Crimson & Slate",
        primary: [126, 42, 52],
        accent: [71, 85, 94],
    },
    BrandPreset {
        name: "Emerald & Charcoal",
        primary: [16, 110, 80],
        accent: [54, 60, 64],
    },
    BrandPreset {
        name: "Royal Blue & Orange",
        primary: [33, 74, 168],
        accent: [226, 122, 38],
    },
    BrandPreset {
        name: "Teal & Midnight",
        primary: [13, 115, 119],
        accent: [37, 48, 82],
    },
];

/// WCAG relative luminance: 0 is black, 1 is white.
pub fn relative_luminance(rgb: [u8; 3]) -> f32 {
    fn channel(value: u8) -> f32 {
        let s = value as f32 / 255.0;
        if s <= 0.039_28 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * channel(rgb[0]) + 0.7152 * channel(rgb[1]) + 0.0722 * channel(rgb[2])
}

/// WCAG contrast ratio between two colours. 4.5 or more reads comfortably as
/// body text; 7 or more is excellent.
pub fn contrast_ratio(a: [u8; 3], b: [u8; 3]) -> f32 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    let (light, dark) = if la > lb { (la, lb) } else { (lb, la) };
    (light + 0.05) / (dark + 0.05)
}

/// The readable foreground for a filled button or badge: white or a near-black
/// ink, whichever has the stronger contrast. This is the contrast guard that
/// keeps text readable for every colour a gym can choose.
pub fn readable_on(rgb: [u8; 3]) -> [u8; 3] {
    let white = [255, 255, 255];
    let ink = [18, 24, 21];
    if contrast_ratio(rgb, white) >= contrast_ratio(rgb, ink) {
        white
    } else {
        ink
    }
}

/// Accepts #RGB, #RRGGBB, or the same without the hash. Returns None for
/// anything else so a half-typed value never changes the saved palette.
pub fn parse_brand_hex(text: &str) -> Option<[u8; 3]> {
    let clean: String = text
        .trim()
        .trim_start_matches('#')
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    match clean.len() {
        3 => {
            let mut out = [0u8; 3];
            for (index, ch) in clean.chars().enumerate() {
                let value = ch.to_digit(16)? as u8;
                out[index] = value * 17;
            }
            Some(out)
        }
        6 => {
            let mut out = [0u8; 3];
            for index in 0..3 {
                out[index] = u8::from_str_radix(&clean[index * 2..index * 2 + 2], 16).ok()?;
            }
            Some(out)
        }
        _ => None,
    }
}

/// The six-digit form shown in the settings box and in the web page CSS.
pub fn brand_hex(rgb: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])
}

/// Mix two colours. `amount` is how much of `tint` to add (0..=1).
pub fn blend_rgb(base: [u8; 3], tint: [u8; 3], amount: f32) -> [u8; 3] {
    let amount = amount.clamp(0.0, 1.0);
    let mix = |a: u8, b: u8| {
        (a as f32 + (b as f32 - a as f32) * amount)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    [
        mix(base[0], tint[0]),
        mix(base[1], tint[1]),
        mix(base[2], tint[2]),
    ]
}

/// A darker or lighter shade used for a gradient or a pressed state. A factor
/// above 1 lightens, below 1 darkens.
pub fn shade_rgb(rgb: [u8; 3], factor: f32) -> [u8; 3] {
    let scale = |value: u8| (value as f32 * factor).round().clamp(0.0, 255.0) as u8;
    [scale(rgb[0]), scale(rgb[1]), scale(rgb[2])]
}

/// One row of the Front desk's saved order. Missing rows are filled from the
/// built-in defaults, so a new panel added in a later version appears without
/// wiping a gym's own order.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct DeskPanelConfig {
    #[serde(default)]
    pub id: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub order: u32,
}

/// What a Front desk panel is and which optional area it belongs to.
pub struct DeskPanelDef {
    pub id: &'static str,
    pub title: &'static str,
    pub hint: &'static str,
    pub feature: &'static str,
    /// The arrivals list gets the full window width; the smaller cards pair up.
    pub wide: bool,
}

pub const DESK_PANEL_DEFS: [DeskPanelDef; 13] = [
    DeskPanelDef {
        id: "reminders",
        title: "Tomorrow's reminders",
        hint: "Tomorrow's families, with one-tap email or copy.",
        feature: "",
        wide: true,
    },
    DeskPanelDef {
        id: "arrivals",
        title: "Arrivals & check-ins",
        hint: "Today's classes and private lessons, with one-tap check-in.",
        feature: "",
        wide: true,
    },
    DeskPanelDef {
        id: "headsup",
        title: "Heads-up from coaches",
        hint: "Running late, need sub and zone swap taps from the coach phones.",
        feature: "",
        wide: false,
    },
    DeskPanelDef {
        id: "radio",
        title: "Coach radio",
        hint: "Families on their way and walkie pages to the coaches on the floor.",
        feature: "coach_pager",
        wide: false,
    },
    DeskPanelDef {
        id: "handoffs",
        title: "Department handoffs",
        hint: "Notes routed to billing, safety, team directors or the rec director.",
        feature: "departments",
        wide: false,
    },
    DeskPanelDef {
        id: "attention",
        title: "Pending approvals & attention",
        hint: "Waiting requests, missing clock-outs, makeups and reimburse claims.",
        feature: "",
        wide: false,
    },
    DeskPanelDef {
        id: "unpaid",
        title: "Unpaid & quick pay",
        hint: "Lessons with money still due, with one-tap mark paid.",
        feature: "",
        wide: false,
    },
    DeskPanelDef {
        id: "walkin",
        title: "Walk-in desk",
        hint: "Add a walk-up lesson or put a booking on the books.",
        feature: "",
        wide: false,
    },
    DeskPanelDef {
        id: "coaches",
        title: "Active coaches / time clock",
        hint: "Who is on shift, with quick clock buttons.",
        feature: "time_clock",
        wide: false,
    },
    DeskPanelDef {
        id: "walls",
        title: "Walls & portal status",
        hint: "Quick links to the lobby boards and coach QR pages.",
        feature: "walls_or_portals",
        wide: false,
    },
    DeskPanelDef {
        id: "closeout",
        title: "Daily closeout",
        hint: "The day's totals, money due and clock-out check.",
        feature: "",
        wide: false,
    },
    DeskPanelDef {
        id: "shop",
        title: "Express shop",
        hint: "Sell a snack or drink without leaving the desk.",
        feature: "pro_shop",
        wide: false,
    },
    DeskPanelDef {
        id: "supplies",
        title: "Low supplies",
        hint: "Chalk, restroom and cleaning items at or below their low line.",
        feature: "consumables_tracking",
        wide: false,
    },
];

pub fn desk_panel_def(id: &str) -> Option<&'static DeskPanelDef> {
    DESK_PANEL_DEFS.iter().find(|def| def.id == id)
}

pub fn default_front_desk_layout() -> Vec<DeskPanelConfig> {
    DESK_PANEL_DEFS
        .iter()
        .enumerate()
        .map(|(index, def)| DeskPanelConfig {
            id: def.id.to_string(),
            enabled: true,
            order: index as u32,
        })
        .collect()
}

// ---------------------------------------------------------------- desk extras

/// The opening and closing routine of a gymnastics front desk. It is a fixed
/// list on purpose: a gym ticks the same jobs every day, and a new day starts
/// a fresh copy without anyone setting it up.
pub const DESK_CHECKLIST_TEMPLATE: [(&str, &str); 12] = [
    ("Open", "Unlock the doors and switch on the lobby lights"),
    ("Open", "Turn on the lobby board and the waiting-area TV"),
    ("Open", "Count the cash float and note any change"),
    ("Open", "Check today's lessons, classes and waiting requests"),
    ("Open", "Check the bathrooms and restock paper"),
    ("Open", "Wipe the lobby, the chairs and the water fountain"),
    ("Close", "Sweep the floor and put the mats and equipment away"),
    ("Close", "Count the till and bag the deposit"),
    ("Close", "Tidy the lost & found shelf"),
    ("Close", "Leave a note for tomorrow's coaches"),
    ("Close", "Turn off the lobby board and the TV"),
    ("Close", "Set the alarm and lock up"),
];

/// One line of the front desk's opening or closing routine for one day.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct DeskChecklistItem {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub label: String,
    /// "Open" or "Close".
    #[serde(default)]
    pub stage: String,
    #[serde(default)]
    pub done: bool,
}

/// A birthday party, open gym, camp or facility rental. It is deliberately not
/// a private lesson: it has its own deposit, headcount and host coach, and it
/// never blocks the lesson calendar.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct PartyBooking {
    #[serde(default)]
    pub id: String,
    /// YYYY-MM-DD of the party.
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub start_min: u32,
    #[serde(default)]
    pub end_min: u32,
    #[serde(default)]
    pub child: String,
    #[serde(default)]
    pub guardian: String,
    #[serde(default)]
    pub phone: String,
    /// Birthday party, Open gym, Camp, Clinic or Facility rental.
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub kids: u32,
    #[serde(default)]
    pub total_cents: u32,
    #[serde(default)]
    pub deposit_cents: u32,
    #[serde(default)]
    pub deposit_paid: bool,
    #[serde(default)]
    pub paid_in_full: bool,
    #[serde(default)]
    pub host_coach: String,
    #[serde(default)]
    pub note: String,
}

impl PartyBooking {
    /// What the family still owes after the deposit, or 0 once paid in full.
    pub fn balance_cents(&self) -> u32 {
        if self.paid_in_full {
            0
        } else {
            self.total_cents
                .saturating_sub(if self.deposit_paid { self.deposit_cents } else { 0 })
        }
    }

    pub fn is_past(&self, today: &str) -> bool {
        !self.date.is_empty() && self.date.as_str() < today
    }

    /// "4:00 PM – 6:00 PM" for a list row.
    pub fn time_label(&self) -> String {
        format!(
            "{} – {}",
            fmt_time_compact(self.start_min),
            fmt_time_compact(self.end_min)
        )
    }
}

/// A child waiting for a place in a class that is full, or nearly full. The
/// front desk offers the spot by hand, so nothing is promised automatically.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct WaitlistEntry {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub class_id: String,
    #[serde(default)]
    pub child: String,
    #[serde(default)]
    pub guardian: String,
    #[serde(default)]
    pub phone: String,
    #[serde(default)]
    pub note: String,
    /// YYYY-MM-DD the child joined the list.
    #[serde(default)]
    pub added: String,
    /// True once the desk has told the family a spot is free.
    #[serde(default)]
    pub offered: bool,
}

/// A coat, bottle, shoe or phone left at the gym.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LostStatus {
    #[default]
    Holding,
    Returned,
    Donated,
}

impl LostStatus {
    pub fn label(self) -> &'static str {
        match self {
            LostStatus::Holding => "Holding",
            LostStatus::Returned => "Returned",
            LostStatus::Donated => "Donated",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct LostItem {
    #[serde(default)]
    pub id: String,
    /// YYYY-MM-DD it was found.
    #[serde(default)]
    pub found_on: String,
    #[serde(default)]
    pub place: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub held_by: String,
    #[serde(default)]
    pub status: LostStatus,
    #[serde(default)]
    pub claimed_by: String,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct AppData {
    #[serde(default)]
    pub coaches: Vec<Coach>,
    /// Gyms and venues that may add their own fee to lessons held there.
    #[serde(default)]
    pub gyms: Vec<Gym>,
    #[serde(default)]
    pub slots: Vec<Slot>,
    #[serde(default)]
    pub bookings: Vec<Booking>,
    /// Every coach clock-in, break, lunch and clock-out event.
    #[serde(default)]
    pub punches: Vec<TimePunch>,
    /// Missed regular classes and their makeup credits.
    #[serde(default)]
    pub makeups: Vec<MakeupEntry>,
    #[serde(default)]
    pub blocks: Vec<Block>,
    #[serde(default)]
    pub busy_rules: Vec<BusyRule>,
    /// Every-day teaching hours that fill the parents' page automatically.
    #[serde(default)]
    pub open_hours: OpenHours,
    /// Default times the coach removed by hand, so the fill leaves them off.
    #[serde(default)]
    pub auto_off: Vec<AutoOff>,
    /// Flyers and notices that cycle on the coaches wall.
    #[serde(default)]
    pub ads: Vec<Ad>,
    /// Full-page flyers that parents scroll through on the phone flyers page.
    #[serde(default)]
    pub flyers: Vec<Flyer>,
    /// Pro shop / merch & snacks inventory.
    #[serde(default)]
    pub shop_items: Vec<ShopItem>,
    /// Gym consumables such as chalk, toilet paper and cleaning supplies.
    /// Kept separate from the customer-facing shop, with no prices.
    #[serde(default)]
    pub supplies: Vec<ConsumableItem>,
    /// Every front-desk shop sale, newest last in the file but shown newest first.
    #[serde(default)]
    pub shop_sales: Vec<ShopSale>,
    /// One-tap coach session statuses (late, need sub, zone swap) set from the
    /// coach phone page and shown on the lobby board.
    #[serde(default)]
    pub session_statuses: Vec<SessionStatus>,
    /// Saved shift handoffs from the end-of-day closeout card.
    #[serde(default)]
    pub handoffs: Vec<ShiftHandoff>,
    /// Notes and follow-ups routed to a department queue.
    #[serde(default)]
    pub department_items: Vec<DepartmentItem>,
    /// Health & safety incident and hazard log.
    #[serde(default)]
    pub safety_incidents: Vec<SafetyIncident>,
    /// Standing athlete medical, allergy and return-to-play flags.
    #[serde(default)]
    pub safety_flags: Vec<AthleteSafetyFlag>,
    /// Credit and refund rows for the billing department.
    #[serde(default)]
    pub billing_adjustments: Vec<BillingAdjustment>,
    /// Which competitive program each team coach belongs to.
    #[serde(default)]
    pub team_programs: Vec<TeamProgramAssignment>,
    /// Optional buying records for supply restocks, kept apart from the count.
    #[serde(default)]
    pub supply_restocks: Vec<SupplyRestock>,
    #[serde(default)]
    pub email: EmailSettings,
    /// The front-desk helper's connection and privacy choices.
    #[serde(default)]
    pub ai: AiSettings,
    #[serde(default)]
    pub next_id: u64,
    #[serde(default = "default_port")]
    pub port: u16,
    /// Address phones should use. Empty means "use the detected Wi-Fi address".
    #[serde(default)]
    pub link_host: String,
    /// True once the coach has finished the welcome setup, or after an older
    /// saved file is opened (so an upgrade never shows the welcome screen to a
    /// coach who is already using FirstServe).
    #[serde(default = "default_true")]
    pub setup_done: bool,
    /// Who is using the desk computer. It is remembered so a front desk PC
    /// opens in front desk view the next morning. Older files open as Owner.
    #[serde(default)]
    pub desk_role: DeskRole,
    /// Jobs the gym added itself. Empty for an older desk, and a role that is
    /// removed never leaves a stale selection behind.
    #[serde(default)]
    pub custom_roles: Vec<CustomRole>,
    /// The gym role currently using the desk, or empty for a built-in one.
    /// The chosen role's base is still kept in `desk_role`, so every existing
    /// screen and test keeps reading the same access it always did.
    #[serde(default)]
    pub active_custom_role: String,
    /// When true a parent's pick becomes a confirmed lesson immediately, with
    /// no accept step. Off by default so the coach still approves new requests.
    #[serde(default)]
    pub instant_book: bool,
    /// The director's skill checklists for every sport and level.
    #[serde(default)]
    pub skill_sheets: Vec<SkillSheet>,
    /// One row per student and shared skill. This is what makes a tick on one
    /// sheet show on every other sheet that has the same skill.
    #[serde(default)]
    pub student_skills: Vec<StudentSkillProgress>,
    /// Which sheets each student is working through, plus move-up exceptions.
    #[serde(default)]
    pub student_sheets: Vec<StudentSheetAssignment>,
    /// Floor rotations for classes and programs.
    #[serde(default)]
    pub rotation_schedules: Vec<RotationSchedule>,
    /// The rotation shown on the coaches floor screen. Empty uses the first.
    #[serde(default)]
    pub active_rotation: String,
    /// Coach expense claims waiting to be approved or reimbursed.
    #[serde(default)]
    pub expenses: Vec<Expense>,
    /// The mileage rate, in cents per mile, used for new claims.
    #[serde(default = "default_mileage_rate")]
    pub mileage_rate_cents: u32,
    /// Optional areas a gym has switched off. Everything defaults to on.
    #[serde(default)]
    pub features: FeaturesConfig,
    /// The Front desk's own panel order and shown/hidden state. Empty means the
    /// built-in default order with every panel showing.
    #[serde(default)]
    pub front_desk_layout: Vec<DeskPanelConfig>,
    /// The desk's keyboard and mouse shortcuts. Missing actions in an older
    /// file fall back to the built-in defaults, so an upgrade keeps working.
    #[serde(default)]
    pub keybinds: KeybindConfig,
    /// The gym's name, logo and colours. Defaults to the original clean theme,
    /// so a saved desk from before branding existed opens unchanged.
    #[serde(default)]
    pub brand: BrandConfig,
    /// The one day whose opening and closing routine is on the desk.
    #[serde(default)]
    pub checklist_date: String,
    /// The ticked or unticked jobs for that day.
    #[serde(default)]
    pub checklist_items: Vec<DeskChecklistItem>,
    /// The gym's own opening and closing jobs. Empty means the built-in
    /// gymnastics starter list, so an older desk opens unchanged.
    #[serde(default)]
    pub checklist_template: Vec<DeskChecklistItem>,
    /// Birthday parties, open gyms, camps and rentals booked at the desk.
    #[serde(default)]
    pub parties: Vec<PartyBooking>,
    /// Children waiting for a place in a full class.
    #[serde(default)]
    pub waitlist: Vec<WaitlistEntry>,
    /// The lost & found shelf.
    #[serde(default)]
    pub lost_items: Vec<LostItem>,
    /// Lessons that were called off, newest last. A cancellation leaves the
    /// diary but keeps a short row here so a coach can still see it.
    #[serde(default)]
    pub cancellations: Vec<CancelledLesson>,
    /// How many hours before a lesson the family's online Cancel button closes.
    /// 0 (the default, and what older desks open with) means any time.
    #[serde(default)]
    pub cancel_cutoff_hours: u32,
    /// The coach radio: a family's "I'm on my way", walkie pages from the desk
    /// and the answers back. Newest last in the file, capped in memory below.
    #[serde(default)]
    pub pager_calls: Vec<PagerCall>,
    /// The desk's own chirp/beep/silent and phone-vibration choices.
    #[serde(default)]
    pub pager: PagerSettings,
}

fn default_mileage_rate() -> u32 {
    DEFAULT_MILEAGE_RATE_CENTS
}

fn default_port() -> u16 {
    8787
}

impl Default for AppData {
    fn default() -> Self {
        AppData {
            coaches: Vec::new(),
            gyms: Vec::new(),
            slots: Vec::new(),
            bookings: Vec::new(),
            punches: Vec::new(),
            makeups: Vec::new(),
            blocks: Vec::new(),
            busy_rules: Vec::new(),
            open_hours: OpenHours::default(),
            auto_off: Vec::new(),
            ads: Vec::new(),
            flyers: Vec::new(),
            shop_items: Vec::new(),
            supplies: Vec::new(),
            shop_sales: Vec::new(),
            session_statuses: Vec::new(),
            handoffs: Vec::new(),
            department_items: Vec::new(),
            safety_incidents: Vec::new(),
            safety_flags: Vec::new(),
            billing_adjustments: Vec::new(),
            team_programs: Vec::new(),
            supply_restocks: Vec::new(),
            email: EmailSettings::default(),
            ai: AiSettings::default(),
            next_id: 1,
            port: default_port(),
            link_host: String::new(),
            setup_done: true,
            desk_role: DeskRole::Owner,
            custom_roles: Vec::new(),
            active_custom_role: String::new(),
            instant_book: false,
            skill_sheets: Vec::new(),
            student_skills: Vec::new(),
            student_sheets: Vec::new(),
            rotation_schedules: Vec::new(),
            active_rotation: String::new(),
            expenses: Vec::new(),
            mileage_rate_cents: DEFAULT_MILEAGE_RATE_CENTS,
            features: FeaturesConfig::default(),
            front_desk_layout: Vec::new(),
            keybinds: KeybindConfig::default(),
            brand: BrandConfig::default(),
            checklist_date: String::new(),
            checklist_items: Vec::new(),
            checklist_template: Vec::new(),
            parties: Vec::new(),
            waitlist: Vec::new(),
            lost_items: Vec::new(),
            cancellations: Vec::new(),
            cancel_cutoff_hours: 0,
            pager_calls: Vec::new(),
            pager: PagerSettings::default(),
        }
    }
}

impl AppData {
    /// Put a follow-up in a department's queue. Empty titles are refused so a
    /// queue never fills with blank rows. The newest 300 are kept.
    pub fn route_department_item(
        &mut self,
        department: Department,
        title: &str,
        detail: &str,
        source: &str,
        date: &str,
    ) -> Option<String> {
        let title = title.trim();
        if title.is_empty() {
            return None;
        }
        let id = self.new_id("handoff-");
        self.department_items.push(DepartmentItem {
            id: id.clone(),
            department,
            title: title.to_string(),
            detail: detail.trim().to_string(),
            status: HandoffStatus::Open,
            source: source.trim().to_string(),
            date: date.to_string(),
            created_at: Local::now().format("%Y-%m-%d %H:%M").to_string(),
        });
        if self.department_items.len() > 300 {
            let drop = self.department_items.len() - 300;
            self.department_items.drain(0..drop);
        }
        Some(id)
    }

    pub fn advance_department_item(&mut self, id: &str) -> Option<HandoffStatus> {
        let item = self
            .department_items
            .iter_mut()
            .find(|item| item.id == id)?;
        item.status = item.status.next();
        Some(item.status)
    }

    /// Open + in-progress follow-ups for one department, the number shown on a
    /// department tab or a desk panel.
    pub fn department_open_count(&self, department: Department) -> usize {
        self.department_items
            .iter()
            .filter(|item| item.department == department && item.status != HandoffStatus::Done)
            .count()
    }

    pub fn open_department_count(&self) -> usize {
        self.department_items
            .iter()
            .filter(|item| item.status != HandoffStatus::Done)
            .count()
    }

    pub fn add_safety_incident(
        &mut self,
        date: &str,
        time: &str,
        zone: &str,
        summary: &str,
        severity: IncidentSeverity,
        athlete: &str,
        reported_by: &str,
    ) -> Option<String> {
        let summary = summary.trim();
        if summary.is_empty() {
            return None;
        }
        let id = self.new_id("incident-");
        self.safety_incidents.push(SafetyIncident {
            id: id.clone(),
            date: date.to_string(),
            time: time.trim().to_string(),
            zone: zone.trim().to_string(),
            summary: summary.to_string(),
            severity,
            follow_up: IncidentStatus::Open,
            athlete: athlete.trim().to_string(),
            reported_by: reported_by.trim().to_string(),
            created_at: Local::now().format("%Y-%m-%d %H:%M").to_string(),
        });
        if self.safety_incidents.len() > 300 {
            let drop = self.safety_incidents.len() - 300;
            self.safety_incidents.drain(0..drop);
        }
        Some(id)
    }

    pub fn advance_safety_incident(&mut self, id: &str) -> Option<IncidentStatus> {
        let incident = self
            .safety_incidents
            .iter_mut()
            .find(|incident| incident.id == id)?;
        incident.follow_up = incident.follow_up.next();
        Some(incident.follow_up)
    }

    pub fn open_safety_incident_count(&self) -> usize {
        self.safety_incidents
            .iter()
            .filter(|incident| incident.follow_up != IncidentStatus::Closed)
            .count()
    }

    /// Add or update one standing flag for an athlete. A second flag of the
    /// same kind replaces the note instead of stacking duplicates.
    pub fn set_safety_flag(
        &mut self,
        athlete: &str,
        kind: SafetyFlagKind,
        note: &str,
        active: bool,
    ) -> bool {
        let athlete = athlete.trim();
        if athlete.is_empty() {
            return false;
        }
        let key = student_key(athlete);
        let stamp = Local::now().format("%Y-%m-%d %H:%M").to_string();
        if let Some(flag) = self.safety_flags.iter_mut().find(|flag| {
            student_key(&flag.athlete) == key && flag.kind == kind
        }) {
            flag.note = note.trim().to_string();
            flag.active = active;
            flag.updated_at = stamp;
            return true;
        }
        let id = self.new_id("safety-");
        self.safety_flags.push(AthleteSafetyFlag {
            id,
            athlete: athlete.to_string(),
            kind,
            note: note.trim().to_string(),
            active,
            updated_at: stamp,
        });
        true
    }

    pub fn toggle_safety_flag(&mut self, id: &str) -> bool {
        match self.safety_flags.iter_mut().find(|flag| flag.id == id) {
            Some(flag) => {
                flag.active = !flag.active;
                flag.updated_at = Local::now().format("%Y-%m-%d %H:%M").to_string();
                true
            }
            None => false,
        }
    }

    pub fn team_program_for(&self, coach_id: &str) -> TeamProgram {
        self.team_programs
            .iter()
            .find(|row| row.coach_id == coach_id)
            .map(|row| row.program)
            .unwrap_or_default()
    }

    pub fn set_team_program(&mut self, coach_id: &str, program: TeamProgram) -> bool {
        if coach_id.trim().is_empty() {
            return false;
        }
        if let Some(row) = self
            .team_programs
            .iter_mut()
            .find(|row| row.coach_id == coach_id)
        {
            row.program = program;
            return true;
        }
        self.team_programs.push(TeamProgramAssignment {
            coach_id: coach_id.to_string(),
            program,
        });
        true
    }

    pub fn add_billing_adjustment(
        &mut self,
        account: &str,
        kind: BillingAdjustmentKind,
        amount_cents: u32,
        note: &str,
        date: &str,
    ) -> Option<String> {
        let account = account.trim();
        if account.is_empty() || amount_cents == 0 {
            return None;
        }
        let id = self.new_id("billing-");
        self.billing_adjustments.push(BillingAdjustment {
            id: id.clone(),
            account: account.to_string(),
            kind,
            amount_cents,
            note: note.trim().to_string(),
            date: date.to_string(),
            handled: false,
        });
        Some(id)
    }

    pub fn toggle_billing_adjustment(&mut self, id: &str) -> bool {
        match self
            .billing_adjustments
            .iter_mut()
            .find(|row| row.id == id)
        {
            Some(row) => {
                row.handled = !row.handled;
                true
            }
            None => false,
        }
    }

    pub fn supply_restock_spend_cents(&self, from: &str, to: &str) -> u32 {
        self.supply_restocks
            .iter()
            .filter(|row| row.date.as_str() >= from && row.date.as_str() <= to)
            .map(|row| row.cost_cents)
            .sum()
    }
}

pub fn data_dir() -> PathBuf {
    if let Ok(p) = std::env::var("FIRSTSERVE_DATA") {
        return PathBuf::from(p);
    }
    #[cfg(target_os = "windows")]
    {
        if let Ok(a) = std::env::var("APPDATA") {
            return PathBuf::from(a).join("FirstServe");
        }
    }
    if let Ok(h) = std::env::var("HOME") {
        return PathBuf::from(h).join(".firstserve");
    }
    PathBuf::from(".").join("firstserve-data")
}

pub fn data_path() -> PathBuf {
    data_dir().join("data.json")
}

pub fn load_or_seed(path: &Path) -> AppData {
    if let Ok(text) = std::fs::read_to_string(path) {
        // Some Windows editors save JSON with a byte-order mark. Ignore it so a
        // hand-edited data file still loads instead of silently reseeding.
        let text = text.trim_start_matches('\u{feff}');
        if let Ok(data) = serde_json::from_str::<AppData>(text) {
            return data;
        }
    }
    seed()
}

pub fn save_to(data: &AppData, path: &Path) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(data).unwrap_or_default();
    std::fs::write(path, text)
}

/// Write a full copy of the desk as one JSON file, ready to keep on a USB stick
/// or email to another computer. The file is the same shape as the app's own
/// data file, so a restore is a straight read.
pub fn write_backup(data: &AppData, path: &Path) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(data).map_err(std::io::Error::other)?;
    std::fs::write(path, text)
}

/// Where automatic safety copies live: a `snapshots` folder beside the desk's
/// own data file, so they travel with the same folder and never appear inside
/// data.json itself.
pub fn snapshots_dir(data_path: &Path) -> PathBuf {
    data_path
        .parent()
        .map(|parent| parent.join("snapshots"))
        .unwrap_or_else(|| PathBuf::from("snapshots"))
}

/// Save a full copy of the desk before a bulk action. The label says why it was
/// taken, for example "before-class-import". Only the newest 12 are kept.
pub fn write_snapshot(data: &AppData, data_path: &Path, label: &str) -> std::io::Result<PathBuf> {
    let dir = snapshots_dir(data_path);
    std::fs::create_dir_all(&dir)?;
    let stamp = Local::now().format("%Y-%m-%d_%H-%M-%S").to_string();
    let safe: String = label
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() {
                ch.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let safe = safe.trim_matches('-').to_string();
    let mut path = dir.join(format!(
        "{stamp}-{}.json",
        if safe.is_empty() { "safety-copy" } else { &safe }
    ));
    let mut bump = 2;
    while path.exists() {
        path = dir.join(format!(
            "{stamp}-{}-{bump}.json",
            if safe.is_empty() { "safety-copy" } else { &safe }
        ));
        bump += 1;
    }
    let text = serde_json::to_string_pretty(data).map_err(std::io::Error::other)?;
    std::fs::write(&path, text)?;
    let mut all = list_snapshots(data_path);
    if all.len() > 12 {
        all.sort();
        let drop = all.len() - 12;
        for old in all.drain(0..drop) {
            let _ = std::fs::remove_file(old);
        }
    }
    Ok(path)
}

/// Newest last, so `.last()` is the copy to undo.
pub fn list_snapshots(data_path: &Path) -> Vec<PathBuf> {
    let dir = snapshots_dir(data_path);
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
        })
        .collect();
    files.sort();
    files
}

pub fn latest_snapshot(data_path: &Path) -> Option<PathBuf> {
    list_snapshots(data_path).pop()
}

/// A readable label from a safety-copy file name, for the Settings card.
pub fn snapshot_label(path: &Path) -> String {
    let name = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().to_string())
        .unwrap_or_else(|| "safety copy".to_string());
    if name.len() > 20 && name.as_bytes().get(10) == Some(&b'_') {
        let date = &name[..10];
        let time = name[11..19].replace('-', ":");
        let label = name[20..].replace('-', " ");
        return format!("{date} {time} · {}", label.trim());
    }
    name.replace('-', " ")
}

/// Read a backup chosen by the front desk. Unlike `load_or_seed`, a bad or
/// unrelated file returns an error instead of quietly replacing the desk with
/// sample data.
pub fn read_backup(path: &Path) -> Result<AppData, String> {
    let text = std::fs::read_to_string(path).map_err(|err| format!("Could not open the file: {err}"))?;
    let text = text.trim_start_matches('\u{feff}');
    // Deserialize loosely first. A plain `AppData` would accept any JSON object
    // because every field is serde-defaulted, so an unrelated file would
    // quietly restore a blank desk. A real backup always carries the desk's
    // main lists.
    let value: serde_json::Value = serde_json::from_str(text).map_err(|_| {
        "That file is not a FirstServe backup. Pick the .json file saved with Save a backup."
            .to_string()
    })?;
    let looks_like_backup = value.as_object().is_some_and(|object| {
        ["coaches", "slots", "bookings", "punches"]
            .iter()
            .any(|key| object.contains_key(*key))
    });
    if !looks_like_backup {
        return Err(
            "That file is not a FirstServe backup. Pick the .json file saved with Save a backup."
                .to_string(),
        );
    }
    serde_json::from_value::<AppData>(value).map_err(|_| {
        "That file is not a FirstServe backup. Pick the .json file saved with Save a backup."
            .to_string()
    })
}

pub fn today() -> NaiveDate {
    Local::now().date_naive()
}

/// Minutes since midnight on this computer's clock, used for "starting soon".
pub fn now_minutes() -> u32 {
    use chrono::Timelike;
    let n = Local::now();
    n.hour() * 60 + n.minute()
}

/// True when a lesson time is already behind us (or starting right now).
pub fn slot_in_past(date: &str, start: u32) -> bool {
    let today_key = date_key(today());
    date < today_key.as_str() || (date == today_key && start <= now_minutes())
}

pub fn parse_date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()
}

/// Dates typed by hand or imported from a spreadsheet: ISO first, then the
/// usual US forms. Both one- and two-digit years work because chrono accepts
/// non-padded month and day numbers in these patterns.
pub fn parse_date_flexible(s: &str) -> Option<NaiveDate> {
    let text = s.trim();
    if text.is_empty() {
        return None;
    }
    for format in [
        "%Y-%m-%d",
        "%m/%d/%y",
        "%m/%d/%Y",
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

pub fn date_key(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

/// The first day of the month that contains `d`.
pub fn month_first(d: NaiveDate) -> NaiveDate {
    NaiveDate::from_ymd_opt(d.year(), d.month(), 1).unwrap_or(d)
}

/// Move a date by whole months, landing on the first of the target month.
pub fn add_months(d: NaiveDate, delta: i32) -> NaiveDate {
    let mut year = d.year();
    let mut month = d.month() as i32 + delta;
    while month < 1 {
        month += 12;
        year -= 1;
    }
    while month > 12 {
        month -= 12;
        year += 1;
    }
    NaiveDate::from_ymd_opt(year, month as u32, 1).unwrap_or(d)
}

pub fn month_label(d: NaiveDate) -> String {
    format!("{} {}", MONTHS_LONG[d.month0() as usize], d.year())
}

/// The Monday on or before the first of the month, so a month grid starts on
/// the same weekday column every time.
pub fn month_grid_start(d: NaiveDate) -> NaiveDate {
    let first = month_first(d);
    first - Duration::days(first.weekday().num_days_from_monday() as i64)
}

pub fn fmt_day_long(d: NaiveDate) -> String {
    format!(
        "{}, {} {}",
        WEEKDAYS_LONG[d.weekday().num_days_from_monday() as usize],
        MONTHS[d.month0() as usize],
        d.day()
    )
}

pub fn fmt_day_short(d: NaiveDate) -> String {
    format!(
        "{}, {} {}",
        WEEKDAYS_SHORT[d.weekday().num_days_from_monday() as usize],
        MONTHS[d.month0() as usize],
        d.day()
    )
}

pub fn fmt_time(min: u32) -> String {
    let h = (min / 60) % 24;
    let m = min % 60;
    let (h12, ap) = match h {
        0 => (12, "AM"),
        1..=11 => (h, "AM"),
        12 => (12, "PM"),
        _ => (h - 12, "PM"),
    };
    format!("{}:{:02} {}", h12, m, ap)
}

pub fn fmt_time_compact(min: u32) -> String {
    let h = (min / 60) % 24;
    let m = min % 60;
    let (h12, ap) = match h {
        0 => (12, "AM"),
        1..=11 => (h, "AM"),
        12 => (12, "PM"),
        _ => (h - 12, "PM"),
    };
    if m == 0 {
        format!("{} {}", h12, ap)
    } else {
        format!("{}:{:02} {}", h12, m, ap)
    }
}

pub fn fmt_money(cents: u32) -> String {
    if cents.is_multiple_of(100) {
        format!("${}", cents / 100)
    } else {
        format!("${}.{:02}", cents / 100, cents % 100)
    }
}

pub fn money_plain(cents: u32) -> String {
    format!("{}.{:02}", cents / 100, cents % 100)
}

pub fn parse_money(text: &str) -> Option<u32> {
    let cleaned: String = text
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    if cleaned.is_empty() {
        return None;
    }
    let value: f64 = cleaned.parse().ok()?;
    if !value.is_finite() || value < 0.0 {
        return None;
    }
    Some((value * 100.0).round() as u32)
}

/// Price for a lesson of `minutes` at an hourly rate, rounded to the nearest cent.
/// A 45 dollar hour gives 22.50 for half an hour, 33.75 for 45 minutes and
/// 67.50 for an hour and a half.
pub fn price_for_minutes(rate_cents: u32, minutes: u32) -> u32 {
    if rate_cents == 0 || minutes == 0 {
        return 0;
    }
    ((rate_cents as u64 * minutes as u64 + 30) / 60) as u32
}

pub fn weekday_index(d: NaiveDate) -> usize {
    d.weekday().num_days_from_monday() as usize
}

pub fn monday_of(d: NaiveDate) -> NaiveDate {
    d - Duration::days(weekday_index(d) as i64)
}

pub fn now_stamp() -> String {
    Local::now().format("%Y-%m-%d %H:%M").to_string()
}

/// The exact local time at the start of a day. When a clock change makes that
/// midnight ambiguous, the earlier moment is used.
fn local_midnight(date: NaiveDate) -> DateTime<Local> {
    Local
        .from_local_datetime(&date.and_hms_opt(0, 0, 0).expect("midnight exists"))
        .earliest()
        .unwrap_or_else(Local::now)
}

/// Turn a day and minutes-since-midnight into an exact local time, for a punch
/// typed in by hand.
pub fn local_at(date: NaiveDate, minutes: u32) -> Option<DateTime<Local>> {
    let hour = (minutes / 60).min(23);
    let minute = minutes % 60;
    Local
        .from_local_datetime(&date.and_hms_opt(hour, minute, 0)?)
        .earliest()
}

/// Read a time typed by hand: "9:30", "09:30", "5:30 PM", "5pm" or "1730".
pub fn parse_time_input(text: &str) -> Option<u32> {
    let cleaned = text.trim().to_lowercase();
    if cleaned.is_empty() {
        return None;
    }
    let (body, meridiem) = if let Some(rest) = cleaned.strip_suffix("pm") {
        (rest.trim().to_string(), Some(true))
    } else if let Some(rest) = cleaned.strip_suffix("am") {
        (rest.trim().to_string(), Some(false))
    } else {
        (cleaned, None)
    };
    // Split the time into up to three parts so "18:00:00" parses the same as
    // "18:00". Seconds are accepted and dropped because the app works in
    // whole minutes.
    let parts: Vec<&str> = body.split(':').map(str::trim).collect();
    let (hour_text, minute_text, second_text) = match parts.len() {
        1 => {
            let part = parts[0];
            if !part.is_empty() && part.len() <= 2 {
                (part.to_string(), "0".to_string(), None)
            } else if part.len() == 3 || part.len() == 4 {
                (
                    part[..part.len() - 2].to_string(),
                    part[part.len() - 2..].to_string(),
                    None,
                )
            } else {
                return None;
            }
        }
        2 => (parts[0].to_string(), parts[1].to_string(), None),
        3 => (
            parts[0].to_string(),
            parts[1].to_string(),
            Some(parts[2].to_string()),
        ),
        _ => return None,
    };
    let mut hour: u32 = hour_text.parse().ok()?;
    let minute: u32 = minute_text.parse().ok()?;
    if minute > 59 {
        return None;
    }
    if let Some(second_text) = second_text {
        let second: u32 = second_text.parse().ok()?;
        if second > 59 {
            return None;
        }
    }
    match meridiem {
        Some(true) => {
            if hour > 12 {
                return None;
            }
            if hour < 12 {
                hour += 12;
            }
        }
        Some(false) => {
            if hour > 12 {
                return None;
            }
            if hour == 12 {
                hour = 0;
            }
        }
        None => {}
    }
    if hour > 23 {
        return None;
    }
    Some(hour * 60 + minute)
}

impl AppData {
    pub fn new_id(&mut self, prefix: &str) -> String {
        self.next_id += 1;
        format!("{}{}", prefix, self.next_id)
    }

    /// The gym role using the desk right now, if it is still in the list.
    pub fn active_custom_role(&self) -> Option<&CustomRole> {
        if self.active_custom_role.is_empty() {
            None
        } else {
            self.custom_roles
                .iter()
                .find(|role| role.id == self.active_custom_role)
        }
    }

    /// Find a gym role by its saved id, its name or its short top-bar name.
    /// Built-in roles are checked first at every call site, so a custom role
    /// can never steal a well-known `--role front` style flag.
    pub fn custom_role_by_key(&self, value: &str) -> Option<&CustomRole> {
        self.custom_roles
            .iter()
            .find(|role| role.matches_key(value))
    }

    /// Drop a selection left behind by a role that is no longer in the file,
    /// for example after a hand edit or a restore from a different PC. The
    /// base access is kept, so the desk still opens somewhere sensible.
    pub fn repair_active_custom_role(&mut self) {
        if !self.active_custom_role.is_empty()
            && !self
                .custom_roles
                .iter()
                .any(|role| role.id == self.active_custom_role)
        {
            self.active_custom_role.clear();
        }
    }

    fn check_custom_role_name(&self, editing: Option<&str>, name: &str) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("Give the role a name first.".into());
        }
        if name.chars().count() > 48 {
            return Err("Keep the role name under 48 letters.".into());
        }
        if self.custom_roles.iter().any(|role| {
            Some(role.id.as_str()) != editing && role.name.eq_ignore_ascii_case(name)
        }) {
            return Err("A role with that name is already on this desk.".into());
        }
        Ok(())
    }

    /// Add a role the gym named. Returns its new id so the screen can switch
    /// straight to it or open it for editing.
    #[allow(clippy::too_many_arguments)]
    pub fn add_custom_role(
        &mut self,
        name: &str,
        short: &str,
        purpose: &str,
        base: DeskRole,
        home: RoleHome,
        department: Option<Department>,
        created_at: &str,
    ) -> Result<String, String> {
        self.check_custom_role_name(None, name)?;
        if self.custom_roles.len() >= MAX_CUSTOM_ROLES {
            return Err(format!(
                "This desk already holds {MAX_CUSTOM_ROLES} roles. Remove one before adding another."
            ));
        }
        let id = self.new_id("role-");
        let short = short.trim();
        let short = if short.is_empty() {
            default_role_short(name)
        } else {
            short.to_string()
        };
        self.custom_roles.push(CustomRole {
            id: id.clone(),
            name: name.trim().to_string(),
            short,
            purpose: purpose.trim().to_string(),
            base,
            home,
            department,
            created_at: created_at.to_string(),
        });
        Ok(id)
    }

    /// Rename or re-point a role the gym already added. The id never changes,
    /// so the current selection and any future assignment keep working.
    #[allow(clippy::too_many_arguments)]
    pub fn update_custom_role(
        &mut self,
        id: &str,
        name: &str,
        short: &str,
        purpose: &str,
        base: DeskRole,
        home: RoleHome,
        department: Option<Department>,
    ) -> Result<(), String> {
        self.check_custom_role_name(Some(id), name)?;
        let Some(role) = self.custom_roles.iter_mut().find(|role| role.id == id) else {
            return Err("That role is no longer on this desk.".into());
        };
        role.name = name.trim().to_string();
        let short = short.trim();
        role.short = if short.is_empty() {
            default_role_short(name)
        } else {
            short.to_string()
        };
        role.purpose = purpose.trim().to_string();
        role.base = base;
        role.home = home;
        role.department = department;
        Ok(())
    }

    /// Remove a role. If it was the one using the desk, the desk goes back to
    /// Owner rather than leaving a selection that points at nothing.
    pub fn remove_custom_role(&mut self, id: &str) -> bool {
        let before = self.custom_roles.len();
        self.custom_roles.retain(|role| role.id != id);
        if self.active_custom_role == id {
            self.active_custom_role.clear();
            self.desk_role = DeskRole::Owner;
        }
        before != self.custom_roles.len()
    }

    /// True when an optional area is switched on. Unknown ids stay on, so a
    /// new optional screen is never hidden by an older saved file.
    pub fn feature_on(&self, id: &str) -> bool {
        self.features.enabled(id)
    }

    /// The Front desk order that is actually drawn. It keeps the saved order,
    /// drops duplicates and unknown ids, and appends any panel added later.
    pub fn desk_layout(&self) -> Vec<DeskPanelConfig> {
        let mut rows: Vec<DeskPanelConfig> = Vec::new();
        for row in &self.front_desk_layout {
            if desk_panel_def(&row.id).is_none() {
                continue;
            }
            if rows.iter().any(|seen| seen.id == row.id) {
                continue;
            }
            rows.push(row.clone());
        }
        rows.sort_by_key(|row| row.order);
        for def in DESK_PANEL_DEFS.iter() {
            if !rows.iter().any(|row| row.id == def.id) {
                let order = rows.len() as u32;
                rows.push(DeskPanelConfig {
                    id: def.id.to_string(),
                    enabled: true,
                    order,
                });
            }
        }
        for (index, row) in rows.iter_mut().enumerate() {
            row.order = index as u32;
        }
        rows
    }

    pub fn set_desk_panel_enabled(&mut self, id: &str, enabled: bool) {
        let mut rows = self.desk_layout();
        let Some(row) = rows.iter_mut().find(|row| row.id == id) else {
            return;
        };
        row.enabled = enabled;
        self.front_desk_layout = rows;
    }

    /// Move one panel one place up or down. The ends stay put instead of
    /// wrapping, so a quick tap cannot throw a card across the whole desk.
    pub fn move_desk_panel(&mut self, id: &str, delta: i32) {
        let mut rows = self.desk_layout();
        let Some(position) = rows.iter().position(|row| row.id == id) else {
            return;
        };
        let target = (position as i32 + delta).clamp(0, rows.len() as i32 - 1) as usize;
        if target == position {
            return;
        }
        let row = rows.remove(position);
        rows.insert(target, row);
        for (index, row) in rows.iter_mut().enumerate() {
            row.order = index as u32;
        }
        self.front_desk_layout = rows;
    }

    pub fn reset_front_desk_layout(&mut self) {
        self.front_desk_layout = default_front_desk_layout();
    }

    // ------------------------------------------------------------ desk extras

    /// Load today's opening and closing routine, or start a fresh one when the
    /// saved day is different. Returns true when the list was replaced, so the
    /// caller can save once instead of on every frame.
    pub fn ensure_checklist(&mut self, day: &str) -> bool {
        if self.checklist_date == day && !self.checklist_items.is_empty() {
            return false;
        }
        self.reset_checklist(day);
        true
    }

    /// Replace the routine with a clean copy for one day. The front desk can
    /// also press this by hand when a shift wants to start over. The gym's own
    /// jobs are used when it has saved a list; otherwise the starter list.
    pub fn reset_checklist(&mut self, day: &str) {
        self.checklist_date = day.to_string();
        let template: Vec<(String, String)> = if self.checklist_template.is_empty() {
            DESK_CHECKLIST_TEMPLATE
                .iter()
                .map(|(stage, label)| (stage.to_string(), label.to_string()))
                .collect()
        } else {
            self.checklist_template
                .iter()
                .filter(|item| !item.label.trim().is_empty())
                .map(|item| {
                    let stage = if item.stage == "Close" { "Close" } else { "Open" };
                    (stage.to_string(), item.label.trim().to_string())
                })
                .collect()
        };
        self.checklist_items = template
            .into_iter()
            .enumerate()
            .map(|(index, (stage, label))| DeskChecklistItem {
                id: format!("check-{}", index + 1),
                label,
                stage,
                done: false,
            })
            .collect();
    }

    /// Start a gym's own opening and closing list from the built-in one, so
    /// renaming a job starts from something real instead of a blank page.
    pub fn start_checklist_from_template(&mut self) {
        self.checklist_template = DESK_CHECKLIST_TEMPLATE
            .iter()
            .enumerate()
            .map(|(index, (stage, label))| DeskChecklistItem {
                id: format!("job-{}", index + 1),
                label: label.to_string(),
                stage: stage.to_string(),
                done: false,
            })
            .collect();
    }

    /// Add one job the gym typed. Returns false when the text is blank or the
    /// list is already at the 40-job cap.
    pub fn add_checklist_job(&mut self, stage: &str, label: &str) -> bool {
        let label = label.trim();
        if label.is_empty() || self.checklist_template.len() >= 40 {
            return false;
        }
        if self.checklist_template.is_empty() {
            self.start_checklist_from_template();
        }
        let id = self.new_id("job-");
        self.checklist_template.push(DeskChecklistItem {
            id,
            label: label.chars().take(90).collect(),
            stage: if stage == "Close" { "Close" } else { "Open" }.to_string(),
            done: false,
        });
        true
    }

    /// Remove one job from the gym's own list.
    pub fn remove_checklist_job(&mut self, id: &str) -> bool {
        let before = self.checklist_template.len();
        self.checklist_template.retain(|item| item.id != id);
        self.checklist_template.len() != before
    }

    /// True when the gym has saved its own list rather than using the starter.
    pub fn has_own_checklist(&self) -> bool {
        !self.checklist_template.is_empty()
    }

    /// (done, total) for the compact progress pill.
    pub fn checklist_progress(&self) -> (usize, usize) {
        (
            self.checklist_items.iter().filter(|item| item.done).count(),
            self.checklist_items.len(),
        )
    }

    /// Move a waiting child onto the class roster. The desk is allowed to go
    /// past the guideline (the roster only warns), so the move always works;
    /// the message says when the class is now over its usual size. A child
    /// who is already on the roster is never added twice, and the waitlist
    /// row is cleared either way.
    pub fn promote_waitlist(&mut self, entry_id: &str) -> Result<String, String> {
        let entry = self
            .waitlist
            .iter()
            .find(|entry| entry.id == entry_id)
            .cloned()
            .ok_or_else(|| "That waitlist row is no longer here.".to_string())?;
        let Some(rule) = self
            .busy_rules
            .iter()
            .find(|rule| rule.id == entry.class_id)
            .cloned()
        else {
            self.waitlist.retain(|row| row.id != entry_id);
            return Err("That class is gone, so the waitlist row was cleared.".to_string());
        };
        let class_title = rule.title();
        let venue_coaches = self.class_venue_coach_count(&rule);
        let limit = rule.capacity_limit(venue_coaches);
        let key = student_key(&entry.child);
        let already = rule
            .roster
            .iter()
            .any(|student| student_key(&student.name) == key);
        if already {
            self.waitlist.retain(|row| row.id != entry_id);
            return Ok(format!(
                "{} is already on the {class_title} roster; the waitlist row was cleared.",
                entry.child
            ));
        }
        let student_id = self.new_id("student-");
        let contact = format!("{} {}", entry.guardian.trim(), entry.phone.trim())
            .trim()
            .to_string();
        if let Some(target) = self
            .busy_rules
            .iter_mut()
            .find(|rule| rule.id == entry.class_id)
        {
            target.roster.push(ClassStudent {
                id: student_id,
                name: entry.child.clone(),
                note: entry.note.clone(),
                emergency_contact: if contact.is_empty() { None } else { Some(contact) },
                waiver_signed: false,
            });
        }
        self.waitlist.retain(|row| row.id != entry_id);
        let now = self
            .busy_rules
            .iter()
            .find(|rule| rule.id == entry.class_id)
            .map(|rule| rule.roster.len())
            .unwrap_or(0);
        if now > limit {
            Ok(format!(
                "{} moved into {class_title} — now {now} of {limit}, above the usual size.",
                entry.child
            ))
        } else {
            Ok(format!(
                "{} moved into {class_title} — {now} of {limit} spots filled, waiver still needed.",
                entry.child
            ))
        }
    }

    /// A small, realistic set for a throwaway desk so a screenshot can show
    /// the new screens with content. Never called on a real desk by itself.
    pub fn seed_desk_extras(&mut self, day: &str) {
        self.reset_checklist(day);
        if self.parties.is_empty() {
            let party_day = parse_date(day)
                .map(|d| date_key(d + chrono::Duration::days(3)))
                .unwrap_or_else(|| day.to_string());
            let coach = self
                .coaches
                .first()
                .map(|c| c.id.clone())
                .unwrap_or_default();
            let id = self.new_id("party-");
            self.parties.push(PartyBooking {
                id,
                date: party_day,
                start_min: 14 * 60,
                end_min: 16 * 60,
                child: "Mia Turner".into(),
                guardian: "Dana Turner".into(),
                phone: "555-0147".into(),
                kind: "Birthday party".into(),
                kids: 12,
                total_cents: 30000,
                deposit_cents: 10000,
                deposit_paid: true,
                paid_in_full: false,
                host_coach: coach.clone(),
                note: "Bring the parachute out; cake table by the lobby".into(),
            });
            let id = self.new_id("party-");
            self.parties.push(PartyBooking {
                id,
                date: day.to_string(),
                start_min: 18 * 60,
                end_min: 20 * 60,
                child: "Open gym".into(),
                guardian: "Front desk".into(),
                phone: String::new(),
                kind: "Open gym".into(),
                kids: 24,
                total_cents: 12000,
                deposit_cents: 0,
                deposit_paid: false,
                paid_in_full: true,
                host_coach: coach,
                note: "Friday night open gym, pay at the door".into(),
            });
        }
        if self.waitlist.is_empty() {
            if let Some(rule) = self
                .busy_rules
                .iter()
                .find(|rule| !rule.is_busy_block())
                .map(|rule| rule.id.clone())
            {
                for (child, guardian, phone, note) in [
                    ("Nora Patel", "Asha Patel", "555-0112", "Prefers the Tuesday class"),
                    ("Leo Brooks", "Sam Brooks", "555-0186", "Trial done, ready to join"),
                ] {
                    let id = self.new_id("wait-");
                    self.waitlist.push(WaitlistEntry {
                        id,
                        class_id: rule.clone(),
                        child: child.into(),
                        guardian: guardian.into(),
                        phone: phone.into(),
                        note: note.into(),
                        added: day.to_string(),
                        offered: false,
                    });
                }
            }
        }
        if self.lost_items.is_empty() {
            let found = parse_date(day)
                .map(|d| date_key(d - chrono::Duration::days(1)))
                .unwrap_or_else(|| day.to_string());
            let id = self.new_id("lost-");
            self.lost_items.push(LostItem {
                id,
                found_on: found.clone(),
                place: "Lobby chairs".into(),
                description: "Pink water bottle with a unicorn sticker".into(),
                held_by: "Front desk".into(),
                status: LostStatus::Holding,
                claimed_by: String::new(),
            });
            let id = self.new_id("lost-");
            self.lost_items.push(LostItem {
                id,
                found_on: found,
                place: "Mat 2".into(),
                description: "One black hair tie and a small towel".into(),
                held_by: "Coach Riley".into(),
                status: LostStatus::Holding,
                claimed_by: String::new(),
            });
        }
    }

    /// Check helper: put a few families on tomorrow's reminder card. It only
    /// adds a family that is not already on that day, so running it twice is
    /// safe, and it marks the first one as already reminded so both states
    /// appear in a picture.
    pub fn seed_reminder_lessons(&mut self, day: &str) -> usize {
        let Some(coach) = self.coaches.first().cloned() else {
            return 0;
        };
        let samples = [
            ("Maya Chen", "Leo", "(555) 214-7788", "maya@example.com", 9 * 60),
            ("Jordan Blake", "Ava", "(555) 330-1922", "jordan@example.com", 10 * 60),
            ("Elena Ruiz", "Sofia", "(555) 441-0198", "elena@example.com", 11 * 60),
        ];
        let mut added = 0;
        for (parent, child, phone, email, start) in samples {
            let already = self.bookings.iter().any(|b| {
                b.parent == parent
                    && self
                        .slot(&b.slot_id)
                        .map(|s| s.date == day)
                        .unwrap_or(false)
            });
            if already {
                continue;
            }
            // Reuse an open time at this hour when the desk has one; otherwise
            // add_manual_booking creates the time.
            let open = self
                .slots
                .iter()
                .find(|s| {
                    s.coach_id == coach.id
                        && s.date == day
                        && s.start == start
                        && s.booking.is_none()
                })
                .map(|s| (s.start, s.duration, s.price_cents));
            let (start_min, duration, price) =
                open.unwrap_or((start, 60, price_for_minutes(coach.rate_cents, 60)));
            if self
                .add_manual_booking(
                    &coach.id, day, start_min, duration, price, parent, child, phone, email, false,
                )
                .is_ok()
            {
                added += 1;
            }
        }
        if let Some(id) = self
            .bookings
            .iter()
            .find(|b| {
                b.parent == "Maya Chen"
                    && self
                        .slot(&b.slot_id)
                        .map(|s| s.date == day)
                        .unwrap_or(false)
            })
            .map(|b| b.id.clone())
        {
            self.mark_reminded(&id, &date_key(today()));
        }
        added
    }

    pub fn coach(&self, id: &str) -> Option<&Coach> {
        self.coaches.iter().find(|c| c.id == id)
    }

    pub fn coach_mut(&mut self, id: &str) -> Option<&mut Coach> {
        self.coaches.iter_mut().find(|c| c.id == id)
    }

    pub fn slot(&self, id: &str) -> Option<&Slot> {
        self.slots.iter().find(|s| s.id == id)
    }

    /// Apply a coach's current hourly rate to every open time that has not
    /// been booked yet, so a rate change does not leave old prices on the
    /// parent page. Lessons already requested keep the price the parent saw.
    pub fn reprice_open_slots(&mut self, coach_id: &str) {
        let Some(rate) = self.coach(coach_id).map(|c| c.rate_cents) else {
            return;
        };
        for slot in self.slots.iter_mut() {
            if slot.coach_id == coach_id && slot.booking.is_none() {
                slot.price_cents = price_for_minutes(rate, slot.duration);
            }
        }
    }

    pub fn booking(&self, id: &str) -> Option<&Booking> {
        self.bookings.iter().find(|b| b.id == id)
    }

    pub fn coach_name(&self, id: &str) -> String {
        self.coach(id)
            .map(|c| c.name.clone())
            .unwrap_or_else(|| "Coach".to_string())
    }

    // ------------------------------------------------------ skill sheets & moves

    pub fn skill_sheet(&self, id: &str) -> Option<&SkillSheet> {
        self.skill_sheets.iter().find(|sheet| sheet.id == id)
    }

    pub fn skill_sheet_mut(&mut self, id: &str) -> Option<&mut SkillSheet> {
        self.skill_sheets.iter_mut().find(|sheet| sheet.id == id)
    }

    /// The saved tick for one student on one skill, if a coach has touched it.
    pub fn skill_progress(
        &self,
        for_student: &str,
        for_skill: &str,
    ) -> Option<&StudentSkillProgress> {
        let student = student_key(for_student);
        let key = skill_key(for_skill);
        self.student_skills
            .iter()
            .find(|row| row.student_key == student && row.skill_key == key)
    }

    pub fn skill_status_for(&self, for_student: &str, for_skill: &str) -> SkillStatus {
        self.skill_progress(for_student, for_skill)
            .map(|row| row.status)
            .unwrap_or_default()
    }

    /// Save a tick or a quick note. The row is shared by every sheet with the
    /// same skill name, so two coaches never overwrite separate copies.
    pub fn set_skill_status(
        &mut self,
        for_student: &str,
        for_skill: &str,
        status: SkillStatus,
        note: Option<String>,
        on_date: &str,
    ) -> bool {
        let student = student_key(for_student);
        let key = skill_key(for_skill);
        if student.is_empty() || key.is_empty() {
            return false;
        }
        if let Some(row) = self
            .student_skills
            .iter_mut()
            .find(|row| row.student_key == student && row.skill_key == key)
        {
            row.status = status;
            if let Some(note) = note {
                row.note = if note.trim().is_empty() {
                    None
                } else {
                    Some(note.trim().to_string())
                };
            }
            row.updated_date = Some(on_date.to_string());
        } else {
            self.student_skills.push(StudentSkillProgress {
                student_key: student,
                skill_key: key,
                status,
                note: note.and_then(|n| {
                    if n.trim().is_empty() {
                        None
                    } else {
                        Some(n.trim().to_string())
                    }
                }),
                updated_date: Some(on_date.to_string()),
            });
        }
        true
    }

    pub fn set_skill_note(&mut self, for_student: &str, for_skill: &str, note: &str) {
        let status = self.skill_status_for(for_student, for_skill);
        self.set_skill_status(for_student, for_skill, status, Some(note.to_string()), "");
    }

    /// Every sheet the director has put this student on, in assignment order.
    pub fn assigned_sheets(&self, for_student: &str) -> Vec<&SkillSheet> {
        let key = student_key(for_student);
        let mut out: Vec<&SkillSheet> = Vec::new();
        for assignment in self
            .student_sheets
            .iter()
            .filter(|row| row.student_key == key)
        {
            if let Some(sheet) = self.skill_sheet(&assignment.sheet_id) {
                if !out.iter().any(|existing| existing.id == sheet.id) {
                    out.push(sheet);
                }
            }
        }
        out
    }

    pub fn assignment_for(&self, for_student: &str, sheet_id: &str) -> Option<&StudentSheetAssignment> {
        let key = student_key(for_student);
        self.student_sheets
            .iter()
            .find(|row| row.student_key == key && row.sheet_id == sheet_id)
    }

    /// Put a student on a sheet. Repeating the same choice does nothing, so a
    /// coach cannot accidentally create two copies of one assignment.
    pub fn assign_sheet(&mut self, name: &str, sheet_id: &str) -> bool {
        let key = student_key(name);
        let name = name.trim();
        if key.is_empty() || name.is_empty() || self.skill_sheet(sheet_id).is_none() {
            return false;
        }
        if self
            .student_sheets
            .iter()
            .any(|row| row.student_key == key && row.sheet_id == sheet_id)
        {
            return false;
        }
        let id = self.new_id("assign-");
        self.student_sheets.push(StudentSheetAssignment {
            id,
            student_key: key,
            student_name: name.to_string(),
            sheet_id: sheet_id.to_string(),
            director_move_up_override: false,
            override_note: None,
            promotion_acknowledged: false,
        });
        true
    }

    pub fn unassign_sheet(&mut self, for_student: &str, sheet_id: &str) -> bool {
        let key = student_key(for_student);
        let before = self.student_sheets.len();
        self.student_sheets
            .retain(|row| !(row.student_key == key && row.sheet_id == sheet_id));
        before != self.student_sheets.len()
    }

    pub fn set_move_up_override(
        &mut self,
        for_student: &str,
        sheet_id: &str,
        on: bool,
        note: &str,
    ) -> bool {
        let key = student_key(for_student);
        for row in self.student_sheets.iter_mut().filter(|row| {
            row.student_key == key && (sheet_id.is_empty() || row.sheet_id == sheet_id)
        }) {
            row.director_move_up_override = on;
            row.override_note = if on && !note.trim().is_empty() {
                Some(note.trim().to_string())
            } else {
                None
            };
            return true;
        }
        false
    }

    /// The front desk's "Mark handled / Moved up" clears the alert for every
    /// sheet this student was on, so it does not come back on the next frame.
    pub fn acknowledge_move_up(&mut self, for_student: &str) -> bool {
        let key = student_key(for_student);
        let mut changed = false;
        for row in self
            .student_sheets
            .iter_mut()
            .filter(|row| row.student_key == key)
        {
            if !row.promotion_acknowledged {
                row.promotion_acknowledged = true;
                changed = true;
            }
        }
        changed
    }

    /// Mastered and total distinct skills on one sheet for one student.
    pub fn sheet_mastery(&self, for_student: &str, sheet: &SkillSheet) -> (usize, usize) {
        let keys = sheet.skill_keys();
        let mastered = keys
            .iter()
            .filter(|key| {
                self.skill_progress(for_student, key)
                    .map(|row| row.status == SkillStatus::Mastery)
                    .unwrap_or(false)
            })
            .count();
        (mastered, keys.len())
    }

    /// The strict move-up rule: every skill on every assigned sheet is Mastery
    /// (each sheet has at least one skill), or a director override is set.
    /// Returns None when the student has no live sheet assignments.
    pub fn student_move_up(&self, for_student: &str) -> Option<MoveUpStatus> {
        let key = student_key(for_student);
        let mut total = 0usize;
        let mut mastered = 0usize;
        let mut count = 0usize;
        let mut all_mastered = true;
        let mut override_used = false;
        for assignment in self
            .student_sheets
            .iter()
            .filter(|row| row.student_key == key)
        {
            let Some(sheet) = self.skill_sheet(&assignment.sheet_id) else {
                continue;
            };
            count += 1;
            let (done, all) = self.sheet_mastery(for_student, sheet);
            total += all;
            mastered += done;
            if all == 0 || done != all {
                all_mastered = false;
            }
            if assignment.director_move_up_override {
                override_used = true;
            }
        }
        if count == 0 {
            return None;
        }
        Some(MoveUpStatus {
            ready: override_used || all_mastered,
            mastered,
            total,
            all_mastered: all_mastered && total > 0,
            override_used,
            sheet_count: count,
        })
    }

    /// Every student with an active sheet, used by the director board and the
    /// front-desk alert queue.
    pub fn students_on_sheets(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = Vec::new();
        for row in &self.student_sheets {
            if self.skill_sheet(&row.sheet_id).is_none() {
                continue;
            }
            if !out
                .iter()
                .any(|(key, _)| key == &row.student_key)
            {
                out.push((row.student_key.clone(), row.student_name.clone()));
            }
        }
        out
    }

    /// Add the optional multi-sport starter sheets. Existing sheets with the
    /// same title and sport are left alone, so pressing this twice is safe.
    pub fn add_starter_skill_sheets(&mut self) -> usize {
        let mut added = 0usize;
        for template in starter_skill_sheets() {
            if self.skill_sheets.iter().any(|sheet| {
                canonical_key(&sheet.title) == canonical_key(&template.title)
                    && canonical_key(&sheet.sport_or_program)
                        == canonical_key(&template.sport_or_program)
            }) {
                continue;
            }
            let mut sheet = template;
            sheet.id = self.new_id("sheet-");
            for skill in sheet.skills.iter_mut() {
                skill.id = self.new_id("skill-");
            }
            self.skill_sheets.push(sheet);
            added += 1;
        }
        added
    }

    pub fn add_starter_rotation(&mut self) -> Option<String> {
        if self
            .rotation_schedules
            .iter()
            .any(|rotation| canonical_key(&rotation.title) == "five station rotation")
        {
            return None;
        }
        let mut rotation = starter_rotation_schedule();
        rotation.id = self.new_id("rotation-");
        for slot in rotation.slots.iter_mut() {
            slot.id = self.new_id("slot-");
        }
        let id = rotation.id.clone();
        self.rotation_schedules.push(rotation);
        if self.active_rotation.is_empty() {
            self.active_rotation = id.clone();
        }
        Some(id)
    }

    pub fn active_rotation_schedule(&self) -> Option<&RotationSchedule> {
        if !self.active_rotation.is_empty() {
            if let Some(found) = self
                .rotation_schedules
                .iter()
                .find(|rotation| rotation.id == self.active_rotation)
            {
                return Some(found);
            }
        }
        self.rotation_schedules.first()
    }

    // --------------------------------------------------------- reimbursements

    pub fn pending_expenses(&self) -> Vec<&Expense> {
        self.expenses
            .iter()
            .filter(|expense| expense.status == ExpenseStatus::Pending)
            .collect()
    }

    pub fn expense_owed_cents(&self) -> u32 {
        self.expenses
            .iter()
            .filter(|expense| expense.status != ExpenseStatus::Reimbursed)
            .map(|expense| expense.total_cents())
            .sum()
    }

    pub fn expense_reimbursed_cents(&self) -> u32 {
        self.expenses
            .iter()
            .filter(|expense| expense.status == ExpenseStatus::Reimbursed)
            .map(|expense| expense.total_cents())
            .sum()
    }

    pub fn expense_mut(&mut self, id: &str) -> Option<&mut Expense> {
        self.expenses.iter_mut().find(|expense| expense.id == id)
    }

    pub fn gym(&self, id: &str) -> Option<&Gym> {
        self.gyms.iter().find(|g| g.id == id)
    }

    /// The gym record whose name matches a coach's venue. Names are compared
    /// without capitals or surrounding spaces so "Riverside Gym" and
    /// "riverside gym " still find the same fee.
    pub fn gym_for_venue(&self, venue: &str) -> Option<&Gym> {
        let venue = venue.trim();
        if venue.is_empty() {
            return None;
        }
        self.gyms
            .iter()
            .find(|g| g.name.trim().eq_ignore_ascii_case(venue))
    }

    pub fn gym_for_coach(&self, coach_id: &str) -> Option<&Gym> {
        self.coach(coach_id)
            .and_then(|c| self.gym_for_venue(&c.venue))
    }

    /// The gym's separate fee for a lesson with this coach, in cents.
    pub fn gym_fee_for_coach(&self, coach_id: &str) -> u32 {
        self.gym_for_coach(coach_id)
            .map(|g| g.fee_cents)
            .unwrap_or(0)
    }

    pub fn mark_gym_paid(&mut self, booking_id: &str, paid: bool) {
        if let Some(b) = self.bookings.iter_mut().find(|b| b.id == booking_id) {
            b.gym_paid = paid;
        }
    }

    /// The lesson price this booking carries. A no-show fee replaces the
    /// normal lesson price only while the lesson is marked No show.
    pub fn booking_lesson_cents(&self, booking: &Booking) -> u32 {
        let price = self
            .slot(&booking.slot_id)
            .map(|slot| slot.price_cents)
            .unwrap_or(0);
        booking.lesson_charge_cents(price)
    }

    pub fn booking_gym_cents(&self, booking: &Booking) -> u32 {
        booking.gym_charge_cents()
    }

    #[cfg(test)]
    pub fn booking_total_cents(&self, booking: &Booking) -> u32 {
        let price = self
            .slot(&booking.slot_id)
            .map(|slot| slot.price_cents)
            .unwrap_or(0);
        booking.total_charge_cents(price)
    }

    #[cfg(test)]
    pub fn booking_paid_cents(&self, booking: &Booking) -> u32 {
        let price = self
            .slot(&booking.slot_id)
            .map(|slot| slot.price_cents)
            .unwrap_or(0);
        booking.paid_charge_cents(price)
    }

    #[cfg(test)]
    pub fn booking_due_cents(&self, booking: &Booking) -> u32 {
        let price = self
            .slot(&booking.slot_id)
            .map(|slot| slot.price_cents)
            .unwrap_or(0);
        booking.due_charge_cents(price)
    }

    /// Set the optional fee for a missed lesson. The lesson must already be
    /// marked No show, so the normal lesson price can never be replaced by
    /// accident from another screen.
    pub fn set_no_show_fee(&mut self, booking_id: &str, cents: u32) -> bool {
        if let Some(b) = self.bookings.iter_mut().find(|b| b.id == booking_id) {
            if b.is_no_show() {
                b.no_show_fee_cents = cents;
                return true;
            }
        }
        false
    }

    /// Tick or untick the signed-waiver flag on a private lesson's player.
    pub fn set_booking_waiver(&mut self, booking_id: &str, signed: bool) -> bool {
        match self.bookings.iter_mut().find(|b| b.id == booking_id) {
            Some(booking) => {
                booking.waiver_signed = signed;
                true
            }
            None => false,
        }
    }

    /// Update a private lesson's emergency contact. A blank value clears it.
    pub fn set_booking_emergency(&mut self, booking_id: &str, contact: &str) -> bool {
        match self.bookings.iter_mut().find(|b| b.id == booking_id) {
            Some(booking) => {
                let trimmed = contact.trim();
                booking.emergency_contact = if trimmed.is_empty() {
                    None
                } else {
                    Some(trimmed.to_string())
                };
                true
            }
            None => false,
        }
    }

    /// True when a class student or a private lesson player still has no signed
    /// waiver on file for the chosen day.
    pub fn unsigned_waivers_for_day(&self, day_key: &str) -> usize {
        let weekday = parse_date(day_key)
            .map(weekday_index)
            .unwrap_or(usize::MAX);
        let mut count = 0;
        for rule in self
            .busy_rules
            .iter()
            .filter(|rule| rule.kind == BusyKind::Class && rule.applies_on(weekday))
        {
            count += rule
                .roster
                .iter()
                .filter(|student| !student.waiver_signed)
                .count();
            count += rule
                .session_for_date(day_key)
                .map(|session| {
                    session
                        .drop_ins
                        .iter()
                        .filter(|drop| !drop.waiver_signed)
                        .count()
                })
                .unwrap_or(0);
        }
        for booking in &self.bookings {
            if booking.is_pending() {
                continue;
            }
            if let Some(slot) = self.slot(&booking.slot_id) {
                if slot.date == day_key && !booking.waiver_signed {
                    count += 1;
                }
            }
        }
        count
    }

    pub fn accent(&self, coach_id: &str) -> egui::Color32 {
        let idx = self.coach(coach_id).map(|c| c.accent).unwrap_or(0);
        let (r, g, b) = ACCENTS[idx % ACCENTS.len()];
        egui::Color32::from_rgb(r, g, b)
    }

    // ------------------------------------------------------------- time clock

    /// Every punch for one coach, oldest first.
    pub fn coach_punches(&self, coach_id: &str) -> Vec<&TimePunch> {
        let mut list: Vec<&TimePunch> = self
            .punches
            .iter()
            .filter(|punch| punch.coach_id == coach_id)
            .collect();
        list.sort_by_key(|punch| punch.timestamp);
        list
    }

    /// What this coach is doing right now, according to their punch history.
    /// A punch that does not fit the previous one is ignored, so a stray entry
    /// cannot flip the badge to the wrong state.
    pub fn coach_shift_state(&self, coach_id: &str) -> CoachShiftState {
        let mut state = CoachShiftState::OffShift;
        for punch in self.coach_punches(coach_id) {
            if punch.kind.is_allowed_from(state) {
                state = punch.kind.next_state(state);
            }
        }
        state
    }

    /// Why a punch cannot be recorded, or Ok when it can.
    pub fn validate_punch(&self, coach_id: &str, kind: PunchKind) -> Result<(), String> {
        let state = self.coach_shift_state(coach_id);
        if kind.is_allowed_from(state) {
            return Ok(());
        }
        let why = match (state, kind) {
            (CoachShiftState::OffShift, _) => "Clock in first.",
            (_, PunchKind::ClockIn) => "This coach is already clocked in.",
            (CoachShiftState::OnBreak, _) => "End the break first.",
            (CoachShiftState::OnLunch, _) => "End lunch first.",
            (CoachShiftState::OnShift, PunchKind::BreakEnd) => "No break is running.",
            (CoachShiftState::OnShift, PunchKind::LunchEnd) => "No lunch is running.",
            _ => "That punch does not follow the last one.",
        };
        Err(why.to_string())
    }

    /// Record a normal coach punch after checking it fits the current status.
    pub fn record_punch(
        &mut self,
        coach_id: &str,
        kind: PunchKind,
        at: DateTime<Local>,
        note: Option<String>,
    ) -> Result<String, String> {
        self.validate_punch(coach_id, kind)?;
        Ok(self.insert_punch(coach_id, at, kind, note))
    }

    /// Add a punch without a status check. This is the front desk's correction
    /// path: a coach who forgot to clock out can be given the missing punch.
    pub fn insert_punch(
        &mut self,
        coach_id: &str,
        at: DateTime<Local>,
        kind: PunchKind,
        note: Option<String>,
    ) -> String {
        let id = self.new_id("punch");
        self.punches.push(TimePunch {
            id: id.clone(),
            coach_id: coach_id.to_string(),
            date: date_key(at.date_naive()),
            timestamp: at,
            kind,
            note: note.filter(|text| !text.trim().is_empty()),
        });
        id
    }

    /// Fix a saved punch, keeping its id so the history row stays the same.
    pub fn update_punch(
        &mut self,
        id: &str,
        coach_id: &str,
        at: DateTime<Local>,
        kind: PunchKind,
        note: Option<String>,
    ) -> bool {
        if let Some(punch) = self.punches.iter_mut().find(|punch| punch.id == id) {
            punch.coach_id = coach_id.to_string();
            punch.date = date_key(at.date_naive());
            punch.timestamp = at;
            punch.kind = kind;
            punch.note = note.filter(|text| !text.trim().is_empty());
            true
        } else {
            false
        }
    }

    pub fn delete_punch(&mut self, id: &str) -> bool {
        let before = self.punches.len();
        self.punches.retain(|punch| punch.id != id);
        self.punches.len() != before
    }

    /// One coach's punches on one day, oldest first.
    pub fn day_punches(&self, coach_id: &str, date: &str) -> Vec<&TimePunch> {
        self.coach_punches(coach_id)
            .into_iter()
            .filter(|punch| punch.date == date)
            .collect()
    }

    /// When the current shift began, if the coach is still on the clock.
    pub fn shift_started_at(&self, coach_id: &str) -> Option<DateTime<Local>> {
        let mut state = CoachShiftState::OffShift;
        let mut started: Option<DateTime<Local>> = None;
        for punch in self.coach_punches(coach_id) {
            if !punch.kind.is_allowed_from(state) {
                continue;
            }
            if punch.kind == PunchKind::ClockIn && state == CoachShiftState::OffShift {
                started = Some(punch.timestamp);
            }
            state = punch.kind.next_state(state);
        }
        if state == CoachShiftState::OffShift {
            None
        } else {
            started
        }
    }

    /// When the current break, lunch or work segment began.
    pub fn state_started_at(&self, coach_id: &str) -> Option<DateTime<Local>> {
        let mut state = CoachShiftState::OffShift;
        let mut last: Option<DateTime<Local>> = None;
        for punch in self.coach_punches(coach_id) {
            if punch.kind.is_allowed_from(state) {
                state = punch.kind.next_state(state);
                last = Some(punch.timestamp);
            }
        }
        if state == CoachShiftState::OffShift {
            None
        } else {
            last
        }
    }

    /// Worked, break and lunch seconds for a coach between two days, inclusive.
    /// An open shift or break is counted up to `now`, so the totals move while
    /// the coach is still on the clock.
    pub fn shift_totals_at(
        &self,
        coach_id: &str,
        from: &str,
        to: &str,
        now: DateTime<Local>,
    ) -> ShiftTotals {
        let mut totals = ShiftTotals::default();
        let (Some(from_date), Some(to_date)) = (parse_date(from), parse_date(to)) else {
            return totals;
        };
        if to_date < from_date {
            return totals;
        }
        let start = local_midnight(from_date);
        let mut end = local_midnight(to_date + Duration::days(1));
        if end > now {
            end = now;
        }
        if end <= start {
            return totals;
        }

        let mut state = CoachShiftState::OffShift;
        let mut segment: Option<DateTime<Local>> = None;
        for punch in self.coach_punches(coach_id) {
            if punch.timestamp <= start {
                if punch.kind.is_allowed_from(state) {
                    state = punch.kind.next_state(state);
                    segment = if state == CoachShiftState::OffShift {
                        None
                    } else {
                        Some(start)
                    };
                }
                continue;
            }
            if punch.timestamp >= end {
                break;
            }
            if let Some(from) = segment {
                add_clock_seconds(
                    &mut totals,
                    state,
                    from.max(start),
                    punch.timestamp.min(end),
                );
            }
            if punch.kind.is_allowed_from(state) {
                state = punch.kind.next_state(state);
            }
            segment = if state == CoachShiftState::OffShift {
                None
            } else {
                Some(punch.timestamp)
            };
        }
        if state != CoachShiftState::OffShift {
            if let Some(from) = segment {
                add_clock_seconds(&mut totals, state, from.max(start), end);
            }
        }
        totals.open = state != CoachShiftState::OffShift;
        totals
    }

    pub fn day_totals_at(
        &self,
        coach_id: &str,
        date: &str,
        now: DateTime<Local>,
    ) -> ShiftTotals {
        self.shift_totals_at(coach_id, date, date, now)
    }

    /// True when a past day has a clock-in with no clock-out and no later
    /// punch that closes the shift. This is the "Missing Clock Out" warning.
    pub fn day_has_missing_clock_out(&self, coach_id: &str, date: &str) -> bool {
        let Some(day) = parse_date(date) else {
            return false;
        };
        // Today's live shift is not missing yet; the status badge already shows
        // the coach is on the clock.
        if date >= date_key(today()).as_str() {
            return false;
        }
        let end = local_midnight(day + Duration::days(1));
        let punches = self.coach_punches(coach_id);
        let mut state = CoachShiftState::OffShift;
        let mut started: Option<DateTime<Local>> = None;
        for punch in &punches {
            if punch.timestamp >= end {
                break;
            }
            if !punch.kind.is_allowed_from(state) {
                continue;
            }
            if punch.kind == PunchKind::ClockIn && state == CoachShiftState::OffShift {
                started = Some(punch.timestamp);
            }
            state = punch.kind.next_state(state);
        }
        if state == CoachShiftState::OffShift {
            return false;
        }
        // Only warn on the day the open shift began, so a long shift does not
        // light up every later day in the range.
        if started
            .map(|moment| date_key(moment.date_naive()) != date)
            .unwrap_or(true)
        {
            return false;
        }
        // A clock-out after midnight still closes the shift.
        let next_out = punches
            .iter()
            .find(|punch| punch.timestamp >= end && punch.kind == PunchKind::ClockOut)
            .map(|punch| punch.timestamp);
        let next_in = punches
            .iter()
            .find(|punch| punch.timestamp >= end && punch.kind == PunchKind::ClockIn)
            .map(|punch| punch.timestamp);
        match (next_out, next_in) {
            (Some(out), Some(next_in)) => !(out < next_in),
            (Some(_), None) => false,
            _ => true,
        }
    }

    /// Punches on a day that do not fit the order of the ones before them.
    /// Front desk can open one and correct its time or kind.
    pub fn out_of_order_punch_ids(&self, coach_id: &str, date: &str) -> Vec<String> {
        let mut state = CoachShiftState::OffShift;
        let mut ids = Vec::new();
        for punch in self.coach_punches(coach_id) {
            if punch.date.as_str() < date {
                if punch.kind.is_allowed_from(state) {
                    state = punch.kind.next_state(state);
                }
            } else if punch.date == date {
                if punch.kind.is_allowed_from(state) {
                    state = punch.kind.next_state(state);
                } else {
                    ids.push(punch.id.clone());
                }
            } else {
                break;
            }
        }
        ids
    }

    #[cfg(test)]
    pub fn open_slots(&self) -> Vec<&Slot> {
        self.slots.iter().filter(|s| self.slot_is_open(s)).collect()
    }

    /// How many coaches teach at the venue named on a class. A whole-venue
    /// class uses this to scale its 8-per-coach guideline.
    pub fn class_venue_coach_count(&self, rule: &BusyRule) -> usize {
        self.coaches
            .iter()
            .filter(|coach| coach.venue.trim().eq_ignore_ascii_case(rule.location.trim()))
            .count()
            .max(1)
    }

    pub fn class_capacity_limit(&self, rule: &BusyRule) -> usize {
        rule.capacity_limit(self.class_venue_coach_count(rule))
    }

    pub fn class_capacity_label(&self, rule: &BusyRule) -> String {
        rule.capacity_label(self.class_venue_coach_count(rule))
    }

    pub fn class_is_over_capacity(&self, rule: &BusyRule) -> bool {
        rule.is_over_capacity(self.class_venue_coach_count(rule))
    }

    /// Check one class student in and keep the makeup list in step: marking
    /// Absent creates (or reuses) a credit, and flipping an unused automatic
    /// credit back to Present removes it again.
    pub fn set_class_attendance(
        &mut self,
        rule_id: &str,
        date: &str,
        student_id: &str,
        status: AttendanceStatus,
    ) -> bool {
        let Some(rule) = self.busy_rules.iter_mut().find(|rule| rule.id == rule_id) else {
            return false;
        };
        if !rule.set_attendance(date, student_id, status) {
            return false;
        }
        let student_name = rule
            .roster
            .iter()
            .find(|student| student.id == student_id)
            .map(|student| student.name.clone())
            .unwrap_or_default();
        let details = (
            rule.title(),
            rule.coach_id.clone(),
            student_id.to_string(),
            student_name,
        );
        let (class_name, coach_id, student_id, student_name) = details;
        let coach_name = if coach_id.trim().is_empty() {
            "Whole venue".to_string()
        } else {
            self.coach_name(&coach_id)
        };
        if status == AttendanceStatus::Absent {
            let exists = self.makeups.iter().any(|entry| {
                entry.class_id == rule_id
                    && entry.student_id == student_id
                    && entry.missed_date == date
                    && entry.status != MakeupStatus::Expired
            });
            if !exists {
                let id = self.new_id("makeup");
                self.makeups.push(MakeupEntry {
                    id,
                    student_id,
                    student_name,
                    class_id: rule_id.to_string(),
                    class_name,
                    coach_id,
                    coach: coach_name,
                    missed_date: date.to_string(),
                    window_days: MAKEUP_WINDOW_DAYS,
                    deadline_date: MakeupEntry::deadline_after(date, MAKEUP_WINDOW_DAYS),
                    allowed_days: String::new(),
                    note: String::new(),
                    status: MakeupStatus::Available,
                    scheduled_date: String::new(),
                    scheduled_note: String::new(),
                    auto_created: true,
                });
            }
        } else {
            // A credit that was never scheduled or used is not needed once the
            // student is corrected to Present, Late or Excused.
            self.makeups.retain(|entry| {
                !(entry.auto_created
                    && entry.class_id == rule_id
                    && entry.student_id == student_id
                    && entry.missed_date == date
                    && entry.status == MakeupStatus::Available)
            });
        }
        true
    }

    /// Mark every student in a class present and clear any unused automatic
    /// makeup credits for that date.
    pub fn mark_all_present_for_class(&mut self, rule_id: &str, date: &str) -> usize {
        let changed = self
            .busy_rules
            .iter_mut()
            .find(|rule| rule.id == rule_id)
            .map(|rule| rule.mark_all_present(date))
            .unwrap_or(0);
        if changed > 0 {
            self.makeups.retain(|entry| {
                !(entry.auto_created
                    && entry.class_id == rule_id
                    && entry.missed_date == date
                    && entry.status == MakeupStatus::Available)
            });
        }
        changed
    }

    /// Mark every open credit past its deadline as Expired. Called when the app
    /// opens, when the makeup screen is shown and before an export, so a stale
    /// save file cannot keep an old credit Available forever.
    pub fn refresh_makeup_statuses(&mut self, today_key: &str) -> usize {
        let mut changed = 0;
        for entry in self.makeups.iter_mut() {
            if entry.status == MakeupStatus::Available
                && !entry.deadline_date.is_empty()
                && entry.deadline_date.as_str() < today_key
            {
                entry.status = MakeupStatus::Expired;
                changed += 1;
            }
        }
        changed
    }

    pub fn makeups_sorted(&self) -> Vec<&MakeupEntry> {
        let mut list: Vec<&MakeupEntry> = self.makeups.iter().collect();
        list.sort_by(|a, b| {
            b.missed_date
                .cmp(&a.missed_date)
                .then_with(|| a.student_name.cmp(&b.student_name))
        });
        list
    }

    pub fn upcoming_bookings(&self) -> Vec<&Booking> {
        let today = date_key(today());
        let mut list: Vec<&Booking> = self
            .bookings
            .iter()
            .filter(|b| {
                self.slot(&b.slot_id)
                    .map(|s| s.date.as_str() >= today.as_str())
                    .unwrap_or(false)
            })
            .collect();
        list.sort_by_key(|b| {
            self.slot(&b.slot_id)
                .map(slot_sort_key)
                .unwrap_or_else(|| (0, 0))
        });
        list
    }

    pub fn pending_bookings(&self) -> Vec<&Booking> {
        let today = date_key(today());
        let mut list: Vec<&Booking> = self
            .bookings
            .iter()
            .filter(|b| {
                b.is_pending()
                    && self
                        .slot(&b.slot_id)
                        .map(|s| s.date.as_str() >= today.as_str())
                        .unwrap_or(false)
            })
            .collect();
        list.sort_by_key(|b| {
            self.slot(&b.slot_id)
                .map(slot_sort_key)
                .unwrap_or_else(|| (0, 0))
        });
        list
    }

    /// Accepted lessons on one day, soonest first, with their time. This is
    /// what the day-before reminder card reads: waiting requests are not
    /// lessons yet, so they never appear there.
    pub fn confirmed_lessons_on(&self, day: &str) -> Vec<(&Booking, &Slot)> {
        let mut list: Vec<(&Booking, &Slot)> = self
            .bookings
            .iter()
            .filter(|b| !b.is_pending())
            .filter_map(|b| {
                self.slot(&b.slot_id)
                    .filter(|s| s.date == day)
                    .map(|s| (b, s))
            })
            .collect();
        list.sort_by_key(|(_, slot)| (slot.start, slot.id.clone()));
        list
    }

    /// Remember that a family was reminded on `on` (YYYY-MM-DD). Returns false
    /// when the lesson is gone, so a stale card cannot keep a dead row alive.
    pub fn mark_reminded(&mut self, booking_id: &str, on: &str) -> bool {
        match self.bookings.iter_mut().find(|b| b.id == booking_id) {
            Some(b) => {
                b.reminded = on.trim().to_string();
                true
            }
            None => false,
        }
    }

    /// Undo an accidental reminder tap.
    pub fn clear_reminded(&mut self, booking_id: &str) -> bool {
        match self.bookings.iter_mut().find(|b| b.id == booking_id) {
            Some(b) => {
                b.reminded.clear();
                true
            }
            None => false,
        }
    }

    pub fn confirm_booking(&mut self, booking_id: &str) {
        if let Some(b) = self.bookings.iter_mut().find(|b| b.id == booking_id) {
            b.status = "confirmed".to_string();
        }
    }

    /// Deny a pending request and give the time back to everyone else.
    pub fn decline_booking(&mut self, booking_id: &str) {
        self.cancel_booking(booking_id);
    }

    pub fn open_count(&self, date: &str, coach: Option<&str>) -> usize {
        self.slots
            .iter()
            .filter(|s| {
                s.date == date
                    && coach.map(|c| c == s.coach_id).unwrap_or(true)
                    && self.slot_is_open(s)
            })
            .count()
    }

    pub fn slot_overlaps(&self, coach_id: &str, date: &str, start: u32, duration: u32) -> bool {
        self.slots.iter().any(|s| {
            s.coach_id == coach_id
                && s.date == date
                && start < s.start + s.duration
                && s.start < start + duration
        })
    }

    /// The venue a coach currently teaches at, trimmed for display and
    /// comparison.
    pub fn coach_venue_name(&self, coach_id: &str) -> String {
        self.coach(coach_id)
            .map(|c| c.venue.trim().to_string())
            .unwrap_or_default()
    }

    /// True when a closure applies to this coach: either it was added for the
    /// coach alone, or it closes the coach's whole venue.
    pub fn block_applies(&self, block: &Block, coach_id: &str) -> bool {
        let venue = block.venue.trim();
        if venue.is_empty() {
            block.coach_id == coach_id
        } else {
            self.coach_venue_name(coach_id)
                .eq_ignore_ascii_case(venue)
        }
    }

    pub fn block_overlaps(
        &self,
        coach_id: &str,
        date: &str,
        start: u32,
        duration: u32,
    ) -> bool {
        self.blocks.iter().any(|b| {
            self.block_applies(b, coach_id)
                && b.covers(date)
                && start < b.end
                && b.start < start + duration
        })
    }

    /// True when any closure, whole day or part day, covers this date.
    pub fn date_has_block(&self, coach_id: &str, date: &str) -> bool {
        self.blocks
            .iter()
            .any(|b| self.block_applies(b, coach_id) && b.covers(date))
    }

    /// True when a class belongs to this coach: either the coach runs it, or
    /// it is a whole-venue class at the coach's current venue.
    pub fn busy_rule_applies(&self, rule: &BusyRule, coach_id: &str) -> bool {
        if !self
            .coach_venue_name(coach_id)
            .eq_ignore_ascii_case(rule.location.trim())
        {
            return false;
        }
        rule.coach_id.trim().is_empty() || rule.coach_id == coach_id
    }

    /// True when a class is part of a coach's workload: they run it, they are
    /// one of its assigned coaches, or it is a whole-venue class at their gym.
    /// The front desk's coach filter uses this, so a shared class is not hidden
    /// from the coach who actually teaches it.
    pub fn class_touches_coach(&self, rule: &BusyRule, coach_id: &str) -> bool {
        if rule.coach_id == coach_id
            || rule
                .assigned_coaches
                .iter()
                .any(|assigned| assigned == coach_id)
        {
            return true;
        }
        rule.coach_id.trim().is_empty()
            && self
                .coach_venue_name(coach_id)
                .eq_ignore_ascii_case(rule.location.trim())
    }

    /// Recurring classes that share a venue and overlap on at least one
    /// weekday. A front desk uses this to spot a double-booked gym before the
    /// week starts. Busy blocks and classes never count as a clash with each
    /// other, because a busy block is personal time rather than a booked room.
    pub fn class_conflicts(&self) -> Vec<(String, String)> {
        let classes: Vec<&BusyRule> = self
            .busy_rules
            .iter()
            .filter(|rule| !rule.is_busy_block() && rule.end > rule.start)
            .collect();
        let mut clashes = Vec::new();
        for (index, first) in classes.iter().enumerate() {
            for second in classes.iter().skip(index + 1) {
                if first.id == second.id {
                    continue;
                }
                if !first
                    .location
                    .trim()
                    .eq_ignore_ascii_case(second.location.trim())
                {
                    continue;
                }
                let shares_day = first.days.is_empty()
                    || second.days.is_empty()
                    || first.days.iter().any(|day| second.days.contains(day));
                if !shares_day {
                    continue;
                }
                if first.start < second.end && second.start < first.end {
                    clashes.push((first.id.clone(), second.id.clone()));
                }
            }
        }
        clashes
    }

    pub fn busy_rule_for_window(
        &self,
        location: &str,
        coach_id: &str,
        date: &str,
        start: u32,
        end: u32,
    ) -> Option<&BusyRule> {
        let weekday = parse_date(date).map(weekday_index).unwrap_or(0);
        let location = location.trim();
        self.busy_rules.iter().find(|r| {
            r.location.trim().eq_ignore_ascii_case(location)
                && self.busy_rule_applies(r, coach_id)
                && r.applies_on(weekday)
                && r.start < end
                && start < r.end
        })
    }

    /// Every class that falls on one day for this coach, in time order. The
    /// week sheet uses this to paint classes as their own colored blocks.
    pub fn classes_for_day(&self, coach_id: &str, date: &str) -> Vec<&BusyRule> {
        let weekday = parse_date(date).map(weekday_index).unwrap_or(0);
        let mut list: Vec<&BusyRule> = self
            .busy_rules
            .iter()
            .filter(|r| {
                self.busy_rule_applies(r, coach_id)
                    && r.applies_on(weekday)
                    && r.end > r.start
            })
            .collect();
        list.sort_by_key(|r| r.start);
        list
    }

    pub fn slot_has_busy(&self, slot: &Slot) -> bool {
        let venue = self
            .coach(&slot.coach_id)
            .map(|c| c.venue.clone())
            .unwrap_or_default();
        self.busy_rule_for_window(
            &venue,
            &slot.coach_id,
            &slot.date,
            slot.start,
            slot.start + slot.duration,
        )
        .is_some()
    }

    pub fn slot_has_block(&self, slot: &Slot) -> bool {
        self.block_overlaps(
            &slot.coach_id,
            &slot.date,
            slot.start,
            slot.duration,
        )
    }

    /// A slot parents can still claim: not booked, not blocked, not in busy class hours.
    pub fn slot_is_open(&self, slot: &Slot) -> bool {
        slot.booking.is_none() && !self.slot_has_block(slot) && !self.slot_has_busy(slot)
    }

    /// Why an unbooked time is not on the parents' list, if it is closed.
    /// Used by the coach's schedule so a stale time reads "Closed" instead of
    /// "Open" when a block or class hour covers it.
    pub fn slot_closed_reason(&self, slot: &Slot) -> Option<String> {
        if slot.booking.is_some() {
            return None;
        }
        if let Some(block) = self.blocks.iter().find(|b| {
            self.block_applies(b, &slot.coach_id)
                && b.covers(&slot.date)
                && slot.start < b.end
                && b.start < slot.start + slot.duration
        }) {
            return Some(if block.reason.trim().is_empty() {
                "Time off".to_string()
            } else {
                format!("Time off · {}", block.reason.trim())
            });
        }
        let venue = self
            .coach(&slot.coach_id)
            .map(|c| c.venue.clone())
            .unwrap_or_default();
        if let Some(rule) = self.busy_rule_for_window(
            &venue,
            &slot.coach_id,
            &slot.date,
            slot.start,
            slot.start + slot.duration,
        ) {
            return Some(if rule.label.trim().is_empty() {
                "Class time".to_string()
            } else {
                format!("Class time · {}", rule.label.trim())
            });
        }
        None
    }

    /// Remove unbooked times across a run of days, for a holiday or gym closure.
    pub fn remove_open_overlapping_range(
        &mut self,
        coach_id: &str,
        from: &str,
        to: &str,
        start: u32,
        end: u32,
    ) -> usize {
        let before = self.slots.len();
        self.slots.retain(|s| {
            !(s.coach_id == coach_id
                && s.date.as_str() >= from
                && s.date.as_str() <= to
                && s.booking.is_none()
                && start < s.start + s.duration
                && s.start < end)
        });
        before - self.slots.len()
    }

    /// Remove unbooked times across a run of days for every coach at a venue,
    /// used when a gym closes. Booked lessons stay so the coach can reschedule
    /// or refund them.
    pub fn remove_open_overlapping_venue_range(
        &mut self,
        venue: &str,
        from: &str,
        to: &str,
        start: u32,
        end: u32,
    ) -> usize {
        let venue = venue.trim();
        if venue.is_empty() {
            return 0;
        }
        let coaches: Vec<String> = self
            .coaches
            .iter()
            .filter(|c| c.venue.trim().eq_ignore_ascii_case(venue))
            .map(|c| c.id.clone())
            .collect();
        if coaches.is_empty() {
            return 0;
        }
        let before = self.slots.len();
        self.slots.retain(|s| {
            !(coaches.iter().any(|id| id == &s.coach_id)
                && s.date.as_str() >= from
                && s.date.as_str() <= to
                && s.booking.is_none()
                && start < s.start + s.duration
                && s.start < end)
        });
        before - self.slots.len()
    }

    /// Remove open lesson times that now fall inside a busy window. Booked lessons stay.
    pub fn apply_busy_rules(&mut self) -> usize {
        let before = self.slots.len();
        let busy: Vec<bool> = self.slots.iter().map(|s| self.slot_has_busy(s)).collect();
        let mut index = 0;
        self.slots.retain(|s| {
            let drop_it = busy.get(index).copied().unwrap_or(false) && s.booking.is_none();
            index += 1;
            !drop_it
        });
        before - self.slots.len()
    }

    /// Keep the default open hours in step with the coach's real schedule.
    ///
    /// This is the heart of "every day is open unless my schedule says
    /// otherwise": it fills each allowed day with lesson times, then takes
    /// away anything a class, busy block, time off, booking or a hand-removed
    /// time already covers. It returns (added, removed) so the screen can say
    /// what changed.
    pub fn sync_auto_slots(&mut self) -> (usize, usize) {
        let settings = self.open_hours.clone();
        let today = today();
        let horizon = today + Duration::days((settings.weeks_ahead.max(1) * 7) as i64);
        let today_key = date_key(today);
        let horizon_key = date_key(horizon);

        // Take away default times that no longer belong: past days, days past
        // the horizon, turned-off weekdays, changed hours, new classes or
        // closures, and times the coach removed by hand.
        let before = self.slots.len();
        let mut kept: Vec<Slot> = Vec::with_capacity(self.slots.len());
        for slot in std::mem::take(&mut self.slots) {
            let drop_it = slot.auto
                && slot.booking.is_none()
                && (!settings.enabled
                    || slot.date.as_str() < today_key.as_str()
                    || slot.date.as_str() > horizon_key.as_str()
                    || slot.start < settings.start
                    || slot.start + slot.duration > settings.end
                    || !settings
                        .days
                        .contains(&(parse_date(&slot.date).map(weekday_index).unwrap_or(0) as u8))
                    || self.auto_off.iter().any(|off| {
                        off.coach_id == slot.coach_id
                            && off.date == slot.date
                            && off.start == slot.start
                    })
                    || self.block_overlaps(
                        &slot.coach_id,
                        &slot.date,
                        slot.start,
                        slot.duration,
                    )
                    || {
                        let venue = self.coach_venue_name(&slot.coach_id);
                        self.busy_rule_for_window(
                            &venue,
                            &slot.coach_id,
                            &slot.date,
                            slot.start,
                            slot.start + slot.duration,
                        )
                        .is_some()
                    });
            if !drop_it {
                kept.push(slot);
            }
        }
        self.slots = kept;
        let removed = before - self.slots.len();

        if !settings.enabled
            || settings.days.is_empty()
            || settings.end <= settings.start
            || settings.duration < 15
        {
            return (0, removed);
        }

        // Fill the days that have no manual time, class, closure or booking in
        // the way. Each new time is marked auto so a later schedule change can
        // take it away again without touching the coach's own times.
        let coaches: Vec<(String, String, u32)> = self
            .coaches
            .iter()
            .map(|c| (c.id.clone(), c.venue.trim().to_string(), c.rate_cents))
            .collect();
        let mut added = 0usize;
        let mut day = today;
        while day <= horizon {
            let key = date_key(day);
            let weekday = weekday_index(day) as u8;
            if settings.days.contains(&weekday) {
                for (coach_id, venue, rate) in &coaches {
                    let mut start = settings.start;
                    while start + settings.duration <= settings.end {
                        let free = !slot_in_past(&key, start)
                            && !self.auto_off.iter().any(|off| {
                                off.coach_id == *coach_id
                                    && off.date == key
                                    && off.start == start
                            })
                            && !self.slot_overlaps(
                                coach_id,
                                &key,
                                start,
                                settings.duration,
                            )
                            && !self.block_overlaps(
                                coach_id,
                                &key,
                                start,
                                settings.duration,
                            )
                            && self
                                .busy_rule_for_window(
                                    venue,
                                    coach_id,
                                    &key,
                                    start,
                                    start + settings.duration,
                                )
                                .is_none();
                        if free {
                            let id = self.new_id("s");
                            self.slots.push(Slot {
                                id,
                                coach_id: coach_id.clone(),
                                date: key.clone(),
                                start,
                                duration: settings.duration,
                                price_cents: price_for_minutes(*rate, settings.duration),
                                location: venue.clone(),
                                notes: String::new(),
                                booking: None,
                                auto: true,
                            });
                            added += 1;
                        }
                        start += settings.duration;
                    }
                }
            }
            day += Duration::days(1);
        }
        (added, removed)
    }

    pub fn cancel_booking(&mut self, booking_id: &str) {
        let slot_id = self
            .bookings
            .iter()
            .find(|b| b.id == booking_id)
            .map(|b| b.slot_id.clone());
        if let Some(slot_id) = slot_id {
            if let Some(slot) = self.slots.iter_mut().find(|s| s.id == slot_id) {
                slot.booking = None;
            }
        }
        self.bookings.retain(|b| b.id != booking_id);
    }

    /// The exact local moment a lesson starts. A missing or unreadable day
    /// gives None, and the cutoff simply does not block that lesson.
    pub fn lesson_start(&self, booking: &Booking) -> Option<DateTime<Local>> {
        let slot = self.slot(&booking.slot_id)?;
        let date = parse_date(&slot.date)?;
        local_at(date, slot.start)
    }

    /// True once the family is inside the coach's cutoff window. 0 hours means
    /// the family may cancel at any time, which is the old behaviour.
    pub fn parent_cancel_blocked_at(&self, booking: &Booking, now: DateTime<Local>) -> bool {
        if self.cancel_cutoff_hours == 0 {
            return false;
        }
        match self.lesson_start(booking) {
            Some(start) => {
                start <= now + Duration::hours(self.cancel_cutoff_hours.min(24 * 30) as i64)
            }
            None => false,
        }
    }

    pub fn parent_cancel_blocked(&self, booking: &Booking) -> bool {
        self.parent_cancel_blocked_at(booking, Local::now())
    }

    /// Inside the cutoff the family's online self-service is closed, moving as
    /// well as cancelling: a last-minute change is worth a phone call to the
    /// coach, and it stops a family dodging the cutoff by moving the lesson.
    /// The coach can still move the lesson from the desk.
    pub fn parent_move_blocked(&self, booking: &Booking) -> bool {
        self.parent_cancel_blocked_at(booking, Local::now())
    }

    /// "any time" or "24 hours before", for the desk and the phone page.
    pub fn cancel_cutoff_label(&self) -> String {
        if self.cancel_cutoff_hours == 0 {
            "any time".to_string()
        } else if self.cancel_cutoff_hours == 1 {
            "1 hour before".to_string()
        } else {
            format!("{} hours before", self.cancel_cutoff_hours)
        }
    }

    // ------------------------------------------------------------ coach radio

    /// The newest "I'm on my way" for one booking, so the family's phone can
    /// show the desk's answer and the desk never shows two cards for one tap.
    pub fn pager_latest_on_way(&self, booking_id: &str) -> Option<&PagerCall> {
        self.pager_calls
            .iter()
            .rev()
            .find(|call| call.kind == "on_way" && call.booking_id == booking_id)
    }

    /// How many radio items still need the desk's attention: family "on the
    /// way" calls, pages from coaches, injury calls and calls from coaches.
    /// This is the badge on the tab and the trigger for the chirp.
    pub fn pager_new_count(&self) -> usize {
        self.pager_calls
            .iter()
            .filter(|call| {
                call.status == "new"
                    && (call.kind == "on_way"
                        || call.kind == "coach_page"
                        || call.kind == "emergency"
                        || (call.kind == "call_ring" && call.from != "desk"))
            })
            .count()
    }

    /// Pages from the desk still waiting on one coach, newest first.
    pub fn pager_pages_for_coach(&self, coach_id: &str) -> Vec<PagerCall> {
        self.pager_calls
            .iter()
            .rev()
            .filter(|call| {
                call.kind == "desk_page" && call.coach_id == coach_id && call.status == "new"
            })
            .cloned()
            .collect()
    }

    /// Pages a coach sent to the desk that are still waiting on an answer,
    /// newest first. The desk answers them with `pager_reply`.
    pub fn pager_pages_from_coaches(&self) -> Vec<PagerCall> {
        self.pager_calls
            .iter()
            .rev()
            .filter(|call| call.kind == "coach_page" && call.status != "done")
            .cloned()
            .collect()
    }

    /// A call still ringing at the desk. Coaches ring the desk from their
    /// Radio tab; the desk rings a coach from the Coach radio screen.
    pub fn pager_ringing_at_desk(&self) -> Option<&PagerCall> {
        self.pager_calls
            .iter()
            .rev()
            .find(|call| {
                call.kind == "call_ring" && call.from != "desk" && call.status == "new"
            })
    }

    /// A call from the desk still ringing on one coach's phone page.
    pub fn pager_ringing_for_coach(&self, coach_id: &str) -> Option<&PagerCall> {
        self.pager_calls.iter().rev().find(|call| {
            call.kind == "call_ring"
                && call.from == "desk"
                && call.coach_id == coach_id
                && call.status == "new"
        })
    }

    /// Injury calls the desk has not finished with, newest first. An answered
    /// emergency stays here until someone presses Handled, so answering it
    /// never makes the red banner vanish before help has actually arrived.
    pub fn pager_emergencies_open(&self) -> Vec<&PagerCall> {
        self.pager_calls
            .iter()
            .rev()
            .filter(|call| call.kind == "emergency" && call.status != "done")
            .collect()
    }

    /// A still-unanswered injury call. This is what keeps the desk alarm
    /// ringing; an answered one is quieter but stays on screen.
    pub fn pager_emergency_waiting(&self) -> Option<&PagerCall> {
        self.pager_calls
            .iter()
            .rev()
            .find(|call| call.kind == "emergency" && call.status == "new")
    }

    /// The open injury call on one coach's phone, so their Radio tab can show
    /// the desk's answer and the phone does not stack five copies of one tap.
    pub fn pager_emergency_for_coach(&self, coach_id: &str) -> Option<&PagerCall> {
        self.pager_calls.iter().rev().find(|call| {
            call.kind == "emergency" && call.coach_id == coach_id && call.status != "done"
        })
    }

    /// A coach presses the red Emergency button on their phone. One open call
    /// per coach: a second tap updates the note and time instead of stacking
    /// another alarm. A blank note still means "someone is hurt", so the
    /// button works with a single tap and no typing.
    pub fn pager_emergency(&mut self, coach_id: &str, note: &str) -> Option<String> {
        let coach = self.coach(coach_id)?.clone();
        let clean = note.trim().chars().take(140).collect::<String>();
        let clean = if clean.is_empty() {
            "Someone is hurt — send help".to_string()
        } else {
            clean
        };
        let now = Local::now();
        if let Some(call) = self.pager_calls.iter_mut().rev().find(|call| {
            call.kind == "emergency" && call.coach_id == coach.id && call.status == "new"
        }) {
            call.note = clean;
            call.created = now_stamp();
            return Some(call.id.clone());
        }
        let id = self.new_id("radio-");
        self.pager_calls.push(PagerCall {
            id: id.clone(),
            kind: "emergency".to_string(),
            from: "coach".to_string(),
            booking_id: String::new(),
            coach_id: coach.id.clone(),
            parent: coach.name.clone(),
            child: String::new(),
            date: date_key(now.date_naive()),
            start: now.hour() * 60 + now.minute(),
            note: clean,
            status: "new".to_string(),
            reply: String::new(),
            replied_by: String::new(),
            created: now_stamp(),
            replied_at: String::new(),
        });
        self.trim_pager_history();
        Some(id)
    }

    /// A parent taps "I'm on my way". A second tap on the same open lesson
    /// refreshes the note and time instead of stacking duplicate alerts.
    pub fn pager_on_way(&mut self, booking_id: &str, note: &str) -> Option<String> {
        let booking = self
            .bookings
            .iter()
            .find(|b| b.id == booking_id)
            .cloned()?;
        let slot = self.slot(&booking.slot_id).cloned();
        let clean = note.trim().chars().take(120).collect::<String>();
        let now = now_stamp();
        if let Some(call) = self
            .pager_calls
            .iter_mut()
            .rev()
            .find(|call| call.kind == "on_way" && call.booking_id == booking_id && call.is_open())
        {
            call.note = clean;
            call.created = now;
            call.status = "new".to_string();
            call.reply.clear();
            call.replied_by.clear();
            call.replied_at.clear();
            return Some(call.id.clone());
        }
        let id = self.new_id("radio-");
        self.pager_calls.push(PagerCall {
            id: id.clone(),
            kind: "on_way".to_string(),
            from: "family".to_string(),
            booking_id: booking.id.clone(),
            coach_id: booking.coach_id.clone(),
            parent: booking.parent.clone(),
            child: booking.child.clone(),
            date: slot.as_ref().map(|s| s.date.clone()).unwrap_or_default(),
            start: slot.as_ref().map(|s| s.start).unwrap_or(0),
            note: clean,
            status: "new".to_string(),
            reply: String::new(),
            replied_by: String::new(),
            created: now,
            replied_at: String::new(),
        });
        self.trim_pager_history();
        Some(id)
    }

    /// The desk sends a walkie page to a coach's phone page.
    pub fn pager_page_coach(&mut self, coach_id: &str, note: &str) -> Option<String> {
        let coach = self.coach(coach_id)?.clone();
        let clean = note.trim().chars().take(120).collect::<String>();
        if clean.is_empty() {
            return None;
        }
        let now = Local::now();
        let id = self.new_id("radio-");
        self.pager_calls.push(PagerCall {
            id: id.clone(),
            kind: "desk_page".to_string(),
            from: "desk".to_string(),
            booking_id: String::new(),
            coach_id: coach.id.clone(),
            parent: "Front desk".to_string(),
            child: String::new(),
            date: date_key(now.date_naive()),
            start: now.hour() * 60 + now.minute(),
            note: clean,
            status: "new".to_string(),
            reply: String::new(),
            replied_by: String::new(),
            created: now_stamp(),
            replied_at: String::new(),
        });
        self.trim_pager_history();
        Some(id)
    }

    /// A coach on the floor pages the front desk from their own phone page.
    /// A second page of the same kind replaces the note on the open one so the
    /// desk does not collect five copies of "need you at my court".
    pub fn pager_page_desk(&mut self, coach_id: &str, note: &str) -> Option<String> {
        let coach = self.coach(coach_id)?.clone();
        let clean = note.trim().chars().take(120).collect::<String>();
        if clean.is_empty() {
            return None;
        }
        let now = Local::now();
        if let Some(call) = self.pager_calls.iter_mut().rev().find(|call| {
            call.kind == "coach_page" && call.coach_id == coach.id && call.status == "new"
        }) {
            call.note = clean;
            call.created = now_stamp();
            return Some(call.id.clone());
        }
        let id = self.new_id("radio-");
        self.pager_calls.push(PagerCall {
            id: id.clone(),
            kind: "coach_page".to_string(),
            from: "coach".to_string(),
            booking_id: String::new(),
            coach_id: coach.id.clone(),
            parent: coach.name.clone(),
            child: String::new(),
            date: date_key(now.date_naive()),
            start: now.hour() * 60 + now.minute(),
            note: clean,
            status: "new".to_string(),
            reply: String::new(),
            replied_by: String::new(),
            created: now_stamp(),
            replied_at: String::new(),
        });
        self.trim_pager_history();
        Some(id)
    }

    /// One-tap calling. The desk rings a coach, or a coach rings the desk.
    /// Nothing is dialled from the program itself: each screen shows a ring
    /// and the saved call link opens the phone or meeting app. Returns the
    /// ring's id.
    pub fn pager_call(&mut self, coach_id: &str, from: &str) -> Option<String> {
        let coach = self.coach(coach_id)?.clone();
        let now = Local::now();
        // One open ring per direction and coach; ringing again refreshes it.
        if let Some(call) = self.pager_calls.iter_mut().rev().find(|call| {
            call.kind == "call_ring"
                && call.from == from
                && call.coach_id == coach.id
                && call.status == "new"
        }) {
            call.created = now_stamp();
            return Some(call.id.clone());
        }
        let id = self.new_id("radio-");
        let (parent, note) = if from == "desk" {
            (
                coach.name.clone(),
                "The front desk is calling you".to_string(),
            )
        } else {
            (
                "Front desk".to_string(),
                format!("{} is calling the front desk", coach.name),
            )
        };
        self.pager_calls.push(PagerCall {
            id: id.clone(),
            kind: "call_ring".to_string(),
            from: from.to_string(),
            booking_id: String::new(),
            coach_id: coach.id.clone(),
            parent,
            child: String::new(),
            date: date_key(now.date_naive()),
            start: now.hour() * 60 + now.minute(),
            note,
            status: "new".to_string(),
            reply: String::new(),
            replied_by: String::new(),
            created: now_stamp(),
            replied_at: String::new(),
        });
        self.trim_pager_history();
        Some(id)
    }

    /// The desk or the coach answers a radio call. The phone pages read the
    /// reply back on their next poll.
    pub fn pager_reply(&mut self, call_id: &str, reply: &str, by: &str) -> bool {
        let clean = reply.trim().chars().take(160).collect::<String>();
        if clean.is_empty() {
            return false;
        }
        let Some(call) = self.pager_calls.iter_mut().find(|call| call.id == call_id) else {
            return false;
        };
        call.reply = clean;
        call.replied_by = by.to_string();
        call.replied_at = now_stamp();
        call.status = "answered".to_string();
        true
    }

    /// A coach taps a short reply on their own phone page. The answer is kept
    /// as a new `coach_reply` row so the desk sees it even after the original
    /// page is closed, and the page itself is marked handled.
    pub fn pager_coach_reply(&mut self, page_id: &str, coach_id: &str, reply: &str) -> bool {
        let clean = reply.trim().chars().take(160).collect::<String>();
        if clean.is_empty() {
            return false;
        }
        let Some(page) = self
            .pager_calls
            .iter_mut()
            .find(|call| call.id == page_id && call.kind == "desk_page" && call.coach_id == coach_id)
        else {
            return false;
        };
        page.reply = clean.clone();
        page.replied_by = "coach".to_string();
        page.replied_at = now_stamp();
        page.status = "answered".to_string();
        let page_date = page.date.clone();
        let page_start = page.start;
        let coach_name = self
            .coach(coach_id)
            .map(|c| c.name.clone())
            .unwrap_or_else(|| "Coach".to_string());
        let id = self.new_id("radio-");
        self.pager_calls.push(PagerCall {
            id,
            kind: "coach_reply".to_string(),
            from: "coach".to_string(),
            booking_id: String::new(),
            coach_id: coach_id.to_string(),
            parent: coach_name,
            child: String::new(),
            date: page_date,
            start: page_start,
            note: clean,
            status: "done".to_string(),
            reply: String::new(),
            replied_by: "coach".to_string(),
            created: now_stamp(),
            replied_at: String::new(),
        });
        self.trim_pager_history();
        true
    }

    /// A coach taps "Coming now" or "Can't talk" when the desk rings them.
    /// The ring is marked answered and a `coach_reply` row tells the desk.
    pub fn pager_coach_ring_reply(&mut self, ring_id: &str, coach_id: &str, reply: &str) -> bool {
        let clean = reply.trim().chars().take(160).collect::<String>();
        if clean.is_empty() {
            return false;
        }
        let Some(ring) = self.pager_calls.iter_mut().find(|call| {
            call.id == ring_id
                && call.kind == "call_ring"
                && call.from == "desk"
                && call.coach_id == coach_id
        }) else {
            return false;
        };
        ring.reply = clean.clone();
        ring.replied_by = "coach".to_string();
        ring.replied_at = now_stamp();
        ring.status = "answered".to_string();
        let ring_date = ring.date.clone();
        let ring_start = ring.start;
        let coach_name = self
            .coach(coach_id)
            .map(|c| c.name.clone())
            .unwrap_or_else(|| "Coach".to_string());
        let id = self.new_id("radio-");
        self.pager_calls.push(PagerCall {
            id,
            kind: "coach_reply".to_string(),
            from: "coach".to_string(),
            booking_id: String::new(),
            coach_id: coach_id.to_string(),
            parent: coach_name,
            child: String::new(),
            date: ring_date,
            start: ring_start,
            note: format!("Call: {clean}"),
            status: "done".to_string(),
            reply: String::new(),
            replied_by: "coach".to_string(),
            created: now_stamp(),
            replied_at: String::new(),
        });
        self.trim_pager_history();
        true
    }

    /// The desk is finished with a radio row. It stays in the short history.
    pub fn pager_done(&mut self, call_id: &str) -> bool {
        let Some(call) = self.pager_calls.iter_mut().find(|call| call.id == call_id) else {
            return false;
        };
        call.status = "done".to_string();
        true
    }

    fn trim_pager_history(&mut self) {
        if self.pager_calls.len() > MAX_PAGER_CALLS {
            let drop = self.pager_calls.len() - MAX_PAGER_CALLS;
            self.pager_calls.drain(0..drop);
        }
    }

    /// Cancel a lesson and keep a row for the cancellation log. The desk and
    /// the parent page both use this; declining a waiting request does not, so
    /// the log stays about lessons that were really on the diary.
    pub fn cancel_booking_logged(
        &mut self,
        booking_id: &str,
        by: CancelledBy,
        reason: &str,
    ) -> Option<CancelledLesson> {
        let booking = self
            .bookings
            .iter()
            .find(|b| b.id == booking_id)
            .cloned()?;
        let slot = self.slot(&booking.slot_id).cloned();
        // A late cancellation is one called off inside the last day, whether or
        // not the family's own online window had already closed.
        let late = self
            .lesson_start(&booking)
            .map(|start| start <= Local::now() + Duration::hours(24))
            .unwrap_or(false);
        let entry = CancelledLesson {
            id: self.new_id("cancel-"),
            booking_id: booking.id.clone(),
            coach_id: booking.coach_id.clone(),
            parent: booking.parent.clone(),
            child: booking.child.clone(),
            phone: booking.phone.clone(),
            date: slot.as_ref().map(|s| s.date.clone()).unwrap_or_default(),
            start: slot.as_ref().map(|s| s.start).unwrap_or(0),
            duration: slot.as_ref().map(|s| s.duration).unwrap_or(0),
            price_cents: slot.as_ref().map(|s| s.price_cents).unwrap_or(0),
            by,
            late,
            reason: reason.trim().to_string(),
            when: Local::now().format("%Y-%m-%d %H:%M").to_string(),
        };
        self.cancel_booking(booking_id);
        self.cancellations.push(entry.clone());
        // A log is useful, but it should not grow forever on a busy desk.
        if self.cancellations.len() > 300 {
            let drop = self.cancellations.len() - 300;
            self.cancellations.drain(0..drop);
        }
        Some(entry)
    }

    /// Find a lesson from the code a parent typed. Capitals, spaces and the
    /// dash are ignored, so "k7m 2qp" finds "K7M-2QP".
    pub fn booking_by_code(&self, code: &str) -> Option<&Booking> {
        let want = normalize_code(code);
        if want.is_empty() {
            return None;
        }
        self.bookings
            .iter()
            .find(|b| normalize_code(&b.code()) == want)
    }

    /// Move a parent's lesson to another open time with the same coach.
    /// The new time is held again for the coach to accept, and the gym fee
    /// follows the coach's current venue. Returns false if the move is not
    /// possible (the time was taken, it belongs to another coach, or the
    /// lesson is already in the past).
    pub fn reschedule_booking(&mut self, booking_id: &str, new_slot_id: &str) -> bool {
        let (coach_id, old_slot_id) = match self.bookings.iter().find(|b| b.id == booking_id) {
            Some(b) => (b.coach_id.clone(), b.slot_id.clone()),
            None => return false,
        };
        let target_ok = self
            .slots
            .iter()
            .find(|s| s.id == new_slot_id)
            .map(|s| s.coach_id == coach_id && self.slot_is_open(s))
            .unwrap_or(false);
        if !target_ok {
            return false;
        }
        let new_date = match self.slots.iter().find(|s| s.id == new_slot_id) {
            Some(s) => s.date.clone(),
            None => return false,
        };
        if new_date.as_str() < date_key(today()).as_str() {
            return false;
        }
        if let Some(slot) = self.slots.iter_mut().find(|s| s.id == old_slot_id) {
            slot.booking = None;
        }
        if let Some(slot) = self.slots.iter_mut().find(|s| s.id == new_slot_id) {
            slot.booking = Some(booking_id.to_string());
        }
        let gym_fee = self.gym_fee_for_coach(&coach_id);
        if let Some(b) = self.bookings.iter_mut().find(|b| b.id == booking_id) {
            b.slot_id = new_slot_id.to_string();
            b.gym_fee_cents = gym_fee;
            // The coach agreed to a different time, so ask again.
            b.status = "pending".to_string();
            // The family was reminded about the old day, not this one.
            b.reminded.clear();
        }
        true
    }

    /// Add a booking the coach took themselves (walk-up, phone or text).
    /// Reuses an open time when one matches, otherwise creates the time.
    #[allow(clippy::too_many_arguments)]
    pub fn add_manual_booking(
        &mut self,
        coach_id: &str,
        date: &str,
        start: u32,
        duration: u32,
        price_cents: u32,
        parent: &str,
        child: &str,
        phone: &str,
        email: &str,
        paid: bool,
    ) -> Result<String, String> {
        let Some(coach) = self.coach(coach_id).cloned() else {
            return Err("That coach no longer exists.".into());
        };
        let gym_fee_cents = self.gym_fee_for_coach(coach_id);
        if parent.trim().is_empty() {
            return Err("Add the parent's name first.".into());
        }
        let existing = self
            .slots
            .iter()
            .find(|s| s.coach_id == coach_id && s.date == date && s.start == start && s.duration == duration)
            .map(|s| (s.id.clone(), s.booking.clone()));
        if let Some((_, Some(_))) = &existing {
            return Err("That time is already booked. Pick another.".into());
        }
        let slot_id = match existing {
            Some((id, _)) => {
                if let Some(slot) = self.slots.iter_mut().find(|s| s.id == id) {
                    slot.price_cents = price_cents;
                }
                id
            }
            None => {
                let id = self.new_id("s");
                self.slots.push(Slot {
                    id: id.clone(),
                    coach_id: coach_id.to_string(),
                    date: date.to_string(),
                    start,
                    duration,
                    price_cents,
                    location: coach.venue.clone(),
                    notes: String::new(),
                    booking: None,
                    auto: false,
                });
                id
            }
        };
        let booking_id = self.new_id("b");
        if let Some(slot) = self.slots.iter_mut().find(|s| s.id == slot_id) {
            slot.booking = Some(booking_id.clone());
        }
        self.bookings.push(Booking {
            id: booking_id.clone(),
            slot_id,
            coach_id: coach_id.to_string(),
            parent: parent.trim().to_string(),
            child: child.trim().to_string(),
            phone: phone.trim().to_string(),
            email: email.trim().to_string(),
            note: "Added by the coach".into(),
            created: now_stamp(),
            paid,
            method: if paid { "cash".into() } else { String::new() },
            gym_fee_cents,
            gym_paid: false,
            status: "accepted".into(),
            email_status: String::new(),
            attendance: None,
            attendance_note: None,
            no_show_fee_cents: 0,
            emergency_contact: None,
            waiver_signed: false,
            reminded: String::new(),
        });
        Ok(booking_id)
    }

    pub fn mark_paid(&mut self, booking_id: &str, paid: bool, method: &str) {        if let Some(b) = self.bookings.iter_mut().find(|b| b.id == booking_id) {
            b.paid = paid;
            if paid && !method.is_empty() {
                b.method = method.to_string();
            }
            if !paid {
                b.method.clear();
            }
        }
    }

    // -------------------------------------------------------------- shop

    pub fn shop_item(&self, id: &str) -> Option<&ShopItem> {
        self.shop_items.iter().find(|item| item.id == id)
    }

    pub fn shop_item_mut(&mut self, id: &str) -> Option<&mut ShopItem> {
        self.shop_items.iter_mut().find(|item| item.id == id)
    }

    /// Items worth a restock warning, smallest stock first. Archived items are
    /// left out of the alert but stay in the shop's history.
    pub fn shop_low_stock(&self) -> Vec<&ShopItem> {
        let mut items: Vec<&ShopItem> = self
            .shop_items
            .iter()
            .filter(|item| item.is_low_stock())
            .collect();
        items.sort_by_key(|item| (item.stock_qty, item.name.to_lowercase()));
        items
    }

    pub fn shop_sales_on(&self, date: &str) -> Vec<&ShopSale> {
        self.shop_sales
            .iter()
            .filter(|sale| sale.date == date)
            .collect()
    }

    /// Today's (or one date's) money split, kept separate so the desk knows
    /// what is actually in the till versus charged to an account.
    pub fn shop_sales_summary(&self, date: &str) -> ShopSalesSummary {
        let mut summary = ShopSalesSummary::default();
        for sale in self.shop_sales_on(date) {
            summary.sales += 1;
            summary.units += sale.quantity;
            summary.gross_cents += sale.total_cents;
            let method = sale.payment_method.to_lowercase();
            if method.contains("booking") || method.contains("account") {
                summary.booking_cents += sale.total_cents;
            } else if method.contains("cash") {
                summary.cash_cents += sale.total_cents;
            } else if method.contains("card") {
                summary.card_cents += sale.total_cents;
            } else {
                summary.other_cents += sale.total_cents;
            }
        }
        summary
    }

    // ---------------------------------------------------------- consumables

    pub fn supply_item(&self, id: &str) -> Option<&ConsumableItem> {
        self.supplies.iter().find(|item| item.id == id)
    }

    pub fn supply_item_mut(&mut self, id: &str) -> Option<&mut ConsumableItem> {
        self.supplies.iter_mut().find(|item| item.id == id)
    }

    /// Items the front desk should reorder, worst first: out, then low, then a
    /// staff flag, then by name. A blank shelf returns an empty list.
    pub fn low_supplies(&self) -> Vec<&ConsumableItem> {
        let mut items: Vec<&ConsumableItem> = self
            .supplies
            .iter()
            .filter(|item| item.is_low_or_out())
            .collect();
        items.sort_by(|a, b| {
            supply_rank(a)
                .cmp(&supply_rank(b))
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        items
    }

    /// How many items are OK, Low and Out. Used by the supplies summary cards.
    pub fn supply_counts(&self) -> (usize, usize, usize) {
        let mut ok = 0usize;
        let mut low = 0usize;
        let mut out = 0usize;
        for item in &self.supplies {
            match item.status() {
                SupplyStatus::Ok => ok += 1,
                SupplyStatus::Low => low += 1,
                SupplyStatus::Out => out += 1,
            }
        }
        (ok, low, out)
    }

    /// Take one (or add one) without opening the editor. The date is stamped so
    /// the front desk can see how fresh the count is.
    pub fn adjust_supply(&mut self, id: &str, delta: i32) -> bool {
        if delta == 0 {
            return false;
        }
        let stamp = date_key(today());
        match self.supply_item_mut(id) {
            Some(item) => {
                item.quantity_on_hand = (item.quantity_on_hand + delta).max(0);
                item.last_updated = stamp;
                // A restock above the line clears the staff flag; the count
                // itself is now the truth.
                if item.quantity_on_hand > item.low_threshold {
                    item.low_reported = false;
                    item.low_reported_by.clear();
                    item.low_reported_at.clear();
                }
                true
            }
            None => false,
        }
    }

    /// Put a delivery away. Returns false for an unknown item or a zero count.
    pub fn restock_supply(&mut self, id: &str, quantity: i32) -> bool {
        if quantity <= 0 {
            return false;
        }
        self.adjust_supply(id, quantity)
    }

    /// A coach on the floor taps "Flag low". The report is kept separately from
    /// the count so the front desk can see who asked and when.
    pub fn flag_supply_low(&mut self, id: &str, by: &str) -> bool {
        let stamp = date_key(today());
        match self.supply_item_mut(id) {
            Some(item) => {
                item.low_reported = true;
                item.low_reported_by = by.to_string();
                item.low_reported_at = stamp.clone();
                item.last_updated = stamp;
                true
            }
            None => false,
        }
    }

    pub fn clear_supply_flag(&mut self, id: &str) -> bool {
        match self.supply_item_mut(id) {
            Some(item) => {
                item.low_reported = false;
                item.low_reported_by.clear();
                item.low_reported_at.clear();
                true
            }
            None => false,
        }
    }

    /// Add a starter shelf. Only names the gym does not already have are added,
    /// compared without capitals or punctuation, so pressing Load preset twice
    /// never makes duplicates. Returns how many items were added.
    pub fn load_supply_preset(&mut self, key: &str) -> usize {
        let Some(preset) = supply_preset(key) else {
            return 0;
        };
        let existing: Vec<String> = self
            .supplies
            .iter()
            .map(|item| canonical_key(&item.name))
            .collect();
        let stamp = date_key(today());
        let mut added = 0usize;
        for starter in preset.items {
            let starter_key = canonical_key(starter.name);
            if starter_key.is_empty() || existing.contains(&starter_key) {
                continue;
            }
            let id = self.new_id("supply-");
            self.supplies.push(ConsumableItem {
                id,
                name: starter.name.to_string(),
                category: starter.category.to_string(),
                unit: starter.unit.to_string(),
                quantity_on_hand: starter.quantity,
                low_threshold: starter.low,
                location_note: String::new(),
                supplier_or_sku: String::new(),
                last_updated: stamp.clone(),
                low_reported: false,
                low_reported_by: String::new(),
                low_reported_at: String::new(),
            });
            added += 1;
        }
        added
    }

    /// Plain text for the clipboard: one line per item that needs reordering.
    pub fn supplies_reorder_text(&self) -> String {
        let low = self.low_supplies();
        if low.is_empty() {
            return "Supplies: everything is stocked. Nothing to reorder.".to_string();
        }
        let mut out = format!("Supply reorder list — {}\n", date_key(today()));
        for item in low {
            out.push_str(&format!(
                "• {} — {} left ({}), {}",
                item.name,
                item.quantity_on_hand,
                item.status().label().to_lowercase(),
                if item.category.trim().is_empty() {
                    "no category".to_string()
                } else {
                    item.category.clone()
                }
            ));
            if !item.supplier_or_sku.trim().is_empty() {
                out.push_str(&format!(" · {}", item.supplier_or_sku.trim()));
            }
            if !item.location_note.trim().is_empty() {
                out.push_str(&format!(" · {}", item.location_note.trim()));
            }
            if item.low_reported && !item.low_reported_by.trim().is_empty() {
                out.push_str(&format!(" · flagged by {}", item.low_reported_by.trim()));
            }
            out.push('\n');
        }
        out
    }

    /// The coach's own one-tap state for a day, if they set one.
    pub fn session_status_for(&self, coach_id: &str, day: &str) -> Option<&SessionStatus> {
        self.session_statuses
            .iter()
            .find(|status| status.coach_id == coach_id && status.date == day)
    }

    /// Set or replace a coach's status for one day. OnTime clears the row, so a
    /// coach who taps "On time" is not left with an old late badge.
    pub fn set_session_status(
        &mut self,
        coach_id: &str,
        day: &str,
        kind: SessionStatusKind,
        minutes: u32,
        note: &str,
    ) -> bool {
        if coach_id.trim().is_empty() || day.trim().is_empty() {
            return false;
        }
        if kind == SessionStatusKind::OnTime {
            return self.clear_session_status(coach_id, day);
        }
        let stamp = Local::now().format("%Y-%m-%d %H:%M").to_string();
        let minutes = minutes.min(240);
        if let Some(status) = self
            .session_statuses
            .iter_mut()
            .find(|status| status.coach_id == coach_id && status.date == day)
        {
            status.kind = kind;
            status.minutes = minutes;
            status.note = note.to_string();
            status.updated_at = stamp;
        } else {
            self.session_statuses.push(SessionStatus {
                coach_id: coach_id.to_string(),
                date: day.to_string(),
                kind,
                minutes,
                note: note.to_string(),
                updated_at: stamp,
            });
        }
        true
    }

    pub fn clear_session_status(&mut self, coach_id: &str, day: &str) -> bool {
        let before = self.session_statuses.len();
        self.session_statuses
            .retain(|status| !(status.coach_id == coach_id && status.date == day));
        self.session_statuses.len() != before
    }

    /// Keep a plain-language handoff for the next shift. Only the newest 30 are
    /// kept so the saved desk does not grow without limit.
    pub fn record_handoff(&mut self, day: &str, text: &str) -> ShiftHandoff {
        let handoff = ShiftHandoff {
            id: self.new_id("handoff-"),
            day: day.to_string(),
            created_at: Local::now().format("%Y-%m-%d %H:%M").to_string(),
            text: text.trim().to_string(),
        };
        self.handoffs.push(handoff.clone());
        if self.handoffs.len() > 30 {
            let drop = self.handoffs.len() - 30;
            self.handoffs.drain(0..drop);
        }
        handoff
    }

    pub fn latest_handoff(&self, day: &str) -> Option<&ShiftHandoff> {
        self.handoffs.iter().rev().find(|handoff| handoff.day == day)
    }

    /// Everything a front desk reads out at the end of the chosen day.
    pub fn daily_closeout(&self, day_key: &str) -> DailyCloseout {
        let mut closeout = DailyCloseout {
            day: day_key.to_string(),
            sales: self.shop_sales_summary(day_key),
            unsigned_waivers: self.unsigned_waivers_for_day(day_key),
            ..DailyCloseout::default()
        };
        let today_key = date_key(today());
        for coach in &self.coaches {
            if self.day_has_missing_clock_out(&coach.id, day_key) {
                closeout.missing_clock_outs.push(coach.name.clone());
            } else if day_key == today_key && self.coach_shift_state(&coach.id).is_active() {
                closeout.on_shift.push(coach.name.clone());
            }
        }
        for booking in self.bookings.iter().filter(|b| !b.is_pending()) {
            let Some(slot) = self.slot(&booking.slot_id) else {
                continue;
            };
            if slot.date != day_key {
                continue;
            }
            closeout.lessons_booked += 1;
            match booking.attendance_status() {
                Some(AttendanceStatus::Present) | Some(AttendanceStatus::Late) => {
                    closeout.lessons_attended += 1;
                }
                Some(AttendanceStatus::NoShow) => closeout.lessons_no_show += 1,
                None => closeout.lessons_unmarked += 1,
                _ => {}
            }
            if booking.paid || booking.gym_paid {
                closeout.lessons_paid += 1;
            }
            closeout.lesson_paid_cents += booking.paid_charge_cents(slot.price_cents);
            closeout.lesson_due_cents += booking.due_charge_cents(slot.price_cents);
        }
        closeout
    }

    /// Record a counter sale and take the units out of stock. The item name and
    /// price are copied onto the sale, so a later price change never rewrites
    /// an old receipt. Stock may go slightly negative when a coach sells the
    /// last one and corrects the count later; that is shown as low stock.
    pub fn record_shop_sale(
        &mut self,
        item_id: &str,
        quantity: i32,
        payment_method: &str,
        buyer_or_note: &str,
        date: &str,
    ) -> Result<String, String> {
        let quantity = quantity.clamp(1, 999);
        let Some(item) = self.shop_item(item_id).cloned() else {
            return Err("That item is no longer in the shop.".into());
        };
        if item.archived {
            return Err(format!("{} is archived. Unarchive it first.", item.name));
        }
        let method = payment_method.trim();
        if method.is_empty() {
            return Err("Pick how the sale was paid.".into());
        }
        let id = self.new_id("sale");
        let note = buyer_or_note.trim();
        self.shop_sales.push(ShopSale {
            id: id.clone(),
            item_id: item.id.clone(),
            item_name: item.name.clone(),
            category: item.category.clone(),
            quantity,
            unit_price_cents: item.price_cents,
            total_cents: item.price_cents.saturating_mul(quantity as u32),
            payment_method: method.to_string(),
            date: date.to_string(),
            buyer_or_note: if note.is_empty() {
                None
            } else {
                Some(note.to_string())
            },
        });
        if let Some(stored) = self.shop_item_mut(item_id) {
            stored.stock_qty -= quantity;
        }
        Ok(id)
    }

    pub fn restock_shop_item(&mut self, item_id: &str, quantity: i32) -> bool {
        if quantity == 0 {
            return false;
        }
        match self.shop_item_mut(item_id) {
            Some(item) => {
                item.stock_qty = (item.stock_qty + quantity).max(0);
                true
            }
            None => false,
        }
    }

    /// The starter shelf for a brand-new shop. Names are deliberately plain so
    /// a gym can rename them to match what it actually sells.
    pub fn add_starter_shop_items(&mut self) -> usize {
        if !self.shop_items.is_empty() {
            return 0;
        }
        let starters = [
            ("Water bottle", "Snacks & Drinks", 300u32, 12, 4, "20 oz"),
            ("Granola bar", "Snacks & Drinks", 250, 8, 3, ""),
            ("Grip tape", "Gear", 500, 2, 3, "Roll"),
        ];
        for (name, category, price, stock, low, note) in starters {
            let id = self.new_id("item");
            self.shop_items.push(ShopItem {
                id,
                name: name.to_string(),
                category: category.to_string(),
                price_cents: price,
                stock_qty: stock,
                low_stock_threshold: low,
                size_or_note: if note.is_empty() {
                    None
                } else {
                    Some(note.to_string())
                },
                archived: false,
            });
        }
        self.shop_items.len()
    }

    pub fn remove_coach(&mut self, coach_id: &str) {
        self.coaches.retain(|c| c.id != coach_id);
        let slot_ids: Vec<String> = self
            .slots
            .iter()
            .filter(|s| s.coach_id == coach_id)
            .map(|s| s.id.clone())
            .collect();
        self.bookings.retain(|b| !slot_ids.contains(&b.slot_id));
        self.slots.retain(|s| s.coach_id != coach_id);
    }

    /// Clear the sample desk and start with one real coach and their venue.
    /// Returns the new coach's id. The computer-wide settings (port, Wi-Fi
    /// address, email) are intentionally left alone.
    pub fn start_fresh(
        &mut self,
        name: &str,
        sport: &str,
        venue: &str,
        rate_cents: u32,
        venmo: &str,
        paypal: &str,
    ) -> String {
        self.coaches.clear();
        self.gyms.clear();
        self.slots.clear();
        self.bookings.clear();
        self.blocks.clear();
        self.busy_rules.clear();
        self.ads.clear();
        self.flyers.clear();
        self.shop_items.clear();
        self.shop_sales.clear();
        self.supplies.clear();

        let coach_id = self.new_id("coach");
        self.coaches.push(Coach {
            is_team_coach: false,
            team_meet_fee_cents: 0,
            team_meet_payout_cents: 0,
            id: coach_id.clone(),
            name: name.to_string(),
            sport: if sport.trim().is_empty() {
                "Private lessons".to_string()
            } else {
                sport.trim().to_string()
            },
            venue: venue.to_string(),
            phone: String::new(),
            rate_cents,
            venmo: venmo.trim().trim_start_matches('@').to_string(),
            paypal: paypal.trim().trim_start_matches('@').to_string(),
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
        let gym_id = self.new_id("gym");
        self.gyms.push(Gym {
            id: gym_id,
            name: venue.to_string(),
            fee_cents: 0,
            venmo: String::new(),
            paypal: String::new(),
            note: String::new(),
        });
        self.setup_done = true;
        coach_id
    }
}

pub fn slot_sort_key(s: &Slot) -> (i64, u32) {
    let day = parse_date(&s.date)
        .map(|d| d.num_days_from_ce() as i64)
        .unwrap_or(0);
    (day, s.start)
}

/// The school or calendar year label used by the demo classes, such as
/// "2026-2027". It rolls over in August so the sample always reads like the
/// current season, whenever a tester opens it.
fn school_year_label(on: NaiveDate) -> String {
    if on.month() >= 8 {
        format!("{}-{}", on.year(), on.year() + 1)
    } else {
        format!("{}-{}", on.year() - 1, on.year())
    }
}

// --------------------------------------------------------------- skill sheets
//
// A skill sheet is the director's checklist for one sport and level. Progress
// is stored once per student and per canonical skill name, not inside one
// class, so a girl who takes Tuesday gymnastics and Saturday tumbling sees the
// same tick on both sheets and both coaches see the update immediately.

/// The three simple steps every coach and parent already understands.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum SkillStatus {
    #[default]
    NeedsWork,
    AlmostThere,
    Mastery,
}

impl SkillStatus {
    pub fn label(self) -> &'static str {
        match self {
            SkillStatus::NeedsWork => "Needs Work",
            SkillStatus::AlmostThere => "Almost There",
            SkillStatus::Mastery => "Mastery",
        }
    }

    pub fn from_label(text: &str) -> Option<Self> {
        match canonical_key(text).as_str() {
            "needs work" | "needs" | "working" => Some(SkillStatus::NeedsWork),
            "almost there" | "almost" | "close" => Some(SkillStatus::AlmostThere),
            "mastery" | "mastered" | "got it" => Some(SkillStatus::Mastery),
            _ => None,
        }
    }
}

/// One line on a skill sheet, such as "Forward roll" at the floor station.
#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Eq)]
pub struct SkillDefinition {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub station_or_area: String,
    #[serde(default)]
    pub notes: String,
}

/// A full checklist for one sport and level.
#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Eq)]
pub struct SkillSheet {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub sport_or_program: String,
    #[serde(default)]
    pub level_label: String,
    #[serde(default)]
    pub next_level_suggestion: Option<String>,
    #[serde(default)]
    pub skills: Vec<SkillDefinition>,
}

impl SkillSheet {
    /// The display label used on badges and the floor view.
    pub fn level_line(&self) -> String {
        let mut line = self.title.clone();
        if !self.level_label.trim().is_empty() {
            line.push_str(" · ");
            line.push_str(self.level_label.trim());
        }
        line
    }

    pub fn next_level(&self) -> String {
        self.next_level_suggestion
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "Next level".to_string())
    }

    /// Distinct canonical skill keys on this sheet, so a duplicated line is
    /// never counted twice in the mastery total.
    pub fn skill_keys(&self) -> Vec<String> {
        let mut keys: Vec<String> = Vec::new();
        for skill in &self.skills {
            let key = skill_key(&skill.name);
            if !key.is_empty() && !keys.contains(&key) {
                keys.push(key);
            }
        }
        keys
    }
}

/// One saved tick or note for a student on one skill. The student is matched by
/// the normalized name, so the same child on two class rosters shares progress.
#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Eq)]
pub struct StudentSkillProgress {
    #[serde(default)]
    pub student_key: String,
    #[serde(default)]
    pub skill_key: String,
    #[serde(default)]
    pub status: SkillStatus,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub updated_date: Option<String>,
}

/// A sheet the director put a student on. Exceptions live here rather than in
/// the sheet, so one child can be waved up without changing the program.
#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Eq)]
pub struct StudentSheetAssignment {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub student_key: String,
    #[serde(default)]
    pub student_name: String,
    #[serde(default)]
    pub sheet_id: String,
    #[serde(default)]
    pub director_move_up_override: bool,
    #[serde(default)]
    pub override_note: Option<String>,
    #[serde(default)]
    pub promotion_acknowledged: bool,
}

/// A floor rotation: warm-up, beam, bars, vault, and so on.
#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Eq)]
pub struct RotationSlot {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub station_or_area: String,
    #[serde(default)]
    pub duration_minutes: Option<u32>,
    #[serde(default)]
    pub coach_or_group_note: Option<String>,
}

/// A whole class rotation, optionally linked to a recurring class.
#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Eq)]
pub struct RotationSchedule {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub class_or_program_note: String,
    #[serde(default)]
    pub class_id: String,
    #[serde(default)]
    pub slots: Vec<RotationSlot>,
}

impl RotationSchedule {
    pub fn total_minutes(&self) -> u32 {
        self.slots
            .iter()
            .filter_map(|slot| slot.duration_minutes)
            .sum()
    }
}

/// A simple result for the "Ready to Move Up" badge.
#[derive(Clone, Debug, Default)]
pub struct MoveUpStatus {
    pub ready: bool,
    pub mastered: usize,
    pub total: usize,
    /// Every assigned sheet has skills and every one is Mastery.
    pub all_mastered: bool,
    /// At least one assignment has a director override.
    pub override_used: bool,
    /// How many sheets the student is on.
    pub sheet_count: usize,
}

impl MoveUpStatus {
    pub fn reason(&self) -> &'static str {
        if self.override_used {
            "Director Override"
        } else if self.all_mastered {
            "All Mastered"
        } else {
            "In progress"
        }
    }
}

/// What kind of coaching cost is being reimbursed.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ExpenseKind {
    #[default]
    Meals,
    Mileage,
    Lodging,
    Parking,
    Supplies,
    Other,
}

impl ExpenseKind {
    pub const ALL: [ExpenseKind; 6] = [
        ExpenseKind::Meals,
        ExpenseKind::Mileage,
        ExpenseKind::Lodging,
        ExpenseKind::Parking,
        ExpenseKind::Supplies,
        ExpenseKind::Other,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ExpenseKind::Meals => "Meals",
            ExpenseKind::Mileage => "Mileage",
            ExpenseKind::Lodging => "Lodging",
            ExpenseKind::Parking => "Parking",
            ExpenseKind::Supplies => "Supplies",
            ExpenseKind::Other => "Other",
        }
    }

    pub fn from_label(text: &str) -> Option<Self> {
        match canonical_key(text).as_str() {
            "meals" | "meal" | "food" => Some(ExpenseKind::Meals),
            "mileage" | "miles" | "drive" => Some(ExpenseKind::Mileage),
            "lodging" | "hotel" => Some(ExpenseKind::Lodging),
            "parking" => Some(ExpenseKind::Parking),
            "supplies" | "gear" => Some(ExpenseKind::Supplies),
            "other" => Some(ExpenseKind::Other),
            _ => None,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ExpenseStatus {
    #[default]
    Pending,
    Approved,
    Reimbursed,
}

impl ExpenseStatus {
    pub fn label(self) -> &'static str {
        match self {
            ExpenseStatus::Pending => "Pending",
            ExpenseStatus::Approved => "Approved",
            ExpenseStatus::Reimbursed => "Reimbursed",
        }
    }

    pub fn from_label(text: &str) -> Option<Self> {
        match canonical_key(text).as_str() {
            "pending" | "waiting" => Some(ExpenseStatus::Pending),
            "approved" | "ok" => Some(ExpenseStatus::Approved),
            "reimbursed" | "paid" => Some(ExpenseStatus::Reimbursed),
            _ => None,
        }
    }
}

/// One out-of-pocket coaching cost, such as fuel to an away meet or lunch at a
/// tournament. Mileage keeps the miles and rate so the amount can be checked.
#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Expense {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub coach_id: String,
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub kind: ExpenseKind,
    #[serde(default)]
    pub description: String,
    /// Amount for meals, lodging, parking and supplies.
    #[serde(default)]
    pub amount_cents: u32,
    /// Miles driven, for a mileage claim.
    #[serde(default)]
    pub miles: f64,
    /// Cents per mile at the time the claim was logged.
    #[serde(default)]
    pub rate_cents_per_mile: u32,
    #[serde(default)]
    pub status: ExpenseStatus,
    #[serde(default)]
    pub note: String,
}

impl Expense {
    /// What the coach is owed. Mileage is miles times the saved rate, rounded to
    /// the nearest cent.
    pub fn total_cents(&self) -> u32 {
        if self.kind == ExpenseKind::Mileage && self.miles > 0.0 {
            let rate = if self.rate_cents_per_mile == 0 {
                DEFAULT_MILEAGE_RATE_CENTS
            } else {
                self.rate_cents_per_mile
            };
            (self.miles * rate as f64).round() as u32
        } else {
            self.amount_cents
        }
    }
}

pub const DEFAULT_MILEAGE_RATE_CENTS: u32 = 67;

/// Compare names and skill names without capitals, punctuation or extra
/// spaces. "Forward Roll!" and "forward  roll" become the same key.
pub fn canonical_key(text: &str) -> String {
    let mut out = String::new();
    let mut gap = false;
    for ch in text.chars() {
        if ch.is_alphanumeric() {
            for lower in ch.to_lowercase() {
                out.push(lower);
            }
            gap = false;
        } else if !out.is_empty() && !gap {
            out.push(' ');
            gap = true;
        }
    }
    out.trim().to_string()
}

pub fn student_key(name: &str) -> String {
    canonical_key(name)
}

/// Skills sync by their name, so the same skill on two different sheets keeps
/// one shared status. The id is only a fallback for an unnamed line.
pub fn skill_key(name: &str) -> String {
    canonical_key(name)
}

// ---------------------------------------------------- optional starter content

/// Five ready-made sheet sets, one for each common sport. They are only added
/// when the director asks for them, and never duplicate a sheet with the same
/// title and sport.
pub fn starter_skill_sheets() -> Vec<SkillSheet> {
    fn skill(name: &str, station: &str, notes: &str) -> SkillDefinition {
        SkillDefinition {
            id: String::new(),
            name: name.into(),
            station_or_area: station.into(),
            notes: notes.into(),
        }
    }
    fn sheet(
        title: &str,
        sport: &str,
        level: &str,
        next: &str,
        skills: Vec<SkillDefinition>,
    ) -> SkillSheet {
        SkillSheet {
            id: String::new(),
            title: title.into(),
            sport_or_program: sport.into(),
            level_label: level.into(),
            next_level_suggestion: Some(next.into()),
            skills,
        }
    }
    vec![
        sheet(
            "Gymnastics Basics",
            "Gymnastics",
            "Level 1",
            "Level 2",
            vec![
                skill("Forward roll", "Floor", "Chin tucked, smooth finish"),
                skill("Cartwheel", "Floor", "Both hands down, land one foot at a time"),
                skill("Beam walk", "Beam", "Arms out, eyes forward"),
                skill("Support hold", "Bars", "Straight arms, shoulders down"),
                skill("Safe landing", "Vault", "Feet together, knees soft"),
            ],
        ),
        sheet(
            "Tennis Rally Ready",
            "Tennis",
            "Beginner",
            "Intermediate",
            vec![
                skill("Ready position", "Baseline", "Racket up, knees bent"),
                skill("Forehand rally", "Baseline", "Five balls in a row"),
                skill("Backhand rally", "Baseline", "Turn shoulders early"),
                skill("Underhand serve", "Service line", "Ball toss in front"),
                skill("Court safety", "All court", "Call the ball, clear the line"),
            ],
        ),
        sheet(
            "Soccer First Touch",
            "Soccer",
            "U8",
            "U10",
            vec![
                skill("Dribble in a lane", "Field", "Head up, small touches"),
                skill("Inside-foot pass", "Field", "Plant, point, pass"),
                skill("First touch control", "Field", "Cushion the ball"),
                skill("Shoot on goal", "Penalty area", "Pick a corner"),
                skill("Team huddle", "Sideline", "Listen and encourage"),
            ],
        ),
        sheet(
            "Swim Safety & Strokes",
            "Swim",
            "Beginner",
            "Stroke School",
            vec![
                skill("Bubble breathing", "Shallow end", "Exhale under water"),
                skill("Front float", "Shallow end", "Relaxed body, face down"),
                skill("Back float", "Shallow end", "Ears in, eyes up"),
                skill("Freestyle arms", "Lane 1", "Alternating reach"),
                skill("Pool safety", "Deck", "Walk, wait, listen"),
            ],
        ),
        sheet(
            "Basketball Fundamentals",
            "Basketball",
            "Rookie",
            "All-Star",
            vec![
                skill("Ball handling", "Court", "Dribble with either hand"),
                skill("Chest pass", "Court", "Step and push"),
                skill("Layup", "Key", "Right foot, right hand"),
                skill("Defensive stance", "Court", "Low and wide"),
                skill("Team huddle", "Bench", "Listen and encourage"),
            ],
        ),
    ]
}

/// A starter floor rotation that is useful for a multi-station gym class.
pub fn starter_rotation_schedule() -> RotationSchedule {
    RotationSchedule {
        id: String::new(),
        title: "Five-station rotation".into(),
        class_or_program_note: "Change stations together when the whistle blows. Keep 2 minutes for water between rounds.".into(),
        class_id: String::new(),
        slots: vec![
            RotationSlot {
                id: String::new(),
                label: "Warm-up".into(),
                station_or_area: "Open floor".into(),
                duration_minutes: Some(8),
                coach_or_group_note: Some("Whole group, follow the coach".into()),
            },
            RotationSlot {
                id: String::new(),
                label: "Station A".into(),
                station_or_area: "Floor".into(),
                duration_minutes: Some(10),
                coach_or_group_note: Some("Group 1 starts here".into()),
            },
            RotationSlot {
                id: String::new(),
                label: "Station B".into(),
                station_or_area: "Beam".into(),
                duration_minutes: Some(10),
                coach_or_group_note: Some("Group 2 starts here".into()),
            },
            RotationSlot {
                id: String::new(),
                label: "Station C".into(),
                station_or_area: "Bars".into(),
                duration_minutes: Some(10),
                coach_or_group_note: Some("Group 3 starts here".into()),
            },
            RotationSlot {
                id: String::new(),
                label: "Station D".into(),
                station_or_area: "Vault".into(),
                duration_minutes: Some(10),
                coach_or_group_note: Some("Group 4 starts here".into()),
            },
        ],
    }
}

pub fn seed() -> AppData {
    let mut data = AppData {
        next_id: 100,
        // A brand-new install opens on the welcome setup. The sample coaches
        // and times still sit behind it, so a coach can look around before
        // changing anything.
        setup_done: false,
        ..AppData::default()
    };
    data.coaches.push(Coach {
        is_team_coach: false,
        team_meet_fee_cents: 0,
        team_meet_payout_cents: 0,
        id: "coach-alex".into(),
        name: "Coach Alex".into(),
        sport: "Basketball".into(),
        venue: "Riverside Gym".into(),
        phone: "(555) 010-2233".into(),
        rate_cents: 4500,
        venmo: "CoachAlex".into(),
        paypal: "CoachAlexLessons".into(),
        venmo_qr: String::new(),
        paypal_qr: String::new(),
        accent: 0,
        notify_email: "alex@example.com".into(),
        photo: String::new(),
        tagline: "Ten years of turning first shots into confident games.".into(),
        schooling: "B.S. in Kinesiology, State University\nUSA Basketball youth coach certification".into(),
        likes: "Fast breaks, teaching footwork, and players who ask questions.\nSaturday morning scrimmages with the whole gym watching.".into(),
        dislikes: "Skipping warm-ups, and drills that run long without a water break.".into(),
        fun_fact: "Once sank a half-court shot at summer camp — the kids still bring it up.".into(),
    });
    data.coaches.push(Coach {
        is_team_coach: false,
        team_meet_fee_cents: 0,
        team_meet_payout_cents: 0,
        id: "coach-riley".into(),
        name: "Coach Riley".into(),
        sport: "Tennis".into(),
        venue: "Northside Courts".into(),
        phone: "(555) 010-8899".into(),
        rate_cents: 5500,
        venmo: "CoachRiley".into(),
        paypal: "CoachRileyTennis".into(),
        venmo_qr: String::new(),
        paypal_qr: String::new(),
        accent: 2,
        notify_email: "riley@example.com".into(),
        photo: String::new(),
        tagline: "Patient, upbeat tennis coaching for first-timers and returning players.".into(),
        schooling: "B.A. in Sports Management, Northside College\nUSTA Level 1 certified coach".into(),
        likes: "Rally drills, doubles strategy, and the moment a serve finally clicks.".into(),
        dislikes: "Coaching in full sun with no shade — we start early instead.".into(),
        fun_fact: "Keeps a tennis ball from every tournament she has ever played.".into(),
    });
    data.coaches.push(Coach {
        is_team_coach: false,
        team_meet_fee_cents: 0,
        team_meet_payout_cents: 0,
        id: "coach-jordan".into(),
        name: "Coach Jordan".into(),
        sport: "Soccer".into(),
        venue: "Eastside Field".into(),
        phone: "(555) 010-4455".into(),
        rate_cents: 4000,
        venmo: "CoachJordan".into(),
        paypal: "CoachJordanSoccer".into(),
        venmo_qr: String::new(),
        paypal_qr: String::new(),
        accent: 3,
        notify_email: "jordan@example.com".into(),
        photo: String::new(),
        tagline: "Small-group skills work and shooting practice for ages 7–14.".into(),
        schooling: "USSF Grassroots coaching license\nFormer college club captain".into(),
        likes: "First-touch drills, small-sided games, and a good team huddle.".into(),
        dislikes: "Cones left on the field and drills that stand in one line.".into(),
        fun_fact: "Can juggle a soccer ball while calling out every player's name.".into(),
    });

    data.coaches.push(Coach {
        is_team_coach: false,
        team_meet_fee_cents: 0,
        team_meet_payout_cents: 0,
        id: "coach-tara".into(),
        name: "Coach Tara".into(),
        sport: "Swim".into(),
        venue: "Riverbend Pool".into(),
        phone: "(555) 010-6611".into(),
        rate_cents: 5000,
        venmo: "CoachTaraSwims".into(),
        paypal: "CoachTaraSwims".into(),
        venmo_qr: String::new(),
        paypal_qr: String::new(),
        accent: 1,
        notify_email: "tara@example.com".into(),
        photo: String::new(),
        tagline: "Stroke work and water confidence for new swimmers and club kids.".into(),
        schooling: "Lifeguard and WSI swim instructor certification\nFormer high school swim captain".into(),
        likes: "Flip turns, bubble practice, and a lane full of happy swimmers.".into(),
        dislikes: "Goggles left on the pool deck and rushed warm-ups.".into(),
        fun_fact: "Can name every stroke drill from memory - and usually does.".into(),
    });
    data.coaches.push(Coach {
        is_team_coach: false,
        team_meet_fee_cents: 0,
        team_meet_payout_cents: 0,
        id: "coach-priya".into(),
        name: "Coach Priya".into(),
        sport: "Volleyball".into(),
        venue: "Downtown Studio".into(),
        phone: "(555) 010-3377".into(),
        rate_cents: 4800,
        venmo: "CoachPriya".into(),
        paypal: "CoachPriyaVB".into(),
        venmo_qr: String::new(),
        paypal_qr: String::new(),
        accent: 4,
        notify_email: "priya@example.com".into(),
        photo: String::new(),
        tagline: "Serve, pass and rotate - small-group volleyball for ages 9-16.".into(),
        schooling: "USA Volleyball IMPACT certified\nFour years of club coaching".into(),
        likes: "Clean passes, loud huddles, and a well-run serve receive.".into(),
        dislikes: "Net calls that nobody explains and drills without a ball.".into(),
        fun_fact: "Keeps a notebook of every new drill the players invent.".into(),
    });
    data.coaches.push(Coach {
        is_team_coach: false,
        team_meet_fee_cents: 0,
        team_meet_payout_cents: 0,
        id: "coach-marcus".into(),
        name: "Coach Marcus".into(),
        sport: "Baseball".into(),
        venue: "Eastside Field".into(),
        phone: "(555) 010-9922".into(),
        rate_cents: 4200,
        venmo: "CoachMarcus".into(),
        paypal: "CoachMarcusBB".into(),
        venmo_qr: String::new(),
        paypal_qr: String::new(),
        accent: 5,
        notify_email: "marcus@example.com".into(),
        photo: String::new(),
        tagline: "Hitting and fielding basics with a calm, repeatable swing.".into(),
        schooling: "NFHS baseball coaching certification\nTen years of youth league coaching".into(),
        likes: "Tee work, short hops, and players who cheer for each other.".into(),
        dislikes: "Dropped bats and throwing without a warm-up.".into(),
        fun_fact: "Still has the first glove he ever owned, oiled and ready.".into(),
    });

    // Riverside Gym adds its own facility fee to every lesson held there.
    // Northside Courts has no fee, so the two cases sit side by side.
    data.gyms.push(Gym {
        id: "gym-riverside".into(),
        name: "Riverside Gym".into(),
        fee_cents: 1500,
        venmo: "RiversideGym".into(),
        paypal: "RiversideGym".into(),
        note: "Gym facility fee".into(),
    });
    data.gyms.push(Gym {
        id: "gym-northside".into(),
        name: "Northside Courts".into(),
        fee_cents: 0,
        venmo: String::new(),
        paypal: String::new(),
        note: String::new(),
    });
    data.gyms.push(Gym {
        id: "gym-eastside".into(),
        name: "Eastside Field".into(),
        fee_cents: 0,
        venmo: String::new(),
        paypal: String::new(),
        note: "Outdoor field, weather permitting.".into(),
    });
    data.gyms.push(Gym {
        id: "gym-riverbend".into(),
        name: "Riverbend Pool".into(),
        fee_cents: 0,
        venmo: String::new(),
        paypal: String::new(),
        note: "Lane fee included in the lesson price.".into(),
    });
    data.gyms.push(Gym {
        id: "gym-downtown".into(),
        name: "Downtown Studio".into(),
        fee_cents: 1000,
        venmo: "DowntownStudio".into(),
        paypal: "DowntownStudio".into(),
        note: "Studio floor fee".into(),
    });

    // Four example notices fill the wall band and show how they take turns.
    data.ads.push(Ad {
        id: "ad-closed".into(),
        title: "Closed tomorrow".into(),
        caption: "The courts are being resurfaced. All lessons move to Friday — thank you!".into(),
        venue: "Riverside Gym".into(),
        image: String::new(),
        seconds: 8,
        active: true,
        flyer: true,
    });
    data.ads.push(Ad {
        id: "ad-camp".into(),
        title: "Summer camp sign-ups".into(),
        caption: "Week-long camps for ages 8–14. Ask the front desk to reserve a spot.".into(),
        venue: "Northside Courts".into(),
        image: String::new(),
        seconds: 8,
        active: true,
        flyer: true,
    });
    data.ads.push(Ad {
        id: "ad-hours".into(),
        title: "Holiday hours".into(),
        caption: "Open gym runs 9 AM–2 PM next week. Lessons resume Monday.".into(),
        venue: "Riverside Gym".into(),
        image: String::new(),
        seconds: 8,
        active: true,
        flyer: true,
    });
    data.ads.push(Ad {
        id: "ad-clinic".into(),
        title: "Junior tennis clinic".into(),
        caption: "A free 30-minute clinic for ages 6–10 on Saturday morning.".into(),
        venue: "Northside Courts".into(),
        image: String::new(),
        seconds: 8,
        active: true,
        flyer: true,
    });

    // The school year label for the recurring classes. It rolls over in
    // August, so the demo always reads like the current season.
    let school_year = school_year_label(today());

    // The gym runs two group classes in the evening, so private lessons cannot
    // be opened then. They show as green and pink blocks on the week sheet.
    data.busy_rules.push(BusyRule {
        id: "class-boys".into(),
        location: "Riverside Gym".into(),
            zone: String::new(),
        start: 18 * 60,
        end: 20 * 60,
        days: vec![0, 2],
        label: "Boys class".into(),
        tint: 1,
        coach_id: String::new(),
        calendar_year: school_year.clone(),
        kind: BusyKind::Class,
        roster: vec![
            ClassStudent {
                id: "boys-ava".into(),
                name: "Ava Chen".into(),
                note: "Pickup at 7:15".into(),
                emergency_contact: Some("Dana Chen · (555) 201-1188".into()),
                waiver_signed: true,
            },
            ClassStudent {
                id: "boys-ben".into(),
                name: "Ben Ortiz".into(),
                note: String::new(),
                emergency_contact: None,
                waiver_signed: true,
            },
            ClassStudent {
                id: "boys-cam".into(),
                name: "Cam Walker".into(),
                note: String::new(),
                emergency_contact: None,
                waiver_signed: false,
            },
            ClassStudent {
                id: "boys-drew".into(),
                name: "Drew Kim".into(),
                note: "Knee brace".into(),
                emergency_contact: Some("Pat Kim · (555) 442-9090".into()),
                waiver_signed: true,
            },
            ClassStudent {
                id: "boys-eli".into(),
                name: "Eli Brooks".into(),
                note: String::new(),
                emergency_contact: None,
                waiver_signed: true,
            },
            ClassStudent {
                id: "boys-finn".into(),
                name: "Finn Hayes".into(),
                note: String::new(),
                emergency_contact: None,
                waiver_signed: true,
            },
            ClassStudent {
                id: "boys-gus".into(),
                name: "Gus Romero".into(),
                note: String::new(),
                emergency_contact: None,
                waiver_signed: true,
            },
        ],
        sessions: Vec::new(),
        assigned_coaches: vec!["coach-alex".into()],
        capacity_override: None,
        allow_over_capacity: false,
        capacity_note: String::new(),
    });
    data.busy_rules.push(BusyRule {
        id: "class-girls".into(),
        location: "Riverside Gym".into(),
            zone: String::new(),
        start: 17 * 60,
        end: 18 * 60 + 30,
        days: vec![1, 3],
        label: "Girls class".into(),
        tint: 2,
        coach_id: String::new(),
        calendar_year: school_year.clone(),
        kind: BusyKind::Class,
        roster: vec![
            ClassStudent {
                id: "girls-mia".into(),
                name: "Mia Patel".into(),
                note: String::new(),
                emergency_contact: Some("Priya Patel · (555) 771-6655".into()),
                waiver_signed: true,
            },
            ClassStudent {
                id: "girls-zoe".into(),
                name: "Zoe Brooks".into(),
                note: String::new(),
                emergency_contact: None,
                waiver_signed: true,
            },
            ClassStudent {
                id: "girls-lily".into(),
                name: "Lily Nguyen".into(),
                note: String::new(),
                emergency_contact: None,
                waiver_signed: true,
            },
            ClassStudent {
                id: "girls-nora".into(),
                name: "Nora Ellis".into(),
                note: "Recital rehearsal".into(),
                emergency_contact: Some("Ellis family · (555) 908-3311".into()),
                waiver_signed: true,
            },
            ClassStudent {
                id: "girls-ruby".into(),
                name: "Ruby Santos".into(),
                note: String::new(),
                emergency_contact: None,
                waiver_signed: true,
            },
            ClassStudent {
                id: "girls-sage".into(),
                name: "Sage Miller".into(),
                note: String::new(),
                emergency_contact: None,
                waiver_signed: true,
            },
            ClassStudent {
                id: "girls-tessa".into(),
                name: "Tessa Ward".into(),
                note: String::new(),
                emergency_contact: None,
                waiver_signed: false,
            },
            ClassStudent {
                id: "girls-uma".into(),
                name: "Uma Shah".into(),
                note: String::new(),
                emergency_contact: None,
                waiver_signed: true,
            },
            ClassStudent {
                id: "girls-viv".into(),
                name: "Viv Carter".into(),
                note: String::new(),
                emergency_contact: None,
                waiver_signed: true,
            },
        ],
        sessions: Vec::new(),
        assigned_coaches: vec!["coach-alex".into()],
        capacity_override: None,
        allow_over_capacity: true,
        capacity_note: "Front desk approved 9 for the recital rehearsal — extra mat space booked."
            .into(),
    });
    // A plain busy block, not a class: Coach Riley's day job keeps private
    // lessons off her weekday mornings. It shows in grey on the sheet.
    data.busy_rules.push(BusyRule {
        id: "busy-riley-work".into(),
        location: "Northside Courts".into(),
            zone: String::new(),
        start: 9 * 60,
        end: 16 * 60,
        days: vec![0, 1, 2, 3, 4],
        label: "Day job".into(),
        tint: 0,
        coach_id: "coach-riley".into(),
        calendar_year: String::new(),
        kind: BusyKind::Busy,
        roster: Vec::new(),
        sessions: Vec::new(),
        assigned_coaches: Vec::new(),
        capacity_override: None,
        allow_over_capacity: false,
        capacity_note: String::new(),
    });

    // A trial attendee on the next Boys class date shows the one-day drop-in
    // without touching the recurring roster.
    data.busy_rules.push(BusyRule {
        id: "class-swim".into(),
        location: "Riverbend Pool".into(),
            zone: String::new(),
        start: 16 * 60,
        end: 17 * 60,
        days: vec![1, 3],
        label: "Swim strokes".into(),
        tint: 1,
        coach_id: "coach-tara".into(),
        calendar_year: school_year.clone(),
        kind: BusyKind::Class,
        roster: vec![
            ClassStudent {
                id: "swim-ivy".into(),
                name: "Ivy Ross".into(),
                note: String::new(),
                emergency_contact: Some("Sam Ross · (555) 310-2211".into()),
                waiver_signed: true,
            },
            ClassStudent {
                id: "swim-jax".into(),
                name: "Jax Reed".into(),
                note: "New goggles".into(),
                emergency_contact: None,
                waiver_signed: true,
            },
            ClassStudent {
                id: "swim-kai".into(),
                name: "Kai Bell".into(),
                note: String::new(),
                emergency_contact: None,
                waiver_signed: false,
            },
            ClassStudent {
                id: "swim-lena".into(),
                name: "Lena Ortiz".into(),
                note: String::new(),
                emergency_contact: Some("Ana Ortiz · (555) 884-1020".into()),
                waiver_signed: true,
            },
            ClassStudent {
                id: "swim-milo".into(),
                name: "Milo Grant".into(),
                note: String::new(),
                emergency_contact: None,
                waiver_signed: true,
            },
        ],
        sessions: Vec::new(),
        assigned_coaches: vec!["coach-tara".into()],
        capacity_override: None,
        allow_over_capacity: false,
        capacity_note: String::new(),
    });
    data.busy_rules.push(BusyRule {
        id: "class-volleyball".into(),
        location: "Downtown Studio".into(),
            zone: String::new(),
        start: 18 * 60,
        end: 19 * 60 + 30,
        days: vec![2],
        label: "Volleyball clinic".into(),
        tint: 3,
        coach_id: "coach-priya".into(),
        calendar_year: school_year.clone(),
        kind: BusyKind::Class,
        roster: vec![
            ClassStudent {
                id: "vb-ana".into(),
                name: "Ana Silva".into(),
                note: String::new(),
                emergency_contact: None,
                waiver_signed: true,
            },
            ClassStudent {
                id: "vb-bree".into(),
                name: "Bree Cole".into(),
                note: "Knee sleeve".into(),
                emergency_contact: Some("Jo Cole · (555) 222-4545".into()),
                waiver_signed: true,
            },
            ClassStudent {
                id: "vb-cyrus".into(),
                name: "Cyrus Lane".into(),
                note: String::new(),
                emergency_contact: None,
                waiver_signed: true,
            },
            ClassStudent {
                id: "vb-dani".into(),
                name: "Dani Fox".into(),
                note: String::new(),
                emergency_contact: None,
                waiver_signed: false,
            },
            ClassStudent {
                id: "vb-emma".into(),
                name: "Emma Stone".into(),
                note: String::new(),
                emergency_contact: None,
                waiver_signed: true,
            },
            ClassStudent {
                id: "vb-finn".into(),
                name: "Finn Park".into(),
                note: String::new(),
                emergency_contact: Some("Min Park · (555) 664-1188".into()),
                waiver_signed: true,
            },
        ],
        sessions: Vec::new(),
        assigned_coaches: vec!["coach-priya".into()],
        capacity_override: None,
        allow_over_capacity: false,
        capacity_note: String::new(),
    });
    data.busy_rules.push(BusyRule {
        id: "class-hitting".into(),
        location: "Eastside Field".into(),
            zone: String::new(),
        start: 9 * 60,
        end: 10 * 60,
        days: vec![5],
        label: "Hitting lab".into(),
        tint: 4,
        coach_id: "coach-marcus".into(),
        calendar_year: school_year.clone(),
        kind: BusyKind::Class,
        roster: vec![
            ClassStudent {
                id: "hit-noah".into(),
                name: "Noah Reyes".into(),
                note: String::new(),
                emergency_contact: None,
                waiver_signed: true,
            },
            ClassStudent {
                id: "hit-olive".into(),
                name: "Olive Hart".into(),
                note: String::new(),
                emergency_contact: Some("Chris Hart · (555) 901-3344".into()),
                waiver_signed: true,
            },
            ClassStudent {
                id: "hit-paul".into(),
                name: "Paul Dean".into(),
                note: "Left-handed bat".into(),
                emergency_contact: None,
                waiver_signed: true,
            },
            ClassStudent {
                id: "hit-quinn".into(),
                name: "Quinn Moss".into(),
                note: String::new(),
                emergency_contact: None,
                waiver_signed: false,
            },
        ],
        sessions: Vec::new(),
        assigned_coaches: vec!["coach-marcus".into()],
        capacity_override: None,
        allow_over_capacity: false,
        capacity_note: String::new(),
    });

    // A trial attendee on the next Boys class date shows the one-day drop-in
    // without touching the recurring roster.
    let mut demo_day = today();
    while !matches!(weekday_index(demo_day), 0 | 2) {
        demo_day += Duration::days(1);
    }
    let demo_key = date_key(demo_day);
    if let Some(rule) = data
        .busy_rules
        .iter_mut()
        .find(|rule| rule.id == "class-boys")
    {
        let session = rule.session_mut(&demo_key);
        session.drop_ins.push(DropIn {
            id: "boys-drop-1".into(),
            name: "Maya Lopez (trial)".into(),
            status: AttendanceStatus::Unmarked,
            note: "Trying the class today".into(),
            waiver_signed: false,
        });
    }

    let base = today();
    let push_slot = |data: &mut AppData,
                     coach: &str,
                     day_offset: i64,
                     start: u32,
                     duration: u32,
                     price: u32,
                     location: &str|
     -> usize {
        let d = base + Duration::days(day_offset);
        let id = data.new_id("s");
        data.slots.push(Slot {
            id,
            coach_id: coach.to_string(),
            date: date_key(d),
            start,
            duration,
            price_cents: price,
            location: location.to_string(),
            notes: String::new(),
            booking: None,
            auto: false,
        });
        data.slots.len() - 1
    };

    // A lively first week so the schedule is easy to understand at a glance.
    push_slot(&mut data, "coach-alex", 0, 15 * 60, 60, 4500, "Riverside Gym");
    push_slot(&mut data, "coach-alex", 0, 16 * 60, 60, 4500, "Riverside Gym");
    push_slot(&mut data, "coach-alex", 1, 9 * 60, 60, 4500, "Riverside Gym");
    push_slot(&mut data, "coach-alex", 1, 10 * 60, 60, 4500, "Riverside Gym");
    push_slot(&mut data, "coach-alex", 1, 11 * 60, 60, 4500, "Riverside Gym");
    push_slot(&mut data, "coach-alex", 2, 9 * 60, 60, 4500, "Riverside Gym");
    push_slot(&mut data, "coach-alex", 2, 10 * 60, 60, 4500, "Riverside Gym");
    push_slot(&mut data, "coach-alex", 3, 15 * 60, 60, 4500, "Riverside Gym");
    push_slot(&mut data, "coach-alex", 3, 16 * 60, 60, 4500, "Riverside Gym");
    push_slot(&mut data, "coach-alex", 4, 15 * 60, 60, 4500, "Riverside Gym");
    push_slot(&mut data, "coach-alex", 4, 16 * 60, 60, 4500, "Riverside Gym");
    push_slot(&mut data, "coach-alex", 5, 9 * 60, 60, 4500, "Riverside Gym");
    push_slot(&mut data, "coach-alex", 5, 10 * 60, 60, 4500, "Riverside Gym");
    push_slot(&mut data, "coach-alex", 6, 15 * 60, 60, 4500, "Riverside Gym");
    push_slot(&mut data, "coach-alex", 6, 16 * 60, 60, 4500, "Riverside Gym");
    push_slot(&mut data, "coach-riley", 2, 17 * 60, 60, 5500, "Northside Courts");
    push_slot(&mut data, "coach-riley", 2, 18 * 60, 60, 5500, "Northside Courts");
    push_slot(&mut data, "coach-riley", 4, 17 * 60, 60, 5500, "Northside Courts");
    push_slot(&mut data, "coach-riley", 4, 18 * 60, 60, 5500, "Northside Courts");
    push_slot(&mut data, "coach-riley", 5, 16 * 60, 60, 5500, "Northside Courts");
    // Shorter and longer lessons show the hourly rate scaling by length.
    push_slot(&mut data, "coach-alex", 5, 11 * 60, 30, price_for_minutes(4500, 30), "Riverside Gym");
    push_slot(&mut data, "coach-alex", 6, 17 * 60, 90, price_for_minutes(4500, 90), "Riverside Gym");
    push_slot(&mut data, "coach-riley", 5, 17 * 60, 45, price_for_minutes(5500, 45), "Northside Courts");

    // A few more coaches with their own open times, so the demo shows a busy
    // staff and the find boxes on the coach and class screens have something
    // real to work with.
    push_slot(&mut data, "coach-tara", 1, 17 * 60 + 30, 45, price_for_minutes(5000, 45), "Riverbend Pool");
    push_slot(&mut data, "coach-tara", 3, 17 * 60 + 30, 45, price_for_minutes(5000, 45), "Riverbend Pool");
    let tara_open = push_slot(&mut data, "coach-tara", 5, 10 * 60, 60, 5000, "Riverbend Pool");
    push_slot(&mut data, "coach-priya", 2, 19 * 60 + 30, 60, 4800, "Downtown Studio");
    push_slot(&mut data, "coach-priya", 4, 17 * 60, 60, 4800, "Downtown Studio");
    push_slot(&mut data, "coach-priya", 5, 11 * 60, 60, 4800, "Downtown Studio");
    push_slot(&mut data, "coach-marcus", 1, 17 * 60, 60, 4200, "Eastside Field");
    push_slot(&mut data, "coach-marcus", 3, 17 * 60, 60, 4200, "Eastside Field");
    push_slot(&mut data, "coach-marcus", 5, 10 * 60 + 30, 60, 4200, "Eastside Field");

    // A blocked-out personal window shows how coaches keep time off the schedule.
    let block_id = data.new_id("blk");
    data.blocks.push(Block {
        id: block_id,
        coach_id: "coach-alex".into(),
        venue: String::new(),
        date: date_key(base + Duration::days(1)),
        until: String::new(),
        start: 12 * 60,
        end: 14 * 60,
        reason: "Family time".into(),
    });

    // One example request waits for the coach, one is already accepted.
    let book = |data: &mut AppData,
                slot_index: usize,
                parent: &str,
                child: &str,
                phone: &str,
                paid: bool,
                method: &str,
                status: &str| {
        let slot_id = data.slots[slot_index].id.clone();
        let coach_id = data.slots[slot_index].coach_id.clone();
        let gym_fee_cents = data.gym_fee_for_coach(&coach_id);
        let id = data.new_id("b");
        data.slots[slot_index].booking = Some(id.clone());
        data.bookings.push(Booking {
            id,
            slot_id,
            coach_id,
            parent: parent.into(),
            child: child.into(),
            phone: phone.into(),
            email: String::new(),
            note: String::new(),
            created: now_stamp(),
            paid,
            method: method.into(),
            gym_fee_cents,
            gym_paid: false,
            status: status.into(),
            email_status: String::new(),
            attendance: None,
            attendance_note: None,
            no_show_fee_cents: 0,
            emergency_contact: None,
            waiver_signed: true,
            reminded: String::new(),
        });
    };
    book(
        &mut data,
        0,
        "Maya Chen",
        "Leo",
        "(555) 214-7788",
        false,
        "",
        "pending",
    );
    book(
        &mut data,
        1,
        "Jordan Blake",
        "Ava",
        "(555) 330-1922",
        true,
        "venmo",
        "confirmed",
    );
    // One more family booked with a newer coach, so the Bookings screen and
    // the front desk show more than one coach's lessons on a fresh install.
    book(
        &mut data,
        tara_open,
        "Elena Ruiz",
        "Sofia",
        "(555) 612-4477",
        false,
        "",
        "confirmed",
    );

    // Past and upcoming private lessons so the Attendance, Reports and Bookings
    // screens all have history on a fresh install. The checked-in lesson is
    // already attended but still owes the coach, which shows both states.
    let checked_in = push_slot(&mut data, "coach-alex", -1, 16 * 60, 60, 4500, "Riverside Gym");
    book(
        &mut data,
        checked_in,
        "Nina Park",
        "Ella",
        "(555) 771-2048",
        false,
        "",
        "confirmed",
    );
    if let Some(booking) = data.bookings.last_mut() {
        booking.attendance = Some(AttendanceStatus::Present);
        booking.attendance_note = Some("Checked in at the front desk".into());
        booking.emergency_contact = Some("Nina Park · (555) 771-2048".into());
        // One demo lesson has no waiver on file, so the front desk can see the
        // red check-in flag without changing the sample data first.
        booking.waiver_signed = false;
    }

    let completed_alex = push_slot(&mut data, "coach-alex", -3, 15 * 60, 60, 4500, "Riverside Gym");
    book(
        &mut data,
        completed_alex,
        "Owen Price",
        "Max",
        "(555) 884-3391",
        true,
        "card",
        "confirmed",
    );
    if let Some(booking) = data.bookings.last_mut() {
        booking.attendance = Some(AttendanceStatus::Present);
        booking.gym_paid = true;
    }

    let completed_riley = push_slot(&mut data, "coach-riley", -5, 17 * 60, 60, 5500, "Northside Courts");
    book(
        &mut data,
        completed_riley,
        "Harper Lee",
        "Ivy",
        "(555) 660-7712",
        true,
        "venmo",
        "confirmed",
    );
    if let Some(booking) = data.bookings.last_mut() {
        booking.attendance = Some(AttendanceStatus::Present);
    }

    let completed_jordan = push_slot(&mut data, "coach-jordan", -2, 16 * 60, 60, 4000, "Eastside Field");
    book(
        &mut data,
        completed_jordan,
        "Priya Shah",
        "Maya",
        "(555) 402-1189",
        true,
        "cash",
        "confirmed",
    );
    if let Some(booking) = data.bookings.last_mut() {
        booking.attendance = Some(AttendanceStatus::Late);
        booking.attendance_note = Some("Arrived ten minutes late after traffic".into());
    }

    let upcoming_jordan = push_slot(&mut data, "coach-jordan", 3, 16 * 60, 60, 4000, "Eastside Field");
    book(
        &mut data,
        upcoming_jordan,
        "Sam Rivera",
        "Noah",
        "(555) 218-3344",
        false,
        "",
        "confirmed",
    );

    // Recent class attendance. The most recent Boys class is used so the
    // Attendance screen opens on a checked-in night, and one absence creates a
    // real makeup credit. The Girls class carries the front-desk override.
    let last_class_day = |days: &[u8]| -> NaiveDate {
        (0..7)
            .map(|back| base - Duration::days(back))
            .find(|day| days.contains(&(day.weekday().num_days_from_monday() as u8)))
            .unwrap_or(base)
    };
    let boys_day = date_key(last_class_day(&[0, 2]));
    let boys_roster: Vec<(String, AttendanceStatus)> = data
        .busy_rules
        .iter()
        .find(|rule| rule.id == "class-boys")
        .map(|rule| {
            rule.roster
                .iter()
                .enumerate()
                .map(|(index, student)| {
                    let status = match index {
                        1 => AttendanceStatus::Late,
                        4 => AttendanceStatus::Absent,
                        _ => AttendanceStatus::Present,
                    };
                    (student.id.clone(), status)
                })
                .collect()
        })
        .unwrap_or_default();
    for (student_id, status) in boys_roster {
        data.set_class_attendance("class-boys", &boys_day, &student_id, status);
    }

    let girls_day = date_key(last_class_day(&[1, 3]));
    let girls_roster: Vec<(String, AttendanceStatus)> = data
        .busy_rules
        .iter()
        .find(|rule| rule.id == "class-girls")
        .map(|rule| {
            rule.roster
                .iter()
                .enumerate()
                .map(|(index, student)| {
                    let status = if index == 6 {
                        AttendanceStatus::Absent
                    } else {
                        AttendanceStatus::Present
                    };
                    (student.id.clone(), status)
                })
                .collect()
        })
        .unwrap_or_default();
    for (student_id, status) in girls_roster {
        data.set_class_attendance("class-girls", &girls_day, &student_id, status);
    }

    // Three makeup states the desk can act on: a scheduled credit, an
    // available one from tonight's class, and one that expires tomorrow.
    data.makeups.push(MakeupEntry {
        id: "makeup-scheduled".into(),
        student_id: "boys-drew".into(),
        student_name: "Drew Kim".into(),
        class_id: "class-boys".into(),
        class_name: "Boys class".into(),
        coach_id: "coach-alex".into(),
        coach: "Coach Alex".into(),
        missed_date: date_key(base - Duration::days(8)),
        window_days: 14,
        deadline_date: MakeupEntry::deadline_after(&date_key(base - Duration::days(8)), 14),
        allowed_days: "Saturday mornings".into(),
        note: "Saturday skills hour with Coach Alex".into(),
        status: MakeupStatus::Scheduled,
        scheduled_date: date_key(base + Duration::days(3)),
        scheduled_note: "Saturday 10 AM, Riverside Gym".into(),
        auto_created: false,
    });
    let near_expiry = date_key(base - Duration::days(13));
    data.makeups.push(MakeupEntry {
        id: "makeup-near-expiry".into(),
        student_id: "girls-mia".into(),
        student_name: "Mia Patel".into(),
        class_id: "class-girls".into(),
        class_name: "Girls class".into(),
        coach_id: "coach-alex".into(),
        coach: "Coach Alex".into(),
        missed_date: near_expiry.clone(),
        window_days: 14,
        deadline_date: MakeupEntry::deadline_after(&near_expiry, 14),
        allowed_days: "Weekday evenings".into(),
        note: "Call the family before the window closes".into(),
        status: MakeupStatus::Available,
        scheduled_date: String::new(),
        scheduled_note: String::new(),
        auto_created: false,
    });

    // Time clock history: a finished day with a break and lunch, a forgotten
    // clock-out, and one coach still on the clock right now.
    let add_punch =
        |data: &mut AppData, coach: &str, day: NaiveDate, minutes: u32, kind: PunchKind| {
            if let Some(at) = local_at(day, minutes) {
                data.insert_punch(coach, at, kind, None);
            }
        };
    let four_days_ago = base - Duration::days(4);
    add_punch(&mut data, "coach-riley", four_days_ago, 9 * 60, PunchKind::ClockIn);
    add_punch(&mut data, "coach-riley", four_days_ago, 10 * 60 + 30, PunchKind::BreakStart);
    add_punch(&mut data, "coach-riley", four_days_ago, 10 * 60 + 45, PunchKind::BreakEnd);
    add_punch(&mut data, "coach-riley", four_days_ago, 12 * 60, PunchKind::LunchStart);
    add_punch(&mut data, "coach-riley", four_days_ago, 12 * 60 + 30, PunchKind::LunchEnd);
    add_punch(&mut data, "coach-riley", four_days_ago, 17 * 60, PunchKind::ClockOut);
    // Forgot to tap out two days ago, so the desk sees a Missing Clock Out.
    add_punch(
        &mut data,
        "coach-riley",
        base - Duration::days(2),
        9 * 60,
        PunchKind::ClockIn,
    );
    let three_days_ago = base - Duration::days(3);
    add_punch(&mut data, "coach-jordan", three_days_ago, 8 * 60, PunchKind::ClockIn);
    add_punch(&mut data, "coach-jordan", three_days_ago, 12 * 60, PunchKind::LunchStart);
    add_punch(&mut data, "coach-jordan", three_days_ago, 12 * 60 + 30, PunchKind::LunchEnd);
    add_punch(&mut data, "coach-jordan", three_days_ago, 16 * 60, PunchKind::ClockOut);
    data.insert_punch(
        "coach-jordan",
        Local::now() - Duration::hours(2),
        PunchKind::ClockIn,
        Some("Opening the field".into()),
    );

    // A small front-desk shelf, including one item below its warning line, so
    // the day hub and the Shop screen have something real to show on a fresh
    // install. A sale today fills the "Today's sales" summary.
    data.shop_items.push(ShopItem {
        id: "item-water".into(),
        name: "Water bottle".into(),
        category: "Snacks & Drinks".into(),
        price_cents: 300,
        stock_qty: 10,
        low_stock_threshold: 4,
        size_or_note: Some("20 oz".into()),
        archived: false,
    });
    data.shop_items.push(ShopItem {
        id: "item-granola".into(),
        name: "Granola bar".into(),
        category: "Snacks & Drinks".into(),
        price_cents: 250,
        stock_qty: 8,
        low_stock_threshold: 3,
        size_or_note: None,
        archived: false,
    });
    data.shop_items.push(ShopItem {
        id: "item-grips".into(),
        name: "Grip tape".into(),
        category: "Gear".into(),
        price_cents: 500,
        stock_qty: 2,
        low_stock_threshold: 3,
        size_or_note: Some("Roll".into()),
        archived: false,
    });
    data.shop_items.push(ShopItem {
        id: "item-leotard".into(),
        name: "Leotard".into(),
        category: "Apparel / Leos".into(),
        price_cents: 3800,
        stock_qty: 6,
        low_stock_threshold: 2,
        size_or_note: Some("Child M".into()),
        archived: false,
    });
    data.shop_items.push(ShopItem {
        id: "item-hoodie".into(),
        name: "Team hoodie".into(),
        category: "Apparel / Leos".into(),
        price_cents: 4500,
        stock_qty: 4,
        low_stock_threshold: 2,
        size_or_note: Some("Adult".into()),
        archived: false,
    });
    data.shop_items.push(ShopItem {
        id: "item-sports-drink".into(),
        name: "Sports drink".into(),
        category: "Snacks & Drinks".into(),
        price_cents: 350,
        stock_qty: 14,
        low_stock_threshold: 5,
        size_or_note: None,
        archived: false,
    });
    data.shop_items.push(ShopItem {
        id: "item-shin-guards".into(),
        name: "Shin guards".into(),
        category: "Gear".into(),
        price_cents: 1800,
        stock_qty: 3,
        low_stock_threshold: 2,
        size_or_note: Some("Youth".into()),
        archived: false,
    });
    data.shop_items.push(ShopItem {
        id: "item-knee-brace".into(),
        name: "Knee brace".into(),
        category: "Gear".into(),
        price_cents: 2200,
        stock_qty: 0,
        low_stock_threshold: 2,
        size_or_note: Some("Adjustable".into()),
        archived: false,
    });
    data.shop_sales.push(ShopSale {
        id: "sale-water".into(),
        item_id: "item-water".into(),
        item_name: "Water bottle".into(),
        category: "Snacks & Drinks".into(),
        quantity: 2,
        unit_price_cents: 300,
        total_cents: 600,
        payment_method: "Cash".into(),
        date: date_key(base),
        buyer_or_note: Some("Court 2".into()),
    });
    data.shop_sales.push(ShopSale {
        id: "sale-leotard".into(),
        item_id: "item-leotard".into(),
        item_name: "Leotard — Child M".into(),
        category: "Apparel / Leos".into(),
        quantity: 1,
        unit_price_cents: 3800,
        total_cents: 3800,
        payment_method: "Card".into(),
        date: date_key(base),
        buyer_or_note: Some("Reese family".into()),
    });
    data.shop_sales.push(ShopSale {
        id: "sale-hoodie-account".into(),
        item_id: "item-hoodie".into(),
        item_name: "Team hoodie — Adult".into(),
        category: "Apparel / Leos".into(),
        quantity: 1,
        unit_price_cents: 4500,
        total_cents: 4500,
        payment_method: "Booking / Account".into(),
        date: date_key(base),
        buyer_or_note: Some("Charged to Ava Chen's lesson account".into()),
    });
    data.shop_sales.push(ShopSale {
        id: "sale-drink-card".into(),
        item_id: "item-sports-drink".into(),
        item_name: "Sports drink".into(),
        category: "Snacks & Drinks".into(),
        quantity: 2,
        unit_price_cents: 350,
        total_cents: 700,
        payment_method: "Card".into(),
        date: date_key(base - Duration::days(1)),
        buyer_or_note: None,
    });

    // A starter supply shelf so the sample gym shows the feature on day one.
    // Paper towels sit below their line on purpose, so the Front desk's Low
    // supplies panel has something real to show.
    data.load_supply_preset("general");
    if let Some(item) = data
        .supplies
        .iter_mut()
        .find(|item| item.name == "Paper towels")
    {
        item.quantity_on_hand = 3;
        item.last_updated = date_key(base);
    }

    data
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helper_privacy_boxes_default_on_and_round_trip() {
        let mut access = AiAccess::default();
        assert!(access.rows().iter().all(|row| row.3));
        assert!(access.set("money", false));
        assert!(!access.money);
        let money = access
            .rows()
            .iter()
            .find(|row| row.0 == "money")
            .copied()
            .expect("money is a row");
        assert!(!money.3);
        let text = serde_json::to_string(&access).expect("access saves");
        let back: AiAccess = serde_json::from_str(&text).expect("access reloads");
        assert_eq!(back, access);
        let older: AiAccess = serde_json::from_str("{}").expect("older desk loads");
        assert_eq!(older, AiAccess::default());
    }

    #[test]
    fn a_walk_up_booking_uses_an_open_time_once() {
        let mut data = seed();
        let (coach, date, start, duration) = {
            let open = data.open_slots();
            let slot = open.first().expect("seed has an open time");
            (
                slot.coach_id.clone(),
                slot.date.clone(),
                slot.start,
                slot.duration,
            )
        };
        let first = data.add_manual_booking(
            &coach, &date, start, duration, 4500, "Sam Reed", "Jo", "555-0100", "", false,
        );
        assert!(first.is_ok(), "first booking should take the open time");
        let first_id = first.unwrap();
        let second = data.add_manual_booking(
            &coach, &date, start, duration, 4500, "Other Parent", "", "", "", false,
        );
        assert!(second.is_err(), "a booked time cannot be booked twice");
        let booked = data
            .bookings
            .iter()
            .find(|b| b.id == first_id)
            .expect("booking exists");
        assert_eq!(booked.parent, "Sam Reed");
        assert_eq!(booked.status, "accepted");
    }

    #[test]
    fn an_hourly_rate_scales_with_the_lesson_length() {
        assert_eq!(price_for_minutes(4500, 60), 4500);
        assert_eq!(price_for_minutes(4500, 30), 2250);
        assert_eq!(price_for_minutes(4500, 45), 3375);
        assert_eq!(price_for_minutes(4500, 90), 6750);
        assert_eq!(price_for_minutes(5500, 30), 2750);
        assert_eq!(price_for_minutes(0, 60), 0);
    }

    #[test]
    fn a_new_hourly_rate_reprices_open_times_but_not_requests() {
        let mut data = seed();
        let coach = data.coaches[0].id.clone();
        let booked_slot = data
            .slots
            .iter()
            .find(|s| s.coach_id == coach && s.booking.is_some())
            .map(|s| s.id.clone());
        assert!(booked_slot.is_some(), "seed has a booked lesson");
        let booked_price = data
            .slot(booked_slot.as_ref().unwrap())
            .unwrap()
            .price_cents;
        if let Some(c) = data.coach_mut(&coach) {
            c.rate_cents = 6000;
        }
        data.reprice_open_slots(&coach);
        for slot in data.slots.iter().filter(|s| s.coach_id == coach) {
            if slot.booking.is_some() {
                assert_eq!(slot.price_cents, booked_price, "a request keeps its price");
            } else {
                assert_eq!(slot.price_cents, price_for_minutes(6000, slot.duration));
            }
        }
    }

    #[test]
    fn a_walk_up_booking_needs_a_parent_name() {
        let mut data = seed();
        let coach = data.coaches[0].id.clone();
        let result = data.add_manual_booking(
            &coach, "2030-01-01", 16 * 60, 60, 4500, "  ", "", "", "", false,
        );
        assert!(result.is_err());
    }

    #[test]
    fn a_gym_fee_is_tracked_separately_from_the_lesson_payment() {
        let mut data = seed();
        let coach = data.coaches[0].id.clone();
        let id = data
            .add_manual_booking(
                &coach, "2030-01-02", 16 * 60, 60, 4500, "Sam Reed", "Jo", "", "", false,
            )
            .expect("walk-up booking");
        let booking = data.booking(&id).expect("booking exists");
        assert_eq!(booking.gym_fee_cents, 1500, "Riverside Gym charges $15");
        assert!(!booking.paid, "the coach has not been paid yet");
        assert!(!booking.gym_paid, "the gym has not been paid yet");
        data.mark_gym_paid(&id, true);
        let booking = data.booking(&id).expect("booking exists");
        assert!(booking.gym_paid);
        assert!(!booking.paid, "paying the gym does not pay the coach");
    }

    #[test]
    fn a_venue_without_a_gym_record_adds_no_fee() {
        let mut data = seed();
        let coach = data.coaches[0].id.clone();
        if let Some(c) = data.coach_mut(&coach) {
            c.venue = "  riverside gym ".into();
        }
        assert_eq!(
            data.gym_fee_for_coach(&coach),
            1500,
            "venue names match without capitals or spaces"
        );
        if let Some(c) = data.coach_mut(&coach) {
            c.venue = "Some Other Court".into();
        }
        assert_eq!(data.gym_fee_for_coach(&coach), 0);
    }

    #[test]
    fn a_multi_day_closure_hides_every_day_in_the_run() {
        let mut data = seed();
        let coach = data.coaches[0].id.clone();
        data.blocks.push(Block {
            id: "blk-run".into(),
            coach_id: coach.clone(),
            venue: String::new(),
            date: "2030-03-04".into(),
            until: "2030-03-06".into(),
            start: 0,
            end: 24 * 60,
            reason: "Gym closed".into(),
        });
        assert!(data.block_overlaps(&coach, "2030-03-04", 16 * 60, 60));
        assert!(data.block_overlaps(&coach, "2030-03-05", 16 * 60, 60));
        assert!(data.block_overlaps(&coach, "2030-03-06", 16 * 60, 60));
        assert!(
            !data.block_overlaps(&coach, "2030-03-07", 16 * 60, 60),
            "the day after the run is open again"
        );
        assert!(data.date_has_block(&coach, "2030-03-05"));
        assert!(!data.date_has_block(&coach, "2030-03-08"));

        for day in ["2030-03-04", "2030-03-05", "2030-03-06", "2030-03-07"] {
            data.slots.push(Slot {
                id: format!("run-{}", day),
                coach_id: coach.clone(),
                date: day.into(),
                start: 16 * 60,
                duration: 60,
                price_cents: 4500,
                location: String::new(),
                notes: String::new(),
                booking: None,
                auto: false,
            });
        }
        let closed = data
            .slots
            .iter()
            .find(|s| s.date == "2030-03-05")
            .expect("slot exists");
        assert!(!data.slot_is_open(closed), "a closure covers the whole run");
        assert!(data
            .slot_closed_reason(closed)
            .unwrap_or_default()
            .contains("Gym closed"));

        let removed =
            data.remove_open_overlapping_range(&coach, "2030-03-04", "2030-03-06", 0, 24 * 60);
        assert_eq!(removed, 3, "only the three closed days lose their open time");
        assert!(
            data.slots.iter().any(|s| s.date == "2030-03-07"),
            "the open day after the run is kept"
        );
    }

    #[test]
    fn a_whole_venue_closure_covers_every_coach_there() {
        let mut data = seed();
        let alex = data.coaches[0].id.clone();
        let riley = data.coaches[1].id.clone();
        if let Some(c) = data.coach_mut(&riley) {
            c.venue = "Riverside Gym".into();
        }
        data.blocks.push(Block {
            id: "blk-gym".into(),
            coach_id: alex.clone(),
            venue: "Riverside Gym".into(),
            date: "2030-04-01".into(),
            until: "2030-04-03".into(),
            start: 0,
            end: 24 * 60,
            reason: "Gym floor resurfaced".into(),
        });
        assert!(data.block_overlaps(&alex, "2030-04-02", 16 * 60, 60));
        assert!(
            data.block_overlaps(&riley, "2030-04-02", 17 * 60, 60),
            "another coach at the same gym is covered too"
        );
        assert!(data.date_has_block(&riley, "2030-04-03"));
        assert!(!data.date_has_block(&riley, "2030-04-04"));

        if let Some(c) = data.coach_mut(&riley) {
            c.venue = "Northside Courts".into();
        }
        assert!(
            !data.date_has_block(&riley, "2030-04-02"),
            "a coach at a different venue keeps their times"
        );

        if let Some(c) = data.coach_mut(&riley) {
            c.venue = "Riverside Gym".into();
        }
        for (coach, id) in [(&alex, "gym-alex"), (&riley, "gym-riley")] {
            data.slots.push(Slot {
                id: id.into(),
                coach_id: coach.clone(),
                date: "2030-04-02".into(),
                start: 16 * 60,
                duration: 60,
                price_cents: 4500,
                location: "Riverside Gym".into(),
                notes: String::new(),
                booking: None,
                auto: false,
            });
        }
        let removed = data.remove_open_overlapping_venue_range(
            "riverside gym",
            "2030-04-01",
            "2030-04-03",
            0,
            24 * 60,
        );
        assert_eq!(removed, 2, "both coaches lose their open time");
    }

    #[test]
    fn a_shelf_flyer_is_only_ready_when_switched_on_and_filled_in() {
        let mut flyer = Flyer {
            id: "fl1".into(),
            title: "Camp".into(),
            note: String::new(),
            venue: String::new(),
            image: String::new(),
            active: true,
            added: now_stamp(),
        };
        assert!(!flyer.ready(), "a flyer without a file cannot show");
        flyer.image = "flyer.png".into();
        assert!(flyer.ready());
        flyer.active = false;
        assert!(!flyer.ready(), "a hidden flyer stays off the phone page");
        flyer.image = "flyer.pdf".into();
        assert!(flyer.is_pdf());
    }

    #[test]
    fn the_demo_data_covers_every_desk_workflow() {
        let data = seed();
        let today_key = date_key(today());

        // Several coaches, each with bookable times, plus a blocked personal
        // window so availability is not just an empty grid.
        assert!(data.coaches.len() >= 2, "the demo shows more than one coach");
        for coach in &data.coaches {
            assert!(
                data.slots.iter().any(|slot| slot.coach_id == coach.id),
                "{} has open times on the schedule",
                coach.name
            );
        }
        assert!(data.blocks.iter().any(|block| !block.coach_id.is_empty()));

        // Recurring classes carry the current school year. One sits at the
        // eight-per-coach guideline; the other is over it on purpose, with the
        // front-desk override already switched on.
        let year = school_year_label(today());
        let classes: Vec<&BusyRule> = data
            .busy_rules
            .iter()
            .filter(|rule| rule.kind == BusyKind::Class)
            .collect();
        assert!(classes.len() >= 2, "the demo has regular classes");
        for class in &classes {
            assert_eq!(class.calendar_year, year, "{} is labelled for this year", class.label);
        }
        let normal = classes
            .iter()
            .find(|rule| !rule.allow_over_capacity)
            .expect("a class inside the guideline");
        assert!(
            normal.enrolled()
                <= CLASS_GUIDELINE_PER_COACH * normal.assigned_coach_count(1),
            "{} stays within the eight-per-coach guideline",
            normal.label
        );
        let over = classes
            .iter()
            .find(|rule| rule.allow_over_capacity)
            .expect("a class the front desk allowed past the guideline");
        assert!(
            over.enrolled() > over.capacity_limit(data.class_venue_coach_count(over)),
            "{} shows the active override",
            over.label
        );
        assert!(!over.capacity_note.trim().is_empty(), "the override has a reason");

        // Recent class attendance, so the check-in screens open with history.
        assert!(classes.iter().any(|class| class
            .sessions
            .iter()
            .any(|session| session.date <= today_key
                && session
                    .entries
                    .iter()
                    .any(|entry| entry.status != AttendanceStatus::Unmarked))));

        // Private lessons in each stage: waiting for the coach, checked in,
        // completed, and coming up.
        assert!(data
            .bookings
            .iter()
            .any(|booking| booking.status == "pending"));
        assert!(data.bookings.iter().any(|booking| booking.attendance
            == Some(AttendanceStatus::Present)));
        assert!(data.bookings.iter().any(|booking| {
            data.slot(&booking.slot_id)
                .map(|slot| slot.date < today_key)
                .unwrap_or(false)
        }));
        assert!(data.bookings.iter().any(|booking| {
            data.slot(&booking.slot_id)
                .map(|slot| slot.date > today_key && booking.status == "confirmed")
                .unwrap_or(false)
        }));

        // Makeup credits that are available, already scheduled, and close to
        // expiring so the desk can practise all three.
        let makeup_statuses: Vec<MakeupStatus> = data
            .makeups
            .iter()
            .map(|entry| entry.status_on(&today_key))
            .collect();
        assert!(makeup_statuses.contains(&MakeupStatus::Available));
        assert!(makeup_statuses.contains(&MakeupStatus::Scheduled));
        assert!(data.makeups.iter().any(|entry| {
            entry.status_on(&today_key) == MakeupStatus::Available
                && parse_date(&entry.deadline_date)
                    .map(|deadline| deadline - today() <= Duration::days(1))
                    .unwrap_or(false)
        }));

        // Time clock: a finished shift with a break and lunch, a forgotten
        // clock-out, and a coach still on the clock.
        assert!(data.punches.iter().any(|punch| punch.kind == PunchKind::BreakStart));
        assert!(data.punches.iter().any(|punch| punch.kind == PunchKind::BreakEnd));
        assert!(data.punches.iter().any(|punch| punch.kind == PunchKind::LunchStart));
        assert!(data.punches.iter().any(|punch| punch.kind == PunchKind::LunchEnd));
        assert_eq!(
            data.coach_shift_state("coach-jordan"),
            CoachShiftState::OnShift,
            "one coach is on the clock right now"
        );
        let forgotten_day = date_key(today() - Duration::days(2));
        assert!(
            data.day_has_missing_clock_out("coach-riley", &forgotten_day),
            "the demo includes a Missing Clock Out"
        );

        // Shop: clothing, snacks and gear, one item below its warning line,
        // and sales through each payment route.
        for category in ["Apparel / Leos", "Snacks & Drinks", "Gear"] {
            assert!(
                data.shop_items.iter().any(|item| item.category == category),
                "the shelf has {category}"
            );
        }
        assert!(!data.shop_low_stock().is_empty(), "a low-stock item is waiting");
        for method in ["Cash", "Card", "Booking / Account"] {
            assert!(
                data.shop_sales.iter().any(|sale| sale.payment_method == method),
                "a sale was paid by {method}"
            );
        }
    }

    #[test]
    fn a_brand_new_desk_opens_the_welcome_setup_but_an_old_save_does_not() {
        assert!(!seed().setup_done, "a new install starts with the welcome card");
        let old_save = r#"{"coaches":[],"slots":[],"bookings":[]}"#;
        let data: AppData = serde_json::from_str(old_save).expect("old saves still load");
        assert!(
            data.setup_done,
            "an upgraded file must not interrupt a coach with the welcome card"
        );
    }

    #[test]
    fn welcome_setup_starts_one_clean_desk_with_the_coachs_details() {
        let mut data = seed();
        assert!(data.coaches.len() > 1, "the sample starts with two coaches");
        let coach_id = data.start_fresh(
            "Coach Jordan",
            "Tennis",
            "Riverside Gym",
            6000,
            "@CoachJordan",
            "CoachJordanPay",
        );
        assert_eq!(data.coaches.len(), 1, "the sample coaches are cleared");
        assert!(data.slots.is_empty(), "the sample times are cleared");
        assert!(data.bookings.is_empty(), "the sample bookings are cleared");
        let coach = data.coach(&coach_id).expect("the new coach exists");
        assert_eq!(coach.name, "Coach Jordan");
        assert_eq!(coach.rate_cents, 6000);
        assert_eq!(coach.venmo, "CoachJordan", "the @ is dropped");
        assert_eq!(data.gyms.len(), 1);
        assert_eq!(data.gyms[0].name, "Riverside Gym");
        assert!(data.setup_done);
    }

    #[test]
    fn a_class_blocks_the_whole_venue_or_only_one_coach() {
        let mut data = seed();
        let mut second = data.coaches[0].clone();
        second.id = "coach-sam".into();
        second.name = "Coach Sam".into();
        data.coaches.push(second);

        let venue_class = data
            .busy_rules
            .iter()
            .find(|r| r.id == "class-boys")
            .expect("the sample has a venue class")
            .clone();
        assert!(data.busy_rule_applies(&venue_class, "coach-alex"));
        assert!(
            data.busy_rule_applies(&venue_class, "coach-sam"),
            "a whole-venue class blocks every coach there"
        );
        assert!(
            !data.busy_rule_applies(&venue_class, "coach-riley"),
            "a class at another venue does not block this coach"
        );

        let mut own = venue_class.clone();
        own.id = "class-own".into();
        own.coach_id = "coach-alex".into();
        assert!(data.busy_rule_applies(&own, "coach-alex"));
        assert!(
            !data.busy_rule_applies(&own, "coach-sam"),
            "a just-me class only blocks the coach who runs it"
        );
    }

    #[test]
    fn adding_a_class_removes_open_times_but_keeps_booked_lessons() {
        let mut data = seed();
        let booked = data.bookings[0].clone();
        let booked_slot = data
            .slots
            .iter()
            .find(|s| s.id == booked.slot_id)
            .expect("the booked lesson has a time")
            .clone();
        let open_slot = data
            .slots
            .iter()
            .find(|s| s.booking.is_none() && s.coach_id == "coach-alex")
            .expect("the sample has an open time")
            .clone();

        data.busy_rules.push(BusyRule {
            id: "class-test".into(),
            location: "Riverside Gym".into(),
            zone: String::new(),
            start: open_slot.start,
            end: open_slot.start + open_slot.duration,
            days: Vec::new(),
            label: "Test class".into(),
            tint: 3,
            coach_id: String::new(),
            calendar_year: String::new(),
            kind: BusyKind::Class,
            roster: Vec::new(),
            sessions: Vec::new(),
            assigned_coaches: Vec::new(),
            capacity_override: None,
            allow_over_capacity: false,
            capacity_note: String::new(),
        });
        data.busy_rules.push(BusyRule {
            id: "class-booked".into(),
            location: "Riverside Gym".into(),
            zone: String::new(),
            start: booked_slot.start,
            end: booked_slot.start + booked_slot.duration,
            days: Vec::new(),
            label: "Booked class".into(),
            tint: 4,
            coach_id: String::new(),
            calendar_year: String::new(),
            kind: BusyKind::Class,
            roster: Vec::new(),
            sessions: Vec::new(),
            assigned_coaches: Vec::new(),
            capacity_override: None,
            allow_over_capacity: false,
            capacity_note: String::new(),
        });

        let removed = data.apply_busy_rules();
        assert!(removed > 0, "open times inside a class are removed");
        assert!(
            !data.slots.iter().any(|s| s.id == open_slot.id),
            "the open time is gone"
        );
        assert!(
            data.slots.iter().any(|s| s.id == booked_slot.id),
            "a booked lesson stays so the coach can reschedule it"
        );
    }

    #[test]
    fn a_busy_block_stops_privates_without_being_a_class() {
        let mut data = seed();
        let open_slot = data
            .slots
            .iter()
            .find(|s| s.booking.is_none() && s.coach_id == "coach-alex")
            .expect("the sample has an open time")
            .clone();

        data.busy_rules.push(BusyRule {
            id: "busy-work".into(),
            location: "Riverside Gym".into(),
            zone: String::new(),
            start: open_slot.start,
            end: open_slot.start + open_slot.duration,
            days: Vec::new(),
            label: "Standard work hours".into(),
            tint: 0,
            coach_id: String::new(),
            calendar_year: String::new(),
            kind: BusyKind::Busy,
            roster: Vec::new(),
            sessions: Vec::new(),
            assigned_coaches: Vec::new(),
            capacity_override: None,
            allow_over_capacity: false,
            capacity_note: String::new(),
        });

        let rule = data
            .busy_rules
            .iter()
            .find(|r| r.id == "busy-work")
            .expect("the busy block was added");
        assert!(rule.is_busy_block(), "it is a busy block, not a class");
        assert_eq!(rule.title(), "Standard work hours");
        assert!(data.slot_has_busy(&open_slot));
        assert!(
            !data.slot_is_open(&open_slot),
            "a busy block keeps the private time off the parents' list"
        );

        let removed = data.apply_busy_rules();
        assert!(removed > 0, "overlapping open times are removed");
        assert!(
            !data.slots.iter().any(|s| s.id == open_slot.id),
            "the blocked open time is gone"
        );
    }

    #[test]
    fn an_old_saved_rule_without_a_kind_is_still_a_class() {
        let rule: BusyRule = serde_json::from_str(
            r#"{"id":"old","location":"Riverside Gym","start":540,"end":600,"days":[0],"label":"Old class"}"#,
        )
        .expect("old saved rules still load");
        assert_eq!(rule.kind, BusyKind::Class);
        assert!(!rule.is_busy_block());
        assert_eq!(rule.title(), "Old class");
    }

    #[test]
    fn a_class_roster_keeps_attendance_separate_for_each_date() {
        let mut rule = BusyRule {
            id: "class-friday".into(),
            location: "Riverside Gym".into(),
            zone: String::new(),
            start: 18 * 60,
            end: 19 * 60,
            days: vec![4],
            label: "Friday class".into(),
            tint: 1,
            coach_id: String::new(),
            calendar_year: String::new(),
            kind: BusyKind::Class,
            roster: Vec::new(),
            sessions: Vec::new(),
            assigned_coaches: Vec::new(),
            capacity_override: None,
            allow_over_capacity: false,
            capacity_note: String::new(),
        };
        let ava = rule
            .add_student("2026-03-06", "Ava", "picks up at 7")
            .expect("a named student is added");
        let ben = rule
            .add_student("2026-03-06", "Ben", "")
            .expect("a second student is added");
        assert_eq!(rule.roster.len(), 2);
        assert_eq!(rule.attendance_summary("2026-03-06"), (0, 2));

        rule.set_attendance("2026-03-06", &ava, AttendanceStatus::Present);
        rule.set_attendance("2026-03-06", &ben, AttendanceStatus::Late);
        rule.set_attendance_note("2026-03-06", &ben, "bus was late");
        assert_eq!(rule.attendance_summary("2026-03-06"), (2, 2));
        assert_eq!(rule.attendance("2026-03-06", &ben), AttendanceStatus::Late);

        // The next week starts unmarked even though the roster is shared.
        assert_eq!(rule.attendance_summary("2026-03-13"), (0, 2));
        assert_eq!(
            rule.attendance("2026-03-13", &ava),
            AttendanceStatus::Unmarked
        );
        rule.set_attendance("2026-03-13", &ava, AttendanceStatus::Absent);
        rule.set_attendance("2026-03-13", &ben, AttendanceStatus::Excused);
        assert_eq!(rule.attendance_summary("2026-03-13"), (0, 2));

        // Last week's check-ins are untouched.
        assert_eq!(rule.attendance_summary("2026-03-06"), (2, 2));
        assert_eq!(
            rule.attendance("2026-03-06", &ava),
            AttendanceStatus::Present
        );

        // Mark All Present only changes the date it is used on.
        rule.mark_all_present("2026-03-13");
        assert_eq!(rule.attendance_summary("2026-03-13"), (2, 2));
        assert_eq!(rule.attendance_summary("2026-03-06"), (2, 2));

        // Adding a walk-in on the date also grows the shared roster.
        rule.add_student("2026-03-13", "Walk-in Cam", "");
        assert_eq!(rule.roster.len(), 3);
        assert_eq!(rule.attendance_summary("2026-03-13"), (2, 3));

        rule.remove_student(&ben);
        assert_eq!(rule.roster.len(), 2);
        assert_eq!(rule.attendance_summary("2026-03-06"), (1, 2));
        assert_eq!(rule.attendance_summary("2026-03-13"), (1, 2));
    }

    #[test]
    fn a_private_lesson_can_be_checked_in_and_cleared() {
        let mut booking: Booking = serde_json::from_str(
            r#"{"id":"b1","slot_id":"s1","coach_id":"coach-alex","parent":"Sam's parent"}"#,
        )
        .expect("a booking without attendance still loads");
        assert_eq!(booking.attendance_status(), None);
        assert!(!booking.has_attendance());

        booking.set_attendance(AttendanceStatus::NoShow);
        assert_eq!(
            booking.attendance_status(),
            Some(AttendanceStatus::NoShow)
        );
        assert!(!booking.attendance_status().unwrap().is_attending());
        let saved = serde_json::to_string(&booking).expect("no show saves");
        let loaded: Booking = serde_json::from_str(&saved).expect("no show loads again");
        assert_eq!(loaded.attendance_status(), Some(AttendanceStatus::NoShow));

        booking.set_attendance(AttendanceStatus::Late);
        booking.attendance_note = Some("traffic".into());
        assert_eq!(booking.attendance_status(), Some(AttendanceStatus::Late));
        assert!(booking.has_attendance());

        let saved = serde_json::to_string(&booking).expect("booking saves");
        let loaded: Booking = serde_json::from_str(&saved).expect("booking loads again");
        assert_eq!(loaded.attendance_status(), Some(AttendanceStatus::Late));
        assert_eq!(loaded.attendance_note.as_deref(), Some("traffic"));

        booking.clear_attendance();
        assert_eq!(booking.attendance_status(), None);
        assert_eq!(booking.attendance_note, None);
    }

    #[test]
    fn a_no_show_is_free_until_the_coach_adds_a_fee() {
        let mut data = seed();
        let booking_id = data
            .bookings
            .iter()
            .find(|b| !b.is_pending())
            .expect("the sample has an accepted lesson")
            .id
            .clone();
        let slot_price = data
            .slot(
                &data
                    .booking(&booking_id)
                    .expect("the accepted lesson still exists")
                    .slot_id,
            )
            .expect("the lesson has a time")
            .price_cents;

        // A lesson that happened costs its usual price plus the gym fee.
        let normal_total = data.booking_total_cents(data.booking(&booking_id).unwrap());
        assert_eq!(
            normal_total,
            slot_price + data.booking_gym_cents(data.booking(&booking_id).unwrap())
        );
        assert!(normal_total > 0);

        let booking = data.bookings.iter_mut().find(|b| b.id == booking_id).unwrap();
        // The sample's confirmed lesson is already paid; a missed lesson that
        // still owes money is the useful case for checking the new fee.
        booking.paid = false;
        booking.set_attendance(AttendanceStatus::NoShow);
        // Missed: the coach fee and the gym fee are both waived by default.
        assert_eq!(data.booking_total_cents(data.booking(&booking_id).unwrap()), 0);
        assert_eq!(data.booking_due_cents(data.booking(&booking_id).unwrap()), 0);

        // The coach can choose a fee just for this missed lesson.
        assert!(data.set_no_show_fee(&booking_id, 2000));
        assert_eq!(data.booking_total_cents(data.booking(&booking_id).unwrap()), 2000);
        assert_eq!(data.booking_due_cents(data.booking(&booking_id).unwrap()), 2000);
        {
            let booking = data.bookings.iter_mut().find(|b| b.id == booking_id).unwrap();
            booking.paid = true;
        }
        assert_eq!(data.booking_paid_cents(data.booking(&booking_id).unwrap()), 2000);
        assert_eq!(data.booking_due_cents(data.booking(&booking_id).unwrap()), 0);

        // A fee cannot be set on a lesson that was not marked as a no-show.
        let booking = data.bookings.iter_mut().find(|b| b.id == booking_id).unwrap();
        booking.set_attendance(AttendanceStatus::Present);
        assert!(!data.set_no_show_fee(&booking_id, 9900));
        assert_eq!(
            data.booking_total_cents(data.booking(&booking_id).unwrap()),
            slot_price + data.booking_gym_cents(data.booking(&booking_id).unwrap())
        );
    }

    fn punch_at(date: &str, hour: u32, minute: u32) -> DateTime<Local> {
        let day = parse_date(date).expect("test date parses");
        Local
            .from_local_datetime(&day.and_hms_opt(hour, minute, 0).expect("valid test time"))
            .earliest()
            .expect("test time is not skipped by a clock change")
    }

    #[test]
    fn a_coach_clocks_through_lunch_break_and_out() {
        let mut data = AppData::default();
        let day = "2026-03-02";
        let coach = "coach-test";
        assert_eq!(data.coach_shift_state(coach), CoachShiftState::OffShift);
        assert!(data
            .record_punch(coach, PunchKind::ClockIn, punch_at(day, 8, 0), None)
            .is_ok());
        assert_eq!(data.coach_shift_state(coach), CoachShiftState::OnShift);
        assert!(data
            .record_punch(coach, PunchKind::LunchStart, punch_at(day, 12, 0), None)
            .is_ok());
        assert_eq!(data.coach_shift_state(coach), CoachShiftState::OnLunch);
        assert!(data
            .record_punch(coach, PunchKind::LunchEnd, punch_at(day, 12, 30), None)
            .is_ok());
        assert_eq!(data.coach_shift_state(coach), CoachShiftState::OnShift);
        assert!(data
            .record_punch(coach, PunchKind::BreakStart, punch_at(day, 15, 0), None)
            .is_ok());
        assert_eq!(data.coach_shift_state(coach), CoachShiftState::OnBreak);
        assert!(data
            .record_punch(coach, PunchKind::BreakEnd, punch_at(day, 15, 15), None)
            .is_ok());
        assert_eq!(data.coach_shift_state(coach), CoachShiftState::OnShift);
        assert!(data
            .record_punch(coach, PunchKind::ClockOut, punch_at(day, 17, 0), None)
            .is_ok());
        assert_eq!(data.coach_shift_state(coach), CoachShiftState::OffShift);
        assert_eq!(data.punches.len(), 6);
    }

    #[test]
    fn impossible_punches_are_refused_but_front_desk_can_correct_them() {
        let mut data = AppData::default();
        let day = "2026-03-03";
        let coach = "coach-test";
        assert!(data
            .record_punch(coach, PunchKind::BreakStart, punch_at(day, 8, 0), None)
            .is_err());
        data.record_punch(coach, PunchKind::ClockIn, punch_at(day, 8, 0), None)
            .expect("first clock in");
        assert!(data
            .record_punch(coach, PunchKind::ClockIn, punch_at(day, 8, 5), None)
            .is_err());
        assert!(data
            .record_punch(coach, PunchKind::BreakEnd, punch_at(day, 8, 10), None)
            .is_err());
        assert!(data
            .record_punch(coach, PunchKind::LunchEnd, punch_at(day, 8, 10), None)
            .is_err());
        assert_eq!(data.punches.len(), 1);
        assert_eq!(data.coach_shift_state(coach), CoachShiftState::OnShift);
        let id = data.insert_punch(
            coach,
            punch_at(day, 9, 0),
            PunchKind::ClockOut,
            Some("forgot to tap".into()),
        );
        assert_eq!(data.coach_shift_state(coach), CoachShiftState::OffShift);
        assert!(data.delete_punch(&id));
    }

    #[test]
    fn worked_break_and_lunch_hours_are_counted_apart() {
        let mut data = AppData::default();
        let day = "2026-03-04";
        let coach = "coach-test";
        for (kind, hour, minute) in [
            (PunchKind::ClockIn, 9, 0),
            (PunchKind::LunchStart, 12, 0),
            (PunchKind::LunchEnd, 12, 30),
            (PunchKind::BreakStart, 15, 0),
            (PunchKind::BreakEnd, 15, 15),
            (PunchKind::ClockOut, 17, 0),
        ] {
            data.record_punch(coach, kind, punch_at(day, hour, minute), None)
                .expect("punch fits the day");
        }
        let totals = data.day_totals_at(coach, day, punch_at(day, 20, 0));
        // 9:00-12:00, 12:30-15:00 and 15:15-17:00 = 7h 15m of work.
        assert_eq!(totals.worked_secs, 7 * 3600 + 15 * 60);
        assert_eq!(totals.break_secs, 15 * 60);
        assert_eq!(totals.lunch_secs, 30 * 60);
        assert!(!totals.open);
        assert_eq!(fmt_seconds_short(totals.worked_secs), "7h 15m");
    }

    #[test]
    fn an_open_shift_grows_up_to_now() {
        let mut data = AppData::default();
        let day = "2026-03-05";
        let coach = "coach-test";
        data.record_punch(coach, PunchKind::ClockIn, punch_at(day, 9, 0), None)
            .expect("clock in");
        data.record_punch(coach, PunchKind::BreakStart, punch_at(day, 11, 0), None)
            .expect("break");
        let totals = data.day_totals_at(coach, day, punch_at(day, 11, 30));
        assert_eq!(totals.worked_secs, 2 * 3600);
        assert_eq!(totals.break_secs, 30 * 60);
        assert!(totals.open);
        assert_eq!(data.shift_started_at(coach), Some(punch_at(day, 9, 0)));
        assert_eq!(data.state_started_at(coach), Some(punch_at(day, 11, 0)));
    }

    #[test]
    fn a_forgotten_clock_out_is_flagged_and_can_be_fixed() {
        let mut data = AppData::default();
        let yesterday = date_key(today() - Duration::days(1));
        let day = yesterday.as_str();
        let coach = "coach-test";
        data.record_punch(coach, PunchKind::ClockIn, punch_at(day, 9, 0), None)
            .expect("clock in");
        assert_eq!(data.coach_shift_state(coach), CoachShiftState::OnShift);
        assert!(data.day_has_missing_clock_out(coach, day));
        let id = data.insert_punch(
            coach,
            punch_at(day, 17, 0),
            PunchKind::ClockOut,
            Some("missed tap".into()),
        );
        assert!(!data.day_has_missing_clock_out(coach, day));
        assert_eq!(data.coach_shift_state(coach), CoachShiftState::OffShift);
        assert!(data.update_punch(
            &id,
            coach,
            punch_at(day, 18, 0),
            PunchKind::ClockOut,
            None
        ));
        let saved = data
            .punches
            .iter()
            .find(|punch| punch.id == id)
            .expect("punch exists");
        assert_eq!(saved.timestamp, punch_at(day, 18, 0));
        assert!(data.delete_punch(&id));
    }

    #[test]
    fn out_of_order_punches_are_found_without_hiding_later_ones() {
        let mut data = AppData::default();
        let day = "2026-03-09";
        data.insert_punch("c1", punch_at(day, 9, 0), PunchKind::ClockIn, None);
        let bad = data.insert_punch("c1", punch_at(day, 9, 30), PunchKind::LunchEnd, None);
        data.insert_punch("c1", punch_at(day, 10, 0), PunchKind::ClockOut, None);
        assert_eq!(data.out_of_order_punch_ids("c1", day), vec![bad]);
    }

    #[test]
    fn a_punch_written_as_plain_json_loads_back() {
        let text = r#"{"punches":[{"id":"p1","coach_id":"c1","date":"2026-11-30","timestamp":"2026-11-30T09:00:00-08:00","kind":"clock_in","note":null}]}"#;
        let data: AppData = serde_json::from_str(text).expect("a hand-written punch loads");
        assert_eq!(data.punches.len(), 1);
        assert_eq!(data.punches[0].kind, PunchKind::ClockIn);
        assert_eq!(data.punches[0].date, "2026-11-30");
        assert_eq!(data.coach_shift_state("c1"), CoachShiftState::OnShift);
    }

    #[test]
    fn old_saved_data_without_punches_still_loads() {
        let data: AppData = serde_json::from_str(
            r#"{"coaches":[],"slots":[],"bookings":[]}"#,
        )
        .expect("an old save file loads");
        assert!(data.punches.is_empty());
        assert_eq!(data.coach_shift_state("nobody"), CoachShiftState::OffShift);

        let mut saved = AppData::default();
        saved
            .record_punch("c1", PunchKind::ClockIn, punch_at("2026-03-06", 9, 0), None)
            .expect("clock in");
        let text = serde_json::to_string(&saved).expect("data saves");
        let back: AppData = serde_json::from_str(&text).expect("data loads again");
        assert_eq!(back.punches.len(), 1);
        assert_eq!(back.punches[0].kind, PunchKind::ClockIn);
        assert_eq!(back.coach_shift_state("c1"), CoachShiftState::OnShift);
    }

    #[test]
    fn old_saved_data_without_attendance_fields_still_loads() {
        let rule: BusyRule = serde_json::from_str(
            r#"{"id":"old","location":"Riverside Gym","start":540,"end":600,"days":[0],"label":"Old class"}"#,
        )
        .expect("an old class loads");
        assert!(rule.roster.is_empty());
        assert!(rule.sessions.is_empty());
        assert_eq!(rule.attendance_summary("2026-03-02"), (0, 0));

        let data: AppData = serde_json::from_str(
            r#"{
                "coaches": [],
                "slots": [],
                "bookings": [
                    {"id":"b1","slot_id":"s1","coach_id":"c1","parent":"Old parent"}
                ],
                "busy_rules": [
                    {"id":"old","location":"Gym","start":540,"end":600,"days":[0],"label":"Old class"}
                ]
            }"#,
        )
        .expect("an old save file loads");
        assert_eq!(data.bookings[0].attendance_status(), None);
        assert!(data.busy_rules[0].roster.is_empty());
        assert!(data.busy_rules[0].sessions.is_empty());
        assert_eq!(data.busy_rules[0].attendance("2026-03-02", "nobody"), AttendanceStatus::Unmarked);
    }

    fn class_rule(id: &str, venue: &str, coach_id: &str, roster: &[&str]) -> BusyRule {
        BusyRule {
            id: id.into(),
            location: venue.into(),
            zone: String::new(),
            start: 18 * 60,
            end: 19 * 60,
            days: vec![0],
            label: "Class".into(),
            tint: 0,
            coach_id: coach_id.into(),
            calendar_year: "2026-2027".into(),
            kind: BusyKind::Class,
            roster: roster
                .iter()
                .enumerate()
                .map(|(index, name)| ClassStudent {
                    id: format!("{id}-student-{index}"),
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

    #[test]
    fn class_capacity_is_eight_per_assigned_coach_with_a_front_desk_override() {
        let data = seed();
        let mut rule = class_rule("class-cap", "Riverside Gym", "coach-alex", &[]);
        // One named coach: eight spots.
        assert_eq!(data.class_capacity_limit(&rule), 8);
        rule.assigned_coaches = vec!["coach-alex".into(), "coach-riley".into()];
        assert_eq!(data.class_capacity_limit(&rule), 16);
        // Whole-venue class counts the coaches at that venue.
        rule.assigned_coaches.clear();
        rule.coach_id.clear();
        let venue_count = data
            .coaches
            .iter()
            .filter(|coach| coach.venue.eq_ignore_ascii_case("Riverside Gym"))
            .count();
        assert_eq!(data.class_capacity_limit(&rule), 8 * venue_count.max(1));

        // A typed limit beats the guideline, and the override tick clears the
        // warning without capping the roster.
        rule.capacity_override = Some(4);
        assert_eq!(rule.capacity_label(1), "0 / 4");
        rule.roster = (0..6)
            .map(|index| ClassStudent {
                id: format!("s{index}"),
                name: format!("Student {index}"),
                note: String::new(),
                emergency_contact: None,
                waiver_signed: true,
            })
            .collect();
        assert!(rule.is_over_capacity(1));
        rule.allow_over_capacity = true;
        assert!(!rule.is_over_capacity(1));
        assert_eq!(rule.enrolled(), 6);
        assert_eq!(rule.capacity_label(1), "6 / 4");
        assert_eq!(rule.calendar_year, "2026-2027");
    }

    #[test]
    fn old_rules_without_capacity_fields_default_to_the_guideline() {
        let rule: BusyRule = serde_json::from_str(
            r#"{"id":"old","location":"Gym","start":540,"end":600,"days":[0],"label":"Old class","kind":"class"}"#,
        )
        .expect("an old class loads");
        assert!(rule.assigned_coaches.is_empty());
        assert_eq!(rule.capacity_override, None);
        assert!(!rule.allow_over_capacity);
        assert!(rule.capacity_note.is_empty());
        assert_eq!(rule.capacity_limit(1), 8);
    }

    #[test]
    fn marking_a_class_student_absent_creates_a_makeup_and_present_removes_it() {
        let mut data = seed();
        data.busy_rules
            .push(class_rule("class-mk", "Riverside Gym", "coach-alex", &["Ava"]));
        let student = data
            .busy_rules
            .iter()
            .find(|rule| rule.id == "class-mk")
            .expect("the class was added")
            .roster[0]
            .id
            .clone();

        let before = data.makeups.len();
        assert!(data.set_class_attendance(
            "class-mk",
            "2026-11-02",
            &student,
            AttendanceStatus::Absent
        ));
        assert_eq!(data.makeups.len(), before + 1);
        let credit_index = data
            .makeups
            .iter()
            .position(|entry| entry.class_id == "class-mk")
            .expect("the absence earned a credit");
        let makeup = &data.makeups[credit_index];
        assert_eq!(makeup.student_name, "Ava");
        assert_eq!(makeup.class_id, "class-mk");
        assert_eq!(makeup.missed_date, "2026-11-02");
        assert_eq!(makeup.deadline_date, "2026-11-16");
        assert_eq!(makeup.status, MakeupStatus::Available);
        assert!(makeup.auto_created);

        // Marking the same student Absent again does not duplicate the credit.
        data.set_class_attendance(
            "class-mk",
            "2026-11-02",
            &student,
            AttendanceStatus::Absent,
        );
        assert_eq!(data.makeups.len(), before + 1);

        // Correcting to Present removes an unused automatic credit.
        data.set_class_attendance(
            "class-mk",
            "2026-11-02",
            &student,
            AttendanceStatus::Present,
        );
        assert_eq!(data.makeups.len(), before);

        // A credit that was already scheduled stays, even after a correction.
        data.set_class_attendance(
            "class-mk",
            "2026-11-02",
            &student,
            AttendanceStatus::Absent,
        );
        let credit_index = data
            .makeups
            .iter()
            .position(|entry| entry.class_id == "class-mk")
            .expect("the absence earned a credit");
        data.makeups[credit_index].status = MakeupStatus::Scheduled;
        data.set_class_attendance(
            "class-mk",
            "2026-11-02",
            &student,
            AttendanceStatus::Present,
        );
        assert_eq!(data.makeups.len(), before + 1);
        let credit = data
            .makeups
            .iter()
            .find(|entry| entry.class_id == "class-mk")
            .expect("the scheduled credit stays");
        assert_eq!(credit.status, MakeupStatus::Scheduled);

        // Mark all present clears the remaining unused credit.
        data.set_class_attendance(
            "class-mk",
            "2026-11-02",
            &student,
            AttendanceStatus::Absent,
        );
        let credit_index = data
            .makeups
            .iter()
            .position(|entry| entry.class_id == "class-mk")
            .expect("the absence earned a credit");
        data.makeups[credit_index].status = MakeupStatus::Available;
        data.mark_all_present_for_class("class-mk", "2026-11-02");
        assert!(!data
            .makeups
            .iter()
            .any(|entry| entry.class_id == "class-mk"));
        assert_eq!(
            data.busy_rules
                .iter()
                .find(|rule| rule.id == "class-mk")
                .expect("the class is still there")
                .attendance("2026-11-02", &student),
            AttendanceStatus::Present
        );
    }

    #[test]
    fn an_available_makeup_expires_after_its_window() {
        let mut entry = MakeupEntry {
            id: "m1".into(),
            student_id: "s1".into(),
            student_name: "Ava".into(),
            class_id: "c1".into(),
            class_name: "Class".into(),
            coach_id: String::new(),
            coach: "Whole venue".into(),
            missed_date: "2026-11-02".into(),
            window_days: 14,
            deadline_date: "2026-11-16".into(),
            allowed_days: String::new(),
            note: String::new(),
            status: MakeupStatus::Available,
            scheduled_date: String::new(),
            scheduled_note: String::new(),
            auto_created: true,
        };
        assert_eq!(entry.status_on("2026-11-16"), MakeupStatus::Available);
        assert_eq!(entry.status_on("2026-11-17"), MakeupStatus::Expired);
        assert_eq!(MakeupEntry::deadline_after("2026-11-02", 14), "2026-11-16");
        assert_eq!(MakeupEntry::deadline_after("not a date", 14), "");

        let mut data = AppData::default();
        entry.status = MakeupStatus::Available;
        data.makeups.push(entry);
        assert_eq!(data.refresh_makeup_statuses("2026-11-17"), 1);
        assert_eq!(data.makeups[0].status, MakeupStatus::Expired);
        // Running the sweep again changes nothing.
        assert_eq!(data.refresh_makeup_statuses("2026-11-18"), 0);
    }

    #[test]
    fn dates_and_times_accept_the_forms_staff_type() {
        for text in [
            "2026-11-02",
            "11/2/2026",
            "11/02/2026",
            "11/2/26",
            "11/02/26",
            "2026/11/02",
        ] {
            assert_eq!(
                parse_date_flexible(text).map(date_key).as_deref(),
                Some("2026-11-02"),
                "{text}"
            );
        }
        assert_eq!(parse_date_flexible("31/12/2026"), None);

        for (text, expected) in [
            ("18:00", 18 * 60),
            ("8:05", 8 * 60 + 5),
            ("18:00:00", 18 * 60),
            ("2:30 PM", 14 * 60 + 30),
            ("2:30pm", 14 * 60 + 30),
            ("12:15 pm", 12 * 60 + 15),
            ("12:15 am", 15),
            ("9:00:30 PM", 21 * 60),
            ("1800", 18 * 60),
            ("7", 7 * 60),
        ] {
            assert_eq!(parse_time_input(text), Some(expected), "{text}");
        }
        assert_eq!(parse_time_input("25:00"), None);
        assert_eq!(parse_time_input("18:99"), None);
        assert_eq!(parse_time_input("18:00:99"), None);
        assert_eq!(parse_time_input("13:00 pm"), None);
        assert_eq!(parse_time_input(""), None);
    }

    #[test]
    fn class_and_private_lesson_attendance_stay_separate() {
        let mut data = seed();
        let makeups_before = data.makeups.len();
        data.busy_rules
            .push(class_rule("class-sep", "Riverside Gym", "coach-alex", &["Ava"]));
        let student = data
            .busy_rules
            .iter()
            .find(|rule| rule.id == "class-sep")
            .expect("the class was added")
            .roster[0]
            .id
            .clone();
        data.set_class_attendance(
            "class-sep",
            "2026-11-02",
            &student,
            AttendanceStatus::Present,
        );

        let booking = data.bookings[0].id.clone();
        if let Some(saved) = data.bookings.iter_mut().find(|row| row.id == booking) {
            saved.set_attendance(AttendanceStatus::Absent);
            saved.attendance_note = Some("Sick".into());
        }
        let saved = data.booking(&booking).expect("the booking is still there");
        assert_eq!(saved.attendance, Some(AttendanceStatus::Absent));
        assert_eq!(saved.attendance_note.as_deref(), Some("Sick"));

        // Class attendance is stored on the night's session, not the booking,
        // so changing one leaves the other alone.
        assert_eq!(
            data.busy_rules
                .iter()
                .find(|rule| rule.id == "class-sep")
                .expect("the class is still there")
                .attendance("2026-11-02", &student),
            AttendanceStatus::Present
        );
        // The private lesson's absence is not a class makeup.
        assert_eq!(
            data.makeups.len(),
            makeups_before,
            "the private lesson does not add a class makeup"
        );
    }

    #[test]
    fn a_shop_sale_updates_stock_and_the_daily_totals() {
        let mut data = AppData::default();
        data.add_starter_shop_items();
        let water = data
            .shop_items
            .iter()
            .find(|item| item.name == "Water bottle")
            .expect("starter shelf")
            .id
            .clone();
        let before = data.shop_item(&water).unwrap().stock_qty;
        let sale = data
            .record_shop_sale(&water, 3, "Cash", "Court 2", "2026-12-01")
            .expect("the sale records");
        let item = data.shop_item(&water).unwrap();
        assert_eq!(item.stock_qty, before - 3);
        let stored = data.shop_sales.iter().find(|row| row.id == sale).unwrap();
        assert_eq!(stored.item_name, "Water bottle");
        assert_eq!(stored.quantity, 3);
        assert_eq!(stored.total_cents, 900);
        assert_eq!(stored.buyer_or_note.as_deref(), Some("Court 2"));

        let summary = data.shop_sales_summary("2026-12-01");
        assert_eq!(summary.sales, 1);
        assert_eq!(summary.units, 3);
        assert_eq!(summary.gross_cents, 900);
        assert_eq!(summary.cash_cents, 900);
        assert_eq!(summary.card_cents, 0);

        assert!(data
            .record_shop_sale("missing", 1, "Cash", "", "2026-12-01")
            .is_err());
        assert!(data
            .record_shop_sale(&water, 1, "", "", "2026-12-01")
            .is_err());
    }

    #[test]
    fn low_stock_alerts_skip_archived_items_and_split_payments() {
        let mut data = AppData::default();
        data.add_starter_shop_items();
        let grips = data
            .shop_items
            .iter()
            .find(|item| item.name == "Grip tape")
            .unwrap()
            .id
            .clone();
        assert!(data
            .shop_low_stock()
            .iter()
            .any(|item| item.id == grips));
        // The warning line is per item, so raising the threshold clears it.
        data.shop_item_mut(&grips).unwrap().stock_qty = 9;
        assert!(!data
            .shop_low_stock()
            .iter()
            .any(|item| item.id == grips));
        data.shop_item_mut(&grips).unwrap().stock_qty = 2;
        data.shop_item_mut(&grips).unwrap().archived = true;
        assert!(!data
            .shop_low_stock()
            .iter()
            .any(|item| item.id == grips));

        data.record_shop_sale(&grips, 1, "Card", "", "2026-12-01")
            .unwrap_err(); // archived items cannot be sold
        data.shop_item_mut(&grips).unwrap().archived = false;
        data.record_shop_sale(&grips, 1, "Card", "", "2026-12-01")
            .unwrap();
        data.record_shop_sale(&grips, 2, "Booking / Account", "", "2026-12-01")
            .unwrap();
        let summary = data.shop_sales_summary("2026-12-01");
        assert_eq!(summary.sales, 2);
        assert_eq!(summary.card_cents, 500);
        assert_eq!(summary.booking_cents, 1000);
        assert_eq!(summary.gross_cents, 1500);
        assert!(summary.is_booking());
    }

    /// Every tab writes through the same save call, so this checks the whole
    /// desk in one pass: a paid booking, a class with attendance, a makeup, a
    /// punch, a shop sale and the ads all come back exactly as they were after
    /// the app closes and reopens.
    #[test]
    fn everything_on_the_desk_survives_save_and_reload() {
        let mut data = seed();
        data.setup_done = true;
        let coach = data.coaches[0].id.clone();

        let at = NaiveDate::from_ymd_opt(2026, 11, 2)
            .unwrap()
            .and_hms_opt(9, 0, 0)
            .unwrap()
            .and_local_timezone(Local)
            .single()
            .unwrap();
        data.record_punch(&coach, PunchKind::ClockIn, at, Some("Front desk".into()))
            .unwrap();
        let item = data.shop_items.first().cloned().expect("seed shelf");
        data.record_shop_sale(&item.id, 2, "Cash", "Court 1", "2026-11-02")
            .unwrap();
        let booking = data.bookings.first_mut().expect("seed booking");
        booking.paid = true;
        booking.attendance = Some(AttendanceStatus::Present);
        if let Some(class) = data
            .busy_rules
            .iter_mut()
            .find(|rule| rule.kind == BusyKind::Class)
        {
            if class.roster.is_empty() {
                class.roster.push(ClassStudent {
                    id: "student-1".into(),
                    name: "Sam Carter".into(),
                    note: String::new(),
                    emergency_contact: None,
                    waiver_signed: true,
                });
            }
            let student_id = class.roster[0].id.clone();
            class.sessions.push(ClassSession {
                date: "2026-11-02".into(),
                entries: vec![ClassAttendance {
                    student_id,
                    status: AttendanceStatus::Present,
                    note: String::new(),
                }],
                drop_ins: Vec::new(),
            });
        }

        let dir = std::env::temp_dir().join(format!(
            "firstserve-save-check-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("data.json");
        save_to(&data, &path).unwrap();
        let back = load_or_seed(&path);
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(
            serde_json::to_value(&data).unwrap(),
            serde_json::to_value(&back).unwrap(),
            "every record has to come back exactly as it was saved"
        );
        assert!(
            back.punches
                .iter()
                .any(|p| p.note.as_deref() == Some("Front desk")),
            "the clock-in punch survived"
        );
        assert!(
            back.shop_sales
                .iter()
                .any(|s| s.buyer_or_note.as_deref() == Some("Court 1")),
            "the counter sale survived"
        );
        assert!(
            back.bookings.iter().any(|b| b.paid),
            "the paid tick survived"
        );
        assert!(
            back.busy_rules.iter().any(|r| !r.sessions.is_empty()),
            "the class attendance survived"
        );
        assert!(!back.makeups.is_empty(), "the makeup credits survived");
    }

    #[test]
    fn a_backup_round_trips_and_refuses_an_unrelated_file() {
        let mut data = seed();
        data.coaches[0].name = "Backup Coach".into();
        let booking = data.bookings.first_mut().expect("seed booking");
        booking.emergency_contact = Some("555-0199".into());
        booking.waiver_signed = true;

        let dir = std::env::temp_dir().join(format!(
            "firstserve-backup-check-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("backup.json");
        write_backup(&data, &path).expect("the backup is written");
        let back = read_backup(&path).expect("the backup reads back");
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(back.coaches[0].name, "Backup Coach");
        assert_eq!(
            back.bookings[0].emergency_contact.as_deref(),
            Some("555-0199")
        );
        assert!(back.bookings[0].waiver_signed);
        assert_eq!(
            serde_json::to_value(&data).unwrap(),
            serde_json::to_value(&back).unwrap(),
            "a saved backup must restore the whole desk unchanged"
        );

        let junk = std::env::temp_dir().join(format!(
            "firstserve-backup-junk-{}.json",
            std::process::id()
        ));
        std::fs::write(&junk, "{\"not\":\"a desk\"}").unwrap();
        assert!(
            read_backup(&junk).is_err(),
            "an unrelated JSON file must not replace the desk"
        );
        let _ = std::fs::remove_file(&junk);
    }

    #[test]
    fn a_drop_in_belongs_to_one_class_date_only() {
        let mut data = seed();
        let class_id = data
            .busy_rules
            .iter()
            .find(|rule| !rule.is_busy_block())
            .map(|rule| rule.id.clone())
            .expect("seed has a class");
        let roster_before = data
            .busy_rules
            .iter()
            .find(|rule| rule.id == class_id)
            .unwrap()
            .roster
            .len();

        let drop_id = data
            .busy_rules
            .iter_mut()
            .find(|rule| rule.id == class_id)
            .unwrap()
            .add_drop_in("2030-03-04", "Trial Player")
            .expect("a named drop-in is added");
        {
            let class = data
                .busy_rules
                .iter_mut()
                .find(|rule| rule.id == class_id)
                .unwrap();
            assert_eq!(class.roster.len(), roster_before, "the roster is unchanged");
            assert!(class
                .roster
                .iter()
                .all(|student| student.id != drop_id));
            assert_eq!(class.drop_ins_for_date("2030-03-04").len(), 1);
            assert!(class.drop_ins_for_date("2030-03-05").is_empty());
            assert!(class.set_drop_in_status(
                "2030-03-04",
                &drop_id,
                AttendanceStatus::Present
            ));
            assert!(class.set_drop_in_waiver("2030-03-04", &drop_id, true));
            assert!(class.set_drop_in_note("2030-03-04", &drop_id, "Trial day"));
        }
        let saved = data
            .busy_rules
            .iter()
            .find(|rule| rule.id == class_id)
            .unwrap()
            .drop_ins_for_date("2030-03-04");
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].status, AttendanceStatus::Present);
        assert!(saved[0].waiver_signed);
        assert_eq!(saved[0].note, "Trial day");

        assert!(data
            .busy_rules
            .iter_mut()
            .find(|rule| rule.id == class_id)
            .unwrap()
            .remove_drop_in("2030-03-04", &drop_id));
        assert!(data
            .busy_rules
            .iter()
            .find(|rule| rule.id == class_id)
            .unwrap()
            .drop_ins_for_date("2030-03-04")
            .is_empty());
    }

    #[test]
    fn the_closeout_adds_up_sales_lessons_payments_and_missing_clock_outs() {
        let mut data = seed();
        let day = "2020-01-06";
        let coach = data.coaches[0].id.clone();
        let coach_name = data.coaches[0].name.clone();

        data.add_starter_shop_items();
        let water = data
            .shop_items
            .iter()
            .find(|item| item.name == "Water bottle")
            .expect("starter shelf")
            .id
            .clone();
        data.record_shop_sale(&water, 2, "Card", "Court 1", day)
            .unwrap();

        let booking = data
            .add_manual_booking(
                &coach, day, 9 * 60, 60, 4500, "Closeout Parent", "Sam", "555-0100", "", false,
            )
            .expect("a lesson on the closeout day");
        let gym_fee = data.booking(&booking).unwrap().gym_fee_cents;
        assert!(
            !data
                .booking(&booking)
                .unwrap()
                .waiver_signed,
            "a new lesson starts as an unsigned waiver"
        );

        let at = NaiveDate::from_ymd_opt(2020, 1, 6)
            .unwrap()
            .and_hms_opt(8, 0, 0)
            .unwrap()
            .and_local_timezone(Local)
            .single()
            .unwrap();
        data.record_punch(&coach, PunchKind::ClockIn, at, None)
            .unwrap();

        let close = data.daily_closeout(day);
        assert_eq!(close.sales.sales, 1);
        assert_eq!(close.sales.gross_cents, 600);
        assert_eq!(close.sales.card_cents, 600);
        assert_eq!(close.lessons_booked, 1);
        assert_eq!(close.lessons_unmarked, 1);
        // The seeded class roster on this weekday is unsigned too, so count
        // the lesson's own waiver relative to that.
        assert!(close.unsigned_waivers >= 1);
        let unsigned_before = close.unsigned_waivers;
        assert_eq!(close.lesson_due_cents, 4500 + gym_fee);
        assert_eq!(close.missing_clock_outs, vec![coach_name]);

        {
            let lesson = data
                .bookings
                .iter_mut()
                .find(|b| b.id == booking)
                .unwrap();
            lesson.attendance = Some(AttendanceStatus::Present);
            lesson.paid = true;
            lesson.gym_paid = true;
            lesson.waiver_signed = true;
        }
        let close = data.daily_closeout(day);
        assert_eq!(close.lessons_attended, 1);
        assert_eq!(close.lessons_paid, 1);
        assert_eq!(close.lesson_paid_cents, 4500 + gym_fee);
        assert_eq!(close.lesson_due_cents, 0);
        assert_eq!(close.unsigned_waivers, unsigned_before - 1);
        assert!(close.as_text().contains("FirstServe daily closeout"));
        assert!(close.as_text().contains("Shop sales: $6"));
    }

    fn progress_data() -> AppData {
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
                    notes: String::new(),
                },
                SkillDefinition {
                    id: "skill-balance".into(),
                    name: "Beam balance".into(),
                    station_or_area: "Beam".into(),
                    notes: String::new(),
                },
            ],
        });
        data.skill_sheets.push(SkillSheet {
            id: "sheet-tumble".into(),
            title: "Tumbling Level 1".into(),
            sport_or_program: "Tumbling".into(),
            level_label: "Level 1".into(),
            next_level_suggestion: None,
            skills: vec![
                SkillDefinition {
                    id: "skill-roll-2".into(),
                    name: "  forward ROLL! ".into(),
                    station_or_area: "Mat".into(),
                    notes: String::new(),
                },
                SkillDefinition {
                    id: "skill-back-roll".into(),
                    name: "Backward roll".into(),
                    station_or_area: "Mat".into(),
                    notes: String::new(),
                },
            ],
        });
        data
    }

    #[test]
    fn skill_status_has_the_three_plain_labels() {
        assert_eq!(SkillStatus::NeedsWork.label(), "Needs Work");
        assert_eq!(SkillStatus::AlmostThere.label(), "Almost There");
        assert_eq!(SkillStatus::Mastery.label(), "Mastery");
        assert_eq!(
            SkillStatus::from_label("almost  there"),
            Some(SkillStatus::AlmostThere)
        );
        assert_eq!(SkillStatus::from_label("nonsense"), None);
    }

    #[test]
    fn a_shared_skill_tick_follows_the_student_to_both_sheets() {
        let mut data = progress_data();
        assert!(data.assign_sheet("  Mia Chen ", "sheet-gym"));
        assert!(data.assign_sheet("mia  chen", "sheet-tumble"));
        assert!(
            !data.assign_sheet("Mia Chen", "sheet-gym"),
            "the same student is not added twice"
        );
        assert!(data.set_skill_status(
            "MIA CHEN",
            "forward roll",
            SkillStatus::Mastery,
            Some("landed it today".into()),
            "2026-05-18",
        ));
        assert_eq!(
            data.skill_status_for("Mia Chen", "  forward ROLL! "),
            SkillStatus::Mastery,
            "skill names are matched without capitals or punctuation"
        );
        assert_eq!(
            data.skill_status_for("mia chen", "Forward roll"),
            SkillStatus::Mastery
        );
        let (mastered, total) = data.sheet_mastery("Mia Chen", &data.skill_sheets[0]);
        assert_eq!((mastered, total), (1, 2));
    }

    #[test]
    fn move_up_needs_every_skill_mastered_or_an_override() {
        let mut data = progress_data();
        data.assign_sheet("Mia Chen", "sheet-gym");
        data.set_skill_status(
            "Mia Chen",
            "Forward roll",
            SkillStatus::Mastery,
            None,
            "2026-05-18",
        );
        data.set_skill_status(
            "Mia Chen",
            "Beam balance",
            SkillStatus::AlmostThere,
            None,
            "2026-05-18",
        );
        let status = data.student_move_up("Mia Chen").expect("on a sheet");
        assert_eq!((status.mastered, status.total), (1, 2));
        assert!(!status.ready);
        assert!(!status.all_mastered);
        assert_eq!(status.reason(), "In progress");

        data.set_skill_status(
            "Mia Chen",
            "beam balance",
            SkillStatus::Mastery,
            None,
            "2026-05-18",
        );
        let status = data.student_move_up("Mia Chen").expect("on a sheet");
        assert!(status.ready);
        assert!(status.all_mastered);
        assert_eq!(status.reason(), "All Mastered");

        data.assign_sheet("Mia Chen", "sheet-tumble");
        let status = data.student_move_up("Mia Chen").expect("on two sheets");
        assert!(
            !status.ready,
            "an unmastered skill on any assigned sheet blocks the move-up"
        );

        data.set_move_up_override("Mia Chen", "sheet-tumble", true, "Moving up early");
        let status = data.student_move_up("Mia Chen").expect("overridden");
        assert!(status.ready);
        assert!(status.override_used);
        assert_eq!(status.reason(), "Director Override");
    }

    #[test]
    fn an_empty_sheet_cannot_count_as_mastered() {
        let mut data = progress_data();
        data.skill_sheets.push(SkillSheet {
            id: "sheet-empty".into(),
            title: "Empty".into(),
            sport_or_program: "Gymnastics".into(),
            level_label: "Level 1".into(),
            next_level_suggestion: None,
            skills: Vec::new(),
        });
        data.assign_sheet("Mia Chen", "sheet-empty");
        let status = data.student_move_up("Mia Chen").expect("assigned");
        assert_eq!(status.total, 0);
        assert!(!status.ready);
        assert!(!status.all_mastered);
    }

    #[test]
    fn acknowledging_a_move_up_clears_the_alert() {
        let mut data = progress_data();
        data.assign_sheet("Mia Chen", "sheet-tumble");
        data.set_skill_status(
            "Mia Chen",
            "Forward roll",
            SkillStatus::Mastery,
            None,
            "2026-05-18",
        );
        let assignment = data
            .assignment_for("mia chen", "sheet-tumble")
            .expect("assigned");
        assert!(!assignment.promotion_acknowledged);
        assert!(data.acknowledge_move_up("Mia Chen"));
        assert!(data
            .assignment_for("Mia Chen", "sheet-tumble")
            .expect("assigned")
            .promotion_acknowledged);
    }

    #[test]
    fn starter_sheets_and_rotation_are_added_once() {
        let mut data = AppData::default();
        assert_eq!(data.add_starter_skill_sheets(), 5);
        assert_eq!(data.add_starter_skill_sheets(), 0);
        assert_eq!(data.skill_sheets.len(), 5);
        let rotation = data.add_starter_rotation().expect("added");
        assert_eq!(data.add_starter_rotation(), None);
        assert_eq!(data.active_rotation, rotation);
        assert!(data.active_rotation_schedule().is_some());
    }

    #[test]
    fn mileage_keeps_the_rate_and_reimbursements_add_up() {
        let mut data = AppData::default();
        data.expenses.push(Expense {
            id: "e1".into(),
            coach_id: "coach".into(),
            date: "2026-05-18".into(),
            kind: ExpenseKind::Mileage,
            description: "Fuel to the meet".into(),
            amount_cents: 0,
            miles: 42.0,
            rate_cents_per_mile: 67,
            status: ExpenseStatus::Pending,
            note: String::new(),
        });
        data.expenses.push(Expense {
            id: "e2".into(),
            coach_id: "coach".into(),
            date: "2026-05-18".into(),
            kind: ExpenseKind::Meals,
            description: "Team lunch".into(),
            amount_cents: 2450,
            miles: 0.0,
            rate_cents_per_mile: 0,
            status: ExpenseStatus::Approved,
            note: String::new(),
        });
        data.expenses.push(Expense {
            id: "e3".into(),
            coach_id: "coach".into(),
            date: "2026-05-19".into(),
            kind: ExpenseKind::Parking,
            description: "Meet parking".into(),
            amount_cents: 1000,
            miles: 0.0,
            rate_cents_per_mile: 0,
            status: ExpenseStatus::Reimbursed,
            note: String::new(),
        });
        assert_eq!(data.expenses[0].total_cents(), 2814);
        assert_eq!(data.pending_expenses().len(), 1);
        assert_eq!(data.expense_owed_cents(), 2814 + 2450);
        assert_eq!(data.expense_reimbursed_cents(), 1000);
    }

    #[test]
    fn the_desk_remembers_a_role_and_old_files_open_as_owner() {
        let old: AppData = serde_json::from_str("{}").expect("an empty old file still loads");
        assert_eq!(old.desk_role, DeskRole::Owner);
        let mut saved = AppData::default();
        saved.desk_role = DeskRole::FrontDesk;
        let json = serde_json::to_string(&saved).expect("the desk saves");
        let back: AppData = serde_json::from_str(&json).expect("the saved desk opens again");
        assert_eq!(back.desk_role, DeskRole::FrontDesk);
        assert_eq!(DeskRole::from_key("front"), Some(DeskRole::FrontDesk));
        assert_eq!(DeskRole::from_key("front desk"), Some(DeskRole::FrontDesk));
        assert_eq!(DeskRole::from_key("coach"), Some(DeskRole::Coach));
        assert_eq!(DeskRole::from_key("owner"), Some(DeskRole::Owner));
        assert_eq!(DeskRole::from_key("nonsense"), None);
        for role in DeskRole::ALL {
            assert!(!role.label().is_empty());
            assert!(!role.hint().is_empty());
        }
    }

    #[test]
    fn a_gym_can_add_name_and_remove_its_own_roles() {
        let old: AppData = serde_json::from_str("{}").expect("an empty old file still loads");
        assert!(old.custom_roles.is_empty());
        assert!(old.active_custom_role.is_empty());

        let mut data = AppData::default();
        let id = data
            .add_custom_role(
                "Team director — East",
                "East team",
                "Runs the East team's classes, roster and meet-day check-ins.",
                DeskRole::BoysTeamDirector,
                RoleHome::Departments,
                Some(Department::BoysTeam),
                "2026-12-14",
            )
            .expect("a new role is accepted");
        assert_eq!(data.custom_roles.len(), 1);
        let role = data.custom_role_by_key("east team").expect("short name finds it");
        assert_eq!(role.id, id);
        assert_eq!(role.base, DeskRole::BoysTeamDirector);
        assert_eq!(role.department, Some(Department::BoysTeam));
        assert_eq!(role.switch_label(), "East team");
        assert!(data
            .add_custom_role(
                "team director — east",
                "",
                "",
                DeskRole::Coach,
                RoleHome::Schedule,
                None,
                "2026-12-14",
            )
            .is_err());

        data.update_custom_role(
            &id,
            "East team director",
            "East team",
            "Runs the East team.",
            DeskRole::FrontDesk,
            RoleHome::FrontDesk,
            None,
        )
        .expect("a role can be renamed and re-pointed");
        let role = data.custom_role_by_key("east-team").expect("hyphen spelling finds it");
        assert_eq!(role.name, "East team director");
        assert_eq!(role.base, DeskRole::FrontDesk);
        assert_eq!(role.home, RoleHome::FrontDesk);

        data.active_custom_role = id.clone();
        let json = serde_json::to_string(&data).expect("the desk saves");
        let back: AppData = serde_json::from_str(&json).expect("the saved desk opens again");
        assert_eq!(back.active_custom_role, id);
        assert_eq!(
            back.active_custom_role().map(|role| role.name.as_str()),
            Some("East team director")
        );

        data.desk_role = DeskRole::FrontDesk;
        assert!(data.remove_custom_role(&id));
        assert!(data.custom_roles.is_empty());
        assert!(data.active_custom_role.is_empty());
        assert_eq!(data.desk_role, DeskRole::Owner);
    }

    #[test]
    fn a_removed_or_missing_role_selection_is_cleared_on_open() {
        let mut data = AppData::default();
        data.active_custom_role = "role-gone".into();
        data.repair_active_custom_role();
        assert!(data.active_custom_role.is_empty());
        assert!(data.active_custom_role().is_none());
    }

    fn class_for_test(id: &str, venue: &str, start: u32, end: u32, days: Vec<u8>) -> BusyRule {
        BusyRule {
            id: id.into(),
            location: venue.into(),
            zone: String::new(),
            start,
            end,
            days,
            label: id.into(),
            tint: 0,
            coach_id: String::new(),
            calendar_year: String::new(),
            kind: BusyKind::Class,
            roster: Vec::new(),
            sessions: Vec::new(),
            assigned_coaches: Vec::new(),
            capacity_override: None,
            allow_over_capacity: false,
            capacity_note: String::new(),
        }
    }

    #[test]
    fn overlapping_classes_at_one_venue_are_flagged_but_other_days_are_not() {
        let mut data = AppData::default();
        data.busy_rules
            .push(class_for_test("a", "Riverside Gym", 9 * 60, 10 * 60, vec![0]));
        data.busy_rules.push(class_for_test(
            "b",
            "riverside gym",
            9 * 60 + 30,
            10 * 60 + 30,
            vec![0, 2],
        ));
        data.busy_rules
            .push(class_for_test("c", "Riverside Gym", 9 * 60, 10 * 60, vec![1]));
        data.busy_rules
            .push(class_for_test("d", "Northside Courts", 9 * 60, 10 * 60, vec![0]));
        let clashes = data.class_conflicts();
        assert_eq!(clashes, vec![("a".to_string(), "b".to_string())]);
    }

    #[test]
    fn a_shared_class_counts_for_the_assigned_coach_and_the_whole_venue() {
        let mut data = AppData::default();
        data.coaches.push(Coach {
            is_team_coach: false,
            team_meet_fee_cents: 0,
            team_meet_payout_cents: 0,
            id: "coach-one".into(),
            name: "Coach One".into(),
            sport: "Gym".into(),
            venue: "Riverside Gym".into(),
            phone: String::new(),
            rate_cents: 4000,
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
        data.coaches.push(Coach {
            is_team_coach: false,
            team_meet_fee_cents: 0,
            team_meet_payout_cents: 0,
            id: "coach-two".into(),
            name: "Coach Two".into(),
            sport: "Gym".into(),
            venue: "Riverside Gym".into(),
            phone: String::new(),
            rate_cents: 4000,
            venmo: String::new(),
            paypal: String::new(),
            venmo_qr: String::new(),
            paypal_qr: String::new(),
            accent: 1,
            notify_email: String::new(),
            photo: String::new(),
            tagline: String::new(),
            schooling: String::new(),
            likes: String::new(),
            dislikes: String::new(),
            fun_fact: String::new(),
        });
        let mut shared = class_for_test("shared", "Riverside Gym", 9 * 60, 10 * 60, vec![0]);
        assert!(data.class_touches_coach(&shared, "coach-one"));
        assert!(data.class_touches_coach(&shared, "coach-two"));
        shared.coach_id = "coach-one".into();
        assert!(data.class_touches_coach(&shared, "coach-one"));
        assert!(!data.class_touches_coach(&shared, "coach-two"));
        shared.coach_id.clear();
        shared.assigned_coaches = vec!["coach-two".into()];
        assert!(data.class_touches_coach(&shared, "coach-two"));
    }

    /// Every optional area is on for an existing desk and for a brand-new one,
    /// and a switch only changes its own flag.
    #[test]
    fn feature_switches_start_on_and_persist_off_and_on() {
        let old: AppData = serde_json::from_str("{}").expect("an old file still loads");
        for (id, _, _, on) in old.features.all() {
            assert!(on, "{id} must start on for an existing desk");
            assert!(old.feature_on(id));
        }
        let mut data = AppData::default();
        for (id, _, _, on) in data.features.all() {
            assert!(on, "{id} is on by default");
        }
        assert!(data.features.set("pro_shop", false));
        assert!(!data.feature_on("pro_shop"));
        assert!(data.feature_on("gym_fees"), "other switches are untouched");
        assert!(
            !data.features.set("pro_shop", false),
            "setting the same value again reports no change"
        );
        let json = serde_json::to_string(&data).expect("the desk saves");
        let back: AppData = serde_json::from_str(&json).expect("the saved desk opens");
        assert!(!back.feature_on("pro_shop"));
        data.features.set("pro_shop", true);
        assert!(data.feature_on("pro_shop"));
    }

    /// The Front desk order survives a save, starts complete on an old file,
    /// fills in a panel added later, and resets to the built-in order.
    #[test]
    fn front_desk_layout_saves_order_and_hidden_panels() {
        let mut data = AppData::default();
        let default = data.desk_layout();
        assert_eq!(default.len(), DESK_PANEL_DEFS.len());
        assert!(default.iter().all(|row| row.enabled));
        assert_eq!(default[0].id, "reminders");
        assert_eq!(default[1].id, "arrivals");
        assert_eq!(default[3].id, "radio");
        assert_eq!(default[11].id, "shop");

        data.move_desk_panel("shop", -1);
        data.set_desk_panel_enabled("attention", false);
        let layout = data.desk_layout();
        assert_eq!(layout[10].id, "shop");
        assert_eq!(layout[11].id, "closeout");
        assert!(!layout.iter().find(|row| row.id == "attention").unwrap().enabled);

        // An old desk with no layout gets every panel in the default order.
        let old: AppData = serde_json::from_str("{}").expect("old file loads");
        assert_eq!(old.desk_layout().len(), DESK_PANEL_DEFS.len());

        // A saved file with only one row still gets the rest appended, and an
        // unknown id is ignored instead of breaking the desk.
        let mut partial = AppData::default();
        partial.front_desk_layout = vec![
            DeskPanelConfig {
                id: "shop".into(),
                enabled: false,
                order: 0,
            },
            DeskPanelConfig {
                id: "removed-panel".into(),
                enabled: true,
                order: 1,
            },
        ];
        let rows = partial.desk_layout();
        assert_eq!(rows.len(), DESK_PANEL_DEFS.len());
        assert_eq!(rows[0].id, "shop");
        assert!(!rows[0].enabled);
        assert!(!rows.iter().any(|row| row.id == "removed-panel"));

        partial.reset_front_desk_layout();
        assert_eq!(partial.desk_layout().len(), DESK_PANEL_DEFS.len());
        assert!(partial.desk_layout().iter().all(|row| row.enabled));

        // The saved order survives a real save and reload.
        let dir = std::env::temp_dir().join(format!("firstserve-layout-check-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("data.json");
        save_to(&data, &path).unwrap();
        let back = load_or_seed(&path);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(back.desk_layout(), data.desk_layout());
        assert!(!back.desk_layout().iter().find(|row| row.id == "attention").unwrap().enabled);
    }

    /// Switching an area off must not remove any saved row. This is the promise
    /// the Settings screen makes to a gym trying a smaller layout.
    #[test]
    fn turning_features_off_keeps_every_saved_record() {
        let mut data = seed();
        let bookings = data.bookings.len();
        let sales = data.shop_sales.len();
        let punches = data.punches.len();
        let ads = data.ads.len();
        data.route_department_item(
            Department::Billing,
            "Refund for Ava",
            "",
            "Front desk",
            "2026-12-01",
        );
        data.add_safety_incident(
            "2026-12-01",
            "16:10",
            "Mat 2",
            "Slipped on a wet spot",
            IncidentSeverity::Low,
            "Ava Blake",
            "Coach Riley",
        );
        data.set_safety_flag("Ava Blake", SafetyFlagKind::Allergy, "Peanuts", true);
        data.add_billing_adjustment(
            "Ava Blake",
            BillingAdjustmentKind::Credit,
            2550,
            "Rained-out class",
            "2026-12-01",
        );
        let department_items = data.department_items.len();
        let incidents = data.safety_incidents.len();
        let flags = data.safety_flags.len();
        let adjustments = data.billing_adjustments.len();
        for (id, _, _, _) in data.features.all() {
            assert!(data.features.set(id, false));
        }
        for (id, _, _, on) in data.features.all() {
            assert!(!on, "{id} is off");
            assert!(!data.feature_on(id));
        }
        assert_eq!(data.bookings.len(), bookings);
        assert_eq!(data.shop_sales.len(), sales);
        assert_eq!(data.punches.len(), punches);
        assert_eq!(data.ads.len(), ads);
        assert_eq!(data.department_items.len(), department_items);
        assert_eq!(data.safety_incidents.len(), incidents);
        assert_eq!(data.safety_flags.len(), flags);
        assert_eq!(data.billing_adjustments.len(), adjustments);
        data.features.turn_everything_on();
        for (id, _, _, on) in data.features.all() {
            assert!(on, "{id} is on again");
        }
    }

    #[test]
    fn supply_presets_add_once_and_blank_starts_empty() {
        let mut data = AppData::default();
        assert_eq!(data.load_supply_preset("blank"), 0);
        assert!(data.supplies.is_empty());

        let added = data.load_supply_preset("gymnastics");
        assert_eq!(added, 5);
        assert!(data.supplies.iter().any(|item| item.name == "Chalk block"));

        // Pressing the same preset again is safe; a different preset adds only
        // the names that are new.
        assert_eq!(data.load_supply_preset("gymnastics"), 0);
        let added = data.load_supply_preset("general");
        assert_eq!(added, 2, "only disinfectant spray and trash bags are new");
        let names: Vec<&str> = data.supplies.iter().map(|item| item.name.as_str()).collect();
        assert_eq!(names.iter().filter(|name| **name == "Paper towels").count(), 1);
    }

    #[test]
    fn supply_status_use_and_staff_flag_stay_in_step() {
        let mut data = AppData::default();
        data.load_supply_preset("general");
        let towels = data
            .supplies
            .iter()
            .find(|item| item.name == "Paper towels")
            .map(|item| item.id.clone())
            .unwrap();
        // Paper towels start at 12 with a low line of 4.
        assert_eq!(data.supply_item(&towels).unwrap().status(), SupplyStatus::Ok);
        for _ in 0..8 {
            assert!(data.adjust_supply(&towels, -1));
        }
        assert_eq!(data.supply_item(&towels).unwrap().quantity_on_hand, 4);
        assert_eq!(data.supply_item(&towels).unwrap().status(), SupplyStatus::Low);

        assert!(data.flag_supply_low(&towels, "Coach Alex"));
        let item = data.supply_item(&towels).unwrap();
        assert!(item.low_reported);
        assert_eq!(item.low_reported_by, "Coach Alex");
        assert!(data.supplies_reorder_text().contains("Paper towels"));

        // Restocking above the line clears the report and the item is OK.
        assert!(data.restock_supply(&towels, 6));
        let item = data.supply_item(&towels).unwrap();
        assert_eq!(item.quantity_on_hand, 10);
        assert_eq!(item.status(), SupplyStatus::Ok);
        assert!(!item.low_reported);
        assert!(!data.low_supplies().iter().any(|low| low.id == towels));

        // Taking the last one makes it Out, not Low.
        assert!(data.adjust_supply(&towels, -10));
        assert_eq!(data.supply_item(&towels).unwrap().status(), SupplyStatus::Out);
        assert_eq!(data.supply_counts().2, 1);
    }

    #[test]
    fn session_status_is_per_coach_and_day_and_clears() {
        let mut data = AppData::default();
        let day = "2026-12-01";
        assert!(data.set_session_status("coach-a", day, SessionStatusKind::Late, 10, ""));
        let saved = data.session_status_for("coach-a", day).unwrap();
        assert_eq!(saved.headline(), "Running 10 min late");
        assert_eq!(saved.short(), "LATE 10");
        assert!(data.session_status_for("coach-b", day).is_none());
        assert!(data.session_status_for("coach-a", "2026-12-02").is_none());

        // A second tap replaces the same coach/day row instead of stacking.
        assert!(data.set_session_status("coach-a", day, SessionStatusKind::NeedSub, 0, ""));
        assert_eq!(data.session_statuses.len(), 1);
        assert_eq!(
            data.session_status_for("coach-a", day).unwrap().headline(),
            "Needs a substitute"
        );
        assert_eq!(data.session_status_for("coach-a", day).unwrap().short(), "NEED SUB");

        // On time removes the badge, so the board is not left stale.
        assert!(data.set_session_status("coach-a", day, SessionStatusKind::OnTime, 0, ""));
        assert!(data.session_status_for("coach-a", day).is_none());
    }

    #[test]
    fn shift_handoffs_are_kept_for_the_day() {
        let mut data = AppData::default();
        let day = "2026-12-01";
        assert!(data.latest_handoff(day).is_none());
        let saved = data.record_handoff(day, "  Front desk: all clear  ");
        assert_eq!(saved.text, "Front desk: all clear");
        assert_eq!(data.latest_handoff(day).unwrap().id, saved.id);
        assert!(data.latest_handoff("2026-12-02").is_none());
        for _ in 0..35 {
            data.record_handoff(day, "more");
        }
        assert_eq!(data.handoffs.len(), 30, "old handoffs do not grow the desk forever");
    }

    #[test]
    fn safety_copies_round_trip_and_keep_only_the_newest() {
        let mut data = seed();
        data.coaches[0].name = "Snapshot Coach".into();
        let dir = std::env::temp_dir().join(format!(
            "firstserve-snapshots-check-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let data_path = dir.join("data.json");
        let first = write_snapshot(&data, &data_path, "before import").unwrap();
        assert!(first.exists());
        let back = read_backup(&first).expect("a safety copy reads like a backup");
        assert_eq!(back.coaches[0].name, "Snapshot Coach");
        assert!(snapshot_label(&first).contains("before import"));

        for _ in 0..14 {
            write_snapshot(&data, &data_path, "bulk change").unwrap();
        }
        let all = list_snapshots(&data_path);
        assert_eq!(all.len(), 12, "only the newest twelve are kept");
        assert!(latest_snapshot(&data_path).is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn supplies_survive_a_backup_round_trip() {
        let mut data = AppData::default();
        data.load_supply_preset("cheer_dance");
        let dir = std::env::temp_dir().join(format!(
            "firstserve-supplies-check-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("backup.json");
        write_backup(&data, &path).unwrap();
        let back = read_backup(&path).expect("the backup reads back");
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(back.supplies.len(), data.supplies.len());
        assert!(back.supplies.iter().any(|item| item.name == "Grip / rosin aid"));
    }

    #[test]
    fn a_routed_note_reaches_its_department_and_can_be_closed() {
        let mut data = AppData::default();
        assert!(
            data.route_department_item(Department::Billing, "   ", "", "Front desk", "2026-12-01")
                .is_none(),
            "a blank note must not fill a queue"
        );
        let first = data
            .route_department_item(
                Department::Billing,
                "Refund for Ava",
                "The card was charged twice",
                "Front desk",
                "2026-12-01",
            )
            .expect("a titled note is routed");
        let second = data
            .route_department_item(
                Department::Billing,
                "Balance question",
                "",
                "Coach Riley",
                "",
            )
            .expect("a second note reaches the same queue");
        data.route_department_item(
            Department::HealthSafety,
            "Wet floor",
            "Mat 2 by the door",
            "Front desk",
            "2026-12-01",
        );
        assert_eq!(data.department_open_count(Department::Billing), 2);
        assert_eq!(data.department_open_count(Department::HealthSafety), 1);
        assert_eq!(data.open_department_count(), 3);

        assert_eq!(
            data.advance_department_item(&first),
            Some(HandoffStatus::InProgress)
        );
        assert_eq!(
            data.department_open_count(Department::Billing),
            2,
            "a note in progress is still open work"
        );
        assert_eq!(data.advance_department_item(&first), Some(HandoffStatus::Done));
        assert_eq!(data.department_open_count(Department::Billing), 1);
        assert_eq!(
            data.advance_department_item(&second),
            Some(HandoffStatus::InProgress)
        );
        assert!(data.advance_department_item("missing").is_none());
    }

    #[test]
    fn a_safety_incident_keeps_its_history_until_closed() {
        let mut data = AppData::default();
        assert!(
            data.add_safety_incident(
                "2026-12-01",
                "16:10",
                "Mat 2",
                "   ",
                IncidentSeverity::Low,
                "",
                "",
            )
            .is_none(),
            "an incident needs a summary"
        );
        let id = data
            .add_safety_incident(
                "2026-12-01",
                "16:10",
                "Mat 2",
                "Slipped on a wet spot",
                IncidentSeverity::Medium,
                "Ava Blake",
                "Coach Riley",
            )
            .expect("an incident is logged");
        assert_eq!(data.safety_incidents[0].follow_up, IncidentStatus::Open);
        assert_eq!(data.open_safety_incident_count(), 1);
        assert_eq!(
            data.advance_safety_incident(&id),
            Some(IncidentStatus::InReview)
        );
        assert_eq!(data.open_safety_incident_count(), 1);
        assert_eq!(
            data.advance_safety_incident(&id),
            Some(IncidentStatus::Closed)
        );
        assert_eq!(data.open_safety_incident_count(), 0);
        assert_eq!(
            data.advance_safety_incident(&id),
            Some(IncidentStatus::Open),
            "reopening keeps the same record instead of losing its history"
        );
        assert!(data.advance_safety_incident("missing").is_none());
    }

    #[test]
    fn an_athlete_flag_updates_instead_of_stacking_duplicates() {
        let mut data = AppData::default();
        assert!(!data.set_safety_flag("  ", SafetyFlagKind::Medical, "x", true));
        assert!(data.set_safety_flag(
            "Ava Blake",
            SafetyFlagKind::Medical,
            "Inhaler at the desk",
            true
        ));
        assert!(data.set_safety_flag(
            " ava blake ",
            SafetyFlagKind::Medical,
            "Inhaler in her bag",
            false
        ));
        assert_eq!(data.safety_flags.len(), 1);
        assert_eq!(data.safety_flags[0].athlete, "Ava Blake");
        assert_eq!(data.safety_flags[0].note, "Inhaler in her bag");
        assert!(!data.safety_flags[0].active);

        assert!(data.set_safety_flag(
            "Ava Blake",
            SafetyFlagKind::Allergy,
            "Peanuts",
            true
        ));
        assert_eq!(
            data.safety_flags.len(),
            2,
            "a different kind of flag belongs to the same child"
        );
        let id = data.safety_flags[1].id.clone();
        assert!(data.toggle_safety_flag(&id));
        assert!(
            !data.safety_flags[1].active,
            "one tap takes an active flag off the child's card"
        );
        assert!(!data.toggle_safety_flag("missing"));
    }

    #[test]
    fn a_billing_credit_needs_an_account_and_an_amount() {
        let mut data = AppData::default();
        assert!(data
            .add_billing_adjustment(
                "   ",
                BillingAdjustmentKind::Credit,
                2500,
                "Rained-out class",
                "2026-12-01",
            )
            .is_none());
        assert!(data
            .add_billing_adjustment(
                "Ava Blake",
                BillingAdjustmentKind::Refund,
                0,
                "Rained-out class",
                "2026-12-01",
            )
            .is_none());
        let id = data
            .add_billing_adjustment(
                "Ava Blake",
                BillingAdjustmentKind::Credit,
                2550,
                "Rained-out class",
                "2026-12-01",
            )
            .expect("a named account and a real amount are accepted");
        assert_eq!(data.billing_adjustments[0].signed_label(), "-$25.50");
        assert!(!data.billing_adjustments[0].handled);
        assert!(data.toggle_billing_adjustment(&id));
        assert!(data.billing_adjustments[0].handled);
        assert!(!data.toggle_billing_adjustment("missing"));
    }

    #[test]
    fn department_records_survive_a_backup_round_trip() {
        let mut data = seed();
        data.route_department_item(
            Department::Billing,
            "Refund for Ava",
            "The card was charged twice",
            "Front desk",
            "2026-12-01",
        );
        data.add_safety_incident(
            "2026-12-01",
            "16:10",
            "Mat 2",
            "Slipped on a wet spot",
            IncidentSeverity::High,
            "Ava Blake",
            "Coach Riley",
        );
        data.set_safety_flag(
            "Ava Blake",
            SafetyFlagKind::ReturnToPlay,
            "Cleared for light training",
            true,
        );
        let credit = data
            .add_billing_adjustment(
                "Ava Blake",
                BillingAdjustmentKind::Credit,
                2550,
                "Rained-out class",
                "2026-12-01",
            )
            .expect("billing note");
        assert!(data.toggle_billing_adjustment(&credit));
        let coach_id = data.coaches[0].id.clone();
        assert!(data.set_team_program(&coach_id, TeamProgram::Girls));

        let dir = std::env::temp_dir().join(format!(
            "firstserve-departments-check-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("backup.json");
        write_backup(&data, &path).expect("the backup is written");
        let back = read_backup(&path).expect("the backup reads back");
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(
            serde_json::to_value(&data).unwrap(),
            serde_json::to_value(&back).unwrap(),
            "department notes, safety records, credits and team programs all survive"
        );
        assert_eq!(back.department_items.len(), 1);
        assert_eq!(back.safety_incidents[0].severity, IncidentSeverity::High);
        assert!(back.safety_flags[0].active);
        assert!(back.billing_adjustments[0].handled);
        assert_eq!(back.team_program_for(&coach_id), TeamProgram::Girls);
    }

    #[test]
    fn an_old_email_setup_opens_on_gmail_and_keeps_its_server_details() {
        // A saved desk from before the hand-off choices has no handoff or
        // reply_to keys. It must still open, choose Gmail, and keep every SMTP
        // field the coach already typed.
        let old = r#"{"enabled":true,"host":"smtp.example.com","port":465,
            "username":"me@example.com","password":"secret","from":"me@example.com",
            "ssl":true}"#;
        let settings: EmailSettings = serde_json::from_str(old).expect("old settings load");
        assert_eq!(settings.handoff, EmailHandoffMode::GmailCompose);
        assert!(settings.reply_to.is_empty());
        assert_eq!(settings.host, "smtp.example.com");
        assert_eq!(settings.port, 465);
        assert!(settings.ssl);

        let mut edited = settings.clone();
        edited.handoff = EmailHandoffMode::Smtp;
        edited.reply_to = "billing@example.com".into();
        let text = serde_json::to_string(&edited).unwrap();
        let back: EmailSettings = serde_json::from_str(&text).unwrap();
        assert_eq!(back.handoff, EmailHandoffMode::Smtp);
        assert_eq!(back.reply_to, "billing@example.com");
        assert!(back.is_configured(), "server details survive the round trip");
    }

    #[test]
    fn brand_defaults_to_the_original_clean_theme_and_old_files_open() {
        let brand = BrandConfig::default();
        assert_eq!(brand.gym_name, "FirstServe");
        assert_eq!(brand.theme_mode, ThemeMode::Light);
        assert_eq!(brand.primary_color, default_brand_primary());
        assert_eq!(brand.accent_color, default_brand_accent());
        assert!(brand.apply_to_walls);
        assert!(brand.apply_to_qr_and_prints);

        // A desk saved before branding has no brand key at all.
        let empty: BrandConfig = serde_json::from_str("{}").expect("an empty brand loads");
        assert_eq!(empty, BrandConfig::default());
        let mut old_desk: AppData = serde_json::from_str("{}").expect("an empty desk loads");
        assert_eq!(old_desk.brand, BrandConfig::default());
        old_desk.brand.gym_name = "Northside Gym".into();
        let text = serde_json::to_string(&old_desk.brand).unwrap();
        let back: BrandConfig = serde_json::from_str(&text).unwrap();
        assert_eq!(back.gym_name, "Northside Gym");
        assert_eq!(back, old_desk.brand);
    }

    #[test]
    fn every_brand_preset_has_readable_button_text() {
        // White or near-black, whichever wins, must pass WCAG body-text
        // contrast on every shipped colour and on the two extremes.
        let mut colours: Vec<[u8; 3]> = vec![[0, 0, 0], [255, 255, 255], [128, 128, 128]];
        for preset in BRAND_PRESETS.iter() {
            colours.push(preset.primary);
            colours.push(preset.accent);
        }
        for rgb in colours {
            let fg = readable_on(rgb);
            let ratio = contrast_ratio(rgb, fg);
            assert!(
                ratio >= 4.5,
                "{} on {} only reaches {:.2}:1",
                brand_hex(fg),
                brand_hex(rgb),
                ratio
            );
        }
    }

    #[test]
    fn brand_hex_accepts_short_and_long_forms_and_refuses_half_typed_values() {
        assert_eq!(parse_brand_hex("#1E5C45"), Some([30, 92, 69]));
        assert_eq!(parse_brand_hex("1e5c45"), Some([30, 92, 69]));
        assert_eq!(parse_brand_hex("#abc"), Some([170, 187, 204]));
        assert_eq!(parse_brand_hex("#12"), None);
        assert_eq!(parse_brand_hex("not a colour"), None);
        assert_eq!(brand_hex([30, 92, 69]), "#1E5C45");
        assert_eq!(parse_brand_hex(&brand_hex([226, 122, 38])), Some([226, 122, 38]));
    }

    #[test]
    fn wall_and_web_switches_fall_back_to_the_clean_brand() {
        let mut brand = BrandConfig::default();
        brand.gym_name = "Northside".into();
        brand.primary_color = [126, 42, 52];
        brand.apply_to_walls = false;
        brand.apply_to_qr_and_prints = false;
        assert_eq!(brand.for_walls(), BrandConfig::default());
        assert_eq!(brand.for_web(), BrandConfig::default());
        brand.apply_to_walls = true;
        brand.apply_to_qr_and_prints = true;
        assert_eq!(brand.for_walls().gym_name, "Northside");
        assert_eq!(brand.for_web().primary_color, [126, 42, 52]);
    }

    #[test]
    fn a_blank_gym_name_still_has_initials_for_the_logo_placeholder() {
        let mut brand = BrandConfig::default();
        brand.gym_name = "   ".into();
        assert_eq!(brand.display_name(), "FirstServe");
        assert_eq!(brand.initials(), "F");
        brand.gym_name = "Northside Volleyball".into();
        assert_eq!(brand.initials(), "NV");
    }

    #[test]
    fn the_desk_checklist_starts_fresh_each_day_and_keeps_ticks() {
        let mut data = AppData::default();
        assert!(data.ensure_checklist("2026-12-15"));
        assert_eq!(data.checklist_items.len(), DESK_CHECKLIST_TEMPLATE.len());
        assert!(data.checklist_items.iter().any(|item| item.stage == "Open"));
        assert!(data.checklist_items.iter().any(|item| item.stage == "Close"));

        // The same day keeps its ticks and does not reset on every frame.
        assert!(!data.ensure_checklist("2026-12-15"));
        data.checklist_items[0].done = true;
        assert!(!data.ensure_checklist("2026-12-15"));
        assert_eq!(data.checklist_progress(), (1, DESK_CHECKLIST_TEMPLATE.len()));

        // A new morning starts a clean routine.
        assert!(data.ensure_checklist("2026-12-16"));
        assert_eq!(data.checklist_progress(), (0, DESK_CHECKLIST_TEMPLATE.len()));
        assert_eq!(data.checklist_date, "2026-12-16");
    }

    #[test]
    fn the_waitlist_moves_a_child_onto_the_roster_only_once() {
        let mut data = AppData::default();
        data.busy_rules.push(BusyRule {
            id: "class-tiny".into(),
            location: "Main gym".into(),
            zone: String::new(),
            start: 10 * 60,
            end: 11 * 60,
            days: vec![1],
            label: "Tiny Tumblers".into(),
            tint: 0,
            coach_id: String::new(),
            calendar_year: String::new(),
            kind: BusyKind::Class,
            roster: vec![ClassStudent {
                id: "student-one".into(),
                name: "Ava Blake".into(),
                note: String::new(),
                emergency_contact: None,
                waiver_signed: true,
            }],
            sessions: Vec::new(),
            assigned_coaches: Vec::new(),
            capacity_override: Some(1),
            allow_over_capacity: false,
            capacity_note: String::new(),
        });
        let row = data.new_id("wait-");
        data.waitlist.push(WaitlistEntry {
            id: row.clone(),
            class_id: "class-tiny".into(),
            child: "Nora Patel".into(),
            guardian: "Asha Patel".into(),
            phone: "555-0112".into(),
            note: "Prefers Tuesday".into(),
            added: "2026-12-15".into(),
            offered: false,
        });
        let message = data.promote_waitlist(&row).expect("the move works");
        assert!(message.contains("above the usual size"));
        assert_eq!(data.busy_rules[0].roster.len(), 2);
        assert_eq!(data.busy_rules[0].roster[1].name, "Nora Patel");
        assert_eq!(
            data.busy_rules[0].roster[1].emergency_contact.as_deref(),
            Some("Asha Patel 555-0112")
        );
        assert!(data.waitlist.is_empty());
        assert!(data.promote_waitlist(&row).is_err());

        // A second row for the same child is cleared, never duplicated.
        let duplicate = data.new_id("wait-");
        data.waitlist.push(WaitlistEntry {
            id: duplicate.clone(),
            class_id: "class-tiny".into(),
            child: "Nora Patel".into(),
            ..Default::default()
        });
        let message = data
            .promote_waitlist(&duplicate)
            .expect("a duplicate is still cleared");
        assert!(message.contains("already on"));
        assert_eq!(data.busy_rules[0].roster.len(), 2);
    }

    #[test]
    fn party_balance_and_lost_and_found_load_on_an_old_desk() {
        // An empty file is an older desk: the new areas simply start empty.
        let mut old: AppData = serde_json::from_str("{}").expect("an empty desk loads");
        assert!(old.parties.is_empty());
        assert!(old.waitlist.is_empty());
        assert!(old.lost_items.is_empty());
        old.ensure_checklist("2026-12-15");
        assert_eq!(old.checklist_items.len(), DESK_CHECKLIST_TEMPLATE.len());

        let mut party = PartyBooking {
            date: "2026-12-15".into(),
            start_min: 16 * 60,
            end_min: 18 * 60,
            total_cents: 30000,
            deposit_cents: 10000,
            deposit_paid: true,
            ..Default::default()
        };
        assert_eq!(party.balance_cents(), 20000);
        party.deposit_paid = false;
        assert_eq!(party.balance_cents(), 30000);
        party.deposit_paid = true;
        party.paid_in_full = true;
        assert_eq!(party.balance_cents(), 0);
        assert_eq!(party.time_label(), "4 PM – 6 PM");
        assert!(party.is_past("2026-12-16"));
        assert!(!party.is_past("2026-12-15"));

        let text = serde_json::to_string(&old).unwrap();
        let back: AppData = serde_json::from_str(&text).unwrap();
        assert_eq!(back.checklist_items.len(), DESK_CHECKLIST_TEMPLATE.len());
        assert_eq!(LostStatus::default(), LostStatus::Holding);
    }

    #[test]
    fn cancelling_a_lesson_keeps_a_log_and_respects_the_family_cutoff() {
        let mut data = seed();
        let booking = data.bookings.first().cloned().expect("seed has a booking");
        let slot_id = booking.slot_id.clone();
        // Put the lesson two hours from now so both the cutoff and the "late"
        // flag can be checked without depending on the seeded calendar.
        let soon = Local::now() + Duration::hours(2);
        if let Some(slot) = data.slots.iter_mut().find(|s| s.id == slot_id) {
            slot.date = date_key(soon.date_naive());
            slot.start = soon.hour() * 60 + soon.minute();
        }
        data.cancel_cutoff_hours = 24;
        assert!(
            data.parent_cancel_blocked(&booking),
            "two hours out is inside a 24-hour cutoff"
        );
        data.cancel_cutoff_hours = 0;
        assert!(
            !data.parent_cancel_blocked(&booking),
            "zero hours means the family may always cancel"
        );

        let entry = data
            .cancel_booking_logged(&booking.id, CancelledBy::Parent, "  Travel  ")
            .expect("a real booking is logged");
        assert_eq!(entry.parent, booking.parent);
        assert_eq!(entry.by, CancelledBy::Parent);
        assert!(entry.late, "a lesson two hours away is a late cancellation");
        assert_eq!(entry.reason, "Travel");
        assert!(data.booking(&booking.id).is_none());
        assert!(data.slot(&slot_id).unwrap().booking.is_none());
        assert_eq!(data.cancellations.len(), 1);
        assert!(
            data.cancel_booking_logged("missing", CancelledBy::Coach, "")
                .is_none(),
            "a missing booking cannot leave a blank log row"
        );

        // An older desk has no log and keeps the old any-time rule.
        let old: AppData = serde_json::from_str("{}").expect("old file loads");
        assert!(old.cancellations.is_empty());
        assert_eq!(old.cancel_cutoff_hours, 0);

        // The log survives a save and reload.
        let text = serde_json::to_string(&data).unwrap();
        let back: AppData = serde_json::from_str(&text).expect("saved desk opens");
        assert_eq!(back.cancellations.len(), 1);
        assert_eq!(back.cancellations[0].reason, "Travel");
        assert_eq!(back.cancel_cutoff_label(), "any time");
    }

    #[test]
    fn the_family_move_link_closes_with_the_cancel_cutoff() {
        let mut data = seed();
        let booking = data.bookings.first().cloned().expect("seed has a booking");
        let slot_id = booking.slot_id.clone();
        let soon = Local::now() + Duration::hours(2);
        if let Some(slot) = data.slots.iter_mut().find(|s| s.id == slot_id) {
            slot.date = date_key(soon.date_naive());
            slot.start = soon.hour() * 60 + soon.minute();
        }
        data.cancel_cutoff_hours = 24;
        assert!(
            data.parent_move_blocked(&booking),
            "inside the cutoff the family moves by phone, not online"
        );
        // The coach still moves it from the desk.
        let open = data
            .slots
            .iter()
            .find(|s| s.booking.is_none() && s.coach_id == booking.coach_id)
            .map(|s| s.id.clone());
        if let Some(open) = open {
            assert!(data.reschedule_booking(&booking.id, &open));
        }
        data.cancel_cutoff_hours = 0;
        let moved = data.booking(&booking.id).cloned().unwrap();
        assert!(
            !data.parent_move_blocked(&moved),
            "any time means the family may move online too"
        );
    }

    #[test]
    fn tomorrow_reminders_list_accepted_lessons_and_remember_the_send() {
        let mut data = seed();
        let day = date_key(today() + Duration::days(1));
        assert_eq!(
            data.seed_reminder_lessons(&day),
            3,
            "the check desk gets three families"
        );
        let lessons = data.confirmed_lessons_on(&day);
        assert_eq!(lessons.len(), 3);
        assert_eq!(lessons[0].1.start, 9 * 60, "soonest first");
        assert!(
            lessons.iter().any(|(booking, _)| booking.is_reminded()),
            "one family starts reminded so both states show"
        );
        let next = lessons
            .iter()
            .find(|(booking, _)| !booking.is_reminded())
            .map(|(booking, _)| booking.id.clone())
            .expect("a family still to remind");
        assert!(data.mark_reminded(&next, "2026-12-15"));
        let text = serde_json::to_string(&data).expect("the desk saves");
        let back: AppData = serde_json::from_str(&text).expect("the saved desk opens");
        let saved = back.booking(&next).expect("the lesson is still there");
        assert_eq!(saved.reminded, "2026-12-15");
        assert_eq!(saved.reminded_day(), parse_date("2026-12-15"));
        let mut reopened = back;
        assert!(reopened.clear_reminded(&next));
        assert!(!reopened.booking(&next).unwrap().is_reminded());
        assert!(
            !reopened.mark_reminded("missing-booking", "2026-12-15"),
            "a stale card cannot mark a dead lesson"
        );
        let old: Booking = serde_json::from_str(
            r#"{"id":"b1","slot_id":"s1","coach_id":"c1","parent":"P"}"#,
        )
        .expect("an older lesson still opens");
        assert!(!old.is_reminded(), "an older desk was never reminded");
    }

    #[test]
    fn a_moved_lesson_asks_for_a_new_reminder() {
        let mut data = seed();
        let coach_id = data.coaches[0].id.clone();
        let day = date_key(today() + Duration::days(2));
        let id = data
            .add_manual_booking(
                &coach_id,
                &day,
                13 * 60,
                60,
                4500,
                "Test Parent",
                "Sam",
                "555-0100",
                "sam@example.com",
                false,
            )
            .expect("the lesson is added");
        assert!(data.mark_reminded(&id, &date_key(today())));
        assert!(data.booking(&id).unwrap().is_reminded());
        let target = data.new_id("s");
        data.slots.push(Slot {
            id: target.clone(),
            coach_id: coach_id.clone(),
            date: day,
            start: 15 * 60,
            duration: 60,
            price_cents: 4500,
            location: "Riverside Gym".into(),
            notes: String::new(),
            booking: None,
            auto: false,
        });
        assert!(data.reschedule_booking(&id, &target));
        let moved = data.booking(&id).unwrap();
        assert!(
            !moved.is_reminded(),
            "the family was reminded about the old day"
        );
        assert!(moved.is_pending(), "the coach sees the new time");
    }

    #[test]
    fn a_coach_pages_the_desk_and_the_desk_answers_back() {
        let mut data = seed();
        let coach_id = data.coaches.first().unwrap().id.clone();
        assert!(
            data.pager_page_desk(&coach_id, "   ").is_none(),
            "a blank page is refused"
        );
        let first = data
            .pager_page_desk(&coach_id, "Need you at my court")
            .expect("a real coach can page the desk");
        assert_eq!(data.pager_new_count(), 1, "the desk counts it as waiting");
        let second = data
            .pager_page_desk(&coach_id, "A parent is asking for me")
            .expect("a second page updates the open one");
        assert_eq!(first, second, "no duplicate rows for one coach");
        let page = data
            .pager_pages_from_coaches()
            .into_iter()
            .next()
            .expect("the desk sees the page");
        assert_eq!(page.kind, "coach_page");
        assert_eq!(page.from, "coach");
        assert_eq!(page.note, "A parent is asking for me");
        assert_eq!(page.parent, data.coach_name(&coach_id));

        assert!(data.pager_reply(&first, "On my way", "desk"));
        let answered = data
            .pager_pages_from_coaches()
            .into_iter()
            .next()
            .unwrap();
        assert_eq!(answered.reply, "On my way");
        assert_eq!(answered.status, "answered");
        assert_eq!(data.pager_new_count(), 0, "answered pages stop chirping");

        // One-tap calling in both directions.
        let ring = data.pager_call(&coach_id, "coach").expect("a coach can ring");
        assert_eq!(data.pager_ringing_at_desk().unwrap().id, ring);
        assert_eq!(data.pager_new_count(), 1, "a ring needs the desk too");
        // The desk picks up the coach's call and closes the ring.
        assert!(data.pager_reply(&ring, "Calling you now", "desk"));
        assert!(data.pager_done(&ring));
        assert!(data.pager_ringing_at_desk().is_none());
        assert_eq!(data.pager_new_count(), 0);

        // The desk rings a coach and the coach answers from their phone.
        let desk_ring = data.pager_call(&coach_id, "desk").unwrap();
        assert_eq!(
            data.pager_ringing_for_coach(&coach_id).unwrap().id,
            desk_ring
        );
        assert!(
            data.pager_coach_ring_reply(&desk_ring, &coach_id, "Coming now"),
            "the coach answers the desk's ring"
        );
        assert!(data.pager_ringing_for_coach(&coach_id).is_none());
        assert_eq!(
            data.pager_new_count(),
            0,
            "a desk ring does not chirp at the desk itself"
        );

        // The call link only opens when it looks like a number or a link.
        assert!(data.pager.clean_call_link().is_none());
        data.pager.call_link = "  +1 (555) 123-4567 ".into();
        assert_eq!(
            data.pager.clean_call_link().as_deref(),
            Some("tel:+1 (555) 123-4567")
        );
        data.pager.call_link = "https://meet.example.com/desk".into();
        assert_eq!(
            data.pager.clean_call_link().as_deref(),
            Some("https://meet.example.com/desk")
        );
        data.pager.call_link = "not a number".into();
        assert!(data.pager.clean_call_link().is_none());

        // An older desk has no call link and no coach pages.
        let old: AppData = serde_json::from_str("{}").expect("older desk loads");
        assert!(old.pager.clean_call_link().is_none());
        assert!(old.pager_calls.is_empty());

        // Everything survives a save and reload.
        let text = serde_json::to_string(&data).unwrap();
        let back: AppData = serde_json::from_str(&text).expect("saved desk opens");
        assert_eq!(back.pager_calls.len(), data.pager_calls.len());
        assert_eq!(back.pager.call_link, "not a number");
    }

    #[test]
    fn a_gym_can_write_its_own_opening_and_closing_jobs() {
        let mut data = seed();
        assert!(!data.has_own_checklist(), "a fresh desk uses the starter");
        let day = "2026-12-15";
        data.reset_checklist(day);
        assert_eq!(data.checklist_items.len(), DESK_CHECKLIST_TEMPLATE.len());

        data.start_checklist_from_template();
        assert!(data.has_own_checklist());
        assert_eq!(data.checklist_template.len(), DESK_CHECKLIST_TEMPLATE.len());
        assert!(data.add_checklist_job("Open", "Unlock the equipment shed"));
        assert!(data.add_checklist_job("Close", "  Wipe the whiteboard  "));
        assert!(!data.add_checklist_job("Open", "   "), "blank is refused");
        assert!(!data.add_checklist_job("Open", ""), "blank is refused");
        let added = data
            .checklist_template
            .iter()
            .find(|item| item.label == "Wipe the whiteboard")
            .expect("the typed job is trimmed and kept");
        assert_eq!(added.stage, "Close");
        let added_id = added.id.clone();
        data.reset_checklist(day);
        assert!(data
            .checklist_items
            .iter()
            .any(|item| item.label == "Unlock the equipment shed"));
        assert_eq!(
            data.checklist_items.iter().filter(|i| i.stage == "Close").count(),
            data.checklist_template
                .iter()
                .filter(|i| i.stage == "Close")
                .count()
        );

        assert!(data.remove_checklist_job(&added_id));
        assert!(!data.remove_checklist_job("missing"));
        data.reset_checklist(day);
        assert!(!data
            .checklist_items
            .iter()
            .any(|item| item.label == "Wipe the whiteboard"));

        // The gym's list and the day's ticks survive a reload; an older desk
        // still opens on the starter list.
        let text = serde_json::to_string(&data).unwrap();
        let back: AppData = serde_json::from_str(&text).expect("saved desk opens");
        assert!(back.has_own_checklist());
        assert_eq!(back.checklist_date, day);
        let old: AppData = serde_json::from_str("{}").expect("older desk loads");
        assert!(!old.has_own_checklist());
        let mut old = old;
        old.reset_checklist(day);
        assert_eq!(old.checklist_items.len(), DESK_CHECKLIST_TEMPLATE.len());
    }

    #[test]
    fn radio_calls_keep_one_alert_per_lesson_and_survive_reload() {
        let mut data = seed();
        let booking = data.bookings.first().cloned().expect("seed has a booking");
        assert_eq!(data.pager_new_count(), 0);

        let first = data
            .pager_on_way(&booking.id, "  Running 10 min late ")
            .expect("a real lesson can call");
        let second = data
            .pager_on_way(&booking.id, "Here now")
            .expect("a second tap updates");
        assert_eq!(first, second, "one open alert per lesson, not a duplicate");
        assert_eq!(data.pager_calls.len(), 1);
        assert_eq!(data.pager_new_count(), 1);
        let call = data.pager_latest_on_way(&booking.id).unwrap();
        assert_eq!(call.note, "Here now");
        assert_eq!(call.parent, booking.parent);
        assert_eq!(call.status, "new");

        assert!(data.pager_reply(&first, "Meet me at the front desk", "desk"));
        let call = data.pager_latest_on_way(&booking.id).unwrap();
        assert_eq!(call.status, "answered");
        assert_eq!(call.reply, "Meet me at the front desk");
        assert_eq!(call.replied_by, "desk");
        assert_eq!(data.pager_new_count(), 0);
        assert!(data.pager_done(&first));
        assert_eq!(
            data.pager_latest_on_way(&booking.id).unwrap().status,
            "done"
        );

        // An older desk has no radio history and gets the gentle defaults.
        let old: AppData = serde_json::from_str("{}").expect("older desk loads");
        assert!(old.pager_calls.is_empty());
        assert_eq!(old.pager.desk_sound, PagerSound::Chirp);
        assert!(old.pager.phone_vibrate);

        let text = serde_json::to_string(&data).unwrap();
        let back: AppData = serde_json::from_str(&text).expect("saved desk opens");
        assert_eq!(back.pager_calls.len(), 1);
        assert_eq!(
            back.pager_latest_on_way(&booking.id).unwrap().reply,
            "Meet me at the front desk"
        );
    }

    #[test]
    fn desk_pages_wait_on_the_coach_and_answers_come_back() {
        let mut data = seed();
        let coach_id = data.coaches.first().unwrap().id.clone();
        assert!(
            data.pager_page_coach(&coach_id, "   ").is_none(),
            "a blank page is refused"
        );
        let page = data
            .pager_page_coach(&coach_id, "Front desk needs you")
            .expect("a real coach can be paged");
        assert_eq!(data.pager_pages_for_coach(&coach_id).len(), 1);
        assert!(!data.pager_coach_reply("missing", &coach_id, "Coming now"));
        assert!(data.pager_coach_reply(&page, &coach_id, "Coming now"));
        assert!(
            data.pager_pages_for_coach(&coach_id).is_empty(),
            "an answered page closes"
        );
        let reply = data
            .pager_calls
            .iter()
            .rev()
            .find(|call| call.kind == "coach_reply")
            .expect("the answer is kept");
        assert_eq!(reply.note, "Coming now");
        assert_eq!(reply.parent, data.coach_name(&coach_id));
        assert_eq!(reply.status, "done");
        let page = data.pager_calls.iter().find(|call| call.id == page).unwrap();
        assert_eq!(page.status, "answered");
        assert_eq!(page.replied_by, "coach");
    }
}
