use crate::model::*;
use lettre::message::header::ContentType;
use lettre::message::{Attachment, Mailbox, MultiPart, SinglePart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::client::{Tls, TlsParameters};
use lettre::{Message, SmtpTransport, Transport};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The longest mailto/Gmail link we will try to open. Anything longer is
/// copied to the clipboard instead, because browsers and mail apps quietly
/// cut off long links.
const LONG_LINK_LIMIT: usize = 1_800;

/// Send one plain-text email through the coach's own mail account.
pub fn send(settings: &EmailSettings, to: &str, subject: &str, body: &str) -> Result<(), String> {
    let email = build_message(settings, to, subject, body, &[])?;
    send_built(settings, &email)
}

fn build_message(
    settings: &EmailSettings,
    to: &str,
    subject: &str,
    body: &str,
    attachments: &[PathBuf],
) -> Result<Message, String> {
    let from: Mailbox = settings
        .from
        .trim()
        .parse()
        .map_err(|err| format!("From address: {}", err))?;
    let to: Mailbox = to
        .trim()
        .parse()
        .map_err(|err| format!("Recipient email: {}", err))?;
    let mut builder = Message::builder()
        .from(from)
        .to(to)
        .subject(subject);
    if let Ok(reply_to) = settings.reply_to.trim().parse::<Mailbox>() {
        builder = builder.reply_to(reply_to);
    }
    if attachments.is_empty() {
        return builder
            .header(ContentType::TEXT_PLAIN)
            .body(body.to_string())
            .map_err(|err| err.to_string());
    }

    let mut mixed = MultiPart::mixed().multipart(
        MultiPart::alternative().singlepart(SinglePart::plain(body.to_string())),
    );
    for path in attachments {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "attachment".to_string());
        let bytes = std::fs::read(path)
            .map_err(|err| format!("Could not read {}: {}", name, err))?;
        let kind = ContentType::parse(mime_for(path))
            .unwrap_or_else(|_| ContentType::parse("application/octet-stream").unwrap());
        mixed = mixed.singlepart(Attachment::new(name).body(bytes, kind));
    }
    builder.multipart(mixed).map_err(|err| err.to_string())
}

fn send_built(settings: &EmailSettings, email: &Message) -> Result<(), String> {
    let host = settings.host.trim().to_string();
    let tls = TlsParameters::new(host.clone()).map_err(|err| format!("Secure connection: {}", err))?;
    let mut builder = SmtpTransport::builder_dangerous(host)
        .port(settings.port)
        .timeout(Some(Duration::from_secs(20)))
        .tls(if settings.ssl {
            Tls::Wrapper(tls)
        } else {
            Tls::Required(tls)
        });
    if !settings.username.trim().is_empty() {
        builder = builder.credentials(Credentials::new(
            settings.username.trim().to_string(),
            settings.password.clone(),
        ));
    }
    builder.build().send(email).map_err(|err| err.to_string())?;
    Ok(())
}

/// A one-line description of how the chosen hand-off went, for the toast.
pub fn deliver(
    settings: &EmailSettings,
    to: &str,
    cc: &str,
    subject: &str,
    body: &str,
    attachments: &[PathBuf],
    copy_to_clipboard: &mut dyn FnMut(&str),
) -> Result<String, String> {
    let to = to.trim();
    if to.is_empty() {
        return Err("Add an email address first".to_string());
    }
    match settings.handoff {
        EmailHandoffMode::Smtp => {
            let email = build_message(settings, to, subject, body, attachments)?;
            send_built(settings, &email)?;
            Ok("Email sent".to_string())
        }
        EmailHandoffMode::GmailCompose => {
            let link = gmail_link(to, cc, subject, body);
            if attachments.is_empty() && link.len() <= LONG_LINK_LIMIT {
                webbrowser::open(&link)
                    .map_err(|err| format!("Could not open the browser: {}", err))?;
                Ok("Gmail opened with the message filled in".to_string())
            } else {
                copy_to_clipboard(&paste_text(to, cc, subject, body, attachments));
                Ok(fallback_note(attachments))
            }
        }
        EmailHandoffMode::MailApp => {
            let link = mailto_link(to, cc, subject, body);
            if attachments.is_empty() && link.len() <= LONG_LINK_LIMIT {
                webbrowser::open(&link)
                    .map_err(|err| format!("Could not open the mail app: {}", err))?;
                Ok("Your mail app opened with the message filled in".to_string())
            } else {
                copy_to_clipboard(&paste_text(to, cc, subject, body, attachments));
                Ok(fallback_note(attachments))
            }
        }
        EmailHandoffMode::EmlDraft => {
            let path = write_eml(settings, to, cc, subject, body, attachments)?;
            webbrowser::open(path.to_string_lossy().as_ref())
                .map_err(|err| format!("Could not open the draft: {}", err))?;
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "FirstServe draft".to_string());
            Ok(format!("Draft {} opened in your mail app", name))
        }
        EmailHandoffMode::Clipboard => {
            copy_to_clipboard(&paste_text(to, cc, subject, body, attachments));
            Ok("Message copied - paste it into any email".to_string())
        }
    }
}

fn fallback_note(attachments: &[PathBuf]) -> String {
    if let Some(first) = attachments.first() {
        let folder = first
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        if folder.is_empty() {
            "Message copied. Attach the file named below.".to_string()
        } else {
            format!("Message copied. Attach the file from {}", folder)
        }
    } else {
        "Message copied - paste it into your email".to_string()
    }
}

/// The whole message as plain text for a webmail paste box, including any
/// attachment names so nothing is silently lost.
pub fn paste_text(
    to: &str,
    cc: &str,
    subject: &str,
    body: &str,
    attachments: &[PathBuf],
) -> String {
    let mut text = format!("To: {}\n", to.trim());
    if !cc.trim().is_empty() {
        text.push_str(&format!("Cc: {}\n", cc.trim()));
    }
    text.push_str(&format!("Subject: {}\n\n{}\n", subject.trim(), body.trim_end()));
    if !attachments.is_empty() {
        text.push_str("\nAttach these files:\n");
        for path in attachments {
            text.push_str(&format!("- {}\n", path.to_string_lossy()));
        }
    }
    text
}

/// A Gmail web compose window, already addressed, with no Google sign-in
/// setup in the app. Gmail itself uses whichever account the browser is in.
pub fn gmail_link(to: &str, cc: &str, subject: &str, body: &str) -> String {
    let mut link = format!(
        "https://mail.google.com/mail/?view=cm&fs=1&to={}&su={}&body={}",
        url_encode(to.trim()),
        url_encode(subject),
        url_encode(body)
    );
    if !cc.trim().is_empty() {
        link.push_str(&format!("&cc={}", url_encode(cc.trim())));
    }
    link
}

pub fn mailto_link(to: &str, cc: &str, subject: &str, body: &str) -> String {
    let mut link = format!(
        "mailto:{}?subject={}&body={}",
        url_encode(to.trim()),
        url_encode(subject),
        url_encode(body)
    );
    if !cc.trim().is_empty() {
        link.push_str(&format!("&cc={}", url_encode(cc.trim())));
    }
    link
}

/// Write a standard `.eml` draft that desktop mail apps open as an editable
/// message with the files already attached.
pub fn write_eml(
    settings: &EmailSettings,
    to: &str,
    cc: &str,
    subject: &str,
    body: &str,
    attachments: &[PathBuf],
) -> Result<PathBuf, String> {
    let folder = draft_folder();
    std::fs::create_dir_all(&folder)
        .map_err(|err| format!("Could not make the draft folder: {}", err))?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let path = folder.join(format!("FirstServe-{}-{}.eml", stamp, safe_name(subject)));
    let mut text = String::new();
    let from = if settings.from.trim().is_empty() {
        "FirstServe <firstserve@localhost>".to_string()
    } else {
        header_value(&settings.from)
    };
    text.push_str(&format!("From: {}\n", from));
    text.push_str(&format!("To: {}\n", header_value(to)));
    if !cc.trim().is_empty() {
        text.push_str(&format!("Cc: {}\n", header_value(cc)));
    }
    if !settings.reply_to.trim().is_empty() {
        text.push_str(&format!("Reply-To: {}\n", header_value(&settings.reply_to)));
    }
    text.push_str(&format!("Subject: {}\n", header_value(subject)));
    text.push_str("X-Unsent: 1\n");
    text.push_str("MIME-Version: 1.0\n");
    let boundary = format!("FirstServe-{}", stamp);
    if attachments.is_empty() {
        text.push_str("Content-Type: text/plain; charset=utf-8\n");
        text.push_str("Content-Transfer-Encoding: 8bit\n\n");
        text.push_str(body);
        text.push('\n');
    } else {
        text.push_str(&format!(
            "Content-Type: multipart/mixed; boundary=\"{}\"\n\n",
            boundary
        ));
        text.push_str(&format!("--{}\n", boundary));
        text.push_str("Content-Type: text/plain; charset=utf-8\n");
        text.push_str("Content-Transfer-Encoding: 8bit\n\n");
        text.push_str(body);
        text.push_str("\n\n");
        for file in attachments {
            let name = file
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "attachment".to_string());
            let bytes = std::fs::read(file)
                .map_err(|err| format!("Could not read {}: {}", name, err))?;
            text.push_str(&format!("--{}\n", boundary));
            text.push_str(&format!("Content-Type: {}; name=\"{}\"\n", mime_for(file), name));
            text.push_str(&format!(
                "Content-Disposition: attachment; filename=\"{}\"\n",
                name
            ));
            text.push_str("Content-Transfer-Encoding: base64\n\n");
            let encoded = base64(&bytes);
            for line in encoded.as_bytes().chunks(76) {
                text.push_str(std::str::from_utf8(line).unwrap_or(""));
                text.push('\n');
            }
        }
        text.push_str(&format!("--{}--\n", boundary));
    }
    std::fs::write(&path, text).map_err(|err| format!("Could not write the draft: {}", err))?;
    Ok(path)
}

pub fn draft_folder() -> PathBuf {
    std::env::temp_dir().join("FirstServe drafts")
}

fn safe_name(text: &str) -> String {
    let mut out = String::new();
    for ch in text.chars().take(40) {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
        } else if (ch == ' ' || ch == '-' || ch == '_') && !out.ends_with('-') {
            out.push('-');
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "message".to_string()
    } else {
        trimmed
    }
}

fn header_value(text: &str) -> String {
    text.replace(['\r', '\n'], " ").trim().to_string()
}

fn mime_for(path: &Path) -> &'static str {
    match path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default()
        .as_str()
    {
        "pdf" => "application/pdf",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "csv" => "text/csv",
        _ => "application/octet-stream",
    }
}

fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

pub fn url_encode(input: &str) -> String {
    let mut out = String::new();
    for b in input.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char)
            }
            b' ' => out.push_str("%20"),
            b'\n' => out.push_str("%0A"),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

pub fn compose(data: &AppData, booking: &Booking) -> (String, String) {
    let slot = data.slot(&booking.slot_id);
    let coach = data.coach(&booking.coach_id);
    let when = slot
        .map(|s| {
            format!(
                "{}, {} - {}",
                parse_date(&s.date)
                    .map(fmt_day_long)
                    .unwrap_or_else(|| s.date.clone()),
                fmt_time(s.start),
                fmt_time(s.start + s.duration)
            )
        })
        .unwrap_or_else(|| "a lesson time".to_string());

    let subject = format!(
        "New lesson booked: {} on {}",
        booking.parent,
        slot.map(|s| fmt_day_short(parse_date(&s.date).unwrap_or(today())))
            .unwrap_or_else(|| "your schedule".to_string())
    );

    let mut body = String::new();
    body.push_str("A parent just booked a private lesson.\n\n");
    body.push_str(&format!("When: {}\n", when));
    if let Some(slot) = slot {
        if !slot.location.is_empty() {
            body.push_str(&format!("Where: {}\n", slot.location));
        }
        if slot.price_cents > 0 {
            body.push_str(&format!("Lesson fee: {}\n", fmt_money(slot.price_cents)));
        }
    }
    if booking.gym_fee_cents > 0 {
        let gym_name = data
            .gym_for_coach(&booking.coach_id)
            .map(|g| g.name.clone())
            .unwrap_or_else(|| "Gym".to_string());
        body.push_str(&format!(
            "{} gym fee: {} (paid to the gym)\n",
            gym_name,
            fmt_money(booking.gym_fee_cents)
        ));
    }
    if let Some(coach) = coach {
        body.push_str(&format!("Coach: {}\n", coach.name));
    }
    body.push_str(&format!("Parent: {}\n", booking.parent));
    if !booking.child.is_empty() {
        body.push_str(&format!("Player: {}\n", booking.child));
    }
    if !booking.phone.is_empty() {
        body.push_str(&format!("Phone: {}\n", booking.phone));
    }
    if !booking.email.is_empty() {
        body.push_str(&format!("Email: {}\n", booking.email));
    }
    if !booking.note.is_empty() {
        body.push_str(&format!("\nParent's note:\n{}\n", booking.note));
    }
    body.push_str(&format!(
        "\nCoach payment: {}\n",
        if booking.paid { "already paid" } else { "due" }
    ));
    if booking.gym_fee_cents > 0 {
        body.push_str(&format!(
            "Gym fee payment: {}\n",
            if booking.gym_paid {
                "already paid"
            } else {
                "due"
            }
        ));
    }
    body.push_str("\nSent by FirstServe.\n");
    (subject, body)
}

/// The confirmation or reminder a parent receives, with the lesson details and
/// any payment links the coach has set up.
pub fn compose_parent(
    data: &AppData,
    booking: &Booking,
    payment_link: &str,
) -> (String, String) {
    let slot = data.slot(&booking.slot_id);
    let coach = data.coach(&booking.coach_id);
    let gym = data.gym_for_coach(&booking.coach_id);
    let when = slot
        .map(|s| {
            format!(
                "{}, {} - {}",
                parse_date(&s.date)
                    .map(fmt_day_long)
                    .unwrap_or_else(|| s.date.clone()),
                fmt_time(s.start),
                fmt_time(s.start + s.duration)
            )
        })
        .unwrap_or_else(|| "a lesson time".to_string());
    let place = slot
        .map(|s| {
            if s.location.is_empty() {
                "the gym".to_string()
            } else {
                s.location.clone()
            }
        })
        .unwrap_or_else(|| "the gym".to_string());
    let player = if booking.child.trim().is_empty() {
        "your player".to_string()
    } else {
        booking.child.clone()
    };
    let subject = if booking.is_pending() {
        format!("Private lesson request for {}", player)
    } else {
        format!("Private lesson booked for {}", player)
    };

    let mut body = String::new();
    body.push_str(&format!("Hi {},\n\n", booking.parent.trim()));
    if booking.is_pending() {
        body.push_str(&format!(
            "Thanks for asking for a private lesson for {}. The coach will accept it shortly.\n\n",
            player
        ));
    } else {
        body.push_str(&format!(
            "Your private lesson for {} is booked.\n\n",
            player
        ));
    }
    body.push_str(&format!("When: {}\n", when));
    body.push_str(&format!("Where: {}\n", place));
    if let Some(coach) = coach {
        body.push_str(&format!("Coach: {}\n", coach.name));
        if !coach.sport.is_empty() {
            body.push_str(&format!("Sport: {}\n", coach.sport));
        }
    }
    if let Some(slot) = slot {
        let lesson = booking.lesson_charge_cents(slot.price_cents);
        let gym_fee = booking.gym_charge_cents();
        let total = lesson + gym_fee;
        if total > 0 {
            body.push_str(&format!("Lesson fee: {}\n", fmt_money(total)));
            if gym_fee > 0 {
                let gym_name = gym.map(|g| g.name.clone()).unwrap_or_else(|| "Gym".to_string());
                body.push_str(&format!(
                    "  {} lesson + {} {} gym fee\n",
                    fmt_money(lesson),
                    fmt_money(gym_fee),
                    gym_name
                ));
            }
            let due = booking.due_charge_cents(slot.price_cents);
            body.push_str(&format!(
                "Due now: {} ({})\n",
                fmt_money(due),
                if due == 0 { "paid" } else { "unpaid" }
            ));
        }
    }
    if !payment_link.trim().is_empty() {
        body.push_str(&format!("\nPay with Venmo or PayPal here:\n{}\n", payment_link.trim()));
    }
    body.push_str(&format!(
        "\nYour parent code is {}. Use it on the booking page to move or cancel this lesson.\n",
        booking.code()
    ));
    if !booking.note.trim().is_empty() {
        body.push_str(&format!("\nYour note to the coach:\n{}\n", booking.note));
    }
    body.push_str("\nSee you at the gym!\n");
    (subject, body)
}

/// A short day-before reminder. It repeats only what a family needs the night
/// before: the day, the time, the place and anything still owed. Every family
/// message ends with the parent code, so a reminder is also a way back into
/// the booking page.
pub fn compose_reminder(
    data: &AppData,
    booking: &Booking,
    booking_link: &str,
) -> (String, String) {
    let slot = data.slot(&booking.slot_id);
    let coach = data.coach(&booking.coach_id);
    let gym = data.gym_for_coach(&booking.coach_id);
    let when = slot
        .map(|s| {
            format!(
                "{}, {} - {}",
                parse_date(&s.date)
                    .map(fmt_day_long)
                    .unwrap_or_else(|| s.date.clone()),
                fmt_time(s.start),
                fmt_time(s.start + s.duration)
            )
        })
        .unwrap_or_else(|| "the lesson time".to_string());
    let place = slot
        .map(|s| {
            if s.location.is_empty() {
                "the gym".to_string()
            } else {
                s.location.clone()
            }
        })
        .unwrap_or_else(|| "the gym".to_string());
    let player = if booking.child.trim().is_empty() {
        "your player".to_string()
    } else {
        booking.child.clone()
    };
    let day = slot
        .and_then(|s| parse_date(&s.date))
        .map(fmt_day_short)
        .unwrap_or_else(|| "the lesson".to_string());
    let subject = format!("Lesson reminder: {} on {}", player, day);

    let mut body = String::new();
    body.push_str(&format!("Hi {},\n\n", booking.parent.trim()));
    body.push_str(&format!(
        "A friendly reminder about {}'s private lesson.\n\n",
        player
    ));
    body.push_str(&format!("When: {}\n", when));
    body.push_str(&format!("Where: {}\n", place));
    if let Some(coach) = coach {
        body.push_str(&format!("Coach: {}\n", coach.name));
    }
    if let Some(slot) = slot {
        let lesson = booking.lesson_charge_cents(slot.price_cents);
        let gym_fee = booking.gym_charge_cents();
        let total = lesson + gym_fee;
        if total > 0 {
            body.push_str(&format!("Lesson fee: {}\n", fmt_money(total)));
            if gym_fee > 0 {
                let gym_name = gym.map(|g| g.name.clone()).unwrap_or_else(|| "Gym".to_string());
                body.push_str(&format!(
                    "  {} lesson + {} {} gym fee\n",
                    fmt_money(lesson),
                    fmt_money(gym_fee),
                    gym_name
                ));
            }
            let due = booking.due_charge_cents(slot.price_cents);
            body.push_str(&format!(
                "Due now: {} ({})\n",
                fmt_money(due),
                if due == 0 { "paid" } else { "unpaid" }
            ));
        }
    }
    if !booking_link.trim().is_empty() {
        body.push_str(&format!(
            "\nOpen your booking page to pay, move or cancel:\n{}\n",
            booking_link.trim()
        ));
    }
    body.push_str(&format!("\nYour parent code is {}.\n", booking.code()));
    body.push_str("\nSee you at the gym!\n");
    (subject, body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn booking_email_has_the_details_a_coach_needs() {
        let data = seed();
        let booking = data.bookings.first().expect("seed booking");
        let (subject, body) = compose(&data, booking);
        assert!(subject.contains("New lesson booked"));
        assert!(body.contains(&booking.parent));
        assert!(body.contains(&booking.phone));
        assert!(body.contains("Riverside Gym"));
    }

    #[test]
    fn reminder_email_is_short_and_carries_the_code_and_link() {
        let data = seed();
        let booking = data.bookings.first().expect("seed booking");
        let (subject, body) = compose_reminder(&data, booking, "https://example.com/my?code=X");
        assert!(subject.contains("Lesson reminder"));
        assert!(body.contains("A friendly reminder"));
        assert!(body.contains(&booking.parent));
        assert!(body.contains(&booking.code()));
        assert!(body.contains("https://example.com/my?code=X"));
    }

    #[test]
    fn parent_email_has_the_lesson_code_and_fee_split() {
        let data = seed();
        let booking = data.bookings.first().expect("seed booking");
        let (subject, body) = compose_parent(&data, booking, "https://example.com/pay");
        assert!(subject.contains("Private lesson"));
        assert!(body.contains(&booking.code()));
        assert!(body.contains("https://example.com/pay"));
        assert!(body.contains("gym fee"));
    }

    #[test]
    fn mailto_link_encodes_spaces_and_newlines() {
        let link = mailto_link("coach@example.com", "", "New lesson", "Line one\nLine two");
        assert!(link.starts_with("mailto:coach%40example.com?subject=New%20lesson"));
        assert!(link.contains("%0A"));
    }

    #[test]
    fn gmail_link_fills_the_compose_window_and_cc() {
        let link = gmail_link("parent@example.com", "billing@example.com", "Lesson", "See you");
        assert!(link.starts_with("https://mail.google.com/mail/?view=cm&fs=1&to=parent%40example.com"));
        assert!(link.contains("&su=Lesson"));
        assert!(link.contains("&body=See%20you"));
        assert!(link.contains("&cc=billing%40example.com"));
    }

    #[test]
    fn an_eml_draft_has_unsent_attachment_bytes_and_a_reply_to() {
        let dir = std::env::temp_dir().join(format!(
            "firstserve-eml-check-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("flyer.csv");
        std::fs::write(&file, b"name,count\nchalk,3\n").unwrap();
        let settings = EmailSettings {
            from: "coach@example.com".into(),
            reply_to: "billing@example.com".into(),
            ..EmailSettings::default()
        };
        let path = write_eml(
            &settings,
            "parent@example.com",
            "",
            "Flyer",
            "Here it is",
            &[file.clone()],
        )
        .expect("draft written");
        let text = std::fs::read_to_string(&path).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(text.contains("X-Unsent: 1"));
        assert!(text.contains("To: parent@example.com"));
        assert!(text.contains("Reply-To: billing@example.com"));
        assert!(text.contains("multipart/mixed"));
        assert!(text.contains("flyer.csv"));
        assert!(!text.contains("firstserve-eml-check"), "the draft copies the file bytes, not the build path");
    }

    #[test]
    fn clipboard_handoff_copies_the_whole_message_without_opening_anything() {
        let settings = EmailSettings {
            handoff: EmailHandoffMode::Clipboard,
            ..EmailSettings::default()
        };
        let mut copied = String::new();
        let note = deliver(
            &settings,
            "parent@example.com",
            "",
            "Lesson",
            "See you Tuesday",
            &[],
            &mut |text| copied.push_str(text),
        )
        .expect("clipboard hand-off");
        assert!(note.contains("copied"));
        assert!(copied.contains("To: parent@example.com"));
        assert!(copied.contains("See you Tuesday"));
    }

    #[test]
    fn a_flyer_in_gmail_mode_copies_the_message_and_names_the_file() {
        let settings = EmailSettings {
            handoff: EmailHandoffMode::GmailCompose,
            ..EmailSettings::default()
        };
        let mut copied = String::new();
        let note = deliver(
            &settings,
            "parent@example.com",
            "",
            "Flyer",
            "Here it is",
            &[PathBuf::from("C:/gym/flyer.pdf")],
            &mut |text| copied.push_str(text),
        )
        .expect("gmail fallback");
        assert!(note.contains("Attach"));
        assert!(copied.contains("C:/gym/flyer.pdf"));
    }

    #[test]
    fn paste_text_lists_attachments_so_nothing_is_lost() {
        let text = paste_text(
            "parent@example.com",
            "",
            "Lesson",
            "Body",
            &[PathBuf::from("C:/gym/flyer.pdf")],
        );
        assert!(text.contains("Subject: Lesson"));
        assert!(text.contains("C:/gym/flyer.pdf"));
    }
}
