use crate::model::*;
use chrono::{Datelike, Duration, Local, NaiveDate, Timelike};
use std::net::ToSocketAddrs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tiny_http::{Header, Method, Request, Response, Server};

pub struct Shared {
    pub data: AppData,
    pub version: u64,
}

pub struct ServerStatus {
    pub running: bool,
    pub port: u16,
    pub ip: String,
    pub error: Option<String>,
}

impl ServerStatus {
}

/// Every likely Wi-Fi/LAN IPv4 address for this computer, best first.
///
/// The old app showed `127.0.0.1` (the test address) whenever the quick UDP
/// probe failed. This checks several routes, the computer name, and (on
/// Windows) `ipconfig`, then ranks normal home/office addresses first.
pub fn lan_ips() -> Vec<String> {
    let mut ips: Vec<String> = Vec::new();

    let mut add = |value: &str| {
        if let Ok(ip) = value.trim().parse::<std::net::Ipv4Addr>() {
            let text = ip.to_string();
            let usable = !ip.is_loopback()
                && !ip.is_unspecified()
                && !ip.is_broadcast()
                && !ip.is_multicast()
                && !ip.is_link_local()
                && !text.starts_with("255.")
                && !text.starts_with("0.");
            if usable && !ips.contains(&text) {
                ips.push(text);
            }
        }
    };

    // The route Windows would use to reach the internet. Try a few targets so
    // one blocked probe does not force the loopback fallback.
    for target in ["8.8.8.8:80", "1.1.1.1:80", "192.168.1.1:80"] {
        if let Ok(sock) = std::net::UdpSocket::bind("0.0.0.0:0") {
            if sock.connect(target).is_ok() {
                if let Ok(addr) = sock.local_addr() {
                    add(&addr.ip().to_string());
                }
            }
        }
    }

    // The machine name usually resolves to its main LAN address.
    for var in ["COMPUTERNAME", "HOSTNAME"] {
        if let Ok(name) = std::env::var(var) {
            if let Ok(addrs) = (name.as_str(), 0u16).to_socket_addrs() {
                for addr in addrs {
                    if addr.is_ipv4() {
                        add(&addr.ip().to_string());
                    }
                }
            }
        }
    }

    // Windows can have several adapters (Wi-Fi, Ethernet, VPN, virtual
    // switches). ipconfig is the reliable way to see them all.
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        if let Ok(output) = std::process::Command::new("ipconfig")
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        {
            let text = String::from_utf8_lossy(&output.stdout);
            for line in text.lines() {
                if let Some((_, value)) = line.split_once(':') {
                    let value = value.trim();
                    if value.contains('.') && value.parse::<std::net::Ipv4Addr>().is_ok() {
                        add(value);
                    }
                }
            }
        }
    }

    // Unix fallback for the same information.
    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(output) = std::process::Command::new("ip").args(["-4", "-o", "addr"]).output() {
            let text = String::from_utf8_lossy(&output.stdout);
            for word in text.split_whitespace() {
                if let Some(value) = word.split('/').next() {
                    add(value);
                }
            }
        }
    }

    ips.sort_by_key(|ip| {
        if ip.starts_with("192.168.") {
            0
        } else if ip.starts_with("10.") {
            1
        } else if ip.starts_with("172.") {
            2
        } else {
            3
        }
    });
    ips
}

pub fn lan_ip() -> String {
    lan_ips()
        .into_iter()
        .next()
        .unwrap_or_else(|| "127.0.0.1".to_string())
}

pub fn start(shared: Arc<Mutex<Shared>>, data_path: PathBuf, port: u16) -> ServerStatus {
    let ip = lan_ip();
    match Server::http(("0.0.0.0", port)) {
        Ok(server) => {
            // The port the socket really got. It matters for the printable
            // poster, whose QR code must hold a full address a phone can use.
            let bound_port = match server.server_addr() {
                tiny_http::ListenAddr::IP(addr) => addr.port(),
                #[allow(unreachable_patterns)]
                _ => port,
            };
            std::thread::spawn(move || {
                for request in server.incoming_requests() {
                    handle(request, &shared, &data_path, bound_port);
                }
            });
            ServerStatus {
                running: true,
                port,
                ip,
                error: None,
            }
        }
        Err(err) => ServerStatus {
            running: false,
            port,
            ip,
            error: Some(format!("{}", err)),
        },
    }
}

fn html_response(request: Request, html: String) {
    let header = Header::from_bytes("Content-Type", "text/html; charset=utf-8").unwrap();
    let cache = Header::from_bytes("Cache-Control", "no-store").unwrap();
    let _ = request.respond(Response::from_string(html).with_header(header).with_header(cache));
}

fn redirect(request: Request, to: &str) {
    let header = Header::from_bytes("Location", to).unwrap();
    let _ = request.respond(Response::empty(303).with_header(header));
}

fn handle(
    mut request: Request,
    shared: &Arc<Mutex<Shared>>,
    data_path: &std::path::Path,
    port: u16,
) {
    let method = request.method().clone();
    let url = request.url().to_string();
    let (route, query) = match url.split_once('?') {
        Some((r, q)) => (r.to_string(), q.to_string()),
        None => (url.clone(), String::new()),
    };
    let coach_filter = query_get(&query, "coach");

    if method == Method::Get && route == "/" {
        let data = shared.lock().unwrap().data.clone();
        let focus = query_get(&query, "day").and_then(|d| parse_date(&d));
        let month = focus
            .map(month_first)
            .or_else(|| {
                query_get(&query, "month")
                    .and_then(|m| NaiveDate::parse_from_str(&format!("{}-01", m), "%Y-%m-%d").ok())
            })
            .unwrap_or_else(|| month_first(today()));
        let html = slots_page_month(&data, coach_filter.as_deref(), None, month, focus);
        html_response(request, html);
        return;
    }

    if method == Method::Get && route == "/brand/logo" {
        let data = shared.lock().unwrap().data.clone();
        let brand = data.brand.for_web();
        if let Some(path) = brand.logo_path.as_ref() {
            if let Ok(bytes) = std::fs::read(path) {
                let kind = Header::from_bytes(
                    "Content-Type",
                    flyer_content_type(&path.to_string_lossy()),
                )
                .unwrap();
                let cache = Header::from_bytes("Cache-Control", "no-store").unwrap();
                let _ = request.respond(
                    Response::from_data(bytes)
                        .with_header(kind)
                        .with_header(cache),
                );
                return;
            }
        }
        let _ = request.respond(Response::empty(404));
        return;
    }

    if method == Method::Get && route == "/flyers" {
        let data = shared.lock().unwrap().data.clone();
        html_response(request, flyers_page(&data));
        return;
    }

    // Printable sign-up posters: /poster picks a coach, /poster/<coach id>
    // opens one full page ready for the browser's Print or Save as PDF. The
    // page is laid out for A4, or for US Letter with ?paper=letter.
    if method == Method::Get && (route == "/poster" || route.starts_with("/poster/")) {
        let data = shared.lock().unwrap().data.clone();
        if route == "/poster" {
            html_response(request, poster_index_page(&data));
            return;
        }
        let id = route.trim_start_matches("/poster/").trim_matches('/');
        let host = request
            .headers()
            .iter()
            .find(|header| header.field.equiv("Host"))
            .map(|header| header.value.as_str().to_string())
            .unwrap_or_default();
        let base = poster_base_url(&host, port);
        let paper = PosterPaper::from_query(&query);
        match data.coach(id) {
            Some(coach) => html_response(request, poster_page(&data, coach, &base, paper)),
            None => html_response(
                request,
                shell_for(
                    &data,
                    "Coach not found",
                    "This poster belongs to a coach who is no longer on the desk.",
                    "<div class=\"empty\"><h2>Pick a coach</h2><p>Every coach on the desk has a printable poster.</p><p style=\"margin-top:16px\"><a class=\"cta\" href=\"/poster\">See all posters</a></p></div>",
                ),
            ),
        }
        return;
    }

    // Staff supply check: the page a coach reaches from the QR on the Gym
    // supplies screen. One form holds the name box and every item button, so
    // it works on an old phone with no scripts.
    if method == Method::Get && route == "/supplies" {
        let data = shared.lock().unwrap().data.clone();
        let flash = query_get(&query, "msg");
        let ok = query_get(&query, "ok").is_some();
        html_response(request, supplies_page(&data, flash.as_deref(), ok, None));
        return;
    }

    // A single shelf label: /supplies/<item id> opens just that item, so a QR
    // taped inside a cupboard door is a one-item checklist.
    if method == Method::Get {
        if let Some(rest) = route.strip_prefix("/supplies/") {
            let id = rest.trim_matches('/');
            if !id.is_empty() && id != "check" {
                let data = shared.lock().unwrap().data.clone();
                let flash = query_get(&query, "msg");
                let ok = query_get(&query, "ok").is_some();
                html_response(
                    request,
                    supplies_page(&data, flash.as_deref(), ok, Some(id)),
                );
                return;
            }
        }
    }

    if method == Method::Post && route == "/supplies/check" {
        let mut body = String::new();
        let _ = request.as_reader().read_to_string(&mut body);
        let form = parse_form(&body);
        let by = form
            .get("by")
            .cloned()
            .unwrap_or_default()
            .trim()
            .to_string();
        let action = form.get("action").cloned().unwrap_or_default();
        let (verb, id) = action.split_once(':').unwrap_or(("", ""));
        let by = if by.is_empty() {
            "Staff".to_string()
        } else {
            by
        };
        let message;
        let mut ok = false;
        let mut snapshot: Option<AppData> = None;
        {
            let mut guard = shared.lock().unwrap();
            if guard.data.supply_item(id).is_none() {
                message = "That supply is no longer on the shelf.".to_string();
            } else {
                let changed = match verb {
                    "minus" => guard.data.adjust_supply(id, -1),
                    "plus" => guard.data.adjust_supply(id, 1),
                    "flag" => guard.data.flag_supply_low(id, &by),
                    "clear" => guard.data.clear_supply_flag(id),
                    _ => false,
                };
                if changed {
                    let name = guard
                        .data
                        .supply_item(id)
                        .map(|item| item.name.clone())
                        .unwrap_or_else(|| "Supply".into());
                    message = match verb {
                        "minus" => format!("{name} · used one"),
                        "plus" => format!("{name} · added one"),
                        "flag" => format!("{name} flagged low — the front desk sees it"),
                        "clear" => format!("{name} · flag cleared"),
                        _ => "Supply updated".to_string(),
                    };
                    ok = true;
                    guard.version += 1;
                    snapshot = Some(guard.data.clone());
                } else {
                    message = "That button was not understood.".to_string();
                }
            }
        }
        if let Some(snapshot) = snapshot {
            let _ = save_to(&snapshot, data_path);
        }
        redirect(
            request,
            &format!(
                "/supplies?ok={}&msg={}",
                if ok { 1 } else { 0 },
                url_encode(&message)
            ),
        );
        return;
    }

    // Pictures and downloads for the parent flyers page. /image is the inline
    // preview and /download asks the phone to save the file.
    if method == Method::Get {
        if let Some(rest) = route.strip_prefix("/flyers/") {
            let (id, action) = match rest.split_once('/') {
                Some((id, action)) => (id.trim_matches('/'), action.trim_matches('/')),
                None => (rest.trim_matches('/'), "image"),
            };
            if action == "image" || action == "download" {
                let data = shared.lock().unwrap().data.clone();
                if let Some(file) = flyer_file(&data, id) {
                    if let Ok(bytes) = std::fs::read(&file.image) {
                        let kind = Header::from_bytes(
                            "Content-Type",
                            flyer_content_type(&file.image),
                        )
                        .unwrap();
                        let disposition = if action == "download" {
                            format!(
                                "attachment; filename=\"{}\"",
                                flyer_file_name(&file.title, &file.image)
                            )
                        } else {
                            "inline".to_string()
                        };
                        let disposition =
                            Header::from_bytes("Content-Disposition", disposition).unwrap();
                        let cache =
                            Header::from_bytes("Cache-Control", "no-store").unwrap();
                        let _ = request.respond(
                            Response::from_data(bytes)
                                .with_header(kind)
                                .with_header(disposition)
                                .with_header(cache),
                        );
                        return;
                    }
                }
            }
            let _ = request.respond(Response::empty(404));
            return;
        }
    }

    // A friendly "meet the coach" page reached from the ABOUT code on that
    // coach's wall card. /about/<coach id>/photo serves the uploaded picture.
    if method == Method::Get {
        if let Some(rest) = route.strip_prefix("/about/") {
            let (id, action) = match rest.split_once('/') {
                Some((id, action)) => (id.trim_matches('/'), action.trim_matches('/')),
                None => (rest.trim_matches('/'), ""),
            };
            let data = shared.lock().unwrap().data.clone();
            if action == "photo" {
                if let Some(coach) = data.coach(id) {
                    if !coach.photo.trim().is_empty() {
                        if let Ok(bytes) = std::fs::read(&coach.photo) {
                            let kind = Header::from_bytes(
                                "Content-Type",
                                flyer_content_type(&coach.photo),
                            )
                            .unwrap();
                            let cache =
                                Header::from_bytes("Cache-Control", "no-store").unwrap();
                            let _ = request.respond(
                                Response::from_data(bytes)
                                    .with_header(kind)
                                    .with_header(cache),
                            );
                            return;
                        }
                    }
                }
                let _ = request.respond(Response::empty(404));
                return;
            }
            html_response(request, about_page(&data, id));
            return;
        }
    }

    if method == Method::Get && route == "/book" {
        let data = shared.lock().unwrap().data.clone();
        if let Some(slot_id) = query_get(&query, "slot") {
            if let Some(slot) = data.slot(&slot_id) {
                // A bookmarked form for a lesson that already started must
                // not open, even if nobody else has claimed it.
                if slot_in_past(&slot.date, slot.start) {
                    let html = slots_page(
                        &data,
                        coach_filter.as_deref(),
                        Some("That time has already passed. Please pick another."),
                    );
                    html_response(request, html);
                    return;
                }
                if slot.booking.is_some() {
                    let day = parse_date(&slot.date);
                    let html = slots_page_month(
                        &data,
                        coach_filter.as_deref(),
                        Some("That time was just booked. Please pick another."),
                        day.map(month_first).unwrap_or_else(|| month_first(today())),
                        day,
                    );
                    html_response(request, html);
                    return;
                }
                if !data.slot_is_open(slot) {
                    let day = parse_date(&slot.date);
                    let html = slots_page_month(
                        &data,
                        coach_filter.as_deref(),
                        Some("That time is closed for time off or a class. Please pick another."),
                        day.map(month_first).unwrap_or_else(|| month_first(today())),
                        day,
                    );
                    html_response(request, html);
                    return;
                }
                html_response(request, booking_form(&data, slot, None));
                return;
            }
        }
        let html = slots_page(&data, coach_filter.as_deref(), Some("That time is no longer available."));
        html_response(request, html);
        return;
    }

    if method == Method::Post && route == "/book" {
        let mut body = String::new();
        let _ = request.as_reader().read_to_string(&mut body);
        let form = parse_form(&body);
        let slot_id = form.get("slot").cloned().unwrap_or_default();
        let parent = form.get("parent").cloned().unwrap_or_default().trim().to_string();
        let phone = form.get("phone").cloned().unwrap_or_default().trim().to_string();
        let child = form.get("child").cloned().unwrap_or_default().trim().to_string();
        let email = form.get("email").cloned().unwrap_or_default().trim().to_string();
        let note = form.get("note").cloned().unwrap_or_default().trim().to_string();

        // Refuse a stale page for a time that has already started.
        {
            let guard = shared.lock().unwrap();
            if let Some(slot) = guard.data.slot(&slot_id) {
                if slot_in_past(&slot.date, slot.start) {
                    let data = guard.data.clone();
                    drop(guard);
                    let html = slots_page(
                        &data,
                        coach_filter.as_deref(),
                        Some("That time has already passed. Please pick another."),
                    );
                    html_response(request, html);
                    return;
                }
            }
        }

        if parent.is_empty() || phone.is_empty() {
            let data = shared.lock().unwrap().data.clone();
            if let Some(slot) = data.slot(&slot_id) {
                if !data.slot_is_open(slot) {
                    let day = parse_date(&slot.date);
                    let html = slots_page_month(
                        &data,
                        coach_filter.as_deref(),
                        Some("That time is closed for time off or a class. Please pick another."),
                        day.map(month_first).unwrap_or_else(|| month_first(today())),
                        day,
                    );
                    html_response(request, html);
                } else {
                    let html =
                        booking_form(&data, slot, Some("Please add your name and a phone number."));
                    html_response(request, html);
                }
            } else {
                let html = slots_page(&data, coach_filter.as_deref(), Some("That time is no longer available."));
                html_response(request, html);
            }
            return;
        }

        let booking_id = {
            let mut guard = shared.lock().unwrap();
            let slot_snapshot = guard.data.slot(&slot_id).cloned();
            let still_open = slot_snapshot
                .as_ref()
                .map(|s| guard.data.slot_is_open(s))
                .unwrap_or(false);
            if !still_open {
                let day = slot_snapshot
                    .as_ref()
                    .and_then(|s| parse_date(&s.date));
                let message = if slot_snapshot
                    .as_ref()
                    .map(|s| s.booking.is_some())
                    .unwrap_or(false)
                {
                    "Someone else booked that time first. Please pick another."
                } else {
                    "That time is closed for time off or a class. Please pick another."
                };
                let data = guard.data.clone();
                drop(guard);
                let html = slots_page_month(
                    &data,
                    coach_filter.as_deref(),
                    Some(message),
                    day.map(month_first).unwrap_or_else(|| month_first(today())),
                    day,
                );
                html_response(request, html);
                return;
            }
            let id = guard.data.new_id("b");
            let coach_id = guard
                .data
                .slot(&slot_id)
                .map(|s| s.coach_id.clone())
                .unwrap_or_default();
            let gym_fee_cents = guard.data.gym_fee_for_coach(&coach_id);
            let instant = guard.data.instant_book;
            if let Some(slot) = guard.data.slots.iter_mut().find(|s| s.id == slot_id) {
                slot.booking = Some(id.clone());
            }
            let alert_ready = guard.data.email.enabled
                && guard.data.email.handoff.is_smtp()
                && guard.data.email.is_configured();
            guard.data.bookings.push(Booking {
                id: id.clone(),
                slot_id,
                coach_id,
                parent,
                child,
                phone,
                email,
                note,
                created: now_stamp(),
                paid: false,
                method: String::new(),
                gym_fee_cents,
                gym_paid: false,
                status: if instant {
                    "confirmed".to_string()
                } else {
                    "pending".to_string()
                },
                email_status: if alert_ready {
                    "queued".to_string()
                } else {
                    String::new()
                },
                attendance: None,
                attendance_note: None,
                no_show_fee_cents: 0,
                emergency_contact: None,
                waiver_signed: false,
                reminded: String::new(),
            });
            guard.version += 1;
            let snapshot = guard.data.clone();
            drop(guard);
            let _ = save_to(&snapshot, data_path);

            if let Some(booking) = snapshot.booking(&id).cloned() {
                let to = snapshot
                    .coach(&booking.coach_id)
                    .map(|c| c.notify_email.clone())
                    .unwrap_or_default();
                if alert_ready && !to.trim().is_empty() {
                    let settings = snapshot.email.clone();
                    let (subject, body) = crate::mail::compose(&snapshot, &booking);
                    let shared_mail = shared.clone();
                    let data_file = data_path.to_path_buf();
                    let booking_id = booking.id.clone();
                    std::thread::spawn(move || {
                        let status = match crate::mail::send(&settings, &to, &subject, &body) {
                            Ok(_) => "sent".to_string(),
                            Err(err) => format!("failed: {err}"),
                        };
                        if let Ok(mut guard) = shared_mail.lock() {
                            if let Some(b) = guard
                                .data
                                .bookings
                                .iter_mut()
                                .find(|b| b.id == booking_id)
                            {
                                b.email_status = status;
                            }
                            guard.version += 1;
                            let snapshot = guard.data.clone();
                            drop(guard);
                            let _ = save_to(&snapshot, &data_file);
                        }
                    });
                }
            }
            id
        };
        redirect(request, &format!("/done?id={}", booking_id));
        return;
    }

    if method == Method::Get && route == "/done" {
        let data = shared.lock().unwrap().data.clone();
        if let Some(id) = query_get(&query, "id") {
            if let Some(booking) = data.booking(&id) {
                html_response(request, confirmation_page(&data, booking));
                return;
            }
        }
        let html = slots_page(&data, coach_filter.as_deref(), Some("That booking could not be found."));
        html_response(request, html);
        return;
    }

    // Parents come back here with the short code from their confirmation page
    // to see the lesson, move it, or cancel it.
    if method == Method::Get && route == "/my" {
        let data = shared.lock().unwrap().data.clone();
        let code = query_get(&query, "code").unwrap_or_default();
        let moved = query_get(&query, "moved").is_some();
        let onway = query_get(&query, "onway").is_some();
        let html = if code.trim().is_empty() {
            manage_lookup_page(&data, None, moved)
        } else if let Some(booking) = data.booking_by_code(&code) {
            manage_booking_page(&data, booking, moved, onway)
        } else {
            manage_lookup_page(
                &data,
                Some("We could not find that code. Check the letters and try again."),
                false,
            )
        };
        html_response(request, html);
        return;
    }

    if method == Method::Post && route == "/my" {
        let mut body = String::new();
        let _ = request.as_reader().read_to_string(&mut body);
        let form = parse_form(&body);
        let code = form.get("code").cloned().unwrap_or_default();
        let clean = normalize_code(&code);
        let data = shared.lock().unwrap().data.clone();
        if clean.is_empty() {
            html_response(request, manage_lookup_page(&data, Some("Type the code from your booking."), false));
        } else {
            redirect(request, &format!("/my?code={}", url_encode(&clean)));
        }
        return;
    }

    if method == Method::Get && route == "/my/cancel" {
        let data = shared.lock().unwrap().data.clone();
        if let Some(code) = query_get(&query, "code") {
            if let Some(booking) = data.booking_by_code(&code) {
                if data.parent_cancel_blocked(booking) {
                    html_response(request, late_cancel_page(&data, booking));
                } else {
                    html_response(request, cancel_confirm_page(&data, booking));
                }
                return;
            }
        }
        html_response(
            request,
            manage_lookup_page(&data, Some("That lesson could not be found."), false),
        );
        return;
    }

    if method == Method::Post && route == "/my/cancel" {
        let mut body = String::new();
        let _ = request.as_reader().read_to_string(&mut body);
        let form = parse_form(&body);
        let code = form.get("code").cloned().unwrap_or_default();
        let reason = form.get("reason").cloned().unwrap_or_default();
        let mut cancelled = None;
        let mut too_late = None;
        {
            let mut guard = shared.lock().unwrap();
            if let Some(booking) = guard.data.booking_by_code(&code).cloned() {
                let slot = guard.data.slot(&booking.slot_id).cloned();
                let coach = guard.data.coach(&booking.coach_id).cloned();
                if guard.data.parent_cancel_blocked(&booking) {
                    too_late = Some(booking);
                } else {
                    guard
                        .data
                        .cancel_booking_logged(&booking.id, CancelledBy::Parent, &reason);
                    guard.version += 1;
                    cancelled = Some((booking, slot, coach));
                }
            }
            let snapshot = guard.data.clone();
            drop(guard);
            let _ = save_to(&snapshot, data_path);
        }
        let data = shared.lock().unwrap().data.clone();
        if let Some(booking) = too_late {
            html_response(request, late_cancel_page(&data, &booking));
        } else if let Some((booking, slot, coach)) = cancelled {
            html_response(request, cancelled_page(&data, &booking, slot.as_ref(), coach.as_ref()));
        } else {
            html_response(
                request,
                manage_lookup_page(&data, Some("That lesson could not be found."), false),
            );
        }
        return;
    }

    if method == Method::Get && route == "/my/move" {
        let data = shared.lock().unwrap().data.clone();
        if let Some(code) = query_get(&query, "code") {
            if let Some(booking) = data.booking_by_code(&code) {
                if data.parent_move_blocked(booking) {
                    html_response(request, late_move_page(&data, booking));
                } else {
                    html_response(request, move_page(&data, booking, None));
                }
                return;
            }
        }
        html_response(
            request,
            manage_lookup_page(&data, Some("That lesson could not be found."), false),
        );
        return;
    }

    if method == Method::Post && route == "/my/move" {
        let mut body = String::new();
        let _ = request.as_reader().read_to_string(&mut body);
        let form = parse_form(&body);
        let code = form.get("code").cloned().unwrap_or_default();
        let slot_id = form.get("slot").cloned().unwrap_or_default();
        let moved = {
            let mut guard = shared.lock().unwrap();
            let booking_id = guard
                .data
                .booking_by_code(&code)
                .map(|b| b.id.clone())
                .unwrap_or_default();
            let blocked = guard
                .data
                .booking_by_code(&code)
                .map(|b| guard.data.parent_move_blocked(b))
                .unwrap_or(false);
            let ok = !blocked
                && !booking_id.is_empty()
                && guard.data.reschedule_booking(&booking_id, &slot_id);
            if ok {
                guard.version += 1;
                let snapshot = guard.data.clone();
                drop(guard);
                let _ = save_to(&snapshot, data_path);
            }
            ok
        };
        let late = {
            let guard = shared.lock().unwrap();
            match guard.data.booking_by_code(&code) {
                Some(booking) => guard.data.parent_move_blocked(booking),
                None => false,
            }
        };
        if moved {
            redirect(request, &format!("/my?code={}&moved=1", url_encode(&normalize_code(&code))));
        } else if late {
            // The form on an old page is refused too, not just the link.
            let data = shared.lock().unwrap().data.clone();
            match data.booking_by_code(&code) {
                Some(booking) => html_response(request, late_move_page(&data, booking)),
                None => html_response(
                    request,
                    manage_lookup_page(&data, Some("That lesson could not be found."), false),
                ),
            }
        } else {
            let data = shared.lock().unwrap().data.clone();
            let html = match data.booking_by_code(&code) {
                Some(booking) => move_page(
                    &data,
                    booking,
                    Some("That time was just taken. Please pick another one."),
                ),
                None => manage_lookup_page(&data, Some("That lesson could not be found."), false),
            };
            html_response(request, html);
        }
        return;
    }

    // The family taps the walkie button on their lesson page. One open call
    // per lesson is kept, so a second tap updates it instead of chirping the
    // desk twice.
    if method == Method::Post && route == "/my/onway" {
        let mut body = String::new();
        let _ = request.as_reader().read_to_string(&mut body);
        let form = parse_form(&body);
        let code = form.get("code").cloned().unwrap_or_default();
        let note = form.get("note").cloned().unwrap_or_default();
        let mut sent = false;
        let mut snapshot: Option<AppData> = None;
        {
            let mut guard = shared.lock().unwrap();
            if let Some(booking) = guard.data.booking_by_code(&code).cloned() {
                if guard.data.pager_on_way(&booking.id, &note).is_some() {
                    guard.version += 1;
                    sent = true;
                    snapshot = Some(guard.data.clone());
                }
            }
        }
        if let Some(snapshot) = snapshot {
            let _ = save_to(&snapshot, data_path);
        }
        let clean = normalize_code(&code);
        redirect(
            request,
            &format!(
                "/my?code={}{}",
                url_encode(&clean),
                if sent { "&onway=1" } else { "" }
            ),
        );
        return;
    }

    if method == Method::Get && route == "/coach" {
        let data = shared.lock().unwrap().data.clone();
        let flash = query_get(&query, "msg");
        let ok = query_get(&query, "ok").is_some();
        let tab = query_get(&query, "tab").unwrap_or_else(|| "private".to_string());
        let date = query_get(&query, "date")
            .and_then(|value| parse_date(&value))
            .unwrap_or_else(today);
        let rotation_start = query_get(&query, "start").and_then(|value| parse_hhmm(&value));
        let html = coach_page(
            &data,
            coach_filter.as_deref(),
            flash.as_deref(),
            ok,
            &tab,
            date,
            rotation_start,
        );
        html_response(request, html);
        return;
    }

    // Short address used by the coach QR on the coaches wall:
    // /c/<coach id> opens that coach's own check-in page. The same address
    // with /schedule on the end is the coach's own schedule editor.
    if method == Method::Get {
        if let Some(rest) = route.strip_prefix("/c/") {
            if let Some(id) = rest.strip_suffix("/schedule") {
                let id = id.trim_matches('/');
                let data = shared.lock().unwrap().data.clone();
                let flash = query_get(&query, "msg");
                let html = coach_schedule_page(&data, id, flash.as_deref());
                html_response(request, html);
                return;
            }
            if let Some(id) = rest.strip_suffix("/skills") {
                let id = id.trim_matches('/');
                let data = shared.lock().unwrap().data.clone();
                let student = query_get(&query, "student").unwrap_or_default();
                let sheet_id = query_get(&query, "sheet").unwrap_or_default();
                let date = query_get(&query, "date")
                    .and_then(|value| parse_date(&value))
                    .unwrap_or_else(today);
                let flash = query_get(&query, "msg");
                let ok = query_get(&query, "ok").is_some();
                let html = coach_skills_page(
                    &data,
                    id,
                    &student,
                    date,
                    &sheet_id,
                    flash.as_deref(),
                    ok,
                );
                html_response(request, html);
                return;
            }
            let id = rest.trim_matches('/');
            let data = shared.lock().unwrap().data.clone();
            let flash = query_get(&query, "msg");
            let ok = query_get(&query, "ok").is_some();
            let tab = query_get(&query, "tab").unwrap_or_else(|| "private".to_string());
            let date = query_get(&query, "date")
                .and_then(|value| parse_date(&value))
                .unwrap_or_else(today);
            let rotation_start = query_get(&query, "start").and_then(|value| parse_hhmm(&value));
            let html = coach_page(
                &data,
                Some(id),
                flash.as_deref(),
                ok,
                &tab,
                date,
                rotation_start,
            );
            html_response(request, html);
            return;
        }
    }

    // A coach taps a one-tap session status from their own phone. It is stored
    // per coach and day and read by the lobby board and the front desk.
    if method == Method::Post && route == "/coach/status" {
        let mut body = String::new();
        let _ = request.as_reader().read_to_string(&mut body);
        let form = parse_form(&body);
        let coach_id = form.get("coach").cloned().unwrap_or_default();
        let tab = form
            .get("tab")
            .cloned()
            .unwrap_or_else(|| "private".to_string());
        let tab = if tab == "attendance" || tab == "rotation" {
            tab.as_str()
        } else {
            "private"
        };
        let date = form.get("date").cloned().unwrap_or_default();
        let date = if parse_date(&date).is_some() {
            date
        } else {
            date_key(today())
        };
        let action = form.get("action").cloned().unwrap_or_default();
        let mut ok = false;
        let message;
        let mut snapshot: Option<AppData> = None;
        {
            let mut guard = shared.lock().unwrap();
            if guard.data.coach(&coach_id).is_none() {
                message = "That coach is no longer here.".to_string();
            } else {
                let (kind, minutes, said) = if let Some(minutes) = action
                    .strip_prefix("late:")
                    .and_then(|value| value.parse::<u32>().ok())
                {
                    (
                        crate::model::SessionStatusKind::Late,
                        minutes,
                        format!("Lobby board: running {minutes} min late."),
                    )
                } else if action == "sub" {
                    (
                        crate::model::SessionStatusKind::NeedSub,
                        0,
                        "Lobby board: needs a substitute.".to_string(),
                    )
                } else if action == "zone" {
                    (
                        crate::model::SessionStatusKind::ZoneSwap,
                        0,
                        "Lobby board: zone swap needed.".to_string(),
                    )
                } else if action == "clear" {
                    (
                        crate::model::SessionStatusKind::OnTime,
                        0,
                        "Lobby board: on time again.".to_string(),
                    )
                } else {
                    (
                        crate::model::SessionStatusKind::OnTime,
                        0,
                        "That status button was not understood.".to_string(),
                    )
                };
                let understood = action == "sub"
                    || action == "zone"
                    || action == "clear"
                    || action.starts_with("late:");
                if understood {
                    guard
                        .data
                        .set_session_status(&coach_id, &date, kind, minutes, "");
                    guard.version += 1;
                    snapshot = Some(guard.data.clone());
                    message = said;
                    ok = true;
                } else {
                    message = said;
                }
            }
        }
        if let Some(snapshot) = snapshot {
            let _ = save_to(&snapshot, data_path);
        }
        redirect(
            request,
            &format!(
                "/c/{}?tab={}&date={}&ok={}&msg={}",
                url_encode(&coach_id),
                tab,
                url_encode(&date),
                if ok { "1" } else { "0" },
                url_encode(&message)
            ),
        );
        return;
    }

    // A coach clocks in, starts or ends a break or lunch, or clocks out from
    // their own QR page. It writes the same punch list the desktop Time clock
    // reads, so the front desk sees the change straight away.
    if method == Method::Post && route == "/coach/clock" {
        let mut body = String::new();
        let _ = request.as_reader().read_to_string(&mut body);
        let form = parse_form(&body);
        let coach_id = form.get("coach").cloned().unwrap_or_default();
        let tab = form
            .get("tab")
            .cloned()
            .unwrap_or_else(|| "private".to_string());
        let tab = if tab == "attendance" || tab == "rotation" {
            tab.as_str()
        } else {
            "private"
        };
        let date = form.get("date").cloned().unwrap_or_default();
        let date = if parse_date(&date).is_some() {
            date
        } else {
            date_key(today())
        };
        let kind = clock_kind_from_form(form.get("kind").map(|s| s.as_str()));

        let message;
        let mut ok = false;
        let mut snapshot: Option<AppData> = None;
        {
            let mut guard = shared.lock().unwrap();
            if guard.data.coach(&coach_id).is_none() {
                message = "That coach is no longer here.".to_string();
            } else if let Some(kind) = kind {
                let at = Local::now();
                match guard.data.record_punch(&coach_id, kind, at, None) {
                    Ok(_) => {
                        let clock = fmt_time(at.hour() * 60 + at.minute());
                        message = clock_confirm_text(kind, &clock);
                        ok = true;
                        guard.version += 1;
                        snapshot = Some(guard.data.clone());
                    }
                    Err(why) => message = why,
                }
            } else {
                message = "That clock button was not understood.".to_string();
            }
        }
        if let Some(snapshot) = snapshot {
            let _ = save_to(&snapshot, data_path);
        }
        redirect(
            request,
            &format!(
                "/c/{}?tab={}&date={}&ok={}&msg={}",
                url_encode(&coach_id),
                tab,
                url_encode(&date),
                if ok { "1" } else { "0" },
                url_encode(&message)
            ),
        );
        return;
    }

    // A coach taps one of four short answers on a radio page from the desk.
    // The answer is copied into the desk's traffic list, so it survives after
    // the page itself is closed.
    if method == Method::Post && route == "/coach/page_reply" {
        let mut body = String::new();
        let _ = request.as_reader().read_to_string(&mut body);
        let form = parse_form(&body);
        let coach_id = form.get("coach").cloned().unwrap_or_default();
        let page_id = form.get("page").cloned().unwrap_or_default();
        let reply = form.get("reply").cloned().unwrap_or_default();
        let tab = form
            .get("tab")
            .cloned()
            .unwrap_or_else(|| "private".to_string());
        let tab = if tab == "attendance" || tab == "rotation" || tab == "radio" {
            tab.as_str()
        } else {
            "private"
        };
        let date = form.get("date").cloned().unwrap_or_default();
        let date = if parse_date(&date).is_some() {
            date
        } else {
            date_key(today())
        };

        let message;
        let mut ok = false;
        let mut snapshot: Option<AppData> = None;
        {
            let mut guard = shared.lock().unwrap();
            if guard.data.coach(&coach_id).is_none() {
                message = "That coach is no longer here.".to_string();
            } else if guard.data.pager_coach_reply(&page_id, &coach_id, &reply) {
                guard.version += 1;
                snapshot = Some(guard.data.clone());
                message = "Answer sent to the front desk.".to_string();
                ok = true;
            } else {
                message = "That page was already answered or is no longer here.".to_string();
            }
        }
        if let Some(snapshot) = snapshot {
            let _ = save_to(&snapshot, data_path);
        }
        redirect(
            request,
            &format!(
                "/c/{}?tab={}&date={}&ok={}&msg={}",
                url_encode(&coach_id),
                tab,
                url_encode(&date),
                if ok { "1" } else { "0" },
                url_encode(&message)
            ),
        );
        return;
    }

    // A coach on the floor pages the front desk. The radio works both ways:
    // the desk answers it from Coach radio on the desk computer.
    if method == Method::Post && route == "/coach/page_desk" {
        let mut body = String::new();
        let _ = request.as_reader().read_to_string(&mut body);
        let form = parse_form(&body);
        let coach_id = form.get("coach").cloned().unwrap_or_default();
        let note = form.get("note").cloned().unwrap_or_default();
        let message;
        let mut ok = false;
        let mut snapshot: Option<AppData> = None;
        {
            let mut guard = shared.lock().unwrap();
            if guard.data.coach(&coach_id).is_none() {
                message = "That coach is no longer here.".to_string();
            } else if guard.data.pager_page_desk(&coach_id, &note).is_some() {
                guard.version += 1;
                snapshot = Some(guard.data.clone());
                message = "Page sent to the front desk.".to_string();
                ok = true;
            } else {
                message = "Type what you need first.".to_string();
            }
        }
        if let Some(snapshot) = snapshot {
            let _ = save_to(&snapshot, data_path);
        }
        redirect(
            request,
            &format!(
                "/c/{}?tab=radio&date={}&ok={}&msg={}",
                url_encode(&coach_id),
                url_encode(&date_key(today())),
                if ok { "1" } else { "0" },
                url_encode(&message)
            ),
        );
        return;
    }

    // A coach taps the red Emergency button. One tap is enough: the desk gets
    // a repeating alarm and a red bar on every screen until someone marks it
    // handled. The confirmation page puts the emergency number one tap away.
    if method == Method::Post && route == "/coach/emergency" {
        let mut body = String::new();
        let _ = request.as_reader().read_to_string(&mut body);
        let form = parse_form(&body);
        let coach_id = form.get("coach").cloned().unwrap_or_default();
        let note = form.get("note").cloned().unwrap_or_default();
        let mut ok = false;
        {
            let mut guard = shared.lock().unwrap();
            if guard.data.coach(&coach_id).is_some()
                && guard.data.pager_emergency(&coach_id, &note).is_some()
            {
                guard.version += 1;
                let snapshot = guard.data.clone();
                drop(guard);
                let _ = save_to(&snapshot, data_path);
                ok = true;
            }
        }
        if ok {
            let data = shared.lock().unwrap().data.clone();
            let coach = data.coach(&coach_id).cloned();
            html_response(request, coach_emergency_page(&data, coach.as_ref()));
        } else {
            redirect(
                request,
                &format!(
                    "/c/{}?tab=radio&date={}&ok=0&msg={}",
                    url_encode(&coach_id),
                    url_encode(&date_key(today())),
                    url_encode("That coach is no longer here. Call 911 if someone is hurt.")
                ),
            );
        }
        return;
    }

    // A coach rings the desk. The desk's Coach radio screen rings straight
    // away, and this phone goes to the call link the gym saved (a number or a
    // meeting link), so one tap is a real call on the coach's side.
    if method == Method::Post && route == "/coach/call" {
        let mut body = String::new();
        let _ = request.as_reader().read_to_string(&mut body);
        let form = parse_form(&body);
        let coach_id = form.get("coach").cloned().unwrap_or_default();
        let message;
        let mut ok = false;
        let mut snapshot: Option<AppData> = None;
        {
            let mut guard = shared.lock().unwrap();
            if guard.data.coach(&coach_id).is_none() {
                message = "That coach is no longer here.".to_string();
            } else if guard.data.pager_call(&coach_id, "coach").is_some() {
                guard.version += 1;
                snapshot = Some(guard.data.clone());
                message = String::new();
                ok = true;
            } else {
                message = "Add a coach first.".to_string();
            }
        }
        if let Some(snapshot) = snapshot {
            let _ = save_to(&snapshot, data_path);
        }
        let data = shared.lock().unwrap().data.clone();
        if ok {
            let link = data.pager.clean_call_link();
            let coach = data.coach(&coach_id).cloned();
            html_response(
                request,
                coach_calling_page(&data, coach.as_ref(), link.as_deref()),
            );
        } else {
            redirect(
                request,
                &format!(
                    "/c/{}?tab=radio&date={}&ok=0&msg={}",
                    url_encode(&coach_id),
                    url_encode(&date_key(today())),
                    url_encode(&message)
                ),
            );
        }
        return;
    }

    // A coach answers a ring from the desk: coming now, or can't talk.
    if method == Method::Post && route == "/coach/ring_reply" {
        let mut body = String::new();
        let _ = request.as_reader().read_to_string(&mut body);
        let form = parse_form(&body);
        let coach_id = form.get("coach").cloned().unwrap_or_default();
        let ring_id = form.get("ring").cloned().unwrap_or_default();
        let reply = form.get("reply").cloned().unwrap_or_default();
        let message;
        let mut ok = false;
        let mut snapshot: Option<AppData> = None;
        {
            let mut guard = shared.lock().unwrap();
            if guard.data.coach(&coach_id).is_none() {
                message = "That coach is no longer here.".to_string();
            } else if guard.data.pager_coach_ring_reply(&ring_id, &coach_id, &reply) {
                guard.version += 1;
                snapshot = Some(guard.data.clone());
                message = "The front desk has your answer.".to_string();
                ok = true;
            } else {
                message = "That call has already ended.".to_string();
            }
        }
        if let Some(snapshot) = snapshot {
            let _ = save_to(&snapshot, data_path);
        }
        redirect(
            request,
            &format!(
                "/c/{}?tab=radio&date={}&ok={}&msg={}",
                url_encode(&coach_id),
                url_encode(&date_key(today())),
                if ok { "1" } else { "0" },
                url_encode(&message)
            ),
        );
        return;
    }

    if method == Method::Post && route == "/coach/decision" {
        let mut body = String::new();
        let _ = request.as_reader().read_to_string(&mut body);
        let form = parse_form(&body);
        let booking_id = form.get("booking").cloned().unwrap_or_default();
        let action = form.get("action").cloned().unwrap_or_default();
        let back = form.get("back").cloned().unwrap_or_default();
        let mut coach_id = String::new();
        let mut lesson_date = String::new();
        {
            let mut guard = shared.lock().unwrap();
            if let Some(booking) = guard.data.booking(&booking_id) {
                coach_id = booking.coach_id.clone();
                lesson_date = guard
                    .data
                    .slot(&booking.slot_id)
                    .map(|slot| slot.date.clone())
                    .unwrap_or_default();
            }
            if action == "accept" {
                guard.data.confirm_booking(&booking_id);
            } else if action == "decline" {
                guard.data.decline_booking(&booking_id);
            }
            guard.version += 1;
            let snapshot = guard.data.clone();
            drop(guard);
            let _ = save_to(&snapshot, data_path);
        }
        // When the coach answered from their own phone page, go straight back
        // to it instead of dropping them on the front-desk board. Accepting a
        // request jumps to that lesson's date so the coach can mark it there.
        if back.starts_with("/c/") || back == "/coach" || back.starts_with("/coach?") {
            let target = if action == "accept"
                && !lesson_date.is_empty()
                && back.starts_with("/c/")
            {
                format!(
                    "/c/{}?tab=private&date={}",
                    url_encode(&coach_id),
                    url_encode(&lesson_date)
                )
            } else {
                back
            };
            let joiner = if target.contains('?') { "&" } else { "?" };
            let message = if action == "accept" {
                "Lesson accepted."
            } else if action == "decline" {
                "Request declined."
            } else {
                "Nothing changed."
            };
            redirect(
                request,
                &format!("{}{}ok=1&msg={}", target, joiner, url_encode(message)),
            );
        } else {
            redirect(request, &format!("/coach?coach={}", url_encode(&coach_id)));
        }
        return;
    }

    // A coach taps a skill level on a child's sheet. Ticks are shared by
    // skill name, so the update appears on every class sheet with that skill.
    if method == Method::Post && route == "/coach/skills/status" {
        let mut body = String::new();
        let _ = request.as_reader().read_to_string(&mut body);
        let form = parse_form(&body);
        let coach_id = form.get("coach").cloned().unwrap_or_default();
        let student = form.get("student").cloned().unwrap_or_default();
        let sheet_id = form.get("sheet").cloned().unwrap_or_default();
        let skill = form.get("skill").cloned().unwrap_or_default();
        let date = form.get("date").cloned().unwrap_or_default();
        let status = skill_from_form(form.get("status").map(|s| s.as_str()));

        let message;
        let mut ok = false;
        let mut snapshot: Option<AppData> = None;
        {
            let mut guard = shared.lock().unwrap();
            let sheet_has_skill = guard
                .data
                .skill_sheet(&sheet_id)
                .map(|sheet| {
                    sheet
                        .skills
                        .iter()
                        .any(|row| skill_key(&row.name) == skill_key(&skill))
                })
                .unwrap_or(false);
            if guard.data.coach(&coach_id).is_none() {
                message = "That coach is no longer here.".to_string();
            } else if student.trim().is_empty() {
                message = "Pick a child from attendance first.".to_string();
            } else if !sheet_has_skill {
                message = "That skill is not on this sheet any more.".to_string();
            } else if let Some(status) = status {
                guard.data.set_skill_status(
                    student.trim(),
                    &skill,
                    status,
                    None,
                    &date,
                );
                message = format!("Saved: {} is {}.", skill, status.label());
                ok = true;
                guard.version += 1;
                snapshot = Some(guard.data.clone());
            } else {
                message = "Pick Needs Work, Almost There or Mastery.".to_string();
            }
        }
        if let Some(snapshot) = snapshot {
            let _ = save_to(&snapshot, data_path);
        }
        redirect(
            request,
            &skills_redirect_url(&coach_id, &student, &date, &sheet_id, ok, &message),
        );
        return;
    }

    if method == Method::Post && route == "/coach/skills/note" {
        let mut body = String::new();
        let _ = request.as_reader().read_to_string(&mut body);
        let form = parse_form(&body);
        let coach_id = form.get("coach").cloned().unwrap_or_default();
        let student = form.get("student").cloned().unwrap_or_default();
        let sheet_id = form.get("sheet").cloned().unwrap_or_default();
        let skill = form.get("skill").cloned().unwrap_or_default();
        let date = form.get("date").cloned().unwrap_or_default();
        let note = form.get("note").cloned().unwrap_or_default();

        let message;
        let mut ok = false;
        let mut snapshot: Option<AppData> = None;
        {
            let mut guard = shared.lock().unwrap();
            let sheet_has_skill = guard
                .data
                .skill_sheet(&sheet_id)
                .map(|sheet| {
                    sheet
                        .skills
                        .iter()
                        .any(|row| skill_key(&row.name) == skill_key(&skill))
                })
                .unwrap_or(false);
            if guard.data.coach(&coach_id).is_none() {
                message = "That coach is no longer here.".to_string();
            } else if student.trim().is_empty() {
                message = "Pick a child from attendance first.".to_string();
            } else if !sheet_has_skill {
                message = "That skill is not on this sheet any more.".to_string();
            } else {
                let status = guard.data.skill_status_for(student.trim(), &skill);
                guard.data.set_skill_status(
                    student.trim(),
                    &skill,
                    status,
                    Some(note.clone()),
                    &date,
                );
                message = if note.trim().is_empty() {
                    "Note cleared.".to_string()
                } else {
                    "Note saved.".to_string()
                };
                ok = true;
                guard.version += 1;
                snapshot = Some(guard.data.clone());
            }
        }
        if let Some(snapshot) = snapshot {
            let _ = save_to(&snapshot, data_path);
        }
        redirect(
            request,
            &skills_redirect_url(&coach_id, &student, &date, &sheet_id, ok, &message),
        );
        return;
    }

    if method == Method::Post && route == "/coach/skills/assign" {
        let mut body = String::new();
        let _ = request.as_reader().read_to_string(&mut body);
        let form = parse_form(&body);
        let coach_id = form.get("coach").cloned().unwrap_or_default();
        let student = form.get("student").cloned().unwrap_or_default();
        let sheet_id = form.get("sheet").cloned().unwrap_or_default();
        let date = form.get("date").cloned().unwrap_or_default();

        let message;
        let mut ok = false;
        let mut snapshot: Option<AppData> = None;
        {
            let mut guard = shared.lock().unwrap();
            if guard.data.coach(&coach_id).is_none() {
                message = "That coach is no longer here.".to_string();
            } else if student.trim().is_empty() {
                message = "Pick a child from attendance first.".to_string();
            } else if guard.data.skill_sheet(&sheet_id).is_none() {
                message = "That skill sheet was removed.".to_string();
            } else if guard.data.assignment_for(student.trim(), &sheet_id).is_some() {
                message = format!("{} is already on that sheet.", student.trim());
                ok = true;
            } else if guard.data.assign_sheet(student.trim(), &sheet_id) {
                message = format!("{} added to the sheet.", student.trim());
                ok = true;
                guard.version += 1;
                snapshot = Some(guard.data.clone());
            } else {
                message = "That sheet could not be added.".to_string();
            }
        }
        if let Some(snapshot) = snapshot {
            let _ = save_to(&snapshot, data_path);
        }
        redirect(
            request,
            &skills_redirect_url(&coach_id, &student, &date, &sheet_id, ok, &message),
        );
        return;
    }

    // A coach checks one student in for a class on their phone page. The
    // attendance is kept per date, so marking this week does not rewrite the
    // class's earlier weeks.
    if method == Method::Post && route == "/coach/attendance" {
        let mut body = String::new();
        let _ = request.as_reader().read_to_string(&mut body);
        let form = parse_form(&body);
        let coach_id = form.get("coach").cloned().unwrap_or_default();
        let rule_id = form.get("rule").cloned().unwrap_or_default();
        let student_id = form.get("student").cloned().unwrap_or_default();
        let date = form
            .get("date")
            .cloned()
            .unwrap_or_default()
            .trim()
            .to_string();
        let status = attendance_from_form(form.get("status").map(|s| s.as_str()));

        let message;
        let mut ok = false;
        let mut snapshot: Option<AppData> = None;
        {
            let mut guard = shared.lock().unwrap();
            let allowed = guard
                .data
                .busy_rules
                .iter()
                .find(|rule| rule.id == rule_id && !rule.is_busy_block())
                .cloned()
                .filter(|rule| guard.data.busy_rule_applies(rule, &coach_id));
            if guard.data.coach(&coach_id).is_none() {
                message = "That coach is no longer here.".to_string();
            } else if parse_date(&date).is_none() {
                message = "Pick a valid class date.".to_string();
            } else if allowed.is_none() {
                message = "That class was not found on your schedule.".to_string();
            } else {
                let student_name = guard
                    .data
                    .busy_rules
                    .iter()
                    .find(|rule| rule.id == rule_id)
                    .and_then(|rule| {
                        rule.roster
                            .iter()
                            .find(|student| student.id == student_id)
                            .map(|student| student.name.clone())
                    })
                    .unwrap_or_default();
                let saved = guard
                    .data
                    .set_class_attendance(&rule_id, &date, &student_id, status);
                if saved {
                    message = format!(
                        "Saved: {} is {}.",
                        if student_name.trim().is_empty() {
                            "Student"
                        } else {
                            student_name.as_str()
                        },
                        status.label()
                    );
                    ok = true;
                } else {
                    message = "That student is no longer on the roster.".to_string();
                }
                if saved {
                    guard.version += 1;
                    snapshot = Some(guard.data.clone());
                }
            }
        }
        if let Some(snapshot) = snapshot {
            let _ = save_to(&snapshot, data_path);
        }
        redirect(
            request,
            &format!(
                "/c/{}?tab=attendance&date={}&ok={}&msg={}",
                url_encode(&coach_id),
                url_encode(&date),
                if ok { "1" } else { "0" },
                url_encode(&message)
            ),
        );
        return;
    }

    // A coach marks an accepted private lesson Present or No show from the
    // same phone page. Pending requests must be accepted first.
    if method == Method::Post && route == "/coach/private/attendance" {
        let mut body = String::new();
        let _ = request.as_reader().read_to_string(&mut body);
        let form = parse_form(&body);
        let coach_id = form.get("coach").cloned().unwrap_or_default();
        let booking_id = form.get("booking").cloned().unwrap_or_default();
        let date = form
            .get("date")
            .cloned()
            .unwrap_or_default()
            .trim()
            .to_string();
        let action = form.get("status").cloned().unwrap_or_default();

        let message;
        let mut ok = false;
        let mut snapshot: Option<AppData> = None;
        {
            let mut guard = shared.lock().unwrap();
            if guard.data.coach(&coach_id).is_none() {
                message = "That coach is no longer here.".to_string();
            } else if let Some(booking) = guard
                .data
                .bookings
                .iter_mut()
                .find(|booking| booking.id == booking_id && booking.coach_id == coach_id)
            {
                if booking.is_pending() {
                    message = "Accept this request before marking it.".to_string();
                } else {
                    match action.as_str() {
                        "present" => {
                            booking.set_attendance(AttendanceStatus::Present);
                            message = "Saved: present.".to_string();
                            ok = true;
                        }
                        "no_show" => {
                            booking.set_attendance(AttendanceStatus::NoShow);
                            message = "Saved: no show.".to_string();
                            ok = true;
                        }
                        "clear" => {
                            booking.clear_attendance();
                            message = "Check-in cleared.".to_string();
                            ok = true;
                        }
                        _ => {
                            message = "Pick Present or No show.".to_string();
                        }
                    }
                    if ok {
                        guard.version += 1;
                        snapshot = Some(guard.data.clone());
                    }
                }
            } else {
                message = "That lesson was not found.".to_string();
            }
        }
        if let Some(snapshot) = snapshot {
            let _ = save_to(&snapshot, data_path);
        }
        redirect(
            request,
            &format!(
                "/c/{}?tab=private&date={}&ok={}&msg={}",
                url_encode(&coach_id),
                url_encode(&date),
                if ok { "1" } else { "0" },
                url_encode(&message)
            ),
        );
        return;
    }

    // The coach chooses an optional fee for a missed private lesson. A missed
    // lesson is free by default; this only changes the bill after No show has
    // been recorded, and never touches the normal lesson price.
    if method == Method::Post && route == "/coach/private/fee" {
        let mut body = String::new();
        let _ = request.as_reader().read_to_string(&mut body);
        let form = parse_form(&body);
        let coach_id = form.get("coach").cloned().unwrap_or_default();
        let booking_id = form.get("booking").cloned().unwrap_or_default();
        let date = form
            .get("date")
            .cloned()
            .unwrap_or_default()
            .trim()
            .to_string();
        let raw_fee = form.get("fee").cloned().unwrap_or_default();
        let fee = if raw_fee.trim().is_empty() {
            Some(0)
        } else {
            parse_money(&raw_fee)
        };

        let message;
        let mut ok = false;
        let mut snapshot: Option<AppData> = None;
        {
            let mut guard = shared.lock().unwrap();
            if guard.data.coach(&coach_id).is_none() {
                message = "That coach is no longer here.".to_string();
            } else if let Some(booking) = guard
                .data
                .bookings
                .iter_mut()
                .find(|booking| booking.id == booking_id && booking.coach_id == coach_id)
            {
                if !booking.is_no_show() {
                    message = "Mark the lesson No show before adding a fee.".to_string();
                } else if let Some(fee) = fee {
                    booking.no_show_fee_cents = fee;
                    message = if fee > 0 {
                        format!(
                            "No-show fee set to {}. {}",
                            fmt_money(fee),
                            if booking.paid {
                                "Marked paid."
                            } else {
                                "It is still to collect."
                            }
                        )
                    } else {
                        "No-show fee removed. Nothing is owed for this miss.".to_string()
                    };
                    ok = true;
                    guard.version += 1;
                    snapshot = Some(guard.data.clone());
                } else {
                    message = "Type the fee as an amount such as 20 or 20.00.".to_string();
                }
            } else {
                message = "That lesson was not found.".to_string();
            }
        }
        if let Some(snapshot) = snapshot {
            let _ = save_to(&snapshot, data_path);
        }
        redirect(
            request,
            &format!(
                "/c/{}?tab=private&date={}&ok={}&msg={}",
                url_encode(&coach_id),
                url_encode(&date),
                if ok { "1" } else { "0" },
                url_encode(&message)
            ),
        );
        return;
    }

    // A coach adds one of their own weekly classes or plain busy blocks.
    if method == Method::Post && route == "/coach/class/add" {
        let mut body = String::new();
        let _ = request.as_reader().read_to_string(&mut body);
        let form = parse_form(&body);
        let coach_id = form.get("coach").cloned().unwrap_or_default();
        let kind = match form.get("kind").map(|v| v.as_str()) {
            Some("busy") => BusyKind::Busy,
            _ => BusyKind::Class,
        };
        let label = form
            .get("label")
            .cloned()
            .unwrap_or_default()
            .trim()
            .to_string();
        let calendar_year = if kind == BusyKind::Class {
            form.get("year")
                .cloned()
                .unwrap_or_default()
                .trim()
                .to_string()
        } else {
            String::new()
        };
        let start = form.get("start").and_then(|v| parse_hhmm(v));
        let end = form.get("end").and_then(|v| parse_hhmm(v));
        let mut days: Vec<u8> = Vec::new();
        for day in 0..7u8 {
            if form
                .get(&format!("day{}", day))
                .map(|v| v == "1" || v.eq_ignore_ascii_case("on"))
                .unwrap_or(false)
            {
                days.push(day);
            }
        }

        let message;
        let mut snapshot: Option<AppData> = None;
        {
            let mut guard = shared.lock().unwrap();
            let venue = guard
                .data
                .coach(&coach_id)
                .map(|c| c.venue.clone())
                .unwrap_or_default();
            if guard.data.coach(&coach_id).is_none() {
                message = "That coach is no longer here.".to_string();
            } else if venue.trim().is_empty() {
                message = "Add a venue for this coach before adding classes.".to_string();
            } else if days.is_empty() {
                message = "Pick at least one day.".to_string();
            } else {
                match (start, end) {
                    (Some(start), Some(end)) if end > start => {
                        let id = guard.data.new_id("class");
                        let tint = (guard.data.busy_rules.len() % 6) as u8;
                        let label = if label.is_empty() {
                            if kind == BusyKind::Busy {
                                "Busy time".to_string()
                            } else {
                                "Class".to_string()
                            }
                        } else {
                            label
                        };
                        guard.data.busy_rules.push(BusyRule {
                            id,
                            location: venue,
            zone: String::new(),
                            start,
                            end,
                            days,
                            label,
                            tint,
                            coach_id: coach_id.clone(),
                            calendar_year,
                            kind,
                            roster: Vec::new(),
                            sessions: Vec::new(),
                            assigned_coaches: Vec::new(),
                            capacity_override: None,
                            allow_over_capacity: false,
                            capacity_note: String::new(),
                        });
                        let removed = guard.data.apply_busy_rules();
                        guard.version += 1;
                        let what = if kind == BusyKind::Busy {
                            "Busy block"
                        } else {
                            "Class"
                        };
                        message = if removed > 0 {
                            format!("{} added — {} open times removed.", what, removed)
                        } else {
                            format!("{} added to your schedule.", what)
                        };
                        snapshot = Some(guard.data.clone());
                    }
                    _ => {
                        message =
                            "Choose a start and end time, with the end after the start.".to_string()
                    }
                }
            }
        }
        if let Some(snapshot) = snapshot {
            let _ = save_to(&snapshot, data_path);
        }
        redirect(
            request,
            &format!(
                "/c/{}/schedule?msg={}",
                url_encode(&coach_id),
                url_encode(&message)
            ),
        );
        return;
    }

    // A coach removes a class or busy block they own. The venue's whole-venue
    // blocks are left for the venue to change.
    if method == Method::Post && route == "/coach/class/remove" {
        let mut body = String::new();
        let _ = request.as_reader().read_to_string(&mut body);
        let form = parse_form(&body);
        let coach_id = form.get("coach").cloned().unwrap_or_default();
        let id = form.get("id").cloned().unwrap_or_default();
        let mut message = "That class or busy block was not found.".to_string();
        let mut snapshot: Option<AppData> = None;
        {
            let mut guard = shared.lock().unwrap();
            if let Some(pos) = guard
                .data
                .busy_rules
                .iter()
                .position(|r| r.id == id && r.coach_id == coach_id)
            {
                guard.data.busy_rules.remove(pos);
                guard.version += 1;
                message = "Removed. Open times stay as they are.".to_string();
                snapshot = Some(guard.data.clone());
            }
        }
        if let Some(snapshot) = snapshot {
            let _ = save_to(&snapshot, data_path);
        }
        redirect(
            request,
            &format!(
                "/c/{}/schedule?msg={}",
                url_encode(&coach_id),
                url_encode(&message)
            ),
        );
        return;
    }

    // A coach blocks one-off time off for themselves.
    if method == Method::Post && route == "/coach/block/add" {
        let mut body = String::new();
        let _ = request.as_reader().read_to_string(&mut body);
        let form = parse_form(&body);
        let coach_id = form.get("coach").cloned().unwrap_or_default();
        let date = form
            .get("date")
            .cloned()
            .unwrap_or_default()
            .trim()
            .to_string();
        let until = form
            .get("until")
            .cloned()
            .unwrap_or_default()
            .trim()
            .to_string();
        let reason = form
            .get("reason")
            .cloned()
            .unwrap_or_default()
            .trim()
            .to_string();
        let start = form.get("start").and_then(|v| parse_hhmm(v));
        let end = form.get("end").and_then(|v| parse_hhmm(v));

        let message;
        let mut snapshot: Option<AppData> = None;
        {
            let mut guard = shared.lock().unwrap();
            let last = if until.is_empty() {
                date.clone()
            } else {
                until.clone()
            };
            if guard.data.coach(&coach_id).is_none() {
                message = "That coach is no longer here.".to_string();
            } else if parse_date(&date).is_none() {
                message = "Pick the first day to block.".to_string();
            } else if !until.is_empty() && parse_date(&until).is_none() {
                message = "Pick a valid last day.".to_string();
            } else if !until.is_empty() && until < date {
                message = "The last day must be on or after the first day.".to_string();
            } else {
                match (start, end) {
                    (Some(start), Some(end)) if end > start => {
                        let id = guard.data.new_id("block");
                        guard.data.blocks.push(Block {
                            id,
                            coach_id: coach_id.clone(),
                            venue: String::new(),
                            date: date.clone(),
                            until: if until.is_empty() {
                                String::new()
                            } else {
                                until.clone()
                            },
                            start,
                            end,
                            reason: reason.clone(),
                        });
                        let removed = guard.data.remove_open_overlapping_range(
                            &coach_id, &date, &last, start, end,
                        );
                        guard.version += 1;
                        message = if removed > 0 {
                            format!("Time off saved — {} open times removed.", removed)
                        } else {
                            "Time off saved.".to_string()
                        };
                        snapshot = Some(guard.data.clone());
                    }
                    _ => {
                        message =
                            "Choose a start and end time, with the end after the start.".to_string()
                    }
                }
            }
        }
        if let Some(snapshot) = snapshot {
            let _ = save_to(&snapshot, data_path);
        }
        redirect(
            request,
            &format!(
                "/c/{}/schedule?msg={}",
                url_encode(&coach_id),
                url_encode(&message)
            ),
        );
        return;
    }

    // A coach takes one of their own one-off closures back off the schedule.
    if method == Method::Post && route == "/coach/block/remove" {
        let mut body = String::new();
        let _ = request.as_reader().read_to_string(&mut body);
        let form = parse_form(&body);
        let coach_id = form.get("coach").cloned().unwrap_or_default();
        let id = form.get("id").cloned().unwrap_or_default();
        let mut message = "That time off was not found.".to_string();
        let mut snapshot: Option<AppData> = None;
        {
            let mut guard = shared.lock().unwrap();
            if let Some(pos) = guard
                .data
                .blocks
                .iter()
                .position(|b| b.id == id && b.coach_id == coach_id && b.venue.trim().is_empty())
            {
                guard.data.blocks.remove(pos);
                guard.version += 1;
                message = "Time off removed.".to_string();
                snapshot = Some(guard.data.clone());
            }
        }
        if let Some(snapshot) = snapshot {
            let _ = save_to(&snapshot, data_path);
        }
        redirect(
            request,
            &format!(
                "/c/{}/schedule?msg={}",
                url_encode(&coach_id),
                url_encode(&message)
            ),
        );
        return;
    }

    if method == Method::Get {
        if let Some(rest) = route.strip_prefix("/calendar/") {
            let id = rest.strip_suffix(".ics").unwrap_or(rest);
            let data = shared.lock().unwrap().data.clone();
            if let Some(booking) = data.booking(id) {
                if !booking.is_pending() {
                    if let Some(file) = crate::calendar::ics(&data, booking) {
                        let name = data
                            .slot(&booking.slot_id)
                            .map(|s| crate::calendar::file_name(booking, s))
                            .unwrap_or_else(|| "firstserve-lesson.ics".to_string());
                        let kind = Header::from_bytes("Content-Type", "text/calendar; charset=utf-8")
                            .unwrap();
                        let disposition = Header::from_bytes(
                            "Content-Disposition",
                            format!("attachment; filename=\"{}\"", name),
                        )
                        .unwrap();
                        let cache = Header::from_bytes("Cache-Control", "no-store").unwrap();
                        let _ = request.respond(
                            Response::from_string(file)
                                .with_header(kind)
                                .with_header(disposition)
                                .with_header(cache),
                        );
                        return;
                    }
                }
            }
            let _ = request.respond(Response::empty(404));
            return;
        }
    }

    if method == Method::Get && route == "/health" {
        let _ = request.respond(Response::from_string("ok"));
        return;
    }

    let _ = request.respond(Response::empty(404));
}

fn query_get(query: &str, key: &str) -> Option<String> {
    for pair in query.split('&') {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        if k == key {
            return Some(url_decode(v));
        }
    }
    None
}

fn parse_form(body: &str) -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    for pair in body.split('&') {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        map.insert(url_decode(k), url_decode(v));
    }
    map
}

/// Read the "HH:MM" value a phone time picker sends, as minutes after midnight.
fn parse_hhmm(value: &str) -> Option<u32> {
    let (hours, minutes) = value.trim().split_once(':')?;
    let hours: u32 = hours.parse().ok()?;
    let minutes: u32 = minutes.parse().ok()?;
    if hours > 23 || minutes > 59 {
        return None;
    }
    Some(hours * 60 + minutes)
}

fn url_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                if let Ok(value) = u8::from_str_radix(hex, 16) {
                    out.push(value);
                    i += 3;
                } else {
                    out.push(bytes[i]);
                    i += 1;
                }
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).to_string()
}

pub fn url_encode(input: &str) -> String {
    let mut out = String::new();
    for b in input.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char)
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn skills_redirect_url(
    coach_id: &str,
    student: &str,
    date: &str,
    sheet_id: &str,
    ok: bool,
    message: &str,
) -> String {
    format!(
        "/c/{}/skills?student={}&sheet={}&date={}&ok={}&msg={}",
        url_encode(coach_id),
        url_encode(student),
        url_encode(sheet_id),
        url_encode(date),
        if ok { "1" } else { "0" },
        url_encode(message)
    )
}

fn esc(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

pub fn venmo_link(handle: &str, amount_cents: u32, note: &str) -> String {
    format!(
        "venmo://paycharge?txn=pay&recipients={}&amount={}&note={}",
        url_encode(handle),
        money_plain(amount_cents),
        url_encode(note)
    )
}

pub fn paypal_link(handle: &str, amount_cents: u32) -> String {
    format!(
        "https://www.paypal.com/paypalme/{}/{}",
        url_encode(handle),
        money_plain(amount_cents)
    )
}

fn css() -> &'static str {
    r#"
:root{--cream:#f6f2e9;--card:#ffffff;--ink:#1b2a24;--muted:#6b7a72;--green:#1e5c45;--green-rgb:30,92,69;--green-2:#2f7a5d;--green-3:#3c8a6b;--green-deep:#1b5340;--green-deep-rgb:27,83,64;--green-soft:#e5f0e9;--green-line:#c6dbd0;--green-wash:#f1f7f3;--line:#e9e2d5;--amber:#b46b1e}
*{box-sizing:border-box;-webkit-tap-highlight-color:transparent}
html{background:var(--cream);scroll-behavior:smooth}
html,body{width:100%;max-width:100%;overflow-x:hidden}
body{margin:0;background:var(--cream);color:var(--ink);font-family:system-ui,-apple-system,"Segoe UI",Roboto,sans-serif;line-height:1.4}
img{max-width:100%;height:auto}
.top{background:linear-gradient(140deg,var(--green-deep),var(--green-2) 70%,var(--green-3));color:#fff;padding:22px 20px 26px;border-radius:0 0 28px 28px;box-shadow:0 8px 24px rgba(var(--green-deep-rgb),.18)}
.brand{display:flex;align-items:center;gap:9px;font-size:13px;font-weight:700;letter-spacing:.14em;text-transform:uppercase;opacity:.9}
.mark{width:26px;height:26px;border-radius:50%;background:rgba(255,255,255,.18);border:1.5px solid rgba(255,255,255,.6);display:flex;align-items:center;justify-content:center;font-size:11px;letter-spacing:.02em}
.markimg{width:26px;height:26px;border-radius:50%;object-fit:cover;background:rgba(255,255,255,.18);border:1.5px solid rgba(255,255,255,.6);flex:0 0 auto}
.brand .tagline{font-size:10.5px;font-weight:600;letter-spacing:.01em;text-transform:none;opacity:.78;margin-left:2px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;max-width:38vw}
h1{font-size:27px;line-height:1.15;margin:16px 0 7px;letter-spacing:-.02em;font-weight:750}
.sub{margin:0;font-size:14.5px;opacity:.86;max-width:34ch}
.wrap{max-width:580px;margin:0 auto;padding:6px 16px 64px}
.day{margin-top:24px}
.day h2{font-size:12.5px;letter-spacing:.09em;text-transform:uppercase;color:var(--muted);margin:0 0 9px 4px;font-weight:700}
.slot{display:flex;align-items:center;justify-content:space-between;gap:12px;background:var(--card);border:1px solid var(--line);border-radius:16px;padding:14px 16px;margin-bottom:9px;text-decoration:none;color:var(--ink);box-shadow:0 1px 3px rgba(27,42,36,.05);transition:transform .08s ease}
.slot:active{transform:scale(.985)}
.time{font-weight:700;font-size:17px;letter-spacing:-.01em}
.meta{font-size:12.8px;color:var(--muted);margin-top:3px}
.pick{background:var(--green);color:#fff;font-weight:650;font-size:14px;padding:10px 19px;border-radius:11px;white-space:nowrap;box-shadow:0 2px 6px rgba(var(--green-rgb),.22)}
.slot.booked{background:#eee9dd;box-shadow:none;opacity:.75}
.slot.held{background:#fbf1df;border-color:#ecd6b0;box-shadow:none}
.tag.held{color:#a4601b;background:#f6e3c6}
.cta.danger{background:#fff;color:#a43e2d;border:1.5px solid #e3b9ae;box-shadow:none}
.cta.emergency{background:#a43e2d;border:1.5px solid #a43e2d;box-shadow:0 4px 14px rgba(164,62,45,.3)}
.cta.row{display:flex;gap:8px;margin-top:14px}
.cta.row button{margin-top:0;flex:1}
.req .who{font-size:18px;font-weight:750;letter-spacing:-.01em;margin:2px 0 2px}
.req .when{color:var(--green);font-weight:700;font-size:14px;margin-bottom:8px}
.req .note{background:#f7f3e9;border-radius:10px;padding:10px 12px;font-size:13.5px;margin-top:10px;color:#3d4b44}
.tag{font-size:11px;font-weight:800;letter-spacing:.06em;color:var(--muted);text-transform:uppercase;background:#e3dccb;padding:7px 11px;border-radius:9px;white-space:nowrap}
.empty{background:var(--card);border:1px dashed #d9d1c0;border-radius:18px;padding:30px 22px;text-align:center;margin-top:26px}
.empty h2{margin:0 0 6px;font-size:19px}
.empty p{margin:0;color:var(--muted);font-size:14px}
.card{background:var(--card);border:1px solid var(--line);border-radius:18px;padding:18px;margin-top:18px;box-shadow:0 1px 3px rgba(27,42,36,.05)}
.eyebrow{font-size:11px;font-weight:800;letter-spacing:.1em;text-transform:uppercase;color:var(--muted)}
.bigtime{font-size:25px;font-weight:750;letter-spacing:-.02em;margin-top:7px}
label{display:block;font-size:12.5px;font-weight:700;color:#3d4b44;margin:15px 0 6px}
input,textarea,select{width:100%;padding:13px 14px;border:1px solid #dcd4c5;border-radius:12px;font-size:16px;background:#fff;color:var(--ink);font-family:inherit;outline:none}
input:focus,textarea:focus,select:focus{border-color:var(--green);box-shadow:0 0 0 3px rgba(var(--green-rgb),.12)}
select{appearance:none;background-image:linear-gradient(45deg,transparent 50%,#6b7a72 50%),linear-gradient(135deg,#6b7a72 50%,transparent 50%);background-position:calc(100% - 20px) 22px,calc(100% - 14px) 22px;background-size:6px 6px,6px 6px;background-repeat:no-repeat;padding-right:38px}
.days{display:flex;gap:6px;flex-wrap:wrap;margin-top:2px}
.days .day{display:flex;align-items:center;justify-content:center;gap:5px;margin:0;background:#fff;border:1px solid #dcd4c5;border-radius:10px;padding:9px 10px;font-size:13px;font-weight:700;color:#3d4b44;flex:1 0 auto}
.days .day input{width:auto;margin:0;accent-color:var(--green)}
.times{display:grid;grid-template-columns:1fr 1fr;gap:10px}
.sched .who{font-size:18px;font-weight:750;letter-spacing:-.01em;margin:4px 0 2px}
.sched .when{color:var(--green);font-weight:700;font-size:14px;margin-bottom:4px}
textarea{min-height:76px;resize:vertical}
.cta{display:block;width:100%;text-align:center;background:var(--green);color:#fff;font-weight:700;font-size:17px;padding:15px;border-radius:14px;border:0;margin-top:22px;text-decoration:none;box-shadow:0 4px 14px rgba(var(--green-rgb),.25)}
.cta.secondary{background:#fff;color:var(--green);border:1.5px solid var(--green);box-shadow:none;margin-top:10px}
.back{display:inline-block;color:var(--muted);font-size:13.5px;text-decoration:none;margin-top:16px}
.codebox{background:#fff;border:1px dashed #c9bfa9;border-radius:18px;padding:18px;margin-top:18px;text-align:center}
.codebox .code{font-size:30px;font-weight:800;letter-spacing:.14em;color:var(--green);margin:7px 0 4px;font-family:ui-monospace,SFMono-Regular,Menlo,monospace}
.codebox p{margin:0;color:var(--muted);font-size:13px}
.manage-top{display:flex;justify-content:space-between;align-items:flex-start;gap:12px;margin:14px 4px 0}
.manage-top .hint{flex:1;min-width:0}
.manage-top a{flex:0 0 auto;white-space:nowrap;background:var(--green-soft);color:var(--green);font-size:12px;font-weight:750;text-decoration:none;padding:7px 11px;border-radius:999px}
.weeks{display:flex;gap:8px;margin:16px 0 0}
.weeks .week{flex:1;min-width:0;background:var(--card);border:1px solid var(--line);border-radius:14px;padding:9px 6px;text-align:center;text-decoration:none;color:var(--ink);box-shadow:0 1px 3px rgba(27,42,36,.04)}
.weeks .week b{display:block;font-size:12.5px;font-weight:750;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.weeks .week small{display:block;font-size:10.5px;color:var(--muted);font-weight:650;margin-top:2px;white-space:nowrap}
.weeks .week.on{background:var(--green);border-color:var(--green);color:#fff;box-shadow:0 4px 12px rgba(var(--green-rgb),.22)}
.weeks .week.on small{color:rgba(255,255,255,.75)}
.week-range{font-size:12px;color:var(--muted);margin:7px 2px 0;text-align:center;font-weight:600}
.month{background:var(--card);border:1px solid var(--line);border-radius:18px;padding:12px 12px 10px;margin-top:16px;box-shadow:0 1px 3px rgba(27,42,36,.05)}
.month-head{display:flex;align-items:center;gap:7px}
.month-head b{flex:1;font-size:15.5px;letter-spacing:-.01em}
.mnav{width:32px;height:32px;display:flex;align-items:center;justify-content:center;border:1px solid var(--line);border-radius:10px;background:var(--cream);color:var(--ink);font-size:18px;font-weight:700;text-decoration:none;flex:0 0 auto}
.mtoday{margin-left:auto;font-size:11.5px;font-weight:700;color:var(--green);text-decoration:none;background:var(--green-soft);padding:7px 10px;border-radius:999px;white-space:nowrap}
.month-sum{font-size:11.5px;color:var(--muted);margin:5px 1px 9px;font-weight:600}
.mall{display:inline-block;font-size:11.5px;font-weight:700;color:var(--green);text-decoration:none;background:var(--green-soft);padding:6px 10px;border-radius:999px;margin:-2px 0 9px}
.month-days{display:grid;grid-template-columns:repeat(7,minmax(0,1fr));gap:4px}
.wd{text-align:center;font-size:9.5px;font-weight:800;color:var(--muted);letter-spacing:.04em;padding-bottom:1px}
.mday{min-height:44px;border:1px solid var(--line);border-radius:8px;padding:4px 3px;display:flex;flex-direction:column;justify-content:space-between;text-decoration:none;color:var(--ink);background:#fff;overflow:hidden}
.mday .md{font-size:12px;font-weight:750;line-height:1}
.mday small{font-size:8.5px;line-height:1.1;color:var(--muted);white-space:nowrap;overflow:hidden;text-overflow:ellipsis;font-weight:650}
.mday.open{background:var(--green-soft);border-color:var(--green-line)}
.mday.open small{color:var(--green)}
.mday.booked{background:#fbf1df;border-color:#ecd6b0}
.mday.booked small{color:#a4601b}
.mday.closed{background:#f1ecdf}
.mday.out{opacity:.3;background:transparent;border-color:transparent}
.mday.past{opacity:.42}
.mday.today{outline:2px solid var(--green-line);outline-offset:-2px}
.mday.on{background:var(--green);border-color:var(--green)}
.mday.on .md,.mday.on small{color:#fff}
.month-legend{display:flex;gap:12px;flex-wrap:wrap;font-size:10px;color:var(--muted);margin-top:9px;font-weight:600}
.month-legend i{width:8px;height:8px;border-radius:3px;display:inline-block;margin-right:4px;vertical-align:-1px}
.state{display:inline-block;font-size:11px;font-weight:800;letter-spacing:.06em;text-transform:uppercase;border-radius:999px;padding:6px 11px;margin-bottom:10px}
.state.ok{background:var(--green-soft);color:var(--green)}
.state.wait{background:#f6e3c6;color:#a4601b}
.state.bad{background:#fbe9e3;color:#a43e2d}
.state.quiet{background:#f1ecdf;color:var(--muted)}
.ctabs{display:flex;gap:8px;margin:18px 0 4px;flex-wrap:wrap}
.ctab{flex:1 1 30%;min-width:0;text-decoration:none;color:var(--ink);background:#fff;border:1.5px solid var(--line);border-radius:14px;padding:11px 9px;text-align:center;box-shadow:0 1px 3px rgba(27,42,36,.04)}
.ctab b{display:block;font-size:13.5px;font-weight:750}
.ctab small{display:block;font-size:10.5px;color:var(--muted);font-weight:650;margin-top:2px}
.ctab.on{background:var(--green);border-color:var(--green);color:#fff;box-shadow:0 4px 12px rgba(var(--green-rgb),.22)}
.ctab.on small{color:rgba(255,255,255,.75)}
.daynav{display:flex;align-items:center;gap:8px;margin:12px 0 0;background:#fff;border:1px solid var(--line);border-radius:14px;padding:9px 10px}
.daynav-label{flex:1;min-width:0;text-align:center}
.daynav-label b{display:block;font-size:13.5px;font-weight:750}
.daynav-label small{display:block;font-size:10.5px;color:var(--muted);font-weight:650}
.datepick{display:flex;gap:7px;margin:8px 0 0}
.datepick input{flex:1;padding:9px 11px;font-size:13.5px;border-radius:10px}
.datepick button{flex:0 0 auto;border:0;background:var(--green-soft);color:var(--green);font-weight:750;font-size:13px;padding:0 16px;border-radius:10px}
.att-person{display:grid;grid-template-columns:1fr auto;gap:4px 10px;align-items:center;border-top:1px solid #f0ebdf;padding:10px 0 2px}
.att-person:first-of-type{border-top:0}
.att-name b{font-size:14.5px;font-weight:700;display:block}
.att-name small{font-size:11px;color:var(--muted);display:block}
.att-person .state{margin:0;justify-self:end}
.att-btns{grid-column:1 / -1;display:flex;gap:6px;flex-wrap:wrap;margin-top:5px}
.abtn{flex:1 0 auto;min-width:64px;border:1.5px solid var(--line);background:#fff;color:var(--ink);font-weight:700;font-size:12.5px;padding:9px 4px;border-radius:10px;font-family:inherit}
.abtn.good{color:var(--green);border-color:var(--green-line)}
.abtn.late{color:#a4601b;border-color:#ecd6b0}
.abtn.bad{color:#a43e2d;border-color:#e3b9ae}
.abtn.excused{color:#493970;border-color:#d8cfe9}
.abtn.clear{color:var(--muted);border-color:var(--line);flex:0 1 70px}
.abtn.on{color:#fff;background:var(--green);border-color:var(--green)}
.abtn.bad.on{background:#a43e2d;border-color:#a43e2d}
.abtn.late.on{background:#b46b1e;border-color:#b46b1e}
.abtn.excused.on{background:#493970;border-color:#493970}
.askill{display:inline-block;grid-column:1 / -1;justify-self:start;margin-top:5px;background:var(--green-soft);color:var(--green);text-decoration:none;font-size:12px;font-weight:750;padding:7px 12px;border-radius:999px}
.rotpeek{display:block;text-decoration:none;color:var(--ink);background:linear-gradient(150deg,var(--green-wash),#fff 70%);border:1.5px solid var(--green-line);border-radius:16px;padding:12px 14px;margin-top:14px;box-shadow:0 1px 3px rgba(27,42,36,.05)}
.rotpeek .eyebrow{color:var(--green)}
.rotpeek b{display:block;font-size:17px;font-weight:750;margin-top:2px}
.rotpeek small{display:block;font-size:11.5px;color:var(--muted);margin-top:2px;font-weight:600}
.rotstart label{margin:13px 0 5px}
.rotcard{display:flex;align-items:flex-start;gap:12px;padding:14px 15px;margin-top:10px}
.rotcard.rot-a{background:linear-gradient(150deg,var(--green-wash),#fff 70%);border-color:var(--green-line)}
.rotcard.rot-b{background:linear-gradient(150deg,#fdf7ea,#fff 70%);border-color:#ecd6b0}
.rotnum{width:38px;height:38px;border-radius:12px;background:var(--green);color:#fff;font-size:17px;font-weight:800;display:flex;align-items:center;justify-content:center;flex:0 0 auto}
.rotcard.rot-b .rotnum{background:#b46b1e}
.rotbody{flex:1;min-width:0}
.rotline{display:flex;align-items:baseline;justify-content:space-between;gap:10px}
.rotline b{font-size:16px;font-weight:750}
.rottime{font-size:12.5px;font-weight:750;color:var(--green);white-space:nowrap}
.rotnote{font-size:12px;color:#3d4b44;background:#f7f3e9;border-radius:8px;padding:6px 8px;margin-top:7px}
.skillsheets{display:flex;gap:7px;flex-wrap:wrap;margin-top:12px}
.skillsheets .ctab{flex:1 1 45%}
.skillhead .state{margin:10px 0 4px}
.skillcard{padding:14px 15px;margin-top:10px}
.skillline b{display:block;font-size:16px;font-weight:750}
.skillmeta{display:block;font-size:12px;color:var(--muted);margin-top:2px}
.skillbtns{margin-top:9px}
.noterow{display:flex;gap:7px;margin-top:7px}
.noterow input{flex:1;min-width:0;padding:9px 11px;font-size:14px;border-radius:10px}
.noterow button{flex:0 0 auto;border:0;border-radius:10px;padding:0 14px;background:var(--green-soft);color:var(--green);font-weight:750;font-size:12.5px;font-family:inherit}
.assignrow{display:flex;align-items:center;gap:10px;background:var(--card);border:1px solid var(--line);border-radius:13px;padding:12px 13px;margin-top:8px}
.assignrow div{flex:1;min-width:0}
.assignrow b{display:block;font-size:14px;font-weight:750}
.assignrow small{display:block;font-size:11px;color:var(--muted)}
.assignrow button{flex:0 0 auto;border:0;border-radius:999px;background:var(--green);color:#fff;font-weight:750;font-size:12.5px;padding:9px 15px;font-family:inherit}
.err{background:#fbe9e3;border:1px solid #edc8b8;color:#8a3b22;border-radius:12px;padding:12px 14px;font-size:14px;margin-top:14px;font-weight:600}
.okmsg{background:var(--green-soft);border:1px solid var(--green-line);color:var(--green-deep);border-radius:12px;padding:12px 14px;font-size:14px;margin-top:14px;font-weight:600}
.done{text-align:center;padding-top:18px}
.check{width:64px;height:64px;border-radius:50%;background:var(--green);color:#fff;font-size:32px;display:flex;align-items:center;justify-content:center;margin:0 auto 16px;box-shadow:0 6px 18px rgba(var(--green-rgb),.3)}
.done h2{font-size:25px;margin:0 0 6px;letter-spacing:-.02em}
.done p{color:var(--muted);margin:0;font-size:14.5px}
.detail{display:flex;justify-content:space-between;gap:10px;padding:9px 0;border-bottom:1px solid #f0ebdf;font-size:14px}
.detail:last-child{border-bottom:0}
.detail b{font-weight:650}
.paybox{background:var(--green-wash);border:1px solid var(--green-line);border-radius:18px;padding:18px;margin-top:20px;text-align:left}
.paybox h3{margin:0 0 4px;font-size:16px}
.paybox p{margin:0;color:var(--muted);font-size:13px}
.pay{display:block;text-align:center;background:var(--green);color:#fff;text-decoration:none;font-weight:700;padding:13px;border-radius:12px;margin-top:12px}
.pay.alt{background:#0070ba}
.hint{font-size:12.5px;color:var(--muted);margin-top:12px;text-align:center}
.foot{text-align:center;color:var(--muted);font-size:12px;margin-top:34px;line-height:1.6}
.pill{display:inline-block;background:rgba(255,255,255,.16);border:1px solid rgba(255,255,255,.32);border-radius:999px;padding:5px 11px;font-size:12px;font-weight:600;margin-top:14px}
.flyer-count{font-size:12.5px;color:var(--muted);margin:18px 4px 0;font-weight:600}
.flyer-jump{display:flex;gap:7px;overflow-x:auto;padding:10px 2px 8px;margin:0 -2px;position:sticky;top:0;z-index:5;background:linear-gradient(180deg,rgba(246,242,233,.98),rgba(246,242,233,.92));-webkit-overflow-scrolling:touch}
.flyer-jump a{flex:0 0 auto;min-width:31px;height:31px;display:flex;align-items:center;justify-content:center;border:1px solid var(--line);border-radius:999px;background:#fff;color:var(--green);font-size:12.5px;font-weight:750;text-decoration:none}
.flyer-card{background:var(--card);border:1px solid var(--line);border-radius:20px;overflow:hidden;margin-top:14px;box-shadow:0 2px 10px rgba(27,42,36,.06);width:100%;max-width:100%;scroll-margin-top:60px}
.flyer-sheet{background:#fff;border-bottom:1px solid var(--line)}
.flyer-card img{display:block;width:100%;height:auto;background:#eee8da}
.flyer-body{padding:16px 18px 18px}
.flyer-top{display:flex;justify-content:space-between;align-items:center;gap:10px;margin-bottom:5px}
.flyer-body h2{font-size:20px;line-height:1.2;margin:3px 0 5px;letter-spacing:-.015em}
.flyer-body p{margin:0 0 14px;color:var(--muted);font-size:14px}
.flyer-body .cta{margin-top:0}
.flyer-actions{display:grid;gap:8px}
.flyer-card .tag{background:#f1ecdf}
.back-top{text-align:center;margin:22px 0 0}
.back-top a{color:var(--green);font-size:13px;font-weight:650;text-decoration:none}
.pdf-poster{display:flex;flex-direction:column;align-items:center;justify-content:center;gap:2px;min-height:300px;background:linear-gradient(145deg,var(--green),var(--green-2));color:#fff}
.pdf-poster span{font-size:12px;font-weight:800;letter-spacing:.18em;opacity:.8}
.pdf-poster strong{font-size:30px;letter-spacing:-.01em}
.pdf-poster em{font-style:normal;font-size:12.5px;opacity:.8;margin-top:4px}
.about-lead{display:flex;align-items:center;gap:16px}
.about-face{width:88px;height:88px;border-radius:50%;object-fit:cover;flex:0 0 auto;border:3px solid #fff;box-shadow:0 3px 12px rgba(27,42,36,.16);background:var(--green-soft)}
.about-initials{display:flex;align-items:center;justify-content:center;color:var(--green);font-weight:800;font-size:27px}
.about-name{font-size:21px;font-weight:750;letter-spacing:-.015em;margin:2px 0 3px}
.about-text{white-space:pre-line;margin:6px 0 0;font-size:15px;color:#33413a}
.about-fun{background:#fbf6e7;border-color:#eadfbe}
.about-fun .eyebrow{color:#9a7420}
.about-lead + .cta{margin-top:14px}
.clockcard{margin-top:16px;background:#fff;border:1.5px solid var(--line);border-radius:18px;padding:15px 16px 13px;box-shadow:0 1px 3px rgba(27,42,36,.05)}
.clockcard.clock-onshift{border-color:var(--green-line);background:linear-gradient(160deg,#f4faf6,#fff 70%)}
.clockcard.clock-onbreak{border-color:#ecd6b0;background:linear-gradient(160deg,#fdf7ea,#fff 70%)}
.clockcard.clock-onlunch{border-color:#c9dbe6;background:linear-gradient(160deg,#f1f7fa,#fff 70%)}
.clock-head{display:flex;align-items:center;justify-content:space-between;gap:10px}
.clockbadge{font-size:11px;font-weight:800;letter-spacing:.06em;text-transform:uppercase;border-radius:999px;padding:6px 11px;background:#f1ecdf;color:var(--muted);white-space:nowrap}
.clock-onshift .clockbadge{background:var(--green-soft);color:var(--green)}
.clock-onbreak .clockbadge{background:#f6e3c6;color:#a4601b}
.clock-onlunch .clockbadge{background:#e5eef4;color:#256380}
.clock-big{font-size:34px;font-weight:800;letter-spacing:-.02em;line-height:1.1;margin-top:5px;font-variant-numeric:tabular-nums;color:var(--green)}
.clock-off .clock-big{color:var(--muted)}
.clock-onbreak .clock-big{color:#a4601b}
.clock-onlunch .clock-big{color:#256380}
.clock-sub{font-size:12px;color:var(--muted);margin-top:3px;font-weight:600}
.clock-actions{display:flex;gap:8px;flex-wrap:wrap;margin-top:13px}
.clock-actions button{flex:1 1 96px;min-width:96px;border:0;border-radius:12px;padding:15px 8px;font-family:inherit;font-weight:750;font-size:15px;line-height:1.1;background:var(--green-soft);color:var(--green);-webkit-appearance:none;appearance:none}
.clock-actions button.primary{background:var(--green);color:#fff;box-shadow:0 4px 12px rgba(var(--green-rgb),.22)}
.clock-actions button.warn{background:#f6e3c6;color:#8a5a16}
.clock-actions button.out{background:#fff;color:#a43e2d;border:1.5px solid #e3b9ae}
.clock-actions button:active{transform:scale(.985)}
.clock-hint{font-size:11.5px;color:var(--muted);margin:9px 0 0;text-align:left}
@media (max-width:380px){
  .month{padding:10px 9px 9px}
  .month-days{gap:3px}
  .mday{padding:4px 2px}
  .mday small{font-size:8px}
  .cta.row .cta,.cta.row button{font-size:15px;padding-left:6px;padding-right:6px}
}
"#
}

fn is_pdf_path(path: &str) -> bool {
    path.rsplit_once('.')
        .map(|(_, e)| e.eq_ignore_ascii_case("pdf"))
        .unwrap_or(false)
}

fn flyer_content_type(path: &str) -> &'static str {
    let ext = path
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "pdf" => "application/pdf",
        _ => "image/png",
    }
}

/// One downloadable flyer, whichever shelf it came from: the full-page flyer
/// library, or a gym-wall ad the coach marked for the phone page.
struct FlyerFile {
    image: String,
    title: String,
}

fn flyer_file(data: &AppData, id: &str) -> Option<FlyerFile> {
    if let Some(flyer) = data.flyers.iter().find(|f| f.id == id && f.ready()) {
        return Some(FlyerFile {
            image: flyer.image.clone(),
            title: flyer.title.clone(),
        });
    }
    if let Some(ad) = data.ads.iter().find(|a| a.id == id && a.downloadable()) {
        return Some(FlyerFile {
            image: ad.image.clone(),
            title: ad.title.clone(),
        });
    }
    None
}

/// A safe file name for the phone's Downloads folder, built from the flyer
/// headline so a parent sees "summer-camp-signups.png" rather than a long path.
fn flyer_file_name(title: &str, image: &str) -> String {
    let ext = image
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .filter(|e| matches!(e.as_str(), "png" | "jpg" | "jpeg" | "webp" | "gif" | "pdf"))
        .unwrap_or_else(|| "png".to_string());
    let mut base = String::new();
    let mut last_dash = true;
    for ch in title.chars() {
        if ch.is_ascii_alphanumeric() {
            base.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash {
            base.push('-');
            last_dash = true;
        }
    }
    let base = base.trim_matches('-');
    let base = if base.is_empty() { "gym-flyer" } else { base };
    format!("{}.{}", base, ext)
}

struct FlyerPageItem<'a> {
    id: &'a str,
    title: &'a str,
    note: &'a str,
    venue: &'a str,
    image: &'a str,
}

/// The scrollable page parents reach from the FLYERS code on the wall. It lists
/// the full-page flyer shelf first, then any gym-wall notices marked for the
/// flyers page, as a long stack of readable pages.
fn flyers_page(data: &AppData) -> String {
    let mut flyers: Vec<FlyerPageItem> = Vec::new();
    for flyer in &data.flyers {
        if flyer.ready() {
            flyers.push(FlyerPageItem {
                id: &flyer.id,
                title: &flyer.title,
                note: &flyer.note,
                venue: &flyer.venue,
                image: &flyer.image,
            });
        }
    }
    for ad in &data.ads {
        if ad.downloadable() {
            flyers.push(FlyerPageItem {
                id: &ad.id,
                title: &ad.title,
                note: &ad.caption,
                venue: &ad.venue,
                image: &ad.image,
            });
        }
    }

    let mut body = String::new();
    body.push_str(&format!(
        "<p class=\"flyer-count\">{} full-page flyer{} · scroll down to see them all</p>",
        flyers.len(),
        if flyers.len() == 1 { "" } else { "s" }
    ));
    if flyers.is_empty() {
        body.push_str(
            "<div class=\"empty\"><h2>No flyers right now</h2><p>Ask the front desk to add a gym flyer, then scan this code again.</p></div>",
        );
    } else if flyers.len() > 2 {
        // A quick jump strip makes a long stack easy to move through on a phone.
        body.push_str("<nav class=\"flyer-jump\" aria-label=\"Jump to a flyer\">");
        for (index, _item) in flyers.iter().enumerate() {
            body.push_str(&format!(
                "<a href=\"#flyer-{}\">{}</a>",
                index + 1,
                index + 1
            ));
        }
        body.push_str("</nav>");
    }

    for (index, item) in flyers.iter().enumerate() {
        let id = url_encode(item.id);
        let title = if item.title.trim().is_empty() {
            "Gym flyer"
        } else {
            item.title.trim()
        };
        let is_pdf = is_pdf_path(item.image);
        let preview = if is_pdf {
            format!(
                "<div class=\"pdf-poster\"><span>PDF</span><strong>Flyer</strong><em>{}</em></div>",
                esc(&format!("Page {}", index + 1))
            )
        } else {
            format!(
                "<img src=\"/flyers/{id}/image\" alt=\"{title}\" loading=\"lazy\" decoding=\"async\">",
                id = id,
                title = esc(title)
            )
        };
        let open_link = if is_pdf {
            format!(
                "<a class=\"cta secondary\" href=\"/flyers/{id}/image\" target=\"_blank\" rel=\"noopener\">Open PDF</a>",
                id = id
            )
        } else {
            format!(
                "<a class=\"cta secondary\" href=\"/flyers/{id}/image\" target=\"_blank\" rel=\"noopener\">Open full size</a>",
                id = id
            )
        };
        body.push_str(&format!(
            r#"<article class="flyer-card" id="flyer-{number}">
<div class="flyer-sheet">{preview}</div>
<div class="flyer-body">
<div class="flyer-top"><span class="eyebrow">{venue}</span><span class="tag">FLYER {number}</span></div>
<h2>{title}</h2>
{note}
<div class="flyer-actions">
<a class="cta" href="/flyers/{id}/download" download="{file}">{save_label}</a>
{open_link}
</div>
</div>
</article>"#,
            number = index + 1,
            preview = preview,
            id = id,
            title = esc(title),
            venue = if item.venue.trim().is_empty() {
                "Gym flyer".to_string()
            } else {
                esc(item.venue.trim())
            },
            note = if item.note.trim().is_empty() {
                String::new()
            } else {
                format!("<p>{}</p>", esc(item.note.trim()))
            },
            file = esc(&flyer_file_name(title, item.image)),
            save_label = if is_pdf { "Save PDF flyer" } else { "Save this flyer" },
            open_link = open_link,
        ));
    }
    if flyers.len() > 2 {
        body.push_str("<p class=\"back-top\"><a href=\"#top\">Back to top</a></p>");
    }
    body.push_str("<p class=\"hint\"><a href=\"/\">Back to booking</a></p>");
    shell_for(data, 
        "Gym flyers",
        "Full-page flyers from the gym. Scroll down, then save any you want to keep.",
        &body,
    )
}

/// The staff check page reached from the QR on the Gym supplies screen. It is
/// deliberately one form with a name box and plain buttons, so it works on an
/// old phone and never needs a script. The front desk sees every change as
/// soon as the phone sends it.
fn supplies_page(
    data: &AppData,
    flash: Option<&str>,
    ok: bool,
    only: Option<&str>,
) -> String {
    let mut body = String::new();
    let only_item = only.and_then(|id| data.supply_item(id));
    if only.is_some() && only_item.is_none() {
        body.push_str(
            "<div class=\"empty\"><h2>That supply is not on the shelf</h2><p>Ask the front desk to check the shelf label.</p></div><p class=\"hint\"><a href=\"/supplies\">All supplies</a></p>",
        );
        return shell_for(data, 
            "Gym supplies",
            "The back-room checklist for staff.",
            &body,
        );
    }
    if !data.feature_on("consumables_tracking") {
        body.push_str(
            "<div class=\"empty\"><h2>Gym supplies are switched off</h2><p>Ask the front desk to turn them on in Settings &middot; Features &amp; modules.</p></div><p class=\"hint\"><a href=\"/\">Back to booking</a></p>",
        );
        return shell_for(data, 
            "Gym supplies",
            "The back-room checklist for staff.",
            &body,
        );
    }
    if let Some(message) = flash {
        body.push_str(&format!(
            "<div class=\"{}\">{}</div>",
            if ok { "okmsg" } else { "err" },
            esc(message)
        ));
    }
    if let Some(item) = only_item {
        let (status, fg, bg) = match item.status() {
            SupplyStatus::Out => ("OUT", "#8a3b22", "#fbe9e3"),
            SupplyStatus::Low => ("LOW", "#a4601b", "#f6e3c6"),
            SupplyStatus::Ok => ("OK", "#174a37", "#e5f0e9"),
        };
        body.push_str(&format!(
            "<div class=\"card\"><span class=\"eyebrow\">SHELF LABEL</span><div class=\"bigtime\">{}</div><p class=\"hint\" style=\"margin:4px 0 0\">{} left &middot; warn at {}{}</p><p class=\"tag\" style=\"display:inline-block;color:{};background:{}\">{}</p></div>",
            esc(&item.name),
            item.quantity_on_hand,
            item.low_threshold,
            if item.location_note.trim().is_empty() {
                String::new()
            } else {
                format!(" &middot; {}", esc(item.location_note.trim()))
            },
            fg,
            bg,
            status
        ));
        body.push_str("<p class=\"hint\"><a href=\"/supplies\">All supplies</a></p>");
    } else {
        let (stocked, low, out) = data.supply_counts();
        body.push_str(&format!(
            "<div class=\"card\"><span class=\"eyebrow\">BACK ROOM</span><div class=\"bigtime\">{} low &middot; {} out</div><p class=\"hint\" style=\"margin:4px 0 0\">{stocked} suppl{} fine. Count what you use and flag anything running low.</p></div>",
            low,
            out,
            if stocked == 1 { "y is" } else { "ies are" }
        ));
    }
    if data.supplies.is_empty() {
        body.push_str(
            "<div class=\"empty\"><h2>The shelf is empty</h2><p>Ask the front desk to add the gym's supplies first.</p></div><p class=\"hint\"><a href=\"/\">Back to booking</a></p>",
        );
        return shell_for(data, 
            "Gym supplies",
            "The back-room checklist for staff.",
            &body,
        );
    }

    body.push_str("<form method=\"post\" action=\"/supplies/check\">");
    body.push_str(
        "<div class=\"card\"><label for=\"by\" style=\"margin-top:0\">Your name</label><input id=\"by\" name=\"by\" placeholder=\"Coach Riley\" autocomplete=\"name\" required><p class=\"hint\" style=\"margin:8px 2px 0\">The front desk sees who flagged an item. Your name is not used for anything else.</p></div>",
    );

    let mut items: Vec<&ConsumableItem> = data
        .supplies
        .iter()
        .filter(|item| only.map(|id| item.id == id).unwrap_or(true))
        .collect();
    // Group by room first so a person can walk the closet once, then put the
    // urgent items at the top of each group.
    items.sort_by(|a, b| {
        let rank = |item: &ConsumableItem| match item.status() {
            SupplyStatus::Out => 0u8,
            SupplyStatus::Low => 1,
            SupplyStatus::Ok => 2,
        };
        a.category
            .to_lowercase()
            .cmp(&b.category.to_lowercase())
            .then_with(|| rank(a).cmp(&rank(b)))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    let mut category = String::new();
    for item in items {
        if !item.category.eq_ignore_ascii_case(&category) {
            category = item.category.clone();
            let label = if category.trim().is_empty() {
                "OTHER"
            } else {
                category.trim()
            };
            body.push_str(&format!(
                "<p class=\"eyebrow\" style=\"margin:18px 4px 6px\">{}</p>",
                esc(label)
            ));
        }
        let (status, fg, bg) = match item.status() {
            SupplyStatus::Out => ("OUT", "#8a3b22", "#fbe9e3"),
            SupplyStatus::Low => ("LOW", "#a4601b", "#f6e3c6"),
            SupplyStatus::Ok => ("OK", "#174a37", "#e5f0e9"),
        };
        let flagged = if item.low_reported {
            format!(
                "<p class=\"hint\" style=\"margin:4px 0 0;color:#a4601b\">Flagged{}</p>",
                if item.low_reported_by.trim().is_empty() {
                    String::new()
                } else {
                    format!(" by {}", esc(item.low_reported_by.trim()))
                }
            )
        } else {
            String::new()
        };
        let where_line = if item.location_note.trim().is_empty() {
            String::new()
        } else {
            format!(" &middot; {}", esc(item.location_note.trim()))
        };
        body.push_str(&format!(
            r#"<article class="slot" style="display:block;padding:13px 14px">
<div style="display:flex;align-items:flex-start;gap:10px">
<div style="flex:1;min-width:0">
<div class="time"><a href="/supplies/{id}" style="color:inherit;text-decoration:none">{name}</a></div>
<div class="meta">{count} left &middot; warn at {low}{where_line}</div>
{flagged}
</div>
<span class="tag" style="color:{fg};background:{bg}">{status}</span>
</div>
<div class="att-btns" style="margin-top:9px">
<button class="abtn" type="submit" name="action" value="minus:{id}">Used one</button>
<button class="abtn" type="submit" name="action" value="plus:{id}">Add one</button>
{flag_button}
</div>
</article>"#,
            name = esc(&item.name),
            count = item.quantity_on_hand,
            low = item.low_threshold,
            where_line = where_line,
            flagged = flagged,
            fg = fg,
            bg = bg,
            status = status,
            id = esc(&item.id),
            flag_button = if item.low_reported {
                format!(
                    "<button class=\"abtn clear\" type=\"submit\" name=\"action\" value=\"clear:{}\">Clear flag</button>",
                    esc(&item.id)
                )
            } else {
                format!(
                    "<button class=\"abtn late\" type=\"submit\" name=\"action\" value=\"flag:{}\">Flag low</button>",
                    esc(&item.id)
                )
            },
        ));
    }
    body.push_str("</form>");
    body.push_str(
        "<p class=\"hint\">Counting one at a time is fine. A restock above the low line clears an old flag automatically.</p><p class=\"hint\"><a href=\"/\">Back to booking</a></p>",
    );
    if let Some(item) = only_item {
        shell_for(data, 
            &format!("{} — shelf label", item.name),
            "Count this item, add one, or flag it low. The front desk sees it straight away.",
            &body,
        )
    } else {
        shell_for(data, 
            "Gym supplies",
            "The back-room checklist for staff. Count what you use and flag anything running low.",
            &body,
        )
    }
}

/// The same page frame with the gym's own name, logo and colours. Every phone
/// page that knows the desk uses this one, so a parent sees the gym's brand
/// from the booking list through to the confirmation and the coach pages.
fn shell_for(data: &AppData, title: &str, subtitle: &str, body: &str) -> String {
    shell_with_footer_for(
        data,
        title,
        subtitle,
        body,
        "Times update as soon as someone books.<br>First come, first served.",
    )
}

fn shell_with_footer_for(
    data: &AppData,
    title: &str,
    subtitle: &str,
    body: &str,
    footer: &str,
) -> String {
    shell_render(&data.brand.for_web(), title, subtitle, body, footer)
}

/// The one place that turns a brand into a phone page. The "Apply to QR
/// portals, printable sheets & flyers" switch is honoured before this runs, so
/// a gym that leaves it off keeps the original clean page exactly.
fn shell_render(
    brand: &BrandConfig,
    title: &str,
    subtitle: &str,
    body: &str,
    footer: &str,
) -> String {
    let name = esc(brand.display_name());
    let initials = esc(&brand.initials());
    let tagline = brand
        .tagline_text()
        .map(|text| format!("<span class=\"tagline\">{}</span>", esc(text)))
        .unwrap_or_default();
    let primary = brand.primary_color;
    let theme = format!("#{:02x}{:02x}{:02x}", primary[0], primary[1], primary[2]);
    let logo = brand
        .logo_path
        .as_ref()
        .filter(|path| path.exists())
        .map(|_| "<img class=\"markimg\" src=\"/brand/logo\" alt=\"\">".to_string())
        .unwrap_or_else(|| format!("<span class=\"mark\">{initials}</span>"));
    let brand_style = brand_style(brand);
    format!(r##"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1,viewport-fit=cover"><meta name="theme-color" content="{theme}"><title>{title} - {name}</title><style>{css}{brand_style}</style></head><body id="top"><div class="top"><div class="brand">{logo}{name}{tagline}</div><h1>{title}</h1><p class="sub">{subtitle}</p></div><div class="wrap">{body}</div><div class="wrap" style="padding-top:0"><p class="foot">{footer}</p></div></body></html>"##,
        title = esc(title),
        subtitle = esc(subtitle),
        name = name,
        theme = theme,
        logo = logo,
        tagline = tagline,
        brand_style = brand_style,
        css = css(),
        body = body,
        footer = footer
    )
}

/// Only the gym's own palette needs an override; the default brand already
/// matches the built-in cream and forest-green stylesheet byte for byte.
fn brand_style(brand: &BrandConfig) -> String {
    let primary = brand.primary_color;
    if primary == default_brand_primary() {
        return String::new();
    }
    let soft = blend_rgb([255, 255, 255], primary, 0.13);
    let line = blend_rgb([255, 255, 255], primary, 0.30);
    let wash = blend_rgb([255, 255, 255], primary, 0.055);
    let second = shade_rgb(primary, 1.18);
    let third = shade_rgb(primary, 1.35);
    let deep = shade_rgb(primary, 0.78);
    format!(
        ":root{{--green:#{p};--green-rgb:{r},{g},{b};--green-2:#{second};--green-3:#{third};--green-deep:#{deep};--green-deep-rgb:{dr},{dg},{db};--green-soft:#{soft};--green-line:#{line};--green-wash:#{wash}}}",
        p = hex_rgb(primary),
        r = primary[0],
        g = primary[1],
        b = primary[2],
        second = hex_rgb(second),
        third = hex_rgb(third),
        deep = hex_rgb(deep),
        dr = deep[0],
        dg = deep[1],
        db = deep[2],
        soft = hex_rgb(soft),
        line = hex_rgb(line),
        wash = hex_rgb(wash),
    )
}

fn hex_rgb(rgb: [u8; 3]) -> String {
    format!("{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

fn open_count_between(
    data: &AppData,
    coach_filter: Option<&str>,
    from: NaiveDate,
    to: NaiveDate,
) -> usize {
    let from_key = date_key(from);
    let to_key = date_key(to);
    data.slots
        .iter()
        .filter(|s| {
            s.date.as_str() >= from_key.as_str()
                && s.date.as_str() <= to_key.as_str()
                && coach_filter.map(|c| c == s.coach_id).unwrap_or(true)
                && data.slot_is_open(s)
                // A time that already started today is no longer a choice, so
                // it must not be counted as open on the month card either.
                && !slot_in_past(&s.date, s.start)
        })
        .count()
}

fn slots_page(data: &AppData, coach_filter: Option<&str>, flash: Option<&str>) -> String {
    slots_page_month(data, coach_filter, flash, month_first(today()), None)
}

fn month_href(month: NaiveDate, coach_filter: Option<&str>) -> String {
    let mut href = format!("/?month={}", month.format("%Y-%m"));
    if let Some(id) = coach_filter {
        href.push_str(&format!("&coach={}", url_encode(id)));
    }
    href
}

fn day_href(day: NaiveDate, coach_filter: Option<&str>) -> String {
    let mut href = format!("/?day={}", date_key(day));
    if let Some(id) = coach_filter {
        href.push_str(&format!("&coach={}", url_encode(id)));
    }
    href
}

/// Open, booked and closed time counts for one day, across one coach or all.
fn day_counts(data: &AppData, coach_filter: Option<&str>, key: &str) -> (usize, usize, usize) {
    let mut open = 0;
    let mut booked = 0;
    let mut closed = 0;
    for slot in data.slots.iter().filter(|s| {
        s.date == key
            && coach_filter.map(|c| c == s.coach_id).unwrap_or(true)
            && !slot_in_past(&s.date, s.start)
    }) {
        if slot.booking.is_some() {
            booked += 1;
        } else if data.slot_is_open(slot) {
            open += 1;
        } else {
            closed += 1;
        }
    }
    (open, booked, closed)
}

fn month_open_count(data: &AppData, coach_filter: Option<&str>, month: NaiveDate) -> usize {
    let from = month_first(month);
    let to = add_months(month, 1) - Duration::days(1);
    open_count_between(data, coach_filter, from, to)
}

/// A phone-sized month calendar. Every day shows whether it has open times,
/// is booked up, is closed or has nothing on it. Tapping a day with times opens
/// that day's list.
fn month_card(
    data: &AppData,
    coach_filter: Option<&str>,
    month: NaiveDate,
    focus: Option<NaiveDate>,
) -> String {
    let today = today();
    let month = month_first(month);
    let grid_start = month_grid_start(month);
    let open_total = month_open_count(data, coach_filter, month);
    let mut html = String::from("<div class=\"month\">");
    html.push_str(&format!(
        "<div class=\"month-head\"><a class=\"mnav\" href=\"{}\" aria-label=\"Previous month\">‹</a><b>{}</b><a class=\"mnav\" href=\"{}\" aria-label=\"Next month\">›</a><a class=\"mtoday\" href=\"/\">Today</a></div>",
        esc(&month_href(add_months(month, -1), coach_filter)),
        esc(&month_label(month)),
        esc(&month_href(add_months(month, 1), coach_filter))
    ));
    html.push_str(&format!(
        "<p class=\"month-sum\">{} open time{} this month</p>",
        open_total,
        if open_total == 1 { "" } else { "s" }
    ));
    if focus.is_some() {
        html.push_str(&format!(
            "<a class=\"mall\" href=\"{}\">See the whole month</a>",
            esc(&month_href(month, coach_filter))
        ));
    }
    html.push_str("<div class=\"month-days\">");
    for name in ["M", "T", "W", "T", "F", "S", "S"] {
        html.push_str(&format!("<span class=\"wd\">{}</span>", name));
    }
    for cell in 0..42 {
        let day = grid_start + Duration::days(cell);
        let key = date_key(day);
        let in_month = day.month() == month.month() && day.year() == month.year();
        let (open, booked, closed) = day_counts(data, coach_filter, &key);
        let blocked = data
            .blocks
            .iter()
            .any(|b| b.covers(&key) && coach_filter.map(|c| c == b.coach_id).unwrap_or(true));
        let past = day < today;
        let selected = focus.map(|f| f == day).unwrap_or(false);
        let mut class = String::from("mday");
        if !in_month {
            class.push_str(" out");
        }
        if past {
            class.push_str(" past");
        }
        if day == today {
            class.push_str(" today");
        }
        if selected {
            class.push_str(" on");
        }
        if in_month && !past {
            if open > 0 {
                class.push_str(" open");
            } else if booked > 0 {
                class.push_str(" booked");
            } else if blocked || closed > 0 {
                class.push_str(" closed");
            }
        }
        let small = if !in_month || past {
            String::new()
        } else if open > 0 {
            format!("{} open", open)
        } else if booked > 0 {
            "Full".to_string()
        } else if blocked || closed > 0 {
            "Closed".to_string()
        } else {
            String::new()
        };
        let body = format!(
            "<span class=\"md\">{}</span><small>{}</small>",
            day.day(),
            esc(&small)
        );
        if in_month && !past && (open > 0 || booked > 0) {
            html.push_str(&format!(
                "<a class=\"{}\" href=\"{}\">{}</a>",
                class,
                esc(&day_href(day, coach_filter)),
                body
            ));
        } else {
            html.push_str(&format!("<div class=\"{}\">{}</div>", class, body));
        }
    }
    html.push_str("</div>");
    html.push_str("<div class=\"month-legend\"><span><i style=\"background:#cfe3d8\"></i>Open</span><span><i style=\"background:#ecd6b0\"></i>Booked</span><span><i style=\"background:#ded7c8\"></i>Closed</span></div>");
    html.push_str("</div>");
    html
}

fn slot_row(data: &AppData, coach_filter: Option<&str>, slot: &Slot) -> String {
    let time = format!(
        "{} – {}",
        fmt_time(slot.start),
        fmt_time(slot.start + slot.duration)
    );
    let mut meta = format!("{} min", slot.duration);
    let gym_fee = data.gym_fee_for_coach(&slot.coach_id);
    // Parents care about the total. Show it first, then the split, so a gym fee
    // is never mistaken for an optional extra.
    if slot.price_cents > 0 {
        if gym_fee > 0 {
            meta.push_str(&format!(
                " · {} ({} + {} gym)",
                fmt_money(slot.price_cents + gym_fee),
                fmt_money(slot.price_cents),
                fmt_money(gym_fee)
            ));
        } else {
            meta.push_str(&format!(" · {}", fmt_money(slot.price_cents)));
        }
    } else if gym_fee > 0 {
        meta.push_str(&format!(" · {} gym", fmt_money(gym_fee)));
    }
    if let Some(c) = data.coach(&slot.coach_id) {
        if coach_filter.is_none() {
            meta.push_str(&format!(" · {}", c.name));
        }
        if !slot.location.is_empty() {
            meta.push_str(&format!(" · {}", slot.location));
        }
    }
    if let Some(booking_id) = &slot.booking {
        let pending = data
            .booking(booking_id)
            .map(|b| b.is_pending())
            .unwrap_or(false);
        if pending {
            format!(
                "<div class=\"slot held\"><div><div class=\"time\">{}</div><div class=\"meta\">{}</div></div><span class=\"tag held\">Awaiting coach</span></div>",
                esc(&time),
                esc(&meta)
            )
        } else {
            format!(
                "<div class=\"slot booked\"><div><div class=\"time\">{}</div><div class=\"meta\">{}</div></div><span class=\"tag\">Booked</span></div>",
                esc(&time),
                esc(&meta)
            )
        }
    } else {
        format!(
            "<a class=\"slot\" href=\"/book?slot={}\"><div><div class=\"time\">{}</div><div class=\"meta\">{}</div></div><span class=\"pick\">Book</span></a>",
            esc(&slot.id),
            esc(&time),
            esc(&meta)
        )
    }
}

fn slots_page_month(
    data: &AppData,
    coach_filter: Option<&str>,
    flash: Option<&str>,
    month: NaiveDate,
    focus: Option<NaiveDate>,
) -> String {
    let coach = coach_filter.and_then(|id| data.coach(id));
    let title = coach
        .map(|c| format!("Book a lesson with {}", c.name))
        .unwrap_or_else(|| "Book a private lesson".to_string());
    let subtitle = coach
        .map(|c| {
            let mut s = format!("{} · {}", c.sport, c.venue);
            if c.rate_cents > 0 {
                s.push_str(&format!(" · {} per hour", fmt_money(c.rate_cents)));
            }
            s
        })
        .unwrap_or_else(|| {
            if data.instant_book {
                "Pick a day, then a time. Your pick is booked right away.".to_string()
            } else {
                "Pick a day, then a time. The coach accepts it when you arrive.".to_string()
            }
        });

    // Late on the last day of a month the next open time can already be in the
    // following month. Start the page on the next month that has an open time
    // so a parent never lands on a page of only past days.
    let mut month = month_first(month);
    if focus.is_none() {
        for _ in 0..12 {
            if month_open_count(data, coach_filter, month) > 0 {
                break;
            }
            month = add_months(month, 1);
        }
    }
    let mut body = String::new();
    if let Some(msg) = flash {
        body.push_str(&format!("<div class=\"err\">{}</div>", esc(msg)));
    }
    body.push_str(&format!(
        "<div class=\"manage-top\"><span class=\"hint\" style=\"margin:0;text-align:left\">{}</span><a href=\"/my\">Manage a lesson</a></div>",
        if data.instant_book {
            "Picking a time books it right away — first come, first served."
        } else {
            "Picking a time holds it. The coach accepts when you arrive."
        }
    ));
    body.push_str(&month_card(data, coach_filter, month, focus));

    let mut groups = 0;
    let mut days: Vec<NaiveDate> = Vec::new();
    if let Some(day) = focus {
        days.push(day);
    } else {
        let start = month_first(month);
        let end = add_months(month, 1) - Duration::days(1);
        let mut day = start;
        while day <= end {
            days.push(day);
            day += Duration::days(1);
        }
    }

    let today_key_start = today();
    for day in days {
        // Never offer a day that is already behind the family. The month grid
        // greys past days out; the list below it must agree with the grid.
        if day < today_key_start {
            continue;
        }
        let key = date_key(day);
        let mut slots: Vec<&Slot> = data
            .slots
            .iter()
            .filter(|s| {
                s.date == key && coach_filter.map(|c| c == s.coach_id).unwrap_or(true)
            })
            // A time inside a blackout or a gym class is not a choice for a
            // parent, so it disappears. Times already booked stay visible so
            // everyone can see the day is filling up.
            .filter(|s| s.booking.is_some() || data.slot_is_open(s))
            // Earlier times today have already started. They are no more
            // bookable than yesterday, so drop them from the list too.
            .filter(|s| !slot_in_past(&s.date, s.start))
            .collect();
        if slots.is_empty() {
            continue;
        }
        slots.sort_by_key(|s| s.start);
        let open = slots.iter().filter(|s| data.slot_is_open(s)).count();
        groups += 1;
        let heading = if open > 0 {
            format!("{} · {} open", fmt_day_long(day), open)
        } else {
            format!("{} · full", fmt_day_long(day))
        };
        body.push_str(&format!(
            "<div class=\"day\" id=\"d-{}\"><h2>{}</h2>",
            esc(&key),
            esc(&heading)
        ));
        for slot in slots {
            body.push_str(&slot_row(data, coach_filter, slot));
        }
        body.push_str("</div>");
    }

    if groups == 0 {
        let heading = if focus.is_some() {
            format!("No open times on {}", focus.map(fmt_day_long).unwrap_or_default())
        } else {
            format!("Nothing open in {}", month_label(month))
        };
        body.push_str(&format!(
            "<div class=\"empty\"><h2>{}</h2><p>The coach may still be opening their schedule. Try another month, or ask the coach when new times go up.</p></div>",
            esc(&heading)
        ));
        let prev = add_months(month, -1);
        let next = add_months(month, 1);
        // Only point at another month when it still has a time a family can
        // claim, never at a month full of past lessons.
        if month_open_count(data, coach_filter, prev) > 0 {
            body.push_str(&format!(
                "<a class=\"cta secondary\" href=\"{}\">See {}</a>",
                esc(&month_href(prev, coach_filter)),
                esc(&month_label(prev))
            ));
        }
        if month_open_count(data, coach_filter, next) > 0 {
            body.push_str(&format!(
                "<a class=\"cta secondary\" href=\"{}\">See {}</a>",
                esc(&month_href(next, coach_filter)),
                esc(&month_label(next))
            ));
        }
    }

    shell_for(data, &title, &subtitle, &body)
}

fn booking_form(data: &AppData, slot: &Slot, error: Option<&str>) -> String {
    let coach = data.coach(&slot.coach_id);
    let title = "Request your time".to_string();
    let subtitle = "Add a few details and hold the spot. The coach accepts it when you arrive.".to_string();
    let time = format!(
        "{} – {}",
        fmt_time(slot.start),
        fmt_time(slot.start + slot.duration)
    );
    let day = parse_date(&slot.date)
        .map(fmt_day_long)
        .unwrap_or_else(|| slot.date.clone());
    let mut meta = format!("{} · {} min", day, slot.duration);
    if !slot.location.is_empty() {
        meta.push_str(&format!(" · {}", slot.location));
    }
    if let Some(c) = coach {
        meta.push_str(&format!(" · {}", c.name));
    }

    let mut body = String::new();
    if let Some(err) = error {
        body.push_str(&format!("<div class=\"err\">{}</div>", esc(err)));
    }
    body.push_str(&format!(
        "<div class=\"card\"><div class=\"eyebrow\">You are booking</div><div class=\"bigtime\">{}</div><div class=\"meta\" style=\"margin-top:6px\">{}</div></div>",
        esc(&time),
        esc(&meta)
    ));
    let gym = data.gym_for_coach(&slot.coach_id);
    let gym_fee = gym.map(|g| g.fee_cents).unwrap_or(0);
    if slot.price_cents > 0 || gym_fee > 0 {
        body.push_str("<div class=\"card\" style=\"padding:16px 18px\"><div class=\"eyebrow\">What you pay</div>");
        if slot.price_cents > 0 {
            body.push_str(&format!(
                "<div class=\"detail\"><span>Lesson</span><b>{}</b></div>",
                esc(&fmt_money(slot.price_cents))
            ));
        }
        if gym_fee > 0 {
            body.push_str(&format!(
                "<div class=\"detail\"><span>{} gym fee</span><b>{}</b></div>",
                esc(gym.map(|g| g.name.as_str()).unwrap_or("Gym")),
                esc(&fmt_money(gym_fee))
            ));
        }
        body.push_str(&format!(
            "<div class=\"detail\"><span>Total</span><b>{}</b></div>",
            esc(&fmt_money(slot.price_cents + gym_fee))
        ));
        if gym_fee > 0 {
            body.push_str("<p class=\"hint\" style=\"text-align:left;margin:8px 0 0\">The gym fee is paid to the gym; the lesson fee goes to your coach.</p>");
        }
        body.push_str("</div>");
    }
    body.push_str(&format!(
        r#"<form method="post" action="/book"><input type="hidden" name="slot" value="{}">
<label for="parent">Your name</label><input id="parent" name="parent" required placeholder="e.g. Jamie Rivera">
<label for="phone">Phone number</label><input id="phone" name="phone" type="tel" required placeholder="So the coach can reach you">
<label for="child">Player's name <span style="font-weight:500;color:#8a968f">(optional)</span></label><input id="child" name="child" placeholder="e.g. Sam, age 9">
<label for="email">Email <span style="font-weight:500;color:#8a968f">(optional)</span></label><input id="email" name="email" type="email" placeholder="you@example.com">
<label for="note">Anything the coach should know? <span style="font-weight:500;color:#8a968f">(optional)</span></label><textarea id="note" name="note" placeholder="Skill level, goals, questions..."></textarea>
<button class="cta" type="submit">{}</button></form>
<a class="back" href="/{}">← Back to open times</a>"#,
        esc(&slot.id),
        coach.map(|c| format!("?coach={}", c.id)).unwrap_or_default(),
        if data.instant_book {
            "Book this time"
        } else {
            "Send request to coach"
        }
    ));

    shell_for(data, &title, &subtitle, &body)
}

fn confirmation_page(data: &AppData, booking: &Booking) -> String {
    let slot = data.slot(&booking.slot_id);
    let coach = data.coach(&booking.coach_id);
    let gym = data.gym_for_coach(&booking.coach_id);
    let pending = booking.is_pending();
    let title = if pending {
        "Request sent".to_string()
    } else {
        "You're booked!".to_string()
    };
    let subtitle = if pending {
        "The time is held for your coach to accept.".to_string()
    } else {
        "The time is now held for you.".to_string()
    };

    let mut body = String::new();
    if pending {
        body.push_str("<div class=\"done\"><div class=\"check\" style=\"background:#b46b1e\">…</div><h2>Request sent</h2><p>Your time is held. The coach accepts it when you arrive — nothing is charged yet.</p></div>");
    } else {
        body.push_str("<div class=\"done\"><div class=\"check\">✓</div><h2>You're booked!</h2><p>Your spot is saved. The coach has your details.</p></div>");
    }

    body.push_str("<div class=\"card\">");
    if let Some(slot) = slot {
        body.push_str(&format!(
            "<div class=\"detail\"><span>When</span><b>{}, {}</b></div>",
            esc(&parse_date(&slot.date).map(fmt_day_long).unwrap_or_else(|| slot.date.clone())),
            esc(&format!(
                "{} – {}",
                fmt_time(slot.start),
                fmt_time(slot.start + slot.duration)
            ))
        ));
        if !slot.location.is_empty() {
            body.push_str(&format!(
                "<div class=\"detail\"><span>Where</span><b>{}</b></div>",
                esc(&slot.location)
            ));
        }
    }
    body.push_str(&format!(
        "<div class=\"detail\"><span>Coach</span><b>{}</b></div>",
        esc(&coach.map(|c| c.name.clone()).unwrap_or_else(|| "Coach".into()))
    ));
    body.push_str(&format!(
        "<div class=\"detail\"><span>Parent</span><b>{}</b></div>",
        esc(&booking.parent)
    ));
    if !booking.child.is_empty() {
        body.push_str(&format!(
            "<div class=\"detail\"><span>Player</span><b>{}</b></div>",
            esc(&booking.child)
        ));
    }
    let lesson_cents = data.booking_lesson_cents(booking);
    let gym_cents = data.booking_gym_cents(booking);
    if lesson_cents > 0 {
        body.push_str(&format!(
            "<div class=\"detail\"><span>{}</span><b>{}</b></div>",
            if booking.is_no_show() {
                "No-show fee"
            } else {
                "Lesson fee"
            },
            esc(&fmt_money(lesson_cents))
        ));
    }
    if gym_cents > 0 {
        body.push_str(&format!(
            "<div class=\"detail\"><span>{} gym fee</span><b>{}</b></div>",
            esc(gym.map(|g| g.name.as_str()).unwrap_or("Gym")),
            esc(&fmt_money(gym_cents))
        ));
    }
    let total_cents = lesson_cents + gym_cents;
    if total_cents > 0 {
        body.push_str(&format!(
            "<div class=\"detail\"><span>Total</span><b>{}</b></div>",
            esc(&fmt_money(total_cents))
        ));
    } else if booking.is_no_show() {
        body.push_str("<div class=\"detail\"><span>Missed lesson</span><b>No charge</b></div>");
    }
    body.push_str("</div>");

    body.push_str(&format!(
        "<div class=\"codebox\"><div class=\"eyebrow\">Your lesson code</div><div class=\"code\">{}</div><p>Keep this code. Use it to move or cancel this lesson.</p></div>",
        esc(&booking.code())
    ));
    body.push_str(&on_way_card(data, booking));
    body.push_str(&format!(
        "<a class=\"cta secondary\" href=\"/my?code={}\">Manage this lesson</a>",
        esc(&url_encode(&booking.code()))
    ));

    if pending {
        if booking.gym_charge_cents() > 0 {
            body.push_str("<div class=\"paybox\"><h3>Payment comes later</h3><p>Your coach accepts the lesson first. Then you pay the lesson fee to your coach and the gym fee to the gym — nothing is charged now.</p></div>");
        } else {
            body.push_str("<div class=\"paybox\"><h3>Payment comes later</h3><p>Your coach accepts the lesson first. Then pay with Venmo or PayPal at the lesson — no charge now.</p></div>");
        }
    } else if total_cents > 0 {
        if let Some(coach) = coach {
            if lesson_cents > 0 {
                let fee_name = if booking.is_no_show() {
                    "no-show fee"
                } else {
                    "lesson fee"
                };
                body.push_str(&format!(
                    "<div class=\"paybox\"><h3>Pay your coach</h3><p>Tap a button to pay the {} in your own Venmo or PayPal app. You can also screenshot the coach's payment code at the lesson.</p>",
                    fee_name
                ));
                if !coach.venmo.is_empty() {
                    body.push_str(&format!(
                        "<a class=\"pay\" href=\"{}\">Pay {} with Venmo</a>",
                        esc(&venmo_link(
                            &coach.venmo,
                            lesson_cents,
                            &format!("{} {}", coach.sport, fee_name)
                        )),
                        esc(&fmt_money(lesson_cents))
                    ));
                }
                if !coach.paypal.is_empty() {
                    body.push_str(&format!(
                        "<a class=\"pay alt\" href=\"{}\">Pay {} with PayPal</a>",
                        esc(&paypal_link(&coach.paypal, lesson_cents)),
                        esc(&fmt_money(lesson_cents))
                    ));
                }
                if coach.venmo.is_empty() && coach.paypal.is_empty() {
                    body.push_str("<p style=\"margin-top:12px\">The coach will collect this fee at the lesson.</p>");
                }
                body.push_str("</div>");
            }
        }
        if gym_cents > 0 {
            let gym_name = gym.map(|g| g.name.clone()).unwrap_or_else(|| "Gym".into());
            body.push_str(&format!(
                "<div class=\"paybox\" style=\"background:#fff;border-color:#e9e2d5\"><h3>Pay the gym</h3><p>{}'s separate gym fee is paid straight to the gym, not to your coach.</p>",
                esc(&gym_name)
            ));
            if let Some(gym) = gym {
                if !gym.venmo.is_empty() {
                    body.push_str(&format!(
                        "<a class=\"pay\" href=\"{}\">Pay {} gym fee with Venmo</a>",
                        esc(&venmo_link(
                            &gym.venmo,
                            gym_cents,
                            &format!("{} gym fee", gym_name)
                        )),
                        esc(&fmt_money(gym_cents))
                    ));
                }
                if !gym.paypal.is_empty() {
                    body.push_str(&format!(
                        "<a class=\"pay alt\" href=\"{}\">Pay {} gym fee with PayPal</a>",
                        esc(&paypal_link(&gym.paypal, gym_cents)),
                        esc(&fmt_money(gym_cents))
                    ));
                }
                if gym.venmo.is_empty() && gym.paypal.is_empty() {
                    body.push_str("<p style=\"margin-top:12px\">The gym collects its fee at the front desk.</p>");
                }
            }
            body.push_str("</div>");
        }
    }

    if !pending {
        if let Some(link) = crate::calendar::google_url(data, booking) {
            body.push_str(
                "<div class=\"paybox\" style=\"background:#fff;border-color:#e9e2d5\"><h3>Save the time</h3><p>Add the lesson to your phone calendar so you do not miss it.</p>",
            );
            body.push_str(&format!(
                "<a class=\"pay\" href=\"{}\" target=\"_blank\" rel=\"noopener\">Add to Google Calendar</a>",
                esc(&link)
            ));
            body.push_str(&format!(
                "<a class=\"cta secondary\" style=\"margin-top:8px\" href=\"/calendar/{}.ics\">Add to iPhone or Android calendar</a>",
                esc(&booking.id)
            ));
            body.push_str("</div>");
        }
    }

    body.push_str(&format!(
        "<a class=\"cta secondary\" href=\"/{}\">Book another time</a>",
        coach.map(|c| format!("?coach={}", c.id)).unwrap_or_default()
    ));

    shell_for(data, &title, &subtitle, &body)
}

fn manage_lookup_page(data: &AppData, error: Option<&str>, moved: bool) -> String {
    let mut body = String::new();
    if moved {
        body.push_str("<div class=\"paybox\" style=\"background:#e5f0e9;border-color:#c6dbd0\"><p style=\"color:#1e5c45;font-weight:650;margin:0\">Your lesson was moved. Your coach will accept the new time.</p></div>");
    }
    if let Some(err) = error {
        body.push_str(&format!("<div class=\"err\">{}</div>", esc(err)));
    }
    body.push_str(
        r#"<div class="card"><div class="eyebrow">Find your lesson</div>
<p style="margin:6px 0 0;color:#6b7a72;font-size:14px">Type the code from your booking page. It looks like <b>K7M-2QP</b>.</p>
<form method="post" action="/my">
<label for="code">Your lesson code</label>
<input id="code" name="code" autofocus autocomplete="off" autocapitalize="characters" spellcheck="false" placeholder="K7M-2QP" style="text-align:center;text-transform:uppercase;letter-spacing:.14em;font-size:22px;font-weight:700">
<button class="cta" type="submit">Find my lesson</button></form></div>
<a class="back" href="/">← Back to open times</a>"#,
    );
    shell_for(data, 
        "Manage your lesson",
        "Move or cancel a lesson you already booked.",
        &body,
    )
}

fn booking_total(data: &AppData, booking: &Booking) -> (u32, u32) {
    (data.booking_lesson_cents(booking), data.booking_gym_cents(booking))
}

/// The family's own walkie button. It sits on the confirmation and manage
/// pages, uses the same POST as the phone form, and shows the desk's answer
/// the next time the page is opened or refreshed.
fn on_way_card(data: &AppData, booking: &Booking) -> String {
    let past = data
        .slot(&booking.slot_id)
        .map(|slot| slot_in_past(&slot.date, slot.start))
        .unwrap_or(false);
    if past {
        return String::new();
    }
    let code = booking.code();
    let latest = data.pager_latest_on_way(&booking.id);
    let open = latest.map(|call| call.is_open()).unwrap_or(false);
    let mut body = String::new();
    body.push_str("<div class=\"card\">");
    body.push_str("<div class=\"eyebrow\">Coach radio · optional</div>");
    body.push_str("<div class=\"who\">I'm on my way</div>");
    body.push_str("<div class=\"meta\">The front desk hears a chirp and can answer right here.</div>");
    if let Some(call) = latest {
        if !call.note.trim().is_empty() {
            body.push_str(&format!(
                "<p class=\"hint\" style=\"text-align:left;margin:12px 0 0\">Your note: “{}”</p>",
                esc(&call.note)
            ));
        }
        if !call.reply.trim().is_empty() {
            body.push_str(&format!(
                "<div class=\"paybox\" style=\"background:#e5f0e9;border-color:#c6dbd0;margin-top:12px\"><h3 style=\"color:#174a37\">The desk says</h3><p style=\"color:#1e5c45;margin:0\">{}</p></div>",
                esc(&call.reply)
            ));
        } else if open {
            body.push_str(
                "<p class=\"hint\" style=\"text-align:left;margin:12px 0 0\">The desk has your call and will answer on this page.</p>",
            );
        }
    }
    let buzz = if data.pager.phone_vibrate {
        " onclick=\"try{navigator.vibrate(35)}catch(e){}\""
    } else {
        ""
    };
    body.push_str(&format!(
        "<form method=\"post\" action=\"/my/onway\"><input type=\"hidden\" name=\"code\" value=\"{}\"><input type=\"text\" name=\"note\" maxlength=\"120\" placeholder=\"Optional note, like running 10 minutes late\" style=\"width:100%;box-sizing:border-box;border:1px solid #e3ddcf;border-radius:10px;padding:10px 12px;font:inherit;font-size:14px;margin:12px 0 9px\"><button class=\"cta\" type=\"submit\"{}>{}</button></form>",
        esc(&code),
        buzz,
        if open {
            "Send an update"
        } else {
            "I'm on my way"
        }
    ));
    body.push_str("<p class=\"hint\">This only tells the front desk. It does not change or cancel your lesson.</p>");
    body.push_str("</div>");
    body
}

fn manage_booking_page(data: &AppData, booking: &Booking, moved: bool, onway: bool) -> String {
    let slot = data.slot(&booking.slot_id);
    let coach = data.coach(&booking.coach_id);
    let pending = booking.is_pending();
    let past = slot
        .map(|s| slot_in_past(&s.date, s.start))
        .unwrap_or(false);
    let code = booking.code();
    let (lesson_cents, gym_cents) = booking_total(data, booking);

    let mut body = String::new();
    if moved {
        body.push_str("<div class=\"paybox\" style=\"background:#e5f0e9;border-color:#c6dbd0\"><p style=\"color:#1e5c45;font-weight:650;margin:0\">Your lesson was moved. Your coach will accept the new time.</p></div>");
    }
    if onway {
        body.push_str("<div class=\"paybox\" style=\"background:#e5f0e9;border-color:#c6dbd0\"><p style=\"color:#1e5c45;font-weight:650;margin:0\">The desk knows you're on your way. Their answer appears below.</p></div>");
    }

    body.push_str("<div class=\"card\">");
    if pending {
        body.push_str("<span class=\"state wait\">Awaiting coach</span>");
    } else if past {
        body.push_str("<span class=\"state ok\">Finished</span>");
    } else {
        body.push_str("<span class=\"state ok\">Confirmed</span>");
    }
    if let Some(slot) = slot {
        let day = parse_date(&slot.date)
            .map(fmt_day_long)
            .unwrap_or_else(|| slot.date.clone());
        body.push_str(&format!(
            "<div class=\"bigtime\">{}</div><div class=\"meta\" style=\"margin-top:5px\">{}</div>",
            esc(&format!(
                "{} – {}",
                fmt_time(slot.start),
                fmt_time(slot.start + slot.duration)
            )),
            esc(&format!("{} · {} min", day, slot.duration))
        ));
        body.push_str("<div style=\"margin-top:14px\">");
        if !slot.location.is_empty() {
            body.push_str(&format!(
                "<div class=\"detail\"><span>Where</span><b>{}</b></div>",
                esc(&slot.location)
            ));
        }
        if let Some(c) = coach {
            body.push_str(&format!(
                "<div class=\"detail\"><span>Coach</span><b>{}</b></div>",
                esc(&c.name)
            ));
        }
        body.push_str(&format!(
            "<div class=\"detail\"><span>Parent</span><b>{}</b></div>",
            esc(&booking.parent)
        ));
        if !booking.child.is_empty() {
            body.push_str(&format!(
                "<div class=\"detail\"><span>Player</span><b>{}</b></div>",
                esc(&booking.child)
            ));
        }
        if lesson_cents > 0 {
            body.push_str(&format!(
                "<div class=\"detail\"><span>{}</span><b>{}</b></div>",
                if booking.is_no_show() {
                    "No-show fee"
                } else {
                    "Lesson fee"
                },
                esc(&fmt_money(lesson_cents))
            ));
        }
        if gym_cents > 0 {
            let gym_name = data
                .gym_for_coach(&booking.coach_id)
                .map(|g| g.name.clone())
                .unwrap_or_else(|| "Gym".into());
            body.push_str(&format!(
                "<div class=\"detail\"><span>{} gym fee</span><b>{}</b></div>",
                esc(&gym_name),
                esc(&fmt_money(gym_cents))
            ));
        }
        if lesson_cents + gym_cents > 0 {
            body.push_str(&format!(
                "<div class=\"detail\"><span>Total</span><b>{}</b></div>",
                esc(&fmt_money(lesson_cents + gym_cents))
            ));
        } else if booking.is_no_show() {
            body.push_str("<div class=\"detail\"><span>Missed lesson</span><b>No charge</b></div>");
        }
        body.push_str("</div>");
    }
    body.push_str("</div>");

    body.push_str(&format!(
        "<div class=\"codebox\"><div class=\"eyebrow\">Your lesson code</div><div class=\"code\">{}</div><p>Keep this code. It finds this lesson again.</p></div>",
        esc(&code)
    ));

    body.push_str(&on_way_card(data, booking));

    if past {
        body.push_str("<p class=\"hint\">This lesson time has already passed.</p>");
    } else if data.parent_move_blocked(booking) {
        body.push_str(&format!(
            "<p class=\"hint\">Online changes have closed for this lesson ({}). Call or text your coach and they can move it or free the time for another family.</p>",
            esc(&data.cancel_cutoff_label())
        ));
        if let Some(c) = data.coach(&booking.coach_id) {
            if !c.phone.trim().is_empty() {
                body.push_str(&format!(
                    "<a class=\"cta\" href=\"tel:{}\">Call {}</a>",
                    esc(c.phone.trim()),
                    esc(&c.name)
                ));
            }
        }
    } else {
        body.push_str(&format!(
            "<a class=\"cta\" href=\"/my/move?code={}\">Move to another time</a>",
            esc(&url_encode(&code))
        ));
        {
            body.push_str(&format!(
                "<a class=\"cta secondary\" style=\"color:#a43e2d;border-color:#e3b9ae\" href=\"/my/cancel?code={}\">I can't make it — cancel</a>",
                esc(&url_encode(&code))
            ));
        }
    }
    body.push_str("<a class=\"back\" href=\"/\">← Back to open times</a>");
    shell_for(data, 
        "Your lesson",
        "Everything about this booking in one place.",
        &body,
    )
}

fn cancel_confirm_page(data: &AppData, booking: &Booking) -> String {
    let slot = data.slot(&booking.slot_id);
    let coach = data.coach(&booking.coach_id);
    let code = booking.code();
    let mut body = String::new();
    body.push_str("<div class=\"card\"><div class=\"eyebrow\">Cancel this lesson?</div>");
    if let Some(slot) = slot {
        let day = parse_date(&slot.date)
            .map(fmt_day_long)
            .unwrap_or_else(|| slot.date.clone());
        body.push_str(&format!(
            "<div class=\"bigtime\">{}</div><div class=\"meta\" style=\"margin-top:5px\">{}</div>",
            esc(&format!(
                "{} – {}",
                fmt_time(slot.start),
                fmt_time(slot.start + slot.duration)
            )),
            esc(&format!("{} · {}", day, booking.parent))
        ));
    }
    if let Some(c) = coach {
        body.push_str(&format!(
            "<div class=\"detail\" style=\"margin-top:10px\"><span>Coach</span><b>{}</b></div>",
            esc(&c.name)
        ));
    }
    body.push_str(
        "<p style=\"margin:14px 0 0;color:#6b7a72;font-size:14px\">The time goes back on the open list for another family. You can book a new time right after.</p></div>",
    );
    body.push_str(&format!(
        "<form method=\"post\" action=\"/my/cancel\"><input type=\"hidden\" name=\"code\" value=\"{}\"><label style=\"display:block;font-size:12px;font-weight:700;color:#6b7a72;margin:0 0 5px\">Reason (optional)</label><textarea name=\"reason\" rows=\"2\" maxlength=\"160\" placeholder=\"Something came up\" style=\"width:100%;box-sizing:border-box;border:1px solid #e3ddcf;border-radius:10px;padding:9px 11px;font:inherit;font-size:14px;margin-bottom:10px\"></textarea><button class=\"cta\" type=\"submit\" style=\"background:#a43e2d;box-shadow:0 4px 14px rgba(164,62,45,.22)\">Yes, cancel this lesson</button></form>",
        esc(&code)
    ));
    body.push_str(&format!(
        "<a class=\"cta secondary\" href=\"/my?code={}\">Keep my lesson</a>",
        esc(&url_encode(&code))
    ));
    shell_for(data, 
        "Cancel your lesson",
        "This frees the time for someone else.",
        &body,
    )
}

/// Shown when the coach's cutoff has passed. The family is asked to call or
/// text instead, so the time is still freed properly by the coach.
fn late_cancel_page(data: &AppData, booking: &Booking) -> String {
    let coach = data.coach(&booking.coach_id);
    let code = booking.code();
    let mut body = String::new();
    body.push_str("<div class=\"card\"><div class=\"eyebrow\">Online cancelling is closed</div><h2 style=\"margin:4px 0 6px\">Please contact your coach</h2>");
    if let Some(slot) = data.slot(&booking.slot_id) {
        let day = parse_date(&slot.date)
            .map(fmt_day_long)
            .unwrap_or_else(|| slot.date.clone());
        body.push_str(&format!(
            "<div class=\"detail\"><span>Lesson</span><b>{}</b></div>",
            esc(&format!(
                "{}, {} – {}",
                day,
                fmt_time(slot.start),
                fmt_time(slot.start + slot.duration)
            ))
        ));
    }
    if let Some(c) = coach {
        body.push_str(&format!(
            "<div class=\"detail\"><span>Coach</span><b>{}</b></div>",
            esc(&c.name)
        ));
        if !c.phone.trim().is_empty() {
            body.push_str(&format!(
                "<div class=\"detail\"><span>Call or text</span><b>{}</b></div>",
                esc(c.phone.trim())
            ));
        }
    }
    body.push_str(&format!(
        "<p style=\"margin:12px 0 0;color:#6b7a72;font-size:14px\">Families can cancel online until {}. This lesson is closer than that, so your coach needs to hear from you directly.</p></div>",
        esc(&data.cancel_cutoff_label())
    ));
    body.push_str(&format!(
        "<a class=\"cta\" href=\"/my?code={}\">Keep my lesson</a>",
        esc(&url_encode(&code))
    ));
    body.push_str("<a class=\"back\" href=\"/\">← Back to open times</a>");
    shell_for(data, "Contact your coach", "The time can still be freed by your coach.", &body)
}

/// A family pressed Move after the coach's cutoff. Moving is closed online for
/// the same window as cancelling, so the coach hears about the change by phone
/// and can move the lesson from the desk.
fn late_move_page(data: &AppData, booking: &Booking) -> String {
    let coach = data.coach(&booking.coach_id);
    let code = booking.code();
    let mut body = String::new();
    body.push_str("<div class=\"card\"><div class=\"eyebrow\">Online changes are closed</div><h2 style=\"margin:4px 0 6px\">Call your coach to move this lesson</h2>");
    if let Some(slot) = data.slot(&booking.slot_id) {
        let day = parse_date(&slot.date)
            .map(fmt_day_long)
            .unwrap_or_else(|| slot.date.clone());
        body.push_str(&format!(
            "<div class=\"detail\"><span>Lesson</span><b>{}</b></div>",
            esc(&format!(
                "{}, {} - {}",
                day,
                fmt_time(slot.start),
                fmt_time(slot.start + slot.duration)
            ))
        ));
    }
    if let Some(c) = coach {
        body.push_str(&format!(
            "<div class=\"detail\"><span>Coach</span><b>{}</b></div>",
            esc(&c.name)
        ));
        if !c.phone.trim().is_empty() {
            body.push_str(&format!(
                "<div class=\"detail\"><span>Call or text</span><b>{}</b></div>",
                esc(c.phone.trim())
            ));
        }
        body.push_str(&format!(
            "<p style=\"margin:12px 0 0;color:#6b7a72;font-size:14px\">Families can move a lesson online until {}. This lesson is closer than that, so your coach moves it for you.</p></div>",
            esc(&data.cancel_cutoff_label())
        ));
        if !c.phone.trim().is_empty() {
            body.push_str(&format!(
                "<a class=\"cta\" href=\"tel:{}\">Call {}</a>",
                esc(c.phone.trim()),
                esc(&c.name)
            ));
        }
    } else {
        body.push_str(&format!(
            "<p style=\"margin:12px 0 0;color:#6b7a72;font-size:14px\">Families can move a lesson online until {}. This lesson is closer than that, so ask your coach for a new time.</p></div>",
            esc(&data.cancel_cutoff_label())
        ));
    }
    body.push_str(&format!(
        "<a class=\"cta secondary\" href=\"/my?code={}\">Keep my lesson</a>",
        esc(&url_encode(&code))
    ));
    body.push_str("<a class=\"back\" href=\"/\">Back to open times</a>");
    shell_for(
        data,
        "Contact your coach",
        "Your coach can move this lesson to another open time.",
        &body,
    )
}

fn cancelled_page(data: &AppData, booking: &Booking, slot: Option<&Slot>, coach: Option<&Coach>) -> String {
    let mut body = String::new();
    body.push_str("<div class=\"done\"><div class=\"check\" style=\"background:#8a968f\">✓</div><h2>Lesson cancelled</h2><p>The time is open again for another family.</p></div>");
    body.push_str("<div class=\"card\">");
    if let Some(slot) = slot {
        let day = parse_date(&slot.date)
            .map(fmt_day_long)
            .unwrap_or_else(|| slot.date.clone());
        body.push_str(&format!(
            "<div class=\"detail\"><span>When</span><b>{}</b></div>",
            esc(&format!(
                "{}, {} – {}",
                day,
                fmt_time(slot.start),
                fmt_time(slot.start + slot.duration)
            ))
        ));
    }
    body.push_str(&format!(
        "<div class=\"detail\"><span>Parent</span><b>{}</b></div>",
        esc(&booking.parent)
    ));
    if let Some(c) = coach {
        body.push_str(&format!(
            "<div class=\"detail\"><span>Coach</span><b>{}</b></div>",
            esc(&c.name)
        ));
        body.push_str(&format!(
            "<a class=\"cta\" href=\"/?coach={}\">Book another time</a>",
            esc(&c.id)
        ));
    } else {
        body.push_str("<a class=\"cta\" href=\"/\">Book another time</a>");
    }
    body.push_str("</div>");
    shell_for(data, 
        "Lesson cancelled",
        "Thanks for letting your coach know.",
        &body,
    )
}

fn move_page(data: &AppData, booking: &Booking, error: Option<&str>) -> String {
    let slot = data.slot(&booking.slot_id);
    let coach = data.coach(&booking.coach_id);
    let code = booking.code();
    let mut body = String::new();
    if let Some(err) = error {
        body.push_str(&format!("<div class=\"err\">{}</div>", esc(err)));
    }
    body.push_str("<div class=\"card\"><div class=\"eyebrow\">Your lesson now</div>");
    if let Some(slot) = slot {
        let day = parse_date(&slot.date)
            .map(fmt_day_long)
            .unwrap_or_else(|| slot.date.clone());
        body.push_str(&format!(
            "<div class=\"bigtime\">{}</div><div class=\"meta\" style=\"margin-top:5px\">{}</div>",
            esc(&format!(
                "{} – {}",
                fmt_time(slot.start),
                fmt_time(slot.start + slot.duration)
            )),
            esc(&format!(
                "{} · {}",
                day,
                coach.map(|c| c.name.clone()).unwrap_or_default()
            ))
        ));
    }
    body.push_str("</div>");
    body.push_str("<p class=\"hint\" style=\"text-align:left;margin:16px 4px 0\">Pick a new open time below. Your coach accepts it again when you arrive.</p>");

    let today_key = date_key(today());
    let mut days = 0;
    let mut last_day = String::new();
    let mut slots: Vec<&Slot> = data
        .slots
        .iter()
        .filter(|s| s.coach_id == booking.coach_id && s.id != booking.slot_id)
        .filter(|s| data.slot_is_open(s) && s.date.as_str() >= today_key.as_str())
        .filter(|s| !slot_in_past(&s.date, s.start))
        .collect();
    slots.sort_by_key(|s| slot_sort_key(s));
    for (shown, slot) in slots.into_iter().enumerate() {
        if shown >= 40 {
            break;
        }
        if slot.date != last_day {
            if !last_day.is_empty() {
                body.push_str("</div>");
            }
            last_day = slot.date.clone();
            days += 1;
            let day = parse_date(&slot.date)
                .map(fmt_day_long)
                .unwrap_or_else(|| slot.date.clone());
            body.push_str(&format!("<div class=\"day\"><h2>{}</h2>", esc(&day)));
        }
        let time = format!(
            "{} – {}",
            fmt_time(slot.start),
            fmt_time(slot.start + slot.duration)
        );
        let mut meta = format!("{} min", slot.duration);
        if slot.price_cents > 0 {
            meta.push_str(&format!(" · {}", fmt_money(slot.price_cents)));
        }
        if !slot.location.is_empty() {
            meta.push_str(&format!(" · {}", slot.location));
        }
        body.push_str(&format!(
            "<form method=\"post\" action=\"/my/move\" class=\"slot\" style=\"margin-bottom:9px\"><input type=\"hidden\" name=\"code\" value=\"{}\"><input type=\"hidden\" name=\"slot\" value=\"{}\"><div><div class=\"time\">{}</div><div class=\"meta\">{}</div></div><button class=\"pick\" type=\"submit\" style=\"border:0\">Move here</button></form>",
            esc(&code),
            esc(&slot.id),
            esc(&time),
            esc(&meta)
        ));
    }
    if !last_day.is_empty() {
        body.push_str("</div>");
    }
    if days == 0 {
        body.push_str("<div class=\"empty\"><h2>No other open times</h2><p>Your coach has not opened another time yet. Check back, or keep the lesson you have.</p></div>");
    }
    body.push_str(&format!(
        "<a class=\"cta secondary\" href=\"/my?code={}\">Keep my current time</a>",
        esc(&url_encode(&code))
    ));
    shell_for(data, 
        "Move your lesson",
        "Pick another open time with the same coach.",
        &body,
    )
}

/// A phone time picker with the same 15-minute choices as the desktop app.
fn time_select(name: &str, selected: u32) -> String {
    let mut out = format!("<select name=\"{}\">", name);
    for minutes in (5 * 60..=21 * 60).step_by(15) {
        out.push_str(&format!(
            "<option value=\"{:02}:{:02}\"{}>{}</option>",
            minutes / 60,
            minutes % 60,
            if minutes == selected { " selected" } else { "" },
            esc(&fmt_time(minutes))
        ));
    }
    out.push_str("</select>");
    out
}

fn day_checkboxes(checked: &[u8]) -> String {
    let mut out = String::from("<div class=\"days\">");
    for (i, name) in WEEKDAYS_SHORT.iter().enumerate() {
        out.push_str(&format!(
            "<label class=\"day\"><input type=\"checkbox\" name=\"day{}\" value=\"1\"{}><span>{}</span></label>",
            i,
            if checked.contains(&(i as u8)) {
                " checked"
            } else {
                ""
            },
            name
        ));
    }
    out.push_str("</div>");
    out
}

/// The coach's own schedule editor. A coach reaches it from the coach code on
/// the wall: check-in first, then "Edit my schedule". They can add and remove
/// their own classes and busy blocks, and block one-off time off. Whole-venue
/// blocks stay with the venue and are shown here read-only.
fn coach_schedule_page(data: &AppData, coach_id: &str, flash: Option<&str>) -> String {
    let Some(coach) = data.coach(coach_id) else {
        return shell_for(data, 
            "Coach not found",
            "This schedule link no longer works. Scan the coach code on the wall again.",
            "<div class=\"empty\"><h2>Try the check-in page</h2><p>The coaches and codes on the wall are always up to date.</p></div>",
        );
    };
    let venue = coach.venue.trim().to_string();
    let mut body = String::new();
    if let Some(msg) = flash {
        body.push_str(&format!("<div class=\"err\">{}</div>", esc(msg)));
    }
    body.push_str(&format!(
        "<div class=\"paybox\" style=\"background:#e5f0e9;border-color:#c6dbd0\"><h3 style=\"color:#174a37\">{}</h3><p style=\"color:#1e5c45\">Your own schedule at {}. Changes here are yours alone and show up right away.</p></div>",
        esc(&coach.name),
        esc(if venue.is_empty() {
            "your venue"
        } else {
            venue.as_str()
        })
    ));
    body.push_str(&format!(
        "<a class=\"cta secondary\" href=\"/c/{}\">Back to my check-in</a>",
        url_encode(&coach.id)
    ));

    // The classes and busy blocks this coach owns.
    let mine: Vec<&BusyRule> = data
        .busy_rules
        .iter()
        .filter(|r| r.coach_id == coach.id)
        .collect();
    body.push_str("<div class=\"day\"><h2>My weekly classes & busy blocks</h2>");
    if mine.is_empty() {
        body.push_str("<div class=\"empty\"><h2>Nothing yet</h2><p>Add a class you run or a regular busy time below.</p></div>");
    } else {
        for rule in &mine {
            let when = format!("{} – {}", fmt_time(rule.start), fmt_time(rule.end));
            let days = if rule.days.is_empty() {
                "Every day".to_string()
            } else {
                rule.days
                    .iter()
                    .filter_map(|d| WEEKDAYS_SHORT.get(*d as usize))
                    .copied()
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            let (kind, badge) = if rule.is_busy_block() {
                ("Busy block", "background:#f1ecdf;color:#6b7a72")
            } else {
                ("Class", "background:#e5f0e9;color:#1e5c45")
            };
            let mut meta = if venue.is_empty() {
                String::new()
            } else {
                venue.clone()
            };
            if !rule.calendar_year.trim().is_empty() {
                if !meta.is_empty() {
                    meta.push_str(" · ");
                }
                meta.push_str(rule.calendar_year.trim());
            }
            body.push_str(&format!(
                "<div class=\"card sched\"><div class=\"eyebrow\" style=\"{}\">{}</div><div class=\"who\">{}</div><div class=\"when\">{}</div><div class=\"meta\">{} · {}</div><form method=\"post\" action=\"/coach/class/remove\"><input type=\"hidden\" name=\"coach\" value=\"{}\"><input type=\"hidden\" name=\"id\" value=\"{}\"><button class=\"cta danger\" style=\"margin-top:10px\">Remove from my schedule</button></form></div>",
                badge,
                esc(kind),
                esc(&rule.title()),
                esc(&when),
                esc(&days),
                esc(&meta),
                esc(&coach.id),
                esc(&rule.id)
            ));
        }
    }
    body.push_str("</div>");

    // Whole-venue blocks the venue set, shown so the coach knows why the hours
    // are unavailable, but not editable here.
    let shared: Vec<&BusyRule> = data
        .busy_rules
        .iter()
        .filter(|r| {
            r.coach_id.trim().is_empty()
                && !venue.is_empty()
                && r.location.trim().eq_ignore_ascii_case(&venue)
        })
        .collect();
    if !shared.is_empty() {
        body.push_str("<div class=\"day\"><h2>Set by the venue</h2>");
        for rule in shared {
            let days = if rule.days.is_empty() {
                "Every day".to_string()
            } else {
                rule.days
                    .iter()
                    .filter_map(|d| WEEKDAYS_SHORT.get(*d as usize))
                    .copied()
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            body.push_str(&format!(
                "<div class=\"slot\"><div><div class=\"time\">{} – {}</div><div class=\"meta\">{} · {} · whole venue</div></div><span class=\"tag\">{}</span></div>",
                esc(&fmt_time(rule.start)),
                esc(&fmt_time(rule.end)),
                esc(&rule.title()),
                esc(&days),
                esc(if rule.is_busy_block() {
                    "Busy"
                } else {
                    "Class"
                })
            ));
        }
        body.push_str("<p class=\"hint\" style=\"text-align:left\">These cover every coach at your venue. Ask the venue if one needs to change.</p></div>");
    }

    // Add a class or busy block.
    body.push_str("<div class=\"day\"><h2>Add a class or busy block</h2><div class=\"card\">");
    body.push_str("<form method=\"post\" action=\"/coach/class/add\">");
    body.push_str(&format!(
        "<input type=\"hidden\" name=\"coach\" value=\"{}\">",
        esc(&coach.id)
    ));
    body.push_str("<label>Type</label><select name=\"kind\"><option value=\"class\">Class — a group lesson</option><option value=\"busy\">Busy block — work, school or other</option></select>");
    body.push_str("<label>Name</label><input name=\"label\" placeholder=\"Boys class or Day job\" maxlength=\"60\">");
    body.push_str("<label>Calendar year (optional)</label><input name=\"year\" placeholder=\"2026-2027\" maxlength=\"20\">");
    body.push_str("<label>Days</label>");
    body.push_str(&day_checkboxes(&[0, 1, 2, 3, 4]));
    body.push_str("<div class=\"times\"><div><label>From</label>");
    body.push_str(&time_select("start", 17 * 60));
    body.push_str("</div><div><label>To</label>");
    body.push_str(&time_select("end", 18 * 60));
    body.push_str("</div></div>");
    body.push_str("<button class=\"cta\">Add to my schedule</button></form>");
    body.push_str("<p class=\"hint\" style=\"text-align:left\">Saving removes your open private times that overlap it. Booked lessons stay.</p>");
    body.push_str("</div></div>");

    // One-off time off.
    let mine_blocks: Vec<&Block> = data
        .blocks
        .iter()
        .filter(|b| b.coach_id == coach.id && b.venue.trim().is_empty())
        .collect();
    body.push_str("<div class=\"day\"><h2>My time off</h2>");
    if mine_blocks.is_empty() {
        body.push_str("<div class=\"empty\"><h2>No time off saved</h2><p>Block a family day, a tournament or a trip below.</p></div>");
    } else {
        for block in &mine_blocks {
            let first = parse_date(&block.date)
                .map(fmt_day_short)
                .unwrap_or_else(|| block.date.clone());
            let when = if block.until.trim().is_empty() || block.until == block.date {
                first
            } else {
                let last = parse_date(block.last_date())
                    .map(fmt_day_short)
                    .unwrap_or_else(|| block.last_date().to_string());
                format!("{} – {}", first, last)
            };
            body.push_str(&format!(
                "<div class=\"card sched\"><div class=\"eyebrow\" style=\"background:#f6e3c6;color:#a4601b\">Time off</div><div class=\"who\">{}</div><div class=\"when\">{}</div><div class=\"meta\">{} – {}</div><form method=\"post\" action=\"/coach/block/remove\"><input type=\"hidden\" name=\"coach\" value=\"{}\"><input type=\"hidden\" name=\"id\" value=\"{}\"><button class=\"cta danger\" style=\"margin-top:10px\">Remove time off</button></form></div>",
                esc(if block.reason.trim().is_empty() {
                    "Time off"
                } else {
                    block.reason.trim()
                }),
                esc(&when),
                esc(&fmt_time(block.start)),
                esc(&fmt_time(block.end)),
                esc(&coach.id),
                esc(&block.id)
            ));
        }
    }
    body.push_str("</div>");

    body.push_str("<div class=\"day\"><h2>Block time off</h2><div class=\"card\">");
    body.push_str("<form method=\"post\" action=\"/coach/block/add\">");
    body.push_str(&format!(
        "<input type=\"hidden\" name=\"coach\" value=\"{}\">",
        esc(&coach.id)
    ));
    body.push_str(&format!(
        "<label>First day</label><input type=\"date\" name=\"date\" value=\"{}\">",
        esc(&date_key(today()))
    ));
    body.push_str("<label>Last day (optional)</label><input type=\"date\" name=\"until\">");
    body.push_str("<div class=\"times\"><div><label>From</label>");
    body.push_str(&time_select("start", 9 * 60));
    body.push_str("</div><div><label>To</label>");
    body.push_str(&time_select("end", 17 * 60));
    body.push_str("</div></div>");
    body.push_str("<label>Reason (optional)</label><input name=\"reason\" placeholder=\"Family time\" maxlength=\"60\">");
    body.push_str("<button class=\"cta\">Save time off</button></form>");
    body.push_str("</div></div>");

    body.push_str(&format!(
        "<p class=\"back-top\"><a href=\"/c/{}\">Back to my check-in</a></p>",
        url_encode(&coach.id)
    ));

    shell_for(data, 
        "My schedule",
        "Add your own classes, busy blocks and time off. Private lessons stay out of those hours.",
        &body,
    )
}

/// Read one of the six clock buttons posted by the coach phone page.
fn clock_kind_from_form(value: Option<&str>) -> Option<PunchKind> {
    match value.unwrap_or("") {
        "clock_in" | "in" => Some(PunchKind::ClockIn),
        "break_start" => Some(PunchKind::BreakStart),
        "break_end" => Some(PunchKind::BreakEnd),
        "lunch_start" => Some(PunchKind::LunchStart),
        "lunch_end" => Some(PunchKind::LunchEnd),
        "clock_out" | "out" => Some(PunchKind::ClockOut),
        _ => None,
    }
}

/// The value sent back for a punch, matching the saved snake_case names.
fn clock_form_value(kind: PunchKind) -> &'static str {
    match kind {
        PunchKind::ClockIn => "clock_in",
        PunchKind::BreakStart => "break_start",
        PunchKind::BreakEnd => "break_end",
        PunchKind::LunchStart => "lunch_start",
        PunchKind::LunchEnd => "lunch_end",
        PunchKind::ClockOut => "clock_out",
    }
}

/// The buttons that make sense right now, in the order a coach would tap them.
fn phone_clock_actions(state: CoachShiftState) -> Vec<PunchKind> {
    match state {
        CoachShiftState::OffShift => vec![PunchKind::ClockIn],
        CoachShiftState::OnShift => vec![
            PunchKind::BreakStart,
            PunchKind::LunchStart,
            PunchKind::ClockOut,
        ],
        CoachShiftState::OnBreak => vec![PunchKind::BreakEnd],
        CoachShiftState::OnLunch => vec![PunchKind::LunchEnd],
    }
}

/// A short, friendly line shown after a coach taps the phone clock.
fn clock_confirm_text(kind: PunchKind, clock: &str) -> String {
    match kind {
        PunchKind::ClockIn => format!("Clocked in at {}. Have a good shift.", clock),
        PunchKind::BreakStart => format!("Break started at {}.", clock),
        PunchKind::BreakEnd => format!("Back on shift at {}.", clock),
        PunchKind::LunchStart => format!("Lunch started at {}.", clock),
        PunchKind::LunchEnd => format!("Back on shift at {}.", clock),
        PunchKind::ClockOut => {
            format!("Clocked out at {}. Your hours are saved for the front desk.", clock)
        }
    }
}

/// The big tap-friendly time clock at the top of a coach's own QR page.
/// It reads the same punches as the desktop Time clock, so a tap here shows
/// up on the front desk without anyone retyping it.
fn coach_status_card(data: &AppData, coach: &Coach, day: &str, tab: &str) -> String {
    let current = data.session_status_for(&coach.id, day);
    let (headline, color) = match current {
        Some(status) if status.kind != crate::model::SessionStatusKind::OnTime => {
            (status.headline(), "#a4601b")
        }
        _ => ("On time".to_string(), "#174a37"),
    };
    let mut card = String::new();
    card.push_str(&format!(
        "<div class=\"card\" style=\"border-color:#e9d3ad\"><span class=\"eyebrow\">MY SESSION &middot; {}</span><div class=\"bigtime\" style=\"color:{color};font-size:22px\">{}</div><p class=\"hint\" style=\"margin:4px 0 0\">One tap tells the lobby board and the front desk. It covers your private lessons and group classes for this day.</p>",
        esc(&fmt_day_long(
            parse_date(day).unwrap_or_else(today)
        )),
        esc(&headline)
    ));
    card.push_str(&format!(
        "<form method=\"post\" action=\"/coach/status\"><input type=\"hidden\" name=\"coach\" value=\"{}\"><input type=\"hidden\" name=\"date\" value=\"{}\"><input type=\"hidden\" name=\"tab\" value=\"{}\">",
        esc(&coach.id),
        esc(day),
        esc(tab)
    ));
    card.push_str("<div class=\"att-btns\" style=\"margin-top:9px\">");
    for minutes in [5u32, 10, 15] {
        card.push_str(&format!(
            "<button class=\"abtn late\" type=\"submit\" name=\"action\" value=\"late:{minutes}\">+{minutes} min</button>"
        ));
    }
    card.push_str(
        "<button class=\"abtn\" type=\"submit\" name=\"action\" value=\"sub\">Need sub</button>",
    );
    card.push_str(
        "<button class=\"abtn\" type=\"submit\" name=\"action\" value=\"zone\">Zone swap</button>",
    );
    card.push_str(
        "<button class=\"abtn clear\" type=\"submit\" name=\"action\" value=\"clear\">On time</button>",
    );
    card.push_str("</div></form></div>");
    card
}

fn coach_clock_card(data: &AppData, coach: &Coach, tab: &str, date: &str) -> String {
    let now = Local::now();
    let state = data.coach_shift_state(&coach.id);
    let totals = data.day_totals_at(&coach.id, &date_key(today()), now);

    let mut timer_secs = 0i64;
    let mut live = false;
    let (big, caption) = match state {
        CoachShiftState::OffShift => {
            let big = fmt_seconds_short(totals.worked_secs);
            let caption = if totals.total_secs() > 0 {
                "Worked today".to_string()
            } else {
                "Not clocked in yet".to_string()
            };
            (big, caption)
        }
        CoachShiftState::OnShift => {
            if let Some(start) = data.shift_started_at(&coach.id) {
                timer_secs = (now - start).num_seconds().max(0);
                live = true;
                (
                    fmt_clock_timer(timer_secs),
                    format!(
                        "On shift since {}",
                        fmt_time(start.hour() * 60 + start.minute())
                    ),
                )
            } else {
                ("00:00:00".to_string(), "On shift".to_string())
            }
        }
        CoachShiftState::OnBreak | CoachShiftState::OnLunch => {
            if let Some(start) = data.state_started_at(&coach.id) {
                timer_secs = (now - start).num_seconds().max(0);
                live = true;
                (
                    fmt_clock_timer(timer_secs),
                    format!(
                        "{} since {}",
                        if state == CoachShiftState::OnBreak {
                            "On break"
                        } else {
                            "At lunch"
                        },
                        fmt_time(start.hour() * 60 + start.minute())
                    ),
                )
            } else {
                ("00:00:00".to_string(), "Taking a pause".to_string())
            }
        }
    };

    let day_line = if totals.total_secs() > 0 {
        format!(
            "Today {} worked · {} break · {} lunch",
            fmt_seconds_short(totals.worked_secs),
            fmt_seconds_short(totals.break_secs),
            fmt_seconds_short(totals.lunch_secs)
        )
    } else {
        "No hours yet today.".to_string()
    };

    let state_class = match state {
        CoachShiftState::OffShift => "clock-off",
        CoachShiftState::OnShift => "clock-onshift",
        CoachShiftState::OnBreak => "clock-onbreak",
        CoachShiftState::OnLunch => "clock-onlunch",
    };
    let hint = match state {
        CoachShiftState::OffShift => {
            "Tap Clock In when you arrive. The front desk sees it right away."
        }
        CoachShiftState::OnShift => {
            "Start a break or lunch when you step away, so worked hours stay right."
        }
        CoachShiftState::OnBreak | CoachShiftState::OnLunch => {
            "Tap the green button when you are back on shift."
        }
    };

    let mut actions = String::new();
    for kind in phone_clock_actions(state) {
        let class = match kind {
            PunchKind::ClockIn | PunchKind::BreakEnd | PunchKind::LunchEnd => " primary",
            PunchKind::ClockOut => " out",
            PunchKind::BreakStart | PunchKind::LunchStart => " warn",
        };
        actions.push_str(&format!(
            "<button type=\"submit\" name=\"kind\" value=\"{}\" class=\"{}\">{}</button>",
            clock_form_value(kind),
            class.trim(),
            esc(kind.action_label())
        ));
    }

    format!(
        "<div class=\"clockcard {state_class}\"><div class=\"clock-head\"><div class=\"eyebrow\">Your time clock</div><span class=\"clockbadge\">{badge}</span></div><div class=\"clock-big\"{live_attr}>{big}</div><div class=\"clock-sub\">{caption} · {day_line}</div><form class=\"clock-actions\" method=\"post\" action=\"/coach/clock\"><input type=\"hidden\" name=\"coach\" value=\"{coach_id}\"><input type=\"hidden\" name=\"tab\" value=\"{tab}\"><input type=\"hidden\" name=\"date\" value=\"{date}\">{actions}</form><p class=\"clock-hint\">{hint}</p></div>",
        state_class = state_class,
        badge = esc(state.label()),
        live_attr = if live {
            format!(" data-secs=\"{}\"", timer_secs)
        } else {
            String::new()
        },
        big = esc(&big),
        caption = esc(&caption),
        day_line = esc(&day_line),
        coach_id = esc(&coach.id),
        tab = esc(tab),
        date = esc(date),
        actions = actions,
        hint = esc(hint)
    )
}

/// Keeps a live phone clock ticking while the page stays open. The server
/// sends the seconds already worked; the page only counts forward from there.
const CLOCK_TICK_SCRIPT: &str = r#"<script>(function(){var el=document.querySelector('.clock-big[data-secs]');if(!el)return;var s=parseInt(el.getAttribute('data-secs'),10)||0;function pad(n){return (n<10?'0':'')+n;}function draw(){el.textContent=pad(Math.floor(s/3600))+':'+pad(Math.floor(s%3600/60))+':'+pad(s%60);}draw();setInterval(function(){s++;draw();},1000);})();</script>"#;

/// The coach's own running order. The active rotation is shown as numbered
/// station blocks with clock times when a start is known: the linked class's
/// start time, or a time the coach types on the page. Without one the blocks
/// still show how many minutes into the session each station begins.
fn rotation_page_body(data: &AppData, start_min: Option<u32>) -> String {
    let mut body = String::new();
    let Some(rotation) = data.active_rotation_schedule() else {
        body.push_str(
            "<div class=\"day\"><div class=\"empty\"><h2>No rotation yet</h2><p>Ask the director to add one on Skills & rotations, then this page shows your station order.</p></div></div>",
        );
        return body;
    };
    let linked_class = data.busy_rules.iter().find(|rule| {
        !rule.is_busy_block() && !rotation.class_id.trim().is_empty() && rule.id == rotation.class_id
    });
    let start = start_min.or_else(|| linked_class.map(|rule| rule.start));

    body.push_str("<div class=\"day\"><h2>Today's rotation</h2>");
    body.push_str(&format!(
        "<div class=\"card sched\"><div class=\"eyebrow\">Running order</div><div class=\"who\">{}</div><div class=\"when\">{} station{} &middot; {} minutes</div>",
        esc(&rotation.title),
        rotation.slots.len(),
        if rotation.slots.len() == 1 { "" } else { "s" },
        rotation.total_minutes()
    ));
    if !rotation.class_or_program_note.trim().is_empty() {
        body.push_str(&format!(
            "<div class=\"meta\">{}</div>",
            esc(&rotation.class_or_program_note)
        ));
    }
    if let Some(rule) = linked_class {
        let days = if rule.days.is_empty() {
            "Every day".to_string()
        } else {
            rule.days
                .iter()
                .filter_map(|day| WEEKDAYS_SHORT.get(*day as usize))
                .copied()
                .collect::<Vec<_>>()
                .join(", ")
        };
        body.push_str(&format!(
            "<div class=\"meta\">With {} &middot; {} &middot; {} &middot; {} - {}</div>",
            esc(&rule.title()),
            esc(&rule.location),
            esc(&days),
            esc(&fmt_time(rule.start)),
            esc(&fmt_time(rule.end))
        ));
    }
    body.push_str("<form class=\"rotstart\" method=\"get\">");
    body.push_str(&format!(
        "<input type=\"hidden\" name=\"tab\" value=\"rotation\"><label for=\"rotstart\">Start the session at</label><div class=\"datepick\"><input id=\"rotstart\" type=\"time\" name=\"start\" value=\"{}\"><button>Show times</button></div>",
        esc(&start.map(fmt_time).unwrap_or_default())
    ));
    body.push_str("</form>");
    body.push_str("</div>");

    let mut elapsed = 0u32;
    for (index, slot) in rotation.slots.iter().enumerate() {
        let minutes = slot.duration_minutes.unwrap_or(0);
        let window = if let Some(start) = start {
            format!(
                "{} - {}",
                fmt_time(start + elapsed),
                fmt_time(start + elapsed + minutes)
            )
        } else {
            format!("{} - {} min in", elapsed, elapsed + minutes)
        };
        let tint = if index % 2 == 0 {
            " rot-a"
        } else {
            " rot-b"
        };
        let note = slot
            .coach_or_group_note
            .as_deref()
            .filter(|note| !note.trim().is_empty())
            .map(|note| format!("<div class=\"rotnote\">{}</div>", esc(note)))
            .unwrap_or_default();
        body.push_str(&format!(
            "<div class=\"card rotcard{}\"><div class=\"rotnum\">{}</div><div class=\"rotbody\"><div class=\"rotline\"><b>{}</b><span class=\"rottime\">{}</span></div><div class=\"meta\">{}{}</div>{}</div></div>",
            tint,
            index + 1,
            esc(&slot.label),
            esc(&window),
            esc(&slot.station_or_area),
            if slot.duration_minutes.is_some() {
                format!(" &middot; {} min", minutes)
            } else {
                " &middot; length not set".to_string()
            },
            note
        ));
        elapsed += minutes;
    }
    body.push_str("<p class=\"hint\">Start at station 1 and move down the list. Each stop tells you where to be and how long to stay.</p>");
    body.push_str("</div>");
    body
}

/// The open walkie pages from the front desk, each with four one-tap answers.
/// The `tab` is carried through the POST so the coach comes back to the same
/// part of their page after answering.
fn coach_radio_pages_html(
    data: &AppData,
    coach: &Coach,
    tab: &str,
    date: &str,
) -> (String, usize) {
    let pages = data.pager_pages_for_coach(&coach.id);
    let count = pages.len();
    let mut body = String::new();
    for page in &pages {
        body.push_str(&format!(
            "<div class=\"who\">{}</div><div class=\"meta\">Sent {}</div>",
            esc(&page.note),
            esc(&page.sent_label())
        ));
        body.push_str("<div class=\"att-btns\" style=\"flex-wrap:wrap;gap:8px;margin-top:10px\">");
        for reply in PAGER_COACH_REPLIES {
            body.push_str(&format!(
                "<form method=\"post\" action=\"/coach/page_reply\"><input type=\"hidden\" name=\"coach\" value=\"{}\"><input type=\"hidden\" name=\"page\" value=\"{}\"><input type=\"hidden\" name=\"reply\" value=\"{}\"><input type=\"hidden\" name=\"tab\" value=\"{}\"><input type=\"hidden\" name=\"date\" value=\"{}\"><button class=\"cta secondary\" type=\"submit\" style=\"margin:0;padding:9px 12px;font-size:13px\">{}</button></form>",
                esc(&coach.id),
                esc(&page.id),
                esc(reply),
                esc(tab),
                esc(date),
                esc(reply)
            ));
        }
        body.push_str("</div>");
    }
    (body, count)
}

/// A permanent red injury button on every coach page, not just the Radio tab.
/// One tap sends the call with no typing; the desk alarm repeats until someone
/// answers. The same card shows the desk's answer while the call is open.
fn coach_emergency_bar(data: &AppData, coach: &Coach) -> String {
    let label = data.pager.emergency_label();
    let link = data.pager.emergency_link();
    let mut body = String::new();
    if let Some(call) = data.pager_emergency_for_coach(&coach.id) {
        let answer = if call.reply.trim().is_empty() {
            "Ringing the front desk now.".to_string()
        } else {
            format!("The desk says: {}", call.reply)
        };
        body.push_str(&format!(
            "<div class=\"card\" style=\"border:2px solid #a43e2d;background:#fff6f1;padding:14px 16px;margin-top:12px\"><div class=\"eyebrow\" style=\"color:#a43e2d\">Emergency sent {}</div><div class=\"who\" style=\"color:#7d3226\">&ldquo;{}&rdquo;</div><div class=\"meta\">{}</div><a class=\"cta emergency\" href=\"{}\" style=\"margin-top:10px\">Call {}</a></div>",
            esc(&call.sent_label()),
            esc(&call.note),
            esc(&answer),
            esc(&link),
            esc(&label)
        ));
    } else {
        body.push_str(&format!(
            "<div style=\"display:flex;gap:8px;margin-top:12px;flex-wrap:wrap\"><form method=\"post\" action=\"/coach/emergency\" style=\"flex:1 1 210px;margin:0\"><input type=\"hidden\" name=\"coach\" value=\"{}\"><button class=\"cta emergency\" type=\"submit\" style=\"margin:0;font-size:15px;padding:12px\">Emergency &mdash; someone is hurt</button></form><a class=\"cta secondary\" href=\"{}\" style=\"flex:0 0 auto;margin:0;padding:12px 14px;border-color:#e3b9ae;color:#a43e2d\">Call {}</a></div><p class=\"hint\" style=\"text-align:left;margin:6px 0 0\">One tap rings the desk loudly. For a serious injury, call {} first.</p>",
            esc(&coach.id),
            esc(&link),
            esc(&label),
            esc(&label)
        ));
    }
    body
}

/// A compact card on the private, attendance and rotation tabs. It only
/// appears when a page is waiting, so a coach's own page stays short, and it
/// points at the Radio tab the rest of the time.
fn coach_radio_card(data: &AppData, coach: &Coach, tab: &str, date: &str) -> String {
    let (pages_html, count) = coach_radio_pages_html(data, coach, tab, date);
    if count == 0 {
        return String::new();
    }
    let mut body = String::new();
    body.push_str("<div class=\"card\" style=\"border-color:#c6dbd0\">");
    body.push_str("<div class=\"eyebrow\">Radio page from the front desk</div>");
    body.push_str(&pages_html);
    body.push_str(&format!(
        "<p class=\"hint\"><a href=\"/c/{}?tab=radio\">Open the Radio tab</a> to see the page and your answer.</p>",
        url_encode(&coach.id)
    ));
    body.push_str("</div>");
    body
}

/// The moment after a coach taps Call: the desk is already ringing, and this
/// page opens the gym's saved call link by itself so one tap is the whole
/// call. Without a link it still tells the coach the desk is ringing.
fn coach_calling_page(data: &AppData, coach: Option<&Coach>, link: Option<&str>) -> String {
    let back = coach
        .map(|c| format!("/c/{}?tab=radio", url_encode(&c.id)))
        .unwrap_or_else(|| "/coach".to_string());
    let mut body = String::new();
    if let Some(link) = link {
        body.push_str(&format!(
            "<meta http-equiv=\"refresh\" content=\"1;url={}\">",
            esc(link)
        ));
    }
    body.push_str("<div class=\"done\"><div class=\"check\" style=\"background:#2f7a5c\">&#9742;</div><h2>Ringing the front desk</h2><p>The desk screen is ringing now. They can pick up from Coach radio.</p></div>");
    body.push_str("<div class=\"card\">");
    if let Some(c) = coach {
        body.push_str(&format!(
            "<div class=\"detail\"><span>Calling as</span><b>{}</b></div>",
            esc(&c.name)
        ));
    }
    if let Some(link) = link {
        body.push_str(&format!(
            "<div class=\"detail\"><span>Call</span><b>{}</b></div>",
            esc(link)
        ));
        body.push_str(&format!(
            "<a class=\"cta\" href=\"{}\">Open the call now</a>",
            esc(link)
        ));
        body.push_str("<p class=\"hint\">If your phone did not open the call by itself, tap the green button.</p>");
    } else {
        body.push_str("<p class=\"hint\" style=\"text-align:left;margin:0\">No call link is saved yet. Ask the front desk to add a number or a meeting link in Settings, Coach radio, Call link.</p>");
    }
    body.push_str(&format!(
        "<a class=\"cta secondary\" href=\"{}\">Back to my radio</a>",
        esc(&back)
    ));
    body.push_str("</div>");
    shell_for(
        data,
        "Ringing the front desk",
        "The desk hears it straight away.",
        &body,
    )
}

/// The moment after a coach taps Emergency. The desk is already ringing with
/// the repeating alarm; this page puts the emergency number one tap away and
/// brings the coach back to their radio tab to see the desk's answer.
fn coach_emergency_page(data: &AppData, coach: Option<&Coach>) -> String {
    let link = data.pager.emergency_link();
    let label = data.pager.emergency_label();
    let saved = coach.and_then(|c| data.pager_emergency_for_coach(&c.id));
    let note = saved
        .map(|call| call.note.clone())
        .unwrap_or_else(|| "Someone is hurt — send help".to_string());
    let sent_at = saved.map(|call| call.sent_label()).unwrap_or_default();
    let back = coach
        .map(|c| format!("/c/{}?tab=radio", url_encode(&c.id)))
        .unwrap_or_else(|| "/coach".to_string());
    let mut body = String::new();
    body.push_str("<div class=\"done\" style=\"padding-top:8px\"><div class=\"check\" style=\"background:#a43e2d\">!</div><h2>The front desk is ringing</h2><p>Your emergency call is at the top of every desk screen and the alarm repeats until someone answers.</p></div>");
    body.push_str("<div class=\"card\" style=\"border:1.5px solid #e3b9ae;background:#fff6f1\">");
    body.push_str(&format!(
        "<div class=\"eyebrow\" style=\"color:#a43e2d\">Emergency &middot; sent {}</div><div class=\"who\" style=\"color:#7d3226\">&ldquo;{}&rdquo;</div>",
        esc(&sent_at),
        esc(&note)
    ));
    if let Some(c) = coach {
        body.push_str(&format!(
            "<div class=\"detail\"><span>Calling as</span><b>{}</b></div>",
            esc(&c.name)
        ));
    }
    body.push_str(&format!(
        "<p class=\"hint\" style=\"text-align:left;margin:12px 0 0\">If this is a serious injury, call {} now and stay with the person. The desk sees your name and the time.</p><a class=\"cta emergency\" href=\"{}\">Call {} now</a>",
        esc(&label),
        esc(&link),
        esc(&label)
    ));
    body.push_str(&format!(
        "<a class=\"cta secondary\" href=\"{}\">Back to my radio</a>",
        esc(&back)
    ));
    body.push_str("</div>");
    shell_for(
        data,
        "Emergency — the desk is ringing",
        "Help is being called. Stay with the person.",
        &body,
    )
}

/// The Radio tab is the coach end of the desk's walkie-talkie. It always says
/// the page is linked, so a coach can find it before a page arrives, and it
/// keeps the last answers so the coach can see they were sent.
fn coach_radio_page_body(data: &AppData, coach: &Coach, tab: &str, date: &str) -> String {
    let (pages_html, count) = coach_radio_pages_html(data, coach, tab, date);
    let answers: Vec<&PagerCall> = data
        .pager_calls
        .iter()
        .rev()
        .filter(|call| call.kind == "coach_reply" && call.coach_id == coach.id)
        .take(6)
        .collect();
    let base = format!("/c/{}", url_encode(&coach.id));
    let ringing = data.pager_ringing_for_coach(&coach.id).cloned();
    let my_ring = data
        .pager_calls
        .iter()
        .rev()
        .find(|call| {
            call.kind == "call_ring"
                && call.from == "coach"
                && call.coach_id == coach.id
                && call.status == "new"
        })
        .cloned();
    let link = data.pager.clean_call_link();
    let my_emergency = data.pager_emergency_for_coach(&coach.id).cloned();
    let emergency_link = data.pager.emergency_link();
    let emergency_label = data.pager.emergency_label();
    let sent: Vec<&PagerCall> = data
        .pager_calls
        .iter()
        .rev()
        .filter(|call| {
            call.coach_id == coach.id
                && call.from == "coach"
                && (call.kind == "coach_page" || call.kind == "call_ring")
        })
        .take(6)
        .collect();
    let mut body = String::new();

    // The red injury button sits above everything else on the Radio tab. One
    // tap sends the call; the same card then shows the desk's answer and lets
    // the coach add where they are without hunting for a form.
    if let Some(call) = my_emergency.as_ref() {
        let answer = if call.reply.trim().is_empty() {
            "Ringing the front desk now. The alarm repeats until someone answers.".to_string()
        } else {
            format!("The desk says: {}", call.reply)
        };
        body.push_str(&format!(
            "<div class=\"card\" id=\"emergency-open\" data-answer=\"{}\" style=\"border:2px solid #a43e2d;background:#fff6f1;margin-top:0\"><div class=\"eyebrow\" style=\"color:#a43e2d\">Your emergency call &middot; {}</div><div class=\"who\" style=\"color:#7d3226\">&ldquo;{}&rdquo;</div><div class=\"meta\">{}</div><a class=\"cta emergency\" href=\"{}\" style=\"margin-top:10px\">Call {} now</a><form method=\"post\" action=\"/coach/emergency\" style=\"margin-top:10px\"><input type=\"hidden\" name=\"coach\" value=\"{}\"><input name=\"note\" maxlength=\"140\" required placeholder=\"Where are you? Court 2, by the door\"><button class=\"cta secondary\" type=\"submit\" style=\"margin-top:8px\">Send where I am</button></form><p class=\"hint\" style=\"text-align:left;margin:8px 0 0\">If this is a serious injury, call {} now and stay with the person.</p></div>",
            if call.reply.trim().is_empty() { "0" } else { "1" },
            esc(&call.sent_label()),
            esc(&call.note),
            esc(&answer),
            esc(&emergency_link),
            esc(&emergency_label),
            esc(&coach.id),
            esc(&emergency_label)
        ));
    } else {
        body.push_str(&format!(
            "<div class=\"card\" id=\"emergency-card\" style=\"border:2px solid #a43e2d;background:#fff6f1;margin-top:0\"><div class=\"eyebrow\" style=\"color:#a43e2d\">If someone is hurt</div><p style=\"margin:6px 0 0;color:#7d3226;font-size:13.5px\">Tap once. The front desk gets a loud alarm that stays at the top of every screen until someone answers. No typing needed.</p><form method=\"post\" action=\"/coach/emergency\" style=\"margin-top:10px\"><input type=\"hidden\" name=\"coach\" value=\"{}\"><button class=\"cta emergency\" type=\"submit\" style=\"margin:0\">Emergency &mdash; someone is hurt</button></form><a class=\"cta secondary\" href=\"{}\" style=\"border-color:#e3b9ae;color:#a43e2d\">Call {}</a></div>",
            esc(&coach.id),
            esc(&emergency_link),
            esc(&emergency_label)
        ));
    }

    body.push_str("<div class=\"paybox\" style=\"background:#e5f0e9;border-color:#c6dbd0\"><h3 style=\"color:#174a37\">Radio &middot; linked to the front desk</h3><p style=\"color:#1e5c45\">The radio works both ways. When the desk pages you, answer here with one tap. When you need the desk, page it or ring it from here: it appears on the desk screen straight away.</p></div>");

    if let Some(ring) = &ringing {
        let call_link = match &link {
            Some(link) => format!(
                "<a class=\"cta\" href=\"{}\">Open the call</a>",
                esc(link)
            ),
            None => "<p class=\"hint\" style=\"text-align:left;margin:0\">No call link is saved yet. Ask the desk to add a number or meeting link in Settings &middot; Coach radio.</p>".to_string(),
        };
        body.push_str(&format!(
            "<div class=\"card\" style=\"border-color:#e3b9ae;background:#fff6f1\"><div class=\"eyebrow\" style=\"color:#a43e2d\">Front desk is calling you</div><h2 style=\"margin:4px 0 6px;color:#7d3226\">Rung at {}</h2><p class=\"hint\" style=\"text-align:left;margin:0 0 10px\">Pick up, or tell the desk where you are.</p>{}<div class=\"att-btns\" style=\"flex-wrap:wrap;gap:8px;margin-top:10px\">",
            esc(&ring.sent_label()),
            call_link
        ));
        for reply in PAGER_COACH_RING_REPLIES {
            body.push_str(&format!(
                "<form method=\"post\" action=\"/coach/ring_reply\"><input type=\"hidden\" name=\"coach\" value=\"{}\"><input type=\"hidden\" name=\"ring\" value=\"{}\"><input type=\"hidden\" name=\"reply\" value=\"{}\"><button class=\"cta secondary\" type=\"submit\" style=\"margin:0;padding:9px 12px;font-size:13px\">{}</button></form>",
                esc(&coach.id),
                esc(&ring.id),
                esc(reply),
                esc(reply)
            ));
        }
        body.push_str("</div></div>");
    } else if let Some(ring) = &my_ring {
        body.push_str(&format!(
            "<div class=\"card\" style=\"border-color:#c6dbd0\"><div class=\"eyebrow\">You rang the desk</div><div class=\"who\">Rung at {} &middot; the desk screen is ringing</div>",
            esc(&ring.sent_label())
        ));
        if let Some(link) = &link {
            body.push_str(&format!(
                "<a class=\"cta\" href=\"{}\">Open the call again</a>",
                esc(link)
            ));
        }
        body.push_str("</div>");
    }

    if count == 0 {
        body.push_str("<div class=\"empty\"><h2>No page from the desk right now</h2><p>The front desk can reach you from Coach radio on the desk computer. Leave this page open: it checks for a new page by itself, and your answer is sent the moment you tap it.</p></div>");
    } else {
        body.push_str("<div class=\"day\"><h2 class=\"ringloud\">Waiting for your answer</h2><p class=\"hint\" style=\"text-align:left;margin:0 0 10px\">Tap the answer that fits. The desk sees it right away.</p>");
        body.push_str(&pages_html);
        body.push_str("</div>");
    }

    body.push_str("<div class=\"day\"><h2>Page the front desk</h2><div class=\"card sched\"><p class=\"hint\" style=\"text-align:left;margin:0 0 8px\">Tap what you need. The desk screen chirps with your name on it.</p><div class=\"att-btns\" style=\"flex-wrap:wrap;gap:8px\">");
    for phrase in PAGER_COACH_TO_DESK {
        body.push_str(&format!(
            "<form method=\"post\" action=\"/coach/page_desk\"><input type=\"hidden\" name=\"coach\" value=\"{}\"><input type=\"hidden\" name=\"note\" value=\"{}\"><button class=\"cta secondary\" type=\"submit\" style=\"margin:0;padding:9px 12px;font-size:13px;white-space:normal;word-break:break-word\">{}</button></form>",
            esc(&coach.id),
            esc(phrase),
            esc(phrase)
        ));
    }
    body.push_str("</div>");
    body.push_str(&format!(
        "<form method=\"post\" action=\"/coach/page_desk\" style=\"margin-top:10px\"><input type=\"hidden\" name=\"coach\" value=\"{}\"><label style=\"display:block;font-size:12px;font-weight:700;color:#6b7a72;margin:0 0 5px\">Or type it</label><input name=\"note\" maxlength=\"120\" placeholder=\"Court 2 needs a towel\" style=\"width:100%;box-sizing:border-box;border:1px solid #e3ddcf;border-radius:10px;padding:10px 12px;font:inherit;font-size:14px;margin-bottom:9px\"><button class=\"cta\" type=\"submit\">Send to the front desk</button></form>",
        esc(&coach.id)
    ));
    body.push_str(&format!(
        "<form method=\"post\" action=\"/coach/call\" style=\"margin-top:10px\"><input type=\"hidden\" name=\"coach\" value=\"{}\"><button class=\"cta\" type=\"submit\" style=\"background:#a43e2d;box-shadow:0 4px 14px rgba(164,62,45,.22)\">Call the front desk</button></form><p class=\"hint\" style=\"text-align:left;margin:6px 0 0\">Rings the desk screen and opens the gym's saved call link on this phone.</p>",
        esc(&coach.id)
    ));
    body.push_str("</div></div>");

    if !sent.is_empty() {
        body.push_str("<div class=\"day\"><h2>What you sent</h2>");
        for call in sent {
            let kind = if call.kind == "call_ring" {
                "Call"
            } else {
                "Page"
            };
            let answer = if call.reply.trim().is_empty() {
                if call.status == "new" {
                    "Waiting on the desk".to_string()
                } else {
                    "Done".to_string()
                }
            } else {
                format!("Desk said: {}", call.reply)
            };
            body.push_str(&format!(
                "<div class=\"card sched\"><div class=\"eyebrow\">{} &middot; {}</div><div class=\"who\">{}</div><div class=\"meta\">{}</div></div>",
                kind,
                esc(&call.sent_label()),
                esc(&call.note),
                esc(&answer)
            ));
        }
        body.push_str("</div>");
    }

    if !answers.is_empty() {
        body.push_str("<div class=\"day\"><h2>Answers you sent</h2>");
        for call in answers {
            body.push_str(&format!(
                "<div class=\"card sched\"><div class=\"eyebrow\">Sent {}</div><div class=\"who\">{}</div></div>",
                esc(&call.sent_label()),
                esc(&call.note)
            ));
        }
        body.push_str("</div>");
    }

    body.push_str(&format!(
        "<div class=\"day\"><h2>How the radio works</h2><div class=\"card sched\"><div class=\"meta\">1. The desk can page you from Coach radio, and you can page the desk from this tab.</div><div class=\"meta\">2. A page from the desk shows here and at the top of your check-in page with one-tap answers.</div><div class=\"meta\">3. Call the front desk rings the desk screen and opens the gym's call link on your phone.</div><div class=\"meta\">4. Call link or not, nothing here changes a lesson, price or payment.</div></div><p class=\"hint\">Bookmark this page or scan the green coach code on the wall to come back.</p><a class=\"cta secondary\" href=\"{}\">Back to my check-in</a></div>",
        esc(&base)
    ));

    // A page or a call can arrive while the phone is sitting on this screen, so
    // the tab looks for one on its own. It only reloads when the number of
    // waiting pages changes, so a coach is never yanked away mid-read.
    body.push_str(
        r#"<script>(function(){var card=document.getElementById('emergency-open');var answer=card?card.getAttribute('data-answer'):'';var shown=document.querySelectorAll('form[action="/coach/page_reply"], form[action="/coach/ring_reply"]').length;function check(){fetch(location.href,{cache:'no-store'}).then(function(r){return r.text();}).then(function(html){var now=(html.match(/action="\/coach\/ring_reply"/g)||[]).length+(html.match(/action="\/coach\/page_reply"/g)||[]).length;var m=html.match(/id="emergency-open" data-answer="([^"]*)"/);var next=m?m[1]:'';if(now!==shown||next!==answer){location.reload();}}).catch(function(){});}setInterval(check,15000);})();</script>"#,
    );

    body
}

fn coach_page(
    data: &AppData,
    coach_filter: Option<&str>,
    flash: Option<&str>,
    ok: bool,
    tab: &str,
    date: NaiveDate,
    rotation_start: Option<u32>,
) -> String {
    let coach = coach_filter.and_then(|id| data.coach(id));
    let personal = coach.is_some();
    let shown_tab = if personal && (tab == "attendance" || tab == "rotation" || tab == "radio") {
        tab
    } else {
        "private"
    };
    let title = coach
        .map(|c| {
            if shown_tab == "attendance" {
                format!("{} attendance", c.name)
            } else if shown_tab == "rotation" {
                format!("{} rotation", c.name)
            } else if shown_tab == "radio" {
                format!("{} radio", c.name)
            } else {
                format!("{} check-in", c.name)
            }
        })
        .unwrap_or_else(|| "Coach check-in".to_string());
    let subtitle = if shown_tab == "attendance" {
        "Take attendance for your regular classes, then open a child's skill sheet to record mastery."
            .to_string()
    } else if shown_tab == "rotation" {
        "Your station order for the day: what to run, where to be, and how long each block lasts."
            .to_string()
    } else if shown_tab == "radio" {
        "Two-way radio with the front desk: answer their page with one tap, or page and call them from here."
            .to_string()
    } else {
        "Clock in when you arrive, then accept requests and mark lessons Present or No show."
            .to_string()
    };
    let date_value = date_key(date);

    let mut body = String::new();
    if let Some(msg) = flash {
        body.push_str(&format!(
            "<div class=\"{}\">{}</div>",
            if ok { "okmsg" } else { "err" },
            esc(msg)
        ));
    }
    if let Some(c) = coach {
        body.push_str(&format!(
            "<div class=\"paybox\" style=\"background:#e5f0e9;border-color:#c6dbd0\"><h3 style=\"color:#174a37\">{}</h3><p style=\"color:#1e5c45\">This is your own page. Bookmark it or scan the coach code on the wall whenever you arrive.</p></div>",
            esc(&c.name)
        ));
        if shown_tab != "radio" {
            body.push_str(&coach_emergency_bar(data, c));
        }
        body.push_str(&coach_clock_card(data, c, shown_tab, &date_value));
        body.push_str(&coach_status_card(data, c, &date_value, shown_tab));
        if shown_tab != "radio" {
            body.push_str(&coach_radio_card(data, c, shown_tab, &date_value));
        }
        body.push_str(&format!(
            "<a class=\"cta secondary\" href=\"/c/{}/schedule\">Edit my schedule</a><p class=\"hint\">Add your own classes, busy blocks and time off.</p>",
            url_encode(&c.id)
        ));
        if data.feature_on("consumables_tracking") {
            body.push_str(
                "<a class=\"cta secondary\" href=\"/supplies\">Gym supplies</a><p class=\"hint\">Count what is left and flag anything running low.</p>",
            );
        }
    }

    let pending: Vec<&Booking> = data
        .pending_bookings()
        .into_iter()
        .filter(|b| coach_filter.map(|c| c == b.coach_id).unwrap_or(true))
        .collect();
    let weekday = weekday_index(date);
    let classes: Vec<&BusyRule> = coach
        .map(|c| {
            data.busy_rules
                .iter()
                .filter(|rule| {
                    !rule.is_busy_block()
                        && data.busy_rule_applies(rule, &c.id)
                        && rule.applies_on(weekday)
                })
                .collect()
        })
        .unwrap_or_default();

    // Two tabs on the coach's own QR page: the normal class sheet for
    // attendance, and private lesson requests. The private tab stays the
    // default so a coach scanning the wall still lands on accept/decline.
    if let Some(c) = coach {
        let base = format!("/c/{}", url_encode(&c.id));
        let private_on = if shown_tab == "private" { " on" } else { "" };
        let attendance_on = if shown_tab == "attendance" { " on" } else { "" };
        let rotation_on = if shown_tab == "rotation" { " on" } else { "" };
        let radio_on = if shown_tab == "radio" { " on" } else { "" };
        let rotation_slots = data
            .active_rotation_schedule()
            .map(|rotation| rotation.slots.len())
            .unwrap_or(0);
        let radio_waiting = data.pager_pages_for_coach(&c.id).len();
        body.push_str("<div class=\"ctabs\">");
        body.push_str(&format!(
            "<a class=\"ctab{}\" href=\"{}?tab=private&date={}\"><b>Private lessons</b><small>{} waiting</small></a>",
            private_on,
            esc(&base),
            esc(&date_value),
            pending.len()
        ));
        body.push_str(&format!(
            "<a class=\"ctab{}\" href=\"{}?tab=attendance&date={}\"><b>Class attendance</b><small>{} class{}</small></a>",
            attendance_on,
            esc(&base),
            esc(&date_value),
            classes.len(),
            if classes.len() == 1 { "" } else { "es" }
        ));
        body.push_str(&format!(
            "<a class=\"ctab{}\" href=\"{}?tab=rotation\"><b>Rotation</b><small>{}</small></a>",
            rotation_on,
            esc(&base),
            if rotation_slots == 0 {
                "not set".to_string()
            } else {
                format!(
                    "{} station{}",
                    rotation_slots,
                    if rotation_slots == 1 { "" } else { "s" }
                )
            }
        ));
        body.push_str(&format!(
            "<a class=\"ctab{}\" href=\"{}?tab=radio\"><b>Radio</b><small>{}</small></a>",
            radio_on,
            esc(&base),
            if radio_waiting == 0 {
                "linked to desk".to_string()
            } else {
                format!(
                    "{} waiting",
                    radio_waiting
                )
            }
        ));
        body.push_str("</div>");

        // One date row for the lesson and attendance tabs. The rotation and
        // radio are not tied to a day, so they do not need a date stepper.
        if shown_tab != "rotation" && shown_tab != "radio" {
        let previous = date - Duration::days(1);
        let next = date + Duration::days(1);
        body.push_str("<div class=\"daynav\">");
        body.push_str(&format!(
            "<a class=\"mnav\" href=\"{}?tab={}&date={}\" aria-label=\"Previous day\">‹</a>",
            esc(&base),
            shown_tab,
            date_key(previous)
        ));
        body.push_str(&format!(
            "<div class=\"daynav-label\"><b>{}</b><small>{}</small></div>",
            esc(&fmt_day_long(date)),
            if shown_tab == "attendance" {
                "Class attendance"
            } else {
                "Private lessons"
            }
        ));
        body.push_str(&format!(
            "<a class=\"mnav\" href=\"{}?tab={}&date={}\" aria-label=\"Next day\">›</a>",
            esc(&base),
            shown_tab,
            date_key(next)
        ));
        if date != today() {
            body.push_str(&format!(
                "<a class=\"mtoday\" href=\"{}?tab={}&date={}\">Today</a>",
                esc(&base),
                shown_tab,
                date_key(today())
            ));
        }
        body.push_str("</div>");
        body.push_str(&format!(
            "<form class=\"datepick\" method=\"get\" action=\"{}\"><input type=\"hidden\" name=\"tab\" value=\"{}\"><input type=\"date\" name=\"date\" value=\"{}\"><button>Go</button></form>",
            esc(&base),
            shown_tab,
            esc(&date_value)
        ));
        }
    }

    if shown_tab == "radio" {
        if let Some(c) = coach {
            body.push_str(&coach_radio_page_body(data, c, shown_tab, &date_value));
        }
    } else if shown_tab == "rotation" {
        body.push_str(&rotation_page_body(data, rotation_start));
    } else if shown_tab == "attendance" {
        if let Some(rotation) = data.active_rotation_schedule() {
            body.push_str(&format!(
                "<a class=\"rotpeek\" href=\"/c/{}?tab=rotation\"><span class=\"eyebrow\">Today's rotation</span><b>{}</b><small>{} station{} &middot; {} min &middot; tap for the order</small></a>",
                esc(coach.map(|c| c.id.as_str()).unwrap_or("")),
                esc(&rotation.title),
                rotation.slots.len(),
                if rotation.slots.len() == 1 { "" } else { "s" },
                rotation.total_minutes()
            ));
        }
        body.push_str(&format!(
            "<div class=\"day\"><h2>Classes on {}</h2>",
            esc(&fmt_day_long(date))
        ));
        if classes.is_empty() {
            body.push_str("<div class=\"empty\"><h2>No class on this day</h2><p>Pick another date above, or add a class from Edit my schedule.</p></div>");
        }
        for rule in &classes {
            let (present, total) = rule.attendance_summary(&date_value);
            body.push_str(&format!(
                "<div class=\"card sched\"><div class=\"eyebrow\">{} · {} / {} present</div><div class=\"who\">{}</div><div class=\"when\">{} – {}</div><div class=\"meta\">{} · {}</div>",
                if rule.coach_id.trim().is_empty() {
                    "Class · whole venue"
                } else {
                    "Class"
                },
                present,
                total,
                esc(&rule.title()),
                esc(&fmt_time(rule.start)),
                esc(&fmt_time(rule.end)),
                esc(WEEKDAYS_SHORT[weekday]),
                esc(&rule.location)
            ));
            if rule.roster.is_empty() {
                body.push_str("<p class=\"hint\" style=\"text-align:left;margin-top:12px\">No students on this roster yet. Add them from the Attendance screen on the coach's computer.</p>");
            }
            for student in &rule.roster {
                let status = rule.attendance(&date_value, &student.id);
                let mut badge = String::new();
                if status.is_marked() {
                    badge = format!(
                        "<span class=\"state {}\">{}</span>",
                        state_class(status),
                        esc(status.label())
                    );
                }
                let skills_href = format!(
                    "/c/{}/skills?student={}&date={}",
                    url_encode(coach.map(|c| c.id.as_str()).unwrap_or("")),
                    url_encode(&student.name),
                    url_encode(&date_value)
                );
                body.push_str(&format!(
                    "<div class=\"att-person\"><div class=\"att-name\"><b>{}</b>{}</div>{}<a class=\"askill\" href=\"{}\">Skill sheet</a>",
                    esc(&student.name),
                    if student.note.trim().is_empty() {
                        String::new()
                    } else {
                        format!("<small>{}</small>", esc(&student.note))
                    },
                    badge,
                    esc(&skills_href)
                ));
                body.push_str("<form method=\"post\" action=\"/coach/attendance\" class=\"att-btns\">");
                body.push_str(&format!(
                    "<input type=\"hidden\" name=\"coach\" value=\"{}\"><input type=\"hidden\" name=\"rule\" value=\"{}\"><input type=\"hidden\" name=\"student\" value=\"{}\"><input type=\"hidden\" name=\"date\" value=\"{}\">",
                    esc(coach.map(|c| c.id.as_str()).unwrap_or("")),
                    esc(&rule.id),
                    esc(&student.id),
                    esc(&date_value)
                ));
                for choice in [
                    AttendanceStatus::Present,
                    AttendanceStatus::Late,
                    AttendanceStatus::Absent,
                    AttendanceStatus::Excused,
                ] {
                    body.push_str(&status_button_html(choice, status == choice));
                }
                body.push_str("</form></div>");
            }
            body.push_str("</div>");
        }
        body.push_str("<p class=\"hint\">Checked in by mistake? Tap a different answer. Each date keeps its own list.</p>");
        body.push_str("</div>");
    } else {
        // Waiting requests, newest first, exactly as the front desk sees them.
        body.push_str(&format!(
            "<div class=\"day\"><h2>Waiting for you · {}</h2>",
            pending.len()
        ));
        if pending.is_empty() {
            body.push_str("<div class=\"empty\"><h2>All caught up</h2><p>New requests show up here the moment a parent picks a time.</p></div>");
        } else {
            for booking in &pending {
                let Some(slot) = data.slot(&booking.slot_id) else {
                    continue;
                };
                let day = parse_date(&slot.date)
                    .map(fmt_day_long)
                    .unwrap_or_else(|| slot.date.clone());
                let when = format!(
                    "{} · {} – {}",
                    day,
                    fmt_time(slot.start),
                    fmt_time(slot.start + slot.duration)
                );
                let mut who = booking.parent.clone();
                if !booking.child.is_empty() {
                    who.push_str(" · ");
                    who.push_str(&booking.child);
                }
                let mut meta = String::new();
                if !booking.phone.is_empty() {
                    meta.push_str(&booking.phone);
                }
                if !slot.location.is_empty() {
                    if !meta.is_empty() {
                        meta.push_str(" · ");
                    }
                    meta.push_str(&slot.location);
                }
                if slot.price_cents > 0 {
                    if !meta.is_empty() {
                        meta.push_str(" · ");
                    }
                    meta.push_str(&fmt_money(slot.price_cents));
                }
                // Use the fee kept on the booking: a later gym-fee change must
                // not rewrite what this parent was told.
                let gym_fee = booking.gym_fee_cents;
                if gym_fee > 0 {
                    if slot.price_cents > 0 {
                        meta.push_str(" + ");
                    } else if !meta.is_empty() {
                        meta.push_str(" · ");
                    }
                    meta.push_str(&format!("{} gym", fmt_money(gym_fee)));
                }
                if !meta.is_empty() {
                    meta.push_str(" · ");
                }
                meta.push_str(&format!("Code {}", booking.code()));
                body.push_str(&format!(
                    "<div class=\"card req\"><div class=\"eyebrow\">New request</div><div class=\"who\">{}</div><div class=\"when\">{}</div><div class=\"meta\">{}</div>",
                    esc(&who),
                    esc(&when),
                    esc(&meta)
                ));
                if !booking.note.is_empty() {
                    body.push_str(&format!(
                        "<div class=\"note\">{}</div>",
                        esc(&booking.note)
                    ));
                }
                let back = format!(
                    "/c/{}?tab=private&date={}",
                    url_encode(&booking.coach_id),
                    url_encode(&date_value)
                );
                body.push_str(&format!(
                    "<form method=\"post\" action=\"/coach/decision\"><input type=\"hidden\" name=\"booking\" value=\"{}\"><input type=\"hidden\" name=\"back\" value=\"{}\"><div style=\"display:flex;gap:8px;margin-top:14px\"><button class=\"cta\" name=\"action\" value=\"accept\" style=\"margin:0;flex:1\">Accept lesson</button><button class=\"cta danger\" name=\"action\" value=\"decline\" style=\"margin:0;flex:1\">Decline</button></div></form></div>",
                    esc(&booking.id),
                    esc(&back)
                ));
            }
        }
        body.push_str("</div>");

        // Confirmed lessons on the chosen date, with the two answers the coach
        // asked for: Present or No show. A wrong tap can be cleared.
        let mut on_day: Vec<(&Booking, &Slot)> = data
            .bookings
            .iter()
            .filter(|b| !b.is_pending())
            .filter(|b| coach_filter.map(|c| c == b.coach_id).unwrap_or(true))
            .filter_map(|b| {
                data.slot(&b.slot_id)
                    .filter(|slot| slot.date == date_value)
                    .map(|slot| (b, slot))
            })
            .collect();
        on_day.sort_by_key(|(_, slot)| slot.start);
        body.push_str(&format!(
            "<div class=\"day\"><h2>Private lessons on {}</h2>",
            esc(&fmt_day_long(date))
        ));
        if on_day.is_empty() {
            body.push_str("<div class=\"empty\"><h2>No private lessons on this day</h2><p>Accepted lessons appear here so you can mark Present or No show.</p></div>");
        }
        for (booking, slot) in &on_day {
            let status = booking.attendance_status();
            let mut who = booking.parent.clone();
            if !booking.child.is_empty() {
                who.push_str(" · ");
                who.push_str(&booking.child);
            }
            let mut meta = String::new();
            if !booking.phone.is_empty() {
                meta.push_str(&booking.phone);
            }
            if !slot.location.is_empty() {
                if !meta.is_empty() {
                    meta.push_str(" · ");
                }
                meta.push_str(&slot.location);
            }
            let lesson_charge = booking.lesson_charge_cents(slot.price_cents);
            if booking.is_no_show() {
                if !meta.is_empty() {
                    meta.push_str(" · ");
                }
                if lesson_charge > 0 {
                    meta.push_str(&format!("{} no-show fee", fmt_money(lesson_charge)));
                } else {
                    meta.push_str("no charge");
                }
            } else if lesson_charge > 0 {
                if !meta.is_empty() {
                    meta.push_str(" · ");
                }
                meta.push_str(&fmt_money(lesson_charge));
            }
            meta.push_str(&format!(" · Code {}", booking.code()));
            body.push_str(&format!(
                "<div class=\"card req\"><div class=\"eyebrow\">Private lesson</div><div class=\"who\">{}</div><div class=\"when\">{} – {}</div><div class=\"meta\">{}</div>",
                esc(&who),
                esc(&fmt_time(slot.start)),
                esc(&fmt_time(slot.start + slot.duration)),
                esc(&meta)
            ));
            if let Some(status) = status {
                body.push_str(&format!(
                    "<span class=\"state {}\">{}</span>",
                    state_class(status),
                    esc(status.label())
                ));
            }
            if !booking.child.trim().is_empty() {
                body.push_str(&format!(
                    "<a class=\"askill\" href=\"/c/{}/skills?student={}&date={}\">Skill sheet &middot; {}</a>",
                    url_encode(coach.map(|c| c.id.as_str()).unwrap_or("")),
                    url_encode(booking.child.trim()),
                    url_encode(&date_value),
                    esc(booking.child.trim())
                ));
            }
            if booking.is_no_show() {
                // A missed lesson is free unless the coach types an amount here.
                let fee_value = money_plain(booking.no_show_fee_cents);
                body.push_str(&format!(
                    "<form method=\"post\" action=\"/coach/private/fee\" style=\"margin:12px 0;padding:12px;border:1px solid #e9e2d5;border-radius:12px;background:#faf8f3\"><input type=\"hidden\" name=\"coach\" value=\"{}\"><input type=\"hidden\" name=\"booking\" value=\"{}\"><input type=\"hidden\" name=\"date\" value=\"{}\"><div style=\"font-size:11px;letter-spacing:.08em;text-transform:uppercase;font-weight:700;color:#6b7a72\">Fee for this missed lesson</div><div style=\"display:flex;align-items:center;gap:8px;margin-top:7px\"><span style=\"font-size:15px;font-weight:700;color:#1e5c45\">$</span><input name=\"fee\" inputmode=\"decimal\" autocomplete=\"off\" value=\"{}\" style=\"flex:1;width:100%;margin:0;padding:9px 10px;font-size:15px;border:1px solid #d9d2c3;border-radius:9px;background:#fff\"><button class=\"cta\" style=\"margin:0;width:auto;padding:9px 15px;flex:0 0 auto\" type=\"submit\">Save fee</button></div><p style=\"margin:7px 0 0;font-size:11.5px;color:#6b7a72\">Leave 0 for no charge. The gym fee is not charged for a missed lesson.</p></form>",
                    esc(coach.map(|c| c.id.as_str()).unwrap_or("")),
                    esc(&booking.id),
                    esc(&date_value),
                    esc(&fee_value)
                ));
            }
            body.push_str("<form method=\"post\" action=\"/coach/private/attendance\" class=\"att-btns\">");
            body.push_str(&format!(
                "<input type=\"hidden\" name=\"coach\" value=\"{}\"><input type=\"hidden\" name=\"booking\" value=\"{}\"><input type=\"hidden\" name=\"date\" value=\"{}\">",
                esc(coach.map(|c| c.id.as_str()).unwrap_or("")),
                esc(&booking.id),
                esc(&date_value)
            ));
            body.push_str(&status_button_html(
                AttendanceStatus::Present,
                status == Some(AttendanceStatus::Present),
            ));
            body.push_str(&status_button_html(
                AttendanceStatus::NoShow,
                status == Some(AttendanceStatus::NoShow),
            ));
            if status.is_some() {
                body.push_str("<button class=\"abtn clear\" name=\"status\" value=\"clear\">Clear</button>");
            }
            body.push_str("</form></div>");
        }
        body.push_str("</div>");

        // Upcoming confirmed lessons, so the coach still sees what is next.
        let today_key = date_key(today());
        let mut accepted: Vec<&Booking> = data
            .bookings
            .iter()
            .filter(|b| !b.is_pending())
            .filter(|b| coach_filter.map(|c| c == b.coach_id).unwrap_or(true))
            .filter(|b| {
                data.slot(&b.slot_id)
                    .map(|s| s.date.as_str() > date_value.as_str() && s.date.as_str() >= today_key.as_str())
                    .unwrap_or(false)
            })
            .collect();
        accepted.sort_by_key(|b| {
            data.slot(&b.slot_id)
                .map(slot_sort_key)
                .unwrap_or((0, 0))
        });
        accepted.truncate(12);
        body.push_str("<div class=\"day\"><h2>Coming up</h2>");
        if accepted.is_empty() {
            body.push_str("<div class=\"empty\"><h2>Nothing else booked</h2><p>Accepted lessons for later days will be listed here with a calendar button.</p></div>");
        } else {
            for booking in accepted {
                let Some(slot) = data.slot(&booking.slot_id) else {
                    continue;
                };
                let day = parse_date(&slot.date)
                    .map(fmt_day_short)
                    .unwrap_or_else(|| slot.date.clone());
                let mut meta = format!("{} · {}", day, booking.parent);
                if !booking.child.is_empty() {
                    meta.push_str(" · ");
                    meta.push_str(&booking.child);
                }
                if !booking.phone.is_empty() {
                    meta.push_str(" · ");
                    meta.push_str(&booking.phone);
                }
                if booking.is_no_show() {
                    if booking.no_show_fee_cents > 0 {
                        meta.push_str(&format!(
                            " · {} no-show fee",
                            fmt_money(booking.no_show_fee_cents)
                        ));
                    } else {
                        meta.push_str(" · no charge");
                    }
                } else {
                    if slot.price_cents > 0 {
                        meta.push_str(&format!(" · {}", fmt_money(slot.price_cents)));
                    }
                    if booking.gym_fee_cents > 0 {
                        meta.push_str(&format!(
                            " + {} gym fee",
                            fmt_money(booking.gym_fee_cents)
                        ));
                    }
                }
                meta.push_str(&format!(" · Code {}", booking.code()));
                let pay_tag = if booking.is_no_show() {
                    if booking.no_show_fee_cents == 0 {
                        "Missed · no charge".to_string()
                    } else if booking.paid {
                        "Missed · fee paid".to_string()
                    } else {
                        format!("Missed · {} due", fmt_money(booking.no_show_fee_cents))
                    }
                } else if booking.gym_fee_cents > 0 {
                    format!(
                        "Coach {} · Gym {}",

                        if booking.paid { "paid" } else { "due" },
                        if booking.gym_paid { "paid" } else { "due" }
                    )
                } else if booking.paid {
                    "Paid".to_string()
                } else {
                    "Confirmed".to_string()
                };
                let calendar = crate::calendar::google_url(data, booking)
                    .map(|link| {
                        format!(
                            "<a class=\"tag\" style=\"background:#e5f0e9;color:#1e5c45;text-decoration:none;margin-top:7px;display:inline-block\" href=\"{}\" target=\"_blank\" rel=\"noopener\">Add to calendar</a>",
                            esc(&link)
                        )
                    })
                    .unwrap_or_default();
                body.push_str(&format!(
                    "<div class=\"slot\"><div><div class=\"time\">{} – {}</div><div class=\"meta\">{}</div>{}</div><span class=\"tag\">{}</span></div>",
                    esc(&fmt_time(slot.start)),
                    esc(&fmt_time(slot.start + slot.duration)),
                    esc(&meta),
                    calendar,
                    esc(&pay_tag)
                ));
            }
        }
        body.push_str("</div>");
        body.push_str("<p class=\"hint\">Keep this page open on your phone. Mark a lesson Present or No show after it starts.</p>");
    }

    if coach.is_some() {
        body.push_str(CLOCK_TICK_SCRIPT);
    }

    shell_for(data, &title, &subtitle, &body)
}

/// A child's own skill sheet on the coach's phone. The same page is reached
/// from the "Skill sheet" button on a class attendance row or a private
/// lesson, so a coach can record mastery in the same place they check in.
fn coach_skills_page(
    data: &AppData,
    coach_id: &str,
    student: &str,
    date: NaiveDate,
    sheet_id: &str,
    flash: Option<&str>,
    ok: bool,
) -> String {
    let Some(coach) = data.coach(coach_id) else {
        return shell_for(data, 
            "Coach not found",
            "That coach is no longer on this desk.",
            "<div class=\"empty\"><h2>This code is not active</h2><p>Ask the front desk for a fresh coach code.</p></div>",
        );
    };
    let student = student.trim();
    let date_value = date_key(date);
    let back = format!(
        "/c/{}?tab=attendance&date={}",
        url_encode(coach_id),
        url_encode(&date_value)
    );
    let mut body = format!(
        "<a class=\"back\" href=\"{}\">Back to attendance</a>",
        esc(&back)
    );
    if let Some(msg) = flash {
        body.push_str(&format!(
            "<div class=\"{}\">{}</div>",
            if ok { "okmsg" } else { "err" },
            esc(msg)
        ));
    }
    if student.is_empty() {
        body.push_str(
            "<div class=\"empty\"><h2>Pick a child first</h2><p>Open Class attendance and tap Skill sheet beside a name.</p></div>",
        );
        return shell_for(data, "Skill sheet", "Record what each child can do.", &body);
    }

    let sheets: Vec<&SkillSheet> = data.assigned_sheets(student);
    let title = format!("{} skills", student);
    let subtitle = format!(
        "{} - tap a level after each skill. The tick follows this child across every class and sheet.",
        coach.name
    );

    // Header: who this is and how close they are to the next level.
    let shown = sheets
        .iter()
        .find(|sheet| sheet.id == sheet_id)
        .or_else(|| sheets.first())
        .copied();
    if let Some(sheet) = shown {
        let (mastered, total) = data.sheet_mastery(student, sheet);
        let move_up = data.student_move_up(student);
        body.push_str(&format!(
            "<div class=\"card sched skillhead\"><div class=\"eyebrow\">Skill sheet</div><div class=\"who\">{}</div><div class=\"when\">{} &middot; {} &middot; Mastered {} / {}</div>",
            esc(&sheet.title),
            esc(&sheet.sport_or_program),
            esc(&sheet.level_label),
            mastered,
            total
        ));
        if let Some(status) = &move_up {
            if status.ready {
                body.push_str(&format!(
                    "<span class=\"state wait\">Ready to move up</span><div class=\"meta\">{} &middot; next: {}</div>",
                    esc(status.reason()),
                    esc(&sheet.next_level())
                ));
            }
        }
        body.push_str("</div>");
    }

    if sheets.len() > 1 {
        body.push_str("<div class=\"skillsheets\">");
        for sheet in &sheets {
            let on = shown.map(|s| s.id == sheet.id).unwrap_or(false);
            body.push_str(&format!(
                "<a class=\"ctab{}\" href=\"/c/{}/skills?student={}&date={}&sheet={}\"><b>{}</b><small>{}</small></a>",
                if on { " on" } else { "" },
                url_encode(coach_id),
                url_encode(student),
                url_encode(&date_value),
                url_encode(&sheet.id),
                esc(&sheet.level_line()),
                esc(&sheet.sport_or_program)
            ));
        }
        body.push_str("</div>");
    }

    if let Some(sheet) = shown {
        body.push_str(&format!(
            "<div class=\"day\"><h2>{} &middot; tap what you saw</h2>",
            esc(&sheet.title)
        ));
        for skill in &sheet.skills {
            let progress = data.skill_progress(student, &skill.name);
            let status = progress.map(|row| row.status);
            let shared = data
                .skill_sheets
                .iter()
                .filter(|other| other.skill_keys().contains(&skill_key(&skill.name)))
                .count();
            let note = progress.and_then(|row| row.note.clone()).unwrap_or_default();
            body.push_str("<div class=\"card skillcard\">");
            body.push_str(&format!(
                "<div class=\"skillline\"><b>{}</b><span class=\"skillmeta\">{}{}</span></div>",
                esc(&skill.name),
                esc(&skill.station_or_area),
                if shared > 1 {
                    format!(" &middot; shared on {} sheets", shared)
                } else {
                    String::new()
                }
            ));
            body.push_str(&format!(
                "<form method=\"post\" action=\"/coach/skills/status\" class=\"att-btns skillbtns\"><input type=\"hidden\" name=\"coach\" value=\"{}\"><input type=\"hidden\" name=\"student\" value=\"{}\"><input type=\"hidden\" name=\"sheet\" value=\"{}\"><input type=\"hidden\" name=\"skill\" value=\"{}\"><input type=\"hidden\" name=\"date\" value=\"{}\">",
                esc(coach_id),
                esc(student),
                esc(&sheet.id),
                esc(&skill.name),
                esc(&date_value)
            ));
            for choice in [
                SkillStatus::NeedsWork,
                SkillStatus::AlmostThere,
                SkillStatus::Mastery,
            ] {
                body.push_str(&skill_button_html(choice, status == Some(choice)));
            }
            body.push_str("</form>");
            body.push_str(&format!(
                "<form method=\"post\" action=\"/coach/skills/note\" class=\"noterow\"><input type=\"hidden\" name=\"coach\" value=\"{}\"><input type=\"hidden\" name=\"student\" value=\"{}\"><input type=\"hidden\" name=\"sheet\" value=\"{}\"><input type=\"hidden\" name=\"skill\" value=\"{}\"><input type=\"hidden\" name=\"date\" value=\"{}\"><input name=\"note\" value=\"{}\" placeholder=\"Quick coaching note (optional)\" autocomplete=\"off\"><button type=\"submit\">Save note</button></form>",
                esc(coach_id),
                esc(student),
                esc(&sheet.id),
                esc(&skill.name),
                esc(&date_value),
                esc(&note)
            ));
            body.push_str("</div>");
        }
        body.push_str("<p class=\"hint\">Mastery means this skill is solid. The director sees a move-up alert when every skill on every sheet is mastered.</p></div>");
    } else {
        body.push_str(
            "<div class=\"empty\"><h2>No sheet yet</h2><p>This child is not on a skill sheet. Start one below.</p></div>",
        );
    }

    // Offer any sheet the child is not on yet, so a coach can start tracking
    // without walking back to the director's computer.
    let available: Vec<&SkillSheet> = data
        .skill_sheets
        .iter()
        .filter(|sheet| !sheets.iter().any(|assigned| assigned.id == sheet.id))
        .collect();
    if !available.is_empty() {
        body.push_str("<div class=\"day\"><h2>Start another sheet</h2>");
        for sheet in available {
            body.push_str(&format!(
                "<form method=\"post\" action=\"/coach/skills/assign\" class=\"assignrow\"><input type=\"hidden\" name=\"coach\" value=\"{}\"><input type=\"hidden\" name=\"student\" value=\"{}\"><input type=\"hidden\" name=\"sheet\" value=\"{}\"><input type=\"hidden\" name=\"date\" value=\"{}\"><div><b>{}</b><small>{} &middot; {} skill{}</small></div><button type=\"submit\">Add</button></form>",
                esc(coach_id),
                esc(student),
                esc(&sheet.id),
                esc(&date_value),
                esc(&sheet.title),
                esc(&sheet.sport_or_program),
                sheet.skills.len(),
                if sheet.skills.len() == 1 { "" } else { "s" }
            ));
        }
        body.push_str("</div>");
    } else if data.skill_sheets.is_empty() {
        body.push_str("<p class=\"hint\">No skill sheets have been set up yet. Ask the director to add one on Skills &amp; rotations.</p>");
    }

    shell_for(data, &title, &subtitle, &body)
}

/// The three skill buttons are deliberately smaller than attendance buttons
/// so all three fit on a phone screen beside a skill name.
fn skill_button_html(status: SkillStatus, selected: bool) -> String {
    let tone = match status {
        SkillStatus::NeedsWork => "bad",
        SkillStatus::AlmostThere => "late",
        SkillStatus::Mastery => "good",
    };
    format!(
        "<button class=\"abtn {}{}\" name=\"status\" value=\"{}\">{}</button>",
        tone,
        if selected { " on" } else { "" },
        skill_form_value(status),
        esc(status.label())
    )
}

fn skill_form_value(status: SkillStatus) -> &'static str {
    match status {
        SkillStatus::NeedsWork => "needs_work",
        SkillStatus::AlmostThere => "almost_there",
        SkillStatus::Mastery => "mastery",
    }
}

fn skill_from_form(value: Option<&str>) -> Option<SkillStatus> {
    match value.unwrap_or("").trim() {
        "needs_work" | "needs" => Some(SkillStatus::NeedsWork),
        "almost_there" | "almost" => Some(SkillStatus::AlmostThere),
        "mastery" | "mastered" => Some(SkillStatus::Mastery),
        _ => None,
    }
}

/// The form value for a check-in answer. "no_show" is kept separate from
/// "absent" so the coach's page can say exactly what happened.
fn status_form_value(status: AttendanceStatus) -> &'static str {
    match status {
        AttendanceStatus::Present => "present",
        AttendanceStatus::Late => "late",
        AttendanceStatus::Absent => "absent",
        AttendanceStatus::NoShow => "no_show",
        AttendanceStatus::Excused => "excused",
        AttendanceStatus::Unmarked => "unmarked",
    }
}

fn attendance_from_form(value: Option<&str>) -> AttendanceStatus {
    match value.unwrap_or("").trim() {
        "present" => AttendanceStatus::Present,
        "late" => AttendanceStatus::Late,
        "absent" => AttendanceStatus::Absent,
        "no_show" => AttendanceStatus::NoShow,
        "excused" => AttendanceStatus::Excused,
        _ => AttendanceStatus::Unmarked,
    }
}

fn state_class(status: AttendanceStatus) -> &'static str {
    match status {
        AttendanceStatus::Present => "ok",
        AttendanceStatus::Late => "wait",
        AttendanceStatus::Absent | AttendanceStatus::NoShow => "bad",
        AttendanceStatus::Excused | AttendanceStatus::Unmarked => "quiet",
    }
}

/// A large phone button for one check-in answer. The chosen one is filled so
/// the coach can see it at a glance.
fn status_button_html(status: AttendanceStatus, selected: bool) -> String {
    let tone = match status {
        AttendanceStatus::Present => "good",
        AttendanceStatus::Late => "late",
        AttendanceStatus::Absent | AttendanceStatus::NoShow => "bad",
        AttendanceStatus::Excused => "excused",
        AttendanceStatus::Unmarked => "quiet",
    };
    format!(
        "<button class=\"abtn {}{}\" name=\"status\" value=\"{}\">{}</button>",
        tone,
        if selected { " on" } else { "" },
        status_form_value(status),
        esc(status.label())
    )
}

fn about_page(data: &AppData, coach_id: &str) -> String {
    let Some(coach) = data.coach(coach_id) else {
        return shell_for(data, 
            "Coach not found",
            "This coach is no longer on the wall. Scan the booking code for the full schedule.",
            "<div class=\"empty\"><h2>Try the main booking page</h2><p>The coaches and times on the wall are always up to date.</p></div>",
        );
    };
    let title = format!("Meet {}", coach.name);
    let subtitle = if coach.tagline.trim().is_empty() {
        format!("{} at {}", coach.sport, coach.venue)
    } else {
        coach.tagline.clone()
    };

    let face = if coach.photo.trim().is_empty() {
        format!(
            "<div class=\"about-face about-initials\">{}</div>",
            esc(&initials(&coach.name))
        )
    } else {
        format!(
            "<img class=\"about-face\" src=\"/about/{}/photo\" alt=\"{}\">",
            esc(&coach.id),
            esc(&coach.name)
        )
    };
    let mut lead_meta = esc(&coach.sport);
    if !coach.venue.trim().is_empty() {
        if !lead_meta.is_empty() {
            lead_meta.push_str(" · ");
        }
        lead_meta.push_str(&esc(&coach.venue));
    }
    if coach.rate_cents > 0 {
        if !lead_meta.is_empty() {
            lead_meta.push_str(" · ");
        }
        lead_meta.push_str(&format!("{} per hour", fmt_money(coach.rate_cents)));
    }

    let mut body = String::new();
    body.push_str(&format!(
        "<div class=\"card about-lead\">{face}<div><div class=\"eyebrow\">Coach profile</div><div class=\"about-name\">{}</div><div class=\"meta\">{}</div></div></div>",
        esc(&coach.name),
        lead_meta
    ));
    body.push_str(&format!(
        "<a class=\"cta\" href=\"/?coach={}\">See {} open times</a>",
        esc(&coach.id),
        esc(&coach.name)
    ));

    body.push_str(&about_section("Schooling & training", &coach.schooling, ""));
    body.push_str(&about_section("What I like", &coach.likes, ""));
    body.push_str(&about_section("What I dislike", &coach.dislikes, ""));
    body.push_str(&about_section("Fun fact", &coach.fun_fact, " about-fun"));

    let note = if coach.sport.trim().is_empty() {
        "lesson".to_string()
    } else {
        format!("{} lesson", coach.sport)
    };
    let mut pay_buttons = String::new();
    let amount = if coach.rate_cents > 0 {
        format!("Pay {} for an hour with Venmo", fmt_money(coach.rate_cents))
    } else {
        "Pay with Venmo".to_string()
    };
    if !coach.venmo.trim().is_empty() {
        pay_buttons.push_str(&format!(
            "<a class=\"pay\" href=\"{}\">{}</a>",
            esc(&venmo_link(&coach.venmo, coach.rate_cents, &note)),
            esc(&amount)
        ));
    }
    if !coach.paypal.trim().is_empty() {
        let amount = if coach.rate_cents > 0 {
            format!("Pay {} for an hour with PayPal", fmt_money(coach.rate_cents))
        } else {
            "Pay with PayPal".to_string()
        };
        pay_buttons.push_str(&format!(
            "<a class=\"pay alt\" href=\"{}\">{}</a>",
            esc(&paypal_link(&coach.paypal, coach.rate_cents)),
            esc(&amount)
        ));
    }
    if !pay_buttons.is_empty() {
        body.push_str(&format!(
            "<div class=\"paybox\"><h3>Pay for an hour</h3><p>Money goes straight to {} in the coach's own Venmo or PayPal app.</p>{}</div>",
            esc(&coach.name),
            pay_buttons
        ));
    }
    if !coach.phone.trim().is_empty() {
        body.push_str(&format!(
            "<p class=\"hint\">Questions? Call or text {}</p>",
            esc(&coach.phone)
        ));
    }

    shell_with_footer_for(
        data,
        &title,
        &subtitle,
        &body,
        "Scan the ABOUT code on the coaches wall anytime.<br>Private lessons, booked in seconds.",
    )
}

fn about_section(label: &str, text: &str, extra: &str) -> String {
    if text.trim().is_empty() {
        return String::new();
    }
    format!(
        "<div class=\"card{}\"><div class=\"eyebrow\">{}</div><p class=\"about-text\">{}</p></div>",
        extra,
        esc(label),
        esc(text)
    )
}

fn initials(name: &str) -> String {
    let mut out = String::new();
    for word in name.split_whitespace() {
        if let Some(ch) = word.chars().next() {
            out.extend(ch.to_uppercase());
        }
        if out.chars().count() == 2 {
            break;
        }
    }
    if out.is_empty() {
        out.push('C');
    }
    out
}

/// The address a printed code should hold. The browser sends the address it
/// actually used in the Host header, so a poster opened from the desk carries
/// the gym's own Wi-Fi address rather than 127.0.0.1.
fn poster_base_url(host: &str, port: u16) -> String {
    let host = host.trim();
    let authority = if host.is_empty() {
        format!("{}:{}", lan_ip(), port)
    } else if host.contains(':') {
        host.to_string()
    } else {
        format!("{host}:{port}")
    };
    format!("http://{authority}")
}

/// A QR code drawn as printable vector shapes. The on-screen `ui::qr` paints
/// pixels for a window; a sheet of paper needs an SVG the browser can enlarge
/// without blurring, so this builds one straight from the same qrcode crate.
fn qr_svg(text: &str, label: &str) -> String {
    match qrcode::QrCode::new(text.as_bytes()) {
        Ok(code) => {
            let colors = code.to_colors();
            let modules = code.width();
            let quiet = 4usize;
            let total = modules + quiet * 2;
            let mut blocks = String::with_capacity(colors.len() * 24);
            for (index, color) in colors.iter().enumerate() {
                if *color == qrcode::Color::Dark {
                    let x = index % modules + quiet;
                    let y = index / modules + quiet;
                    blocks.push_str(&format!(
                        "<rect x=\"{}\" y=\"{}\" width=\"1\" height=\"1\"/>",
                        x, y
                    ));
                }
            }
            format!(
                "<svg class=\"qrsvg\" xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {total} {total}\" role=\"img\" aria-label=\"{label}\" shape-rendering=\"crispEdges\"><rect width=\"{total}\" height=\"{total}\" fill=\"#ffffff\"/><g fill=\"#14211b\">{blocks}</g></svg>",
                total = total,
                label = esc(label),
                blocks = blocks
            )
        }
        Err(_) => "<div class=\"qrfallback\">Booking code unavailable</div>".to_string(),
    }
}

/// Paper sizes the printable coach poster is laid out for. A4 is the default;
/// US Letter is a little wider and shorter, so it gets its own sheet size,
/// print margin and slightly tighter vertical gaps to keep every block on one
/// page. The choice travels in the address (?paper=letter), so the same
/// poster can be printed on either paper without changing a gym setting.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum PosterPaper {
    A4,
    Letter,
}

impl PosterPaper {
    fn from_query(query: &str) -> PosterPaper {
        match query_get(query, "paper")
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "letter" | "us-letter" | "usletter" | "8.5x11" => PosterPaper::Letter,
            _ => PosterPaper::A4,
        }
    }

    fn is_letter(self) -> bool {
        matches!(self, PosterPaper::Letter)
    }

    fn label(self) -> &'static str {
        match self {
            PosterPaper::A4 => "A4",
            PosterPaper::Letter => "US Letter",
        }
    }

    /// The address of this coach's poster on the chosen paper.
    fn href(self, coach_id: &str) -> String {
        match self {
            PosterPaper::A4 => format!("/poster/{}", url_encode(coach_id)),
            PosterPaper::Letter => format!("/poster/{}?paper=letter", url_encode(coach_id)),
        }
    }
}

/// One full page per coach, ready for a gym wall or a handout. The browser's
/// own Print / Save as PDF makes the paper copy, so the program needs no
/// printer code and the coach sees exactly what will be printed.
fn poster_page(data: &AppData, coach: &Coach, base: &str, paper: PosterPaper) -> String {
    let brand = data.brand.for_web();
    let gym = esc(brand.display_name());
    let theme = format!("#{}", hex_rgb(brand.primary_color));
    let soft = format!(
        "#{}",
        hex_rgb(blend_rgb([255, 255, 255], brand.primary_color, 0.13))
    );
    let logo = brand
        .logo_path
        .as_ref()
        .filter(|path| path.exists())
        .map(|_| "<img class=\"markimg\" src=\"/brand/logo\" alt=\"\">".to_string())
        .unwrap_or_else(|| format!("<span class=\"mark\">{}</span>", esc(&brand.initials())));
    let tagline = brand
        .tagline_text()
        .map(|text| format!("<div class=\"tagline\">{}</div>", esc(text)))
        .unwrap_or_default();
    let face = if coach.photo.trim().is_empty() {
        format!(
            "<div class=\"face face-initials\">{}</div>",
            esc(&initials(&coach.name))
        )
    } else {
        format!(
            "<img class=\"face\" src=\"/about/{}/photo\" alt=\"\">",
            esc(&coach.id)
        )
    };
    let mut where_line = esc(&coach.sport);
    if !coach.venue.trim().is_empty() {
        if !where_line.is_empty() {
            where_line.push_str(" &middot; ");
        }
        where_line.push_str(&esc(&coach.venue));
    }
    if where_line.is_empty() {
        where_line = "Private coaching".to_string();
    }
    let price = if coach.rate_cents > 0 {
        format!("{} <span>per hour</span>", fmt_money(coach.rate_cents))
    } else {
        "Ask your coach".to_string()
    };
    let mut pay = Vec::new();
    if !coach.venmo.trim().is_empty() {
        pay.push(format!("Venmo {}", esc(&coach.venmo)));
    }
    if !coach.paypal.trim().is_empty() {
        pay.push(format!("PayPal {}", esc(&coach.paypal)));
    }
    let pay_line = if pay.is_empty() {
        "Payment to your coach at the lesson.".to_string()
    } else {
        format!("Pay by {}", pay.join(" or "))
    };
    let contact = if coach.phone.trim().is_empty() {
        String::new()
    } else {
        format!(
            "<div class=\"contact\">Questions? Call or text {}</div>",
            esc(&coach.phone)
        )
    };
    let quote = if coach.tagline.trim().is_empty() {
        String::new()
    } else {
        format!("<div class=\"quote\">{}</div>", esc(&coach.tagline))
    };
    let booking = format!("{}/?coach={}", base, coach.id);
    let code = qr_svg(&booking, "Scan to book a lesson");
    let shown_address = esc(base.trim_start_matches("http://"));
    let letter = paper.is_letter();
    let body_class = if letter { "paper-letter" } else { "paper-a4" };
    // The printed sheet: A4 is 210 x 297 mm, US Letter is 215.9 x 279.4 mm.
    let page_rule = if letter {
        "@page{size:Letter portrait;margin:11mm}"
    } else {
        "@page{size:A4 portrait;margin:13mm}"
    };
    let a4_href = esc(&PosterPaper::A4.href(&coach.id));
    let letter_href = esc(&PosterPaper::Letter.href(&coach.id));
    let a4_on = if letter { "" } else { " class=\"on\"" };
    let letter_on = if letter { " class=\"on\"" } else { "" };

    format!(
        r##"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Poster - {coach}</title>
<style>
*{{box-sizing:border-box}}
html,body{{margin:0;padding:0}}
body{{background:#dfe7e1;color:#14211b;font-family:ui-sans-serif,-apple-system,"Segoe UI",Roboto,Helvetica,Arial,sans-serif;-webkit-print-color-adjust:exact;print-color-adjust:exact}}
.screenbar{{display:flex;align-items:center;justify-content:space-between;gap:16px;padding:12px 18px;background:#fff;border-bottom:1px solid #cfdad3;position:sticky;top:0;z-index:5}}
.screenbar .note{{font-size:12px;color:#5d6b63;line-height:1.35}}
.screenbar .note b{{display:block;color:#14211b;font-size:13px}}
.screenbar .acts{{display:flex;gap:8px;flex:none;align-items:center}}
.paper{{display:flex;gap:4px;margin-right:2px}}
.paper a{{display:inline-block;padding:9px 11px;border-radius:11px;border:1.5px solid #cfdad3;color:#14211b;text-decoration:none;font-size:12.5px;font-weight:800;background:#fff}}
.paper a.on{{background:{theme};border-color:{theme};color:#fff}}
.screenbar button{{border:0;border-radius:12px;padding:12px 18px;font-size:14px;font-weight:800;cursor:pointer;background:{theme};color:#fff;box-shadow:0 6px 18px rgba(20,33,27,.24)}}
.screenbar button.alt{{background:#fff;color:{theme};border:1.5px solid {theme};box-shadow:none}}
.sheet{{position:relative;width:210mm;min-height:297mm;margin:26px auto 40px;background:#fff;padding:15mm;display:flex;flex-direction:column;justify-content:space-between;overflow:hidden;box-shadow:0 16px 50px rgba(20,33,27,.25)}}
body.paper-letter .sheet{{width:215.9mm;min-height:279.4mm;padding:13mm}}
body.paper-letter .face-row{{margin-top:12mm}}
body.paper-letter .body{{margin-top:10mm}}
body.paper-letter .step{{margin-bottom:6.5mm}}
body.paper-letter .quote{{margin-top:4mm}}
body.paper-letter .bottom{{padding-top:5.5mm}}
.edge{{position:absolute;top:0;left:0;right:0;height:7mm;background:{theme}}}
.brandrow{{display:flex;align-items:center;gap:10px;margin-top:4mm}}
.mark,.markimg{{width:13mm;height:13mm;border-radius:4mm;flex:none;display:flex;align-items:center;justify-content:center;object-fit:cover;background:{soft};color:{theme};font-weight:900;font-size:16px;letter-spacing:.02em}}
.gymname{{font-size:15px;font-weight:900;letter-spacing:.01em}}
.tagline{{font-size:11px;color:#5d6b63;margin-top:1px}}
.face-row{{display:flex;align-items:flex-start;justify-content:space-between;gap:10mm;margin-top:17mm}}
.eyebrow{{font-size:11px;font-weight:900;letter-spacing:.3em;color:{theme}}}
h1{{font-size:44px;line-height:1.02;letter-spacing:-.025em;margin:5px 0 0;max-width:135mm}}
.where{{font-size:15px;color:#5d6b63;margin-top:7px}}
.quote{{font-size:12px;color:#5d6b63;margin-top:5mm;max-width:120mm;line-height:1.45;font-style:italic}}
.face{{width:40mm;height:40mm;border-radius:50%;object-fit:cover;flex:none;border:4px solid #fff;box-shadow:0 3px 14px rgba(20,33,27,.2);background:{soft}}}
.face-initials{{display:flex;align-items:center;justify-content:center;color:{theme};font-weight:900;font-size:34px}}
.body{{display:flex;gap:11mm;align-items:flex-start;margin-top:13mm}}
.steps{{flex:1;min-width:0}}
.step{{display:flex;gap:11px;margin-bottom:9mm;align-items:flex-start}}
.num{{width:25px;height:25px;border-radius:50%;background:{theme};color:#fff;font-weight:900;font-size:13px;display:flex;align-items:center;justify-content:center;flex:none}}
.step b{{display:block;font-size:14.5px;margin-bottom:2px}}
.step span{{font-size:11.5px;color:#5d6b63;line-height:1.35}}
.qrbox{{width:78mm;flex:none;border:2.5px solid #14211b;border-radius:7mm;padding:6mm 6mm 5mm;text-align:center;background:#fff}}
.qrsvg{{width:64mm;height:64mm;display:block;margin:0 auto}}
.scan{{font-size:11px;font-weight:900;letter-spacing:.2em;margin-top:4mm}}
.address{{font-size:9.5px;color:#5d6b63;margin-top:1.5mm;word-break:break-all}}
.address a{{color:inherit;text-decoration:none}}
.qrfallback{{padding:20mm 4mm;font-size:11px;color:#8a3b22}}
.facts{{display:flex;gap:5mm}}
.fact{{flex:1;background:{soft};border-radius:5mm;padding:5mm 5mm 6mm}}
.fact b{{display:block;font-size:12.5px;margin-bottom:2px}}
.fact span{{font-size:10.5px;color:#5d6b63;line-height:1.4}}
.bottom{{padding-top:7mm;border-top:2.5px solid #14211b;display:flex;align-items:flex-end;justify-content:space-between;gap:10mm}}
.price{{font-size:23px;font-weight:900;letter-spacing:-.01em}}
.price span{{font-size:11px;font-weight:700;color:#5d6b63;letter-spacing:0}}
.pay{{font-size:11px;color:#5d6b63;margin-top:2px}}
.contact{{font-size:10.5px;color:#5d6b63;margin-top:2px}}
.slogan{{text-align:right;font-size:10.5px;color:#5d6b63;line-height:1.4;max-width:72mm}}
.slogan b{{display:block;color:#14211b;font-size:11.5px}}
@media screen and (max-width:820px){{
  .screenbar{{flex-wrap:wrap;gap:8px;padding:10px 12px}}
  .screenbar .note{{flex:1 1 100%}}
  .screenbar .acts{{flex:1 1 100%;flex-wrap:wrap;gap:6px}}
  .paper{{margin-right:0}}
  .screenbar button{{padding:10px 14px;font-size:13px}}
  .sheet{{zoom:.86;margin:16px auto 28px}}
}}
@media screen and (max-width:700px){{.sheet{{zoom:.72}}}}
@media screen and (max-width:580px){{.sheet{{zoom:.58}}}}
@media screen and (max-width:470px){{.sheet{{zoom:.46}}}}
@media print{{
  body{{background:#fff}}
  .screenbar{{display:none}}
  .sheet,body.paper-letter .sheet{{margin:0;box-shadow:none;width:auto;min-height:0;padding:0}}
  .edge{{height:5mm}}
}}
{page_rule}
</style></head><body class="{body_class}">
<div class="screenbar"><div class="note"><b>Poster preview</b>Print it, or choose Save as PDF to email it to a coach. Pick the paper this printer uses: A4 or US Letter.</div><div class="acts"><span class="paper"><a{a4_on} href="{a4_href}">A4</a><a{letter_on} href="{letter_href}">US Letter</a></span><button onclick="window.print()">Print poster</button><button class="alt" onclick="window.close()">Close</button></div></div>
<div class="sheet">
<div class="edge"></div>
<div class="brandrow">{logo}<div><div class="gymname">{gym}</div>{tagline}</div></div>
<div class="face-row"><div><div class="eyebrow">Private lessons</div><h1>{coach}</h1><div class="where">{where_line}</div>{quote}</div>{face}</div>
<div class="body">
<div class="steps">
<div class="step"><div class="num">1</div><div><b>Scan the code</b><span>Point your phone camera at the code on the right.</span></div></div>
<div class="step"><div class="num">2</div><div><b>Pick a time</b><span>Green times are open. Booked times turn grey for everyone.</span></div></div>
<div class="step"><div class="num">3</div><div><b>You are booked</b><span>Pay your coach by Venmo or PayPal, right from your phone.</span></div></div>
</div>
<div class="qrbox">{code}<div class="scan">SCAN TO BOOK</div><div class="address"><a href="{booking}">{shown_address}</a></div></div>
</div>
<div class="facts">
<div class="fact"><b>One to one</b><span>Every lesson is private time with your coach.</span></div>
<div class="fact"><b>Pick any open time</b><span>Green times are free. A booked time turns grey for everyone.</span></div>
<div class="fact"><b>No waiting</b><span>The time is yours the moment you book it.</span></div>
</div>
<div class="bottom"><div><div class="price">{price}</div><div class="pay">{pay_line}</div>{contact}</div><div class="slogan"><b>First come, first served.</b>A time locks the moment someone books it.</div></div>
</div>
</body></html>"##,
        coach = esc(&coach.name),
        gym = gym,
        tagline = tagline,
        logo = logo,
        theme = theme,
        soft = soft,
        where_line = where_line,
        quote = quote,
        face = face,
        code = code,
        booking = esc(&booking),
        shown_address = shown_address,
        price = price,
        pay_line = pay_line,
        contact = contact,
        body_class = body_class,
        page_rule = page_rule,
        a4_on = a4_on,
        letter_on = letter_on,
        a4_href = a4_href,
        letter_href = letter_href
    )
}

/// The little picker behind `/poster`: one card per coach, so a gym with
/// several coaches prints the right sign without hunting through the desk.
fn poster_index_page(data: &AppData) -> String {
    let mut body = String::new();
    body.push_str(
        "<div class=\"card\"><div class=\"eyebrow\">Printable signs</div><h2 style=\"margin:4px 0 4px;font-size:21px\">Print a poster</h2><p class=\"hint\" style=\"margin:0\">Each coach has a one-page sign with their own booking code. Open one, then use the browser's Print button or Save as PDF.</p></div>",
    );
    if data.coaches.is_empty() {
        body.push_str(
            "<div class=\"empty\"><h2>No coaches yet</h2><p>Add a coach on the desk, then come back for their poster.</p></div>",
        );
        return shell_for(
            data,
            "Print a poster",
            "One page per coach, ready for the gym wall.",
            &body,
        );
    }
    for coach in &data.coaches {
        let face = if coach.photo.trim().is_empty() {
            format!(
                "<div class=\"about-face about-initials\">{}</div>",
                esc(&initials(&coach.name))
            )
        } else {
            format!(
                "<img class=\"about-face\" src=\"/about/{}/photo\" alt=\"\">",
                esc(&coach.id)
            )
        };
        let mut meta = esc(&coach.sport);
        if !coach.venue.trim().is_empty() {
            if !meta.is_empty() {
                meta.push_str(" &middot; ");
            }
            meta.push_str(&esc(&coach.venue));
        }
        if coach.rate_cents > 0 {
            if !meta.is_empty() {
                meta.push_str(" &middot; ");
            }
            meta.push_str(&format!("{} per hour", fmt_money(coach.rate_cents)));
        }
        // Both paper sizes are one tap away: the original A4 sheet and the US
        // Letter version, which has its own sheet size and tighter gaps.
        body.push_str(&format!(
            "<div class=\"card about-lead\">{face}<div style=\"flex:1;min-width:0\"><div class=\"about-name\">{}</div><div class=\"meta\">{}</div><div style=\"display:flex;gap:8px;flex-wrap:wrap;margin-top:12px\"><a class=\"cta\" style=\"margin-top:0\" href=\"{}\">Open printable poster ({})</a><a class=\"cta secondary\" style=\"margin-top:0\" href=\"{}\">Print on {} paper</a></div></div></div>",
            esc(&coach.name),
            meta,
            esc(&PosterPaper::A4.href(&coach.id)),
            PosterPaper::A4.label(),
            esc(&PosterPaper::Letter.href(&coach.id)),
            PosterPaper::Letter.label()
        ));
    }
    shell_for(
        data,
        "Print a poster",
        "One page per coach, ready for the gym wall.",
        &body,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::time::Duration;

    fn http_request(port: u16, method: &str, path: &str, body: &str) -> String {
        let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let request = format!(
            "{} {} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\n{}",
            method,
            path,
            body.len(),
            body
        );
        stream.write_all(request.as_bytes()).unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        response
    }

    /// Keep HTML copies made by tests out of the source folder. They are
    /// scratch output for debugging only, so they live under `target/`, which
    /// Cargo already cleans and which is never uploaded to GitHub.
    fn test_artifact(name: &str, contents: &str) {
        let dir = std::path::Path::new("target/test-output");
        let _ = std::fs::create_dir_all(dir);
        let _ = std::fs::write(dir.join(name), contents);
    }

    #[test]
    fn phone_page_lists_times_and_books_once() {
        let data = crate::model::seed();
        let open = data
            .slots
            .iter()
            .find(|s| {
                s.booking.is_none()
                    && !crate::model::slot_in_past(&s.date, s.start)
            })
            .expect("seed has an open slot")
            .clone();

        let html = slots_page(&data, None, None);
        assert!(html.contains("Book a private lesson"));
        assert!(html.contains(&format!("/book?slot={}", open.id)));
        assert!(html.contains("Booked"));
        assert!(html.contains("viewport"));
        test_artifact("phone-slots.html", &html);

        let form = booking_form(&data, &open, None);
        assert!(form.contains("Send request to coach"));
        assert!(form.contains("name=\"slot\""));

        let shared = Arc::new(Mutex::new(Shared {
            data: data.clone(),
            version: 0,
        }));
        let port = 18987;
        let status = start(
            shared.clone(),
            std::env::temp_dir().join("firstserve-test-data.json"),
            port,
        );
        assert!(status.running, "test server should start: {:?}", status.error);

        let body = format!(
            "slot={}&parent=Test%20Parent&phone=555-0100&child=Sam&note=First%20lesson",
            open.id
        );
        let response = http_request(port, "POST", "/book", &body);
        assert!(response.contains("303"), "expected redirect, got: {}", &response[..120.min(response.len())]);

        {
            let guard = shared.lock().unwrap();
            let slot = guard.data.slot(&open.id).unwrap();
            assert!(slot.booking.is_some());
            assert_eq!(
                guard
                    .data
                    .bookings
                    .iter()
                    .filter(|b| b.slot_id == open.id)
                    .count(),
                1
            );
        }

        let before = shared.lock().unwrap().data.bookings.len();
        let second = http_request(port, "POST", "/book", &body);
        assert!(second.contains("Someone else booked") || second.contains("303"));
        let after = shared.lock().unwrap().data.bookings.len();
        assert_eq!(before, after, "a slot must only be booked once");

        let confirmation = shared
            .lock()
            .unwrap()
            .data
            .bookings
            .iter()
            .find(|b| b.slot_id == open.id)
            .cloned()
            .unwrap();
        let done = confirmation_page(&shared.lock().unwrap().data.clone(), &confirmation);
        assert!(confirmation.is_pending());
        assert!(done.contains("Request sent"));
        assert!(done.contains("Payment comes later"));
        test_artifact("phone-done.html", &done);
    }

    #[test]
    fn instant_booking_confirms_the_lesson_without_an_accept_step() {
        let mut data = crate::model::seed();
        data.instant_book = true;
        let open = data
            .slots
            .iter()
            .find(|s| {
                s.booking.is_none()
                    && !crate::model::slot_in_past(&s.date, s.start)
            })
            .expect("seed has an open slot")
            .clone();

        let html = slots_page(&data, None, None);
        assert!(html.contains("books it right away"));
        let form = booking_form(&data, &open, None);
        assert!(form.contains("Book this time"));
        assert!(!form.contains("Send request to coach"));

        let shared = Arc::new(Mutex::new(Shared {
            data: data.clone(),
            version: 0,
        }));
        let port = 18999;
        let status = start(
            shared.clone(),
            std::env::temp_dir().join("firstserve-test-instant.json"),
            port,
        );
        assert!(status.running, "test server should start: {:?}", status.error);

        let body = format!("slot={}&parent=Instant%20Parent&phone=555-0111", open.id);
        let response = http_request(port, "POST", "/book", &body);
        assert!(response.contains("303"));

        let booking = shared
            .lock()
            .unwrap()
            .data
            .bookings
            .iter()
            .find(|b| b.slot_id == open.id)
            .cloned()
            .expect("instant booking should be saved");
        assert!(!booking.is_pending(), "instant bookings must be confirmed");
        let done = confirmation_page(&shared.lock().unwrap().data.clone(), &booking);
        assert!(done.contains("You&#39;re booked") || done.contains("You're booked"));
        assert!(!done.contains("Request sent"));
    }

    #[test]
    fn gym_fee_shows_on_the_phone_page_and_splits_payment_links() {
        let data = crate::model::seed();
        let open = data
            .slots
            .iter()
            .find(|s| {
                s.booking.is_none()
                    && s.coach_id == "coach-alex"
                    && !crate::model::slot_in_past(&s.date, s.start)
            })
            .expect("seed has an open Coach Alex slot")
            .clone();

        let html = slots_page(&data, None, None);
        assert!(
            html.contains("+ $15 gym"),
            "open times should name the gym fee"
        );
        let form = booking_form(&data, &open, None);
        assert!(form.contains("Riverside Gym gym fee"));
        assert!(form.contains("Total"));
        assert!(form.contains("$60"));

        let shared = Arc::new(Mutex::new(Shared {
            data: data.clone(),
            version: 0,
        }));
        let port = 18991;
        let status = start(
            shared.clone(),
            std::env::temp_dir().join("firstserve-gym-fee-test.json"),
            port,
        );
        assert!(status.running, "test server should start: {:?}", status.error);

        let body = format!(
            "slot={}&parent=Gym%20Test&phone=555-0111&child=Sam&note=",
            open.id
        );
        let response = http_request(port, "POST", "/book", &body);
        assert!(response.contains("303"), "expected redirect, got: {}", &response[..120.min(response.len())]);

        let booking_id = {
            let guard = shared.lock().unwrap();
            let booking = guard
                .data
                .bookings
                .iter()
                .find(|b| b.slot_id == open.id)
                .expect("booking was saved");
            assert_eq!(
                booking.gym_fee_cents, 1500,
                "the $15 gym fee is kept with the booking"
            );
            booking.id.clone()
        };

        {
            let mut guard = shared.lock().unwrap();
            guard.data.confirm_booking(&booking_id);
        }

        let page = http_request(port, "GET", &format!("/done?id={}", booking_id), "");
        assert!(page.contains("200"));
        assert!(page.contains("Pay your coach"));
        assert!(page.contains("Pay the gym"));
        assert!(page.contains("amount=45.00"), "coach link charges the lesson only");
        assert!(page.contains("amount=15.00"), "gym link charges the gym fee only");
        assert!(page.contains("RiversideGym/15.00"));
        assert!(page.contains("CoachAlexLessons/45.00"));
        test_artifact("gym-confirmed.html", &page);
    }

    #[test]
    fn phone_month_page_shows_closed_days_and_hides_their_times() {
        let mut data = crate::model::seed();
        let coach = "coach-alex".to_string();
        let month = add_months(month_first(crate::model::today()), 2);
        let first = month + chrono::Duration::days(5);
        let last = first + chrono::Duration::days(2);
        let slot_id = "closed-test-slot".to_string();
        data.slots.push(Slot {
            id: slot_id.clone(),
            coach_id: coach.clone(),
            date: date_key(first),
            start: 15 * 60,
            duration: 60,
            price_cents: 4500,
            location: "Riverside Gym".into(),
            notes: String::new(),
            booking: None,
            auto: false,
        });
        let open_day = last + chrono::Duration::days(2);
        let open_slot_id = "open-test-slot".to_string();
        data.slots.push(Slot {
            id: open_slot_id.clone(),
            coach_id: coach.clone(),
            date: date_key(open_day),
            start: 15 * 60,
            duration: 60,
            price_cents: 4500,
            location: "Riverside Gym".into(),
            notes: String::new(),
            booking: None,
            auto: false,
        });
        data.blocks.push(crate::model::Block {
            id: "blk-phone".into(),
            coach_id: coach.clone(),
            venue: String::new(),
            date: date_key(first),
            until: date_key(last),
            start: 0,
            end: 24 * 60,
            reason: "Gym closed".into(),
        });

        let html = slots_page_month(
            &data,
            Some(&coach),
            None,
            month_first(first),
            None,
        );
        assert!(html.contains("month-days"), "the phone page has a month grid");
        assert!(
            html.contains(&format!("?day={}", date_key(open_day))),
            "an open day is tappable"
        );
        assert!(
            !html.contains(&format!("?day={}", date_key(first))),
            "a fully closed day is not offered"
        );
        assert!(
            !html.contains(&format!("/book?slot={}", slot_id)),
            "a time inside a multi-day closure is not offered"
        );
        assert!(
            html.contains(&format!("/book?slot={}", open_slot_id)),
            "a day after the closure still books"
        );
        assert!(html.contains("Closed"), "the closed day is labelled");

        let day_html = slots_page_month(
            &data,
            Some(&coach),
            Some("Pick another day."),
            month_first(first),
            Some(first),
        );
        assert!(day_html.contains("Pick another day."));
        assert!(
            !day_html.contains(&format!("id=\"d-{}\"", date_key(first))),
            "a fully closed day has no times list"
        );
        test_artifact("phone-month.html", &html);
        test_artifact("phone-day.html", &day_html);
        let tomorrow = crate::model::today() + chrono::Duration::days(1);
        let open_day_html = slots_page_month(
            &data,
            Some(&coach),
            None,
            month_first(tomorrow),
            Some(tomorrow),
        );
        test_artifact("phone-day-open.html", &open_day_html);
    }

    #[test]
    fn coach_qr_link_opens_their_own_checkin_page() {
        let shared = Arc::new(Mutex::new(Shared {
            data: crate::model::seed(),
            version: 0,
        }));
        let port = 18988;
        let status = start(
            shared.clone(),
            std::env::temp_dir().join("firstserve-coach-test.json"),
            port,
        );
        assert!(status.running, "test server should start: {:?}", status.error);

        let page = http_request(port, "GET", "/c/coach-alex", "");
        assert!(page.contains("200"));
        assert!(page.contains("Coach Alex check-in"));
        assert!(page.contains("Accept lesson"));
        assert!(page.contains("/coach/decision"));
        assert!(page.contains("Private lessons"));
        assert!(page.contains("Class attendance"));
        assert!(
            page.contains("/c/coach-alex?tab=attendance"),
            "the coach can swap to class attendance"
        );
        assert!(
            page.contains("/c/coach-alex/schedule"),
            "the coach can reach their own schedule from check-in"
        );
    }

    #[test]
    fn coach_phone_tabs_mark_class_attendance_and_private_no_show() {
        let dir = std::env::temp_dir().join("firstserve-coach-tabs-test");
        std::fs::create_dir_all(&dir).ok();
        let shared = Arc::new(Mutex::new(Shared {
            data: crate::model::seed(),
            version: 0,
        }));
        let port = 19001;
        let status = start(shared.clone(), dir.join("data.json"), port);
        assert!(status.running, "test server should start: {:?}", status.error);

        // Wednesday, 2 December 2026: the Boys class (Mon/Wed) is on.
        let class_date = "2026-12-02";
        let page = http_request(
            port,
            "GET",
            &format!("/c/coach-alex?tab=attendance&date={}", class_date),
            "",
        );
        assert!(page.contains("200"));
        assert!(page.contains("Coach Alex attendance"));
        assert!(page.contains("Boys class"));
        assert!(page.contains("Ava Chen"));
        assert!(page.contains("/coach/attendance"));
        assert!(page.contains("Present"));
        test_artifact("coach-attendance.html", &page);

        let body = format!(
            "coach=coach-alex&rule=class-boys&student=boys-ava&date={}&status=present",
            class_date
        );
        let response = http_request(port, "POST", "/coach/attendance", &body);
        assert!(
            response.contains("303"),
            "marking a class student redirects back to attendance"
        );
        {
            let guard = shared.lock().unwrap();
            let rule = guard
                .data
                .busy_rules
                .iter()
                .find(|rule| rule.id == "class-boys")
                .expect("the class is still there");
            assert_eq!(
                rule.attendance(class_date, "boys-ava"),
                AttendanceStatus::Present
            );
        }

        // The confirmed seed lesson (Jordan Blake) is on tomorrow. Opening that
        // date on the private tab shows Present and No show.
        let (booking_id, lesson_date) = {
            let guard = shared.lock().unwrap();
            let booking = guard
                .data
                .bookings
                .iter()
                .find(|booking| !booking.is_pending())
                .expect("seed has an accepted lesson");
            let slot = guard
                .data
                .slot(&booking.slot_id)
                .expect("the accepted lesson has a time");
            (booking.id.clone(), slot.date.clone())
        };
        // The sample's confirmed lesson is already paid. Make it unpaid so the
        // optional missed-lesson fee still has something to collect.
        {
            let mut guard = shared.lock().unwrap();
            if let Some(booking) = guard
                .data
                .bookings
                .iter_mut()
                .find(|booking| booking.id == booking_id)
            {
                booking.paid = false;
            }
        }
        let page = http_request(
            port,
            "GET",
            &format!("/c/coach-alex?tab=private&date={}", lesson_date),
            "",
        );
        assert!(page.contains("Jordan Blake"));
        assert!(page.contains("/coach/private/attendance"));
        assert!(page.contains("No show"));

        let body = format!(
            "coach=coach-alex&booking={}&date={}&status=no_show",
            booking_id, lesson_date
        );
        let response = http_request(port, "POST", "/coach/private/attendance", &body);
        assert!(response.contains("303"));
        {
            let guard = shared.lock().unwrap();
            let booking = guard
                .data
                .booking(&booking_id)
                .expect("the lesson is still there");
            assert_eq!(booking.attendance_status(), Some(AttendanceStatus::NoShow));
        }
        let page = http_request(
            port,
            "GET",
            &format!("/c/coach-alex?tab=private&date={}", lesson_date),
            "",
        );
        assert!(page.contains("No show"));
        assert!(page.contains("state bad"));
        assert!(page.contains("no charge"), "a missed lesson is free by default");
        assert!(page.contains("/coach/private/fee"));
        test_artifact("coach-private.html", &page);

        // The coach can add a fee for this miss from the same phone page.
        let body = format!(
            "coach=coach-alex&booking={}&date={}&fee=20.00",
            booking_id, lesson_date
        );
        let response = http_request(port, "POST", "/coach/private/fee", &body);
        assert!(response.contains("303"));
        {
            let guard = shared.lock().unwrap();
            let booking = guard.data.booking(&booking_id).unwrap();
            assert_eq!(booking.no_show_fee_cents, 2000);
            assert_eq!(guard.data.booking_due_cents(booking), 2000);
        }
        let page = http_request(
            port,
            "GET",
            &format!("/c/coach-alex?tab=private&date={}", lesson_date),
            "",
        );
        assert!(page.contains("$20 no-show fee"));
        test_artifact("coach-private-fee.html", &page);
    }

    #[test]
    fn coach_phone_rotation_and_skill_sheet_record_mastery() {
        let dir = std::env::temp_dir().join("firstserve-coach-skills-test");
        std::fs::create_dir_all(&dir).ok();
        let mut data = crate::model::seed();
        data.add_starter_skill_sheets();
        data.add_starter_rotation();
        let sheet_id = data.skill_sheets[0].id.clone();
        let sheet_title = data.skill_sheets[0].title.clone();
        let first_skill = data.skill_sheets[0]
            .skills
            .first()
            .map(|skill| skill.name.clone())
            .expect("starter sheet has skills");
        assert!(data.assign_sheet("Ava Chen", &sheet_id));
        let shared = Arc::new(Mutex::new(Shared { data, version: 0 }));
        let port = 19012;
        let status = start(shared.clone(), dir.join("data.json"), port);
        assert!(status.running, "test server should start: {:?}", status.error);

        // The rotation tab shows the running order, and a typed start time
        // turns the minutes into real clock times.
        let page = http_request(port, "GET", "/c/coach-alex?tab=rotation", "");
        assert!(page.contains("200"));
        assert!(page.contains("Coach Alex rotation"));
        assert!(page.contains("Show times"));
        assert!(page.contains("Running order"));
        assert!(page.contains("station"));
        test_artifact("coach-rotation.html", &page);
        let timed = http_request(port, "GET", "/c/coach-alex?tab=rotation&start=09%3A00", "");
        assert!(timed.contains("9:00 AM"), "a typed start makes clock times");

        // Each class attendance row has a Skill sheet button.
        let class_date = "2026-12-02";
        let page = http_request(
            port,
            "GET",
            &format!("/c/coach-alex?tab=attendance&date={}", class_date),
            "",
        );
        assert!(page.contains("Ava Chen"));
        assert!(
            page.contains("/c/coach-alex/skills?student=Ava%20Chen"),
            "attendance links straight to the child's skill sheet"
        );
        test_artifact("coach-attendance-skills.html", &page);

        // The skill sheet page lists the assigned sheet and its skills.
        let page = http_request(
            port,
            "GET",
            &format!(
                "/c/coach-alex/skills?student=Ava%20Chen&date={}&sheet={}",
                class_date, sheet_id
            ),
            "",
        );
        assert!(page.contains("200"));
        assert!(page.contains("Ava Chen skills"));
        assert!(page.contains(&sheet_title));
        assert!(page.contains(&first_skill));
        assert!(page.contains("Mastery"));
        assert!(page.contains("Save note"));
        test_artifact("coach-skills.html", &page);

        // A mastery tap saves through the shared skill row.
        let body = format!(
            "coach=coach-alex&student=Ava%20Chen&sheet={}&skill={}&date={}&status=mastery",
            sheet_id,
            url_encode(&first_skill),
            class_date
        );
        let response = http_request(port, "POST", "/coach/skills/status", &body);
        assert!(response.contains("303"), "a skill tap redirects back");
        {
            let guard = shared.lock().unwrap();
            assert_eq!(
                guard.data.skill_status_for("Ava Chen", &first_skill),
                SkillStatus::Mastery
            );
        }

        // A note saves without changing the tick.
        let body = format!(
            "coach=coach-alex&student=Ava%20Chen&sheet={}&skill={}&date={}&note=Clean%20landing",
            sheet_id,
            url_encode(&first_skill),
            class_date
        );
        let response = http_request(port, "POST", "/coach/skills/note", &body);
        assert!(response.contains("303"));
        {
            let guard = shared.lock().unwrap();
            assert_eq!(
                guard.data.skill_status_for("Ava Chen", &first_skill),
                SkillStatus::Mastery
            );
            assert_eq!(
                guard
                    .data
                    .skill_progress("Ava Chen", &first_skill)
                    .and_then(|row| row.note.as_deref()),
                Some("Clean landing")
            );
        }
        let page = http_request(
            port,
            "GET",
            &format!(
                "/c/coach-alex/skills?student=Ava%20Chen&date={}&sheet={}",
                class_date, sheet_id
            ),
            "",
        );
        assert!(
            page.contains("abtn good on"),
            "the saved mastery stays lit on the phone page"
        );
        assert!(page.contains("Clean landing"));
        test_artifact("coach-skills-saved.html", &page);
    }

    #[test]
    fn coach_schedule_page_adds_a_busy_block_and_time_off() {
        let dir = std::env::temp_dir().join("firstserve-coach-schedule-test");
        std::fs::create_dir_all(&dir).ok();
        let shared = Arc::new(Mutex::new(Shared {
            data: crate::model::seed(),
            version: 0,
        }));
        let port = 18997;
        let status = start(shared.clone(), dir.join("data.json"), port);
        assert!(status.running, "test server should start: {:?}", status.error);

        let page = http_request(port, "GET", "/c/coach-alex/schedule", "");
        assert!(page.contains("200"));
        assert!(page.contains("My schedule"));
        assert!(page.contains("My weekly classes & busy blocks"));
        assert!(page.contains("Add a class or busy block"));
        assert!(page.contains("Block time off"));
        assert!(page.contains("/coach/class/add"));
        assert!(page.contains("/coach/block/add"));
        assert!(
            page.contains("Set by the venue"),
            "whole-venue classes are shown read-only"
        );
        test_artifact("coach-schedule.html", &page);

        let body = "coach=coach-alex&kind=busy&label=Standard%20work%20hours&day0=1&day1=1&day2=1&day3=1&day4=1&start=09%3A00&end=11%3A00";
        let response = http_request(port, "POST", "/coach/class/add", body);
        assert!(
            response.contains("303"),
            "adding a busy block redirects back to the schedule"
        );
        let rule_id = {
            let guard = shared.lock().unwrap();
            let rule = guard
                .data
                .busy_rules
                .iter()
                .find(|r| r.label == "Standard work hours")
                .expect("the coach's busy block was saved");
            assert_eq!(rule.kind, BusyKind::Busy);
            assert_eq!(rule.coach_id, "coach-alex");
            assert_eq!(rule.days, vec![0, 1, 2, 3, 4]);
            assert_eq!(rule.start, 9 * 60);
            assert_eq!(rule.end, 11 * 60);
            rule.id.clone()
        };

        let body = format!("coach=coach-alex&id={}", rule_id);
        let response = http_request(port, "POST", "/coach/class/remove", &body);
        assert!(response.contains("303"));
        {
            let guard = shared.lock().unwrap();
            assert!(
                !guard.data.busy_rules.iter().any(|r| r.id == rule_id),
                "the coach can remove their own busy block"
            );
        }

        let body = "coach=coach-alex&kind=class&label=Fall%20class&year=2026-2027&day0=1&start=17%3A00&end=18%3A00";
        let response = http_request(port, "POST", "/coach/class/add", body);
        assert!(response.contains("303"));
        {
            let guard = shared.lock().unwrap();
            let rule = guard
                .data
                .busy_rules
                .iter()
                .find(|r| r.label == "Fall class")
                .expect("the coach's class was saved");
            assert_eq!(rule.kind, BusyKind::Class);
            assert_eq!(rule.calendar_year, "2026-2027");
        }

        let body = "coach=coach-alex&date=2026-12-01&until=&start=09%3A00&end=17%3A00&reason=Coach%20test%20time%20off";
        let response = http_request(port, "POST", "/coach/block/add", body);
        assert!(response.contains("303"));
        {
            let guard = shared.lock().unwrap();
            let block = guard
                .data
                .blocks
                .iter()
                .find(|b| b.coach_id == "coach-alex" && b.reason == "Coach test time off")
                .expect("the coach's time off was saved");
            assert_eq!(block.start, 9 * 60);
            assert_eq!(block.end, 17 * 60);
            assert!(block.venue.is_empty(), "it is the coach's own time off");
        }
    }

    #[test]
    fn about_page_shows_the_coach_story_and_photo() {
        let dir = std::env::temp_dir().join("firstserve-about-test");
        std::fs::create_dir_all(&dir).unwrap();
        let photo = dir.join("coach.png");
        std::fs::write(&photo, b"fake-coach-photo-bytes").unwrap();

        let mut data = crate::model::seed();
        data.coaches[0].photo = photo.display().to_string();
        let shared = Arc::new(Mutex::new(Shared { data, version: 0 }));
        let port = 18990;
        let status = start(
            shared,
            std::env::temp_dir().join("firstserve-about-test.json"),
            port,
        );
        assert!(status.running, "test server should start: {:?}", status.error);

        let page = http_request(port, "GET", "/about/coach-alex", "");
        assert!(page.contains("200"));
        assert!(page.contains("Meet Coach Alex"));
        assert!(page.contains("about-name\">Coach Alex"));
        assert!(page.contains("Ten years of turning first shots"));
        assert!(page.contains("Kinesiology"));
        assert!(page.contains("Fast breaks"));
        assert!(page.contains("Skipping warm-ups"));
        assert!(page.contains("half-court shot"));
        assert!(page.contains("/?coach=coach-alex"));
        assert!(page.contains("venmo://paycharge"));
        assert!(page.contains("recipients=CoachAlex"));
        assert!(page.contains("/about/coach-alex/photo"));
        test_artifact("about-page.html", &page);

        let photo_page = http_request(port, "GET", "/about/coach-alex/photo", "");
        assert!(photo_page.contains("fake-coach-photo-bytes"));

        let missing = http_request(port, "GET", "/about/nobody", "");
        assert!(missing.contains("Coach not found"));
    }

    #[test]
    fn poster_page_is_a_print_ready_sign_with_a_booking_code() {
        let data = crate::model::seed();
        let coach = data
            .coach("coach-alex")
            .expect("seed has Coach Alex")
            .clone();
        let html = poster_page(&data, &coach, "http://192.168.1.20:8787", PosterPaper::A4);

        assert!(html.contains("Coach Alex"));
        assert!(html.contains("Private lessons"));
        assert!(html.contains("SCAN TO BOOK"));
        assert!(html.contains("<svg"), "the code is drawn as sharp vector shapes");
        assert!(
            html.contains("href=\"http://192.168.1.20:8787/?coach=coach-alex\""),
            "the sign points at this coach's booking page"
        );
        assert!(html.contains("192.168.1.20:8787"));
        assert!(html.contains("@page"), "it prints as one A4 page");
        assert!(
            html.contains("@page{size:A4 portrait;margin:13mm}"),
            "the default sheet is A4 portrait"
        );
        assert!(
            html.contains("width:210mm;min-height:297mm"),
            "the preview sheet matches A4"
        );
        assert!(
            html.contains("href=\"/poster/coach-alex?paper=letter\""),
            "the preview offers the US Letter version"
        );
        assert!(html.contains("window.print()"));
        assert!(html.contains("First come, first served"));
        assert!(html.contains("Green times are open"));
        assert!(
            html.contains("Ten years of turning first shots"),
            "the coach's own line personalises the sign"
        );
        assert!(html.contains("Pick any open time"));
        assert!(
            !html.contains("<nav"),
            "a printed sign carries no desk navigation"
        );

        // The same sign laid out for US Letter: its own @page size and sheet
        // size, with the tighter vertical gaps so every block still fits on one
        // page, while keeping the QR code and all the words.
        let letter = poster_page(&data, &coach, "http://192.168.1.20:8787", PosterPaper::Letter);
        assert!(
            letter.contains("@page{size:Letter portrait;margin:11mm}"),
            "US Letter gets its own print page rule"
        );
        assert!(
            letter.contains("width:215.9mm;min-height:279.4mm"),
            "the preview sheet is 8.5 x 11 inches"
        );
        assert!(
            letter.contains(".sheet,body.paper-letter .sheet{margin:0;box-shadow:none;width:auto;min-height:0;padding:0}"),
            "print mode lets the Letter sheet fill the printable area"
        );
        assert!(letter.contains("class=\"paper-letter\""));
        assert!(letter.contains("SCAN TO BOOK"));
        assert!(letter.contains("<svg"));
        assert!(letter.contains("href=\"http://192.168.1.20:8787/?coach=coach-alex\""));
        assert!(letter.contains("First come, first served"));
        assert!(
            html.contains("@media screen and (max-width:820px)"),
            "narrow screens get a wrapping preview bar"
        );
        assert!(
            html.contains(".screenbar .acts{flex:1 1 100%;flex-wrap:wrap;gap:6px}"),
            "the paper and print buttons wrap instead of clipping"
        );
        assert!(
            html.contains("@media screen and (max-width:470px){.sheet{zoom:.46}}"),
            "the poster sheet scales down to fit a phone preview"
        );
        assert!(
            css().contains("@media (max-width:380px)"),
            "small phones keep open counts and paired buttons readable"
        );
        assert!(letter.contains("href=\"/poster/coach-alex\""), "the switch points back to A4");
        assert_eq!(
            PosterPaper::from_query("paper=letter"),
            PosterPaper::Letter,
            "the query picks the Letter layout"
        );
        assert_eq!(
            PosterPaper::from_query("paper=US-Letter"),
            PosterPaper::Letter
        );
        assert_eq!(PosterPaper::from_query(""), PosterPaper::A4);
        assert_eq!(PosterPaper::from_query("paper=a4"), PosterPaper::A4);

        let index = poster_index_page(&data);
        assert!(index.contains("Printable signs"));
        assert!(index.contains("/poster/coach-alex"));
        assert!(index.contains("Open printable poster (A4)"));
        assert!(index.contains("/poster/coach-alex?paper=letter"));
        assert!(index.contains("Print on US Letter paper"));

        test_artifact("poster-page.html", &html);
        test_artifact("poster-page-letter.html", &letter);
        test_artifact("poster-index.html", &index);
    }

    #[test]
    fn poster_routes_serve_one_page_per_coach() {
        let data = crate::model::seed();
        let shared = Arc::new(Mutex::new(Shared { data, version: 0 }));
        let port = 19033;
        let status = start(
            shared,
            std::env::temp_dir().join("firstserve-poster-test.json"),
            port,
        );
        assert!(status.running, "test server should start: {:?}", status.error);

        let page = http_request(port, "GET", "/poster/coach-alex", "");
        assert!(page.contains("200"));
        assert!(page.contains("SCAN TO BOOK"));
        assert!(
            page.contains(":19033/?coach=coach-alex"),
            "the printed code carries the port the desk is really using"
        );

        assert!(
            page.contains("size:A4 portrait"),
            "no paper chosen means the default A4 layout"
        );
        let letter = http_request(port, "GET", "/poster/coach-alex?paper=letter", "");
        assert!(letter.contains("200"));
        assert!(
            letter.contains("size:Letter portrait"),
            "asking for US Letter serves the Letter layout"
        );
        assert!(letter.contains("SCAN TO BOOK"));

        let index = http_request(port, "GET", "/poster", "");
        assert!(index.contains("200"));
        assert!(index.contains("Printable signs"));
        assert!(index.contains("/poster/coach-alex"));
        assert!(index.contains("/poster/coach-alex?paper=letter"));

        let missing = http_request(port, "GET", "/poster/nobody", "");
        assert!(missing.contains("Coach not found"));
    }

    #[test]
    fn flyers_page_lists_and_downloads_gym_flyers() {
        let dir = std::env::temp_dir().join("firstserve-flyer-test");
        std::fs::create_dir_all(&dir).unwrap();
        let picture = dir.join("camp.png");
        std::fs::write(&picture, b"fake-png-bytes-for-a-download-test").unwrap();

        let mut data = crate::model::seed();
        data.ads.clear();
        data.ads.push(Ad {
            id: "ad-flyer".into(),
            title: "Summer camp sign-ups".into(),
            caption: "Week-long camps for ages 8-14.".into(),
            venue: "Riverside Gym".into(),
            image: picture.display().to_string(),
            seconds: 8,
            active: true,
            flyer: true,
        });
        data.ads.push(Ad {
            id: "ad-notice".into(),
            title: "Closed tomorrow".into(),
            caption: String::new(),
            venue: "Riverside Gym".into(),
            image: picture.display().to_string(),
            seconds: 8,
            active: true,
            flyer: false,
        });
        data.flyers.push(Flyer {
            id: "fl-camp".into(),
            title: "Fall clinic".into(),
            note: "Saturday skills clinic for ages 9-12.".into(),
            venue: "Riverside Gym".into(),
            image: picture.display().to_string(),
            active: true,
            added: "2026-11-27 09:00".into(),
        });

        let html = flyers_page(&data);
        assert!(html.contains("Summer camp sign-ups"));
        assert!(html.contains("/flyers/ad-flyer/image"));
        assert!(html.contains("/flyers/ad-flyer/download"));
        assert!(!html.contains("Closed tomorrow"), "a wall-only notice is not a flyer");
        assert!(html.contains("Save this flyer"));
        assert!(html.contains("Fall clinic"), "a shelf flyer is on the phone page");
        assert!(html.contains("/flyers/fl-camp/download"));
        assert!(html.contains("2 full-page flyers"), "both shelves are counted");
        test_artifact("flyers-page.html", &html);

        let shared = Arc::new(Mutex::new(Shared {
            data,
            version: 0,
        }));
        let port = 18989;
        let status = start(
            shared,
            std::env::temp_dir().join("firstserve-flyer-data.json"),
            port,
        );
        assert!(status.running, "test server should start: {:?}", status.error);

        let page = http_request(port, "GET", "/flyers", "");
        assert!(page.contains("200"));
        assert!(page.contains("Summer camp sign-ups"));

        let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        stream
            .write_all(
                b"GET /flyers/ad-flyer/download HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n",
            )
            .unwrap();
        let mut response = Vec::new();
        stream.read_to_end(&mut response).unwrap();
        let text = String::from_utf8_lossy(&response);
        assert!(text.contains("Content-Disposition: attachment"));
        assert!(text.contains("summer-camp-sign-ups.png"));
        assert!(text.contains("fake-png-bytes-for-a-download-test"));

        let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        stream
            .write_all(
                b"GET /flyers/fl-camp/download HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n",
            )
            .unwrap();
        let mut response = Vec::new();
        stream.read_to_end(&mut response).unwrap();
        let text = String::from_utf8_lossy(&response);
        assert!(text.contains("fall-clinic.png"), "a shelf flyer downloads too");
    }

    #[test]
    fn staff_supply_page_flags_and_counts_from_a_phone() {
        let mut data = crate::model::seed();
        data.supplies.clear();
        data.load_supply_preset("gymnastics");
        let towels = data
            .supplies
            .iter()
            .find(|item| item.name == "Paper towels")
            .map(|item| item.id.clone())
            .unwrap();

        let html = supplies_page(&data, None, false, None);
        assert!(html.contains("Gym supplies"));
        assert!(html.contains("Paper towels"));
        assert!(html.contains(&format!("value=\"flag:{}\"", towels)));
        assert!(html.contains("name=\"by\""));
        assert!(html.contains("Used one"));

        let shared = Arc::new(Mutex::new(Shared {
            data,
            version: 0,
        }));
        let port = 19014;
        let status = start(
            shared.clone(),
            std::env::temp_dir().join("firstserve-supplies-test.json"),
            port,
        );
        assert!(status.running, "test server should start: {:?}", status.error);

        let page = http_request(port, "GET", "/supplies", "");
        assert!(page.contains("200"));
        assert!(page.contains("Paper towels"));

        let body = format!("by=Coach%20Riley&action=flag:{}", towels);
        let response = http_request(port, "POST", "/supplies/check", &body);
        assert!(
            response.contains("303"),
            "expected a redirect, got: {}",
            &response[..120.min(response.len())]
        );
        {
            let guard = shared.lock().unwrap();
            let item = guard.data.supply_item(&towels).unwrap();
            assert!(item.low_reported, "the flag reaches the saved desk");
            assert_eq!(item.low_reported_by, "Coach Riley");
        }

        // One "Used one" tap takes the count down and the date is stamped.
        let body = format!("by=Coach%20Riley&action=minus:{}", towels);
        let _ = http_request(port, "POST", "/supplies/check", &body);
        {
            let guard = shared.lock().unwrap();
            let item = guard.data.supply_item(&towels).unwrap();
            assert_eq!(item.quantity_on_hand, 11);
            assert!(!item.last_updated.is_empty());
        }
    }

    #[test]
    fn shelf_label_and_session_status_from_a_phone() {
        let mut data = crate::model::seed();
        data.supplies.clear();
        data.load_supply_preset("gymnastics");
        let towels = data
            .supplies
            .iter()
            .find(|item| item.name == "Paper towels")
            .map(|item| item.id.clone())
            .unwrap();

        let html = supplies_page(&data, None, false, Some(&towels));
        assert!(html.contains("Paper towels"));
        assert!(html.contains("SHELF LABEL"));
        assert!(html.contains("All supplies"));
        assert!(!html.contains("Chalk block"), "the label shows one item only");

        let shared = Arc::new(Mutex::new(Shared {
            data,
            version: 0,
        }));
        let port = 19015;
        let status = start(
            shared.clone(),
            std::env::temp_dir().join("firstserve-status-test.json"),
            port,
        );
        assert!(status.running, "test server should start: {:?}", status.error);

        let page = http_request(port, "GET", &format!("/supplies/{}", towels), "");
        assert!(page.contains("200"));
        assert!(page.contains("Paper towels"));
        assert!(page.contains("Used one"));

        let day = date_key(today());
        let body = format!(
            "coach=coach-alex&date={}&tab=private&action=late%3A10",
            day
        );
        let response = http_request(port, "POST", "/coach/status", &body);
        assert!(response.contains("303"), "expected a redirect");
        {
            let guard = shared.lock().unwrap();
            let saved = guard
                .data
                .session_status_for("coach-alex", &day)
                .expect("the coach status is saved");
            assert_eq!(saved.kind, crate::model::SessionStatusKind::Late);
            assert_eq!(saved.minutes, 10);
        }
        let page = http_request(
            port,
            "GET",
            &format!("/c/coach-alex?tab=private&date={}", day),
            "",
        );
        assert!(page.contains("Running 10 min late"));
        assert!(page.contains("value=\"sub\""));

        // "On time" clears the badge again.
        let body = format!("coach=coach-alex&date={}&tab=private&action=clear", day);
        let _ = http_request(port, "POST", "/coach/status", &body);
        {
            let guard = shared.lock().unwrap();
            assert!(guard
                .data
                .session_status_for("coach-alex", &day)
                .is_none());
        }
    }

    #[test]
    fn parents_find_move_and_cancel_with_their_code() {
        let mut data = crate::model::seed();
        let seeded = data.bookings.first().cloned().expect("seed has a booking");
        assert!(
            data.booking_by_code(&seeded.code().to_lowercase().replace('-', " "))
                .is_some(),
            "codes ignore capitals, spaces and the dash"
        );
        assert!(
            !seeded.code().contains(['0', 'O', '1', 'I']),
            "the code avoids letters that look like numbers"
        );

        // Give the parent a confirmed lesson on a future day so moving and
        // cancelling are allowed whenever the test runs.
        let today_key = date_key(today());
        let source = data
            .slots
            .iter()
            .find(|s| {
                s.booking.is_none()
                    && s.date.as_str() > today_key.as_str()
                    && s.coach_id == "coach-alex"
            })
            .expect("seed has a future open Coach Alex time")
            .clone();
        let id = "b900".to_string();
        data.slots
            .iter_mut()
            .find(|s| s.id == source.id)
            .unwrap()
            .booking = Some(id.clone());
        data.bookings.push(Booking {
            id: id.clone(),
            slot_id: source.id.clone(),
            coach_id: source.coach_id.clone(),
            parent: "Test Parent".into(),
            child: "Sam".into(),
            phone: "555-0100".into(),
            email: String::new(),
            note: String::new(),
            created: now_stamp(),
            paid: false,
            method: String::new(),
            gym_fee_cents: data.gym_fee_for_coach(&source.coach_id),
            gym_paid: false,
            status: "confirmed".into(),
            email_status: String::new(),
            attendance: None,
            attendance_note: None,
            no_show_fee_cents: 0,
            emergency_contact: None,
            waiver_signed: false,
            reminded: String::new(),
        });
        let booking = data.booking(&id).cloned().unwrap();
        let code = booking.code();

        let page = manage_booking_page(&data, &booking, false, false);
        assert!(page.contains(&code));
        assert!(page.contains("Move to another time"));
        assert!(page.contains("cancel"));
        test_artifact("phone-manage.html", &page);

        let target = data
            .slots
            .iter()
            .find(|s| {
                s.booking.is_none()
                    && s.date.as_str() > today_key.as_str()
                    && s.coach_id == booking.coach_id
                    && s.id != source.id
            })
            .expect("seed has a second future open time")
            .clone();
        let move_html = move_page(&data, &booking, None);
        assert!(move_html.contains(&format!("value=\"{}\"", target.id)));
        test_artifact("phone-move.html", &move_html);

        let shared = Arc::new(Mutex::new(Shared {
            data: data.clone(),
            version: 0,
        }));
        let port = 18996;
        let status = start(
            shared.clone(),
            std::env::temp_dir().join("firstserve-manage-test.json"),
            port,
        );
        assert!(status.running, "test server should start: {:?}", status.error);

        let found = http_request(port, "GET", &format!("/my?code={}", url_encode(&code)), "");
        assert!(found.contains("Your lesson"));
        assert!(found.contains(&code));

        let body = format!("code={}&slot={}", url_encode(&code), target.id);
        let moved = http_request(port, "POST", "/my/move", &body);
        assert!(
            moved.contains("303"),
            "a move redirects back to the lesson: {}",
            &moved[..120.min(moved.len())]
        );
        {
            let guard = shared.lock().unwrap();
            let booking = guard.data.booking_by_code(&code).unwrap();
            assert_eq!(booking.slot_id, target.id);
            assert!(booking.is_pending(), "the coach accepts the new time again");
            assert!(guard.data.slot(&target.id).unwrap().booking.is_some());
            assert!(guard.data.slot(&source.id).unwrap().booking.is_none());
        }

        let cancel = http_request(
            port,
            "POST",
            "/my/cancel",
            &format!("code={}", url_encode(&code)),
        );
        assert!(cancel.contains("Lesson cancelled"));
        {
            let guard = shared.lock().unwrap();
            assert!(guard.data.booking_by_code(&code).is_none());
            assert!(guard.data.slot(&target.id).unwrap().booking.is_none());
            assert_eq!(guard.data.cancellations.len(), 1, "the cancellation is kept");
            assert_eq!(guard.data.cancellations[0].by, CancelledBy::Parent);
            assert_eq!(guard.data.cancellations[0].parent, "Test Parent");
        }
    }

    #[test]
    fn a_cutoff_stops_the_phone_page_from_cancelling_but_not_the_coach() {
        let mut data = crate::model::seed();
        data.cancel_cutoff_hours = 48;
        let source = data
            .slots
            .iter()
            .find(|s| s.booking.is_none() && s.coach_id == "coach-alex")
            .expect("seed has an open Coach Alex time")
            .clone();
        let soon = Local::now() + chrono::Duration::hours(2);
        let id = "b901".to_string();
        let slot = data.slots.iter_mut().find(|s| s.id == source.id).unwrap();
        slot.date = date_key(soon.date_naive());
        slot.start = soon.hour() * 60 + soon.minute();
        slot.booking = Some(id.clone());
        data.bookings.push(Booking {
            id: id.clone(),
            slot_id: source.id.clone(),
            coach_id: source.coach_id.clone(),
            parent: "Late Parent".into(),
            child: "Avery".into(),
            phone: "555-0111".into(),
            email: String::new(),
            note: String::new(),
            created: now_stamp(),
            paid: false,
            method: String::new(),
            gym_fee_cents: 0,
            gym_paid: false,
            status: "confirmed".into(),
            email_status: String::new(),
            attendance: None,
            attendance_note: None,
            no_show_fee_cents: 0,
            emergency_contact: None,
            waiver_signed: false,
            reminded: String::new(),
        });
        let booking = data.booking(&id).cloned().unwrap();
        let code = booking.code();
        let manage = manage_booking_page(&data, &booking, false, false);
        assert!(
            manage.contains("Online changes have closed"),
            "the phone page explains the cutoff"
        );
        assert!(!manage.contains("/my/cancel?code="));
        assert!(
            !manage.contains("/my/move?code="),
            "moving is closed inside the cutoff too"
        );
        assert!(data.parent_move_blocked(&booking));

        let shared = Arc::new(Mutex::new(Shared {
            data: data.clone(),
            version: 0,
        }));
        let port = 19016;
        let status = start(
            shared.clone(),
            std::env::temp_dir().join("firstserve-cutoff-test.json"),
            port,
        );
        assert!(status.running, "test server should start: {:?}", status.error);

        let page = http_request(port, "GET", &format!("/my/cancel?code={}", url_encode(&code)), "");
        assert!(page.contains("Please contact your coach"));
        assert!(!page.contains("Yes, cancel this lesson"));

        // Moving is shut by the same window: the page explains it and a POST
        // from an old page is refused, so the cutoff cannot be dodged.
        let move_html = http_request(port, "GET", &format!("/my/move?code={}", url_encode(&code)), "");
        assert!(move_html.contains("Call your coach to move this lesson"));
        let open_slot = data
            .slots
            .iter()
            .find(|s| s.booking.is_none() && s.coach_id == "coach-alex")
            .map(|s| s.id.clone())
            .unwrap_or_default();
        let refused_move = http_request(
            port,
            "POST",
            "/my/move",
            &format!(
                "code={}&slot={}",
                url_encode(&code),
                url_encode(&open_slot)
            ),
        );
        assert!(
            refused_move.contains("Call your coach to move this lesson"),
            "a late move is refused, not saved"
        );
        {
            let guard = shared.lock().unwrap();
            assert_eq!(
                guard.data.booking(&id).unwrap().slot_id,
                source.id,
                "the lesson stayed on its time"
            );
        }

        let refused = http_request(
            port,
            "POST",
            "/my/cancel",
            &format!("code={}&reason=Traffic", url_encode(&code)),
        );
        assert!(refused.contains("Please contact your coach"));
        {
            let guard = shared.lock().unwrap();
            assert!(
                guard.data.booking_by_code(&code).is_some(),
                "a late family cannot cancel online"
            );
            assert!(guard.data.cancellations.is_empty());
        }

        // The coach can always cancel from the desk, and that call is logged.
        {
            let mut guard = shared.lock().unwrap();
            let entry = guard
                .data
                .cancel_booking_logged(&id, CancelledBy::Coach, "Family called");
            assert!(entry.is_some());
            assert!(guard.data.booking_by_code(&code).is_none());
            assert_eq!(guard.data.cancellations.len(), 1);
            assert_eq!(guard.data.cancellations[0].by, CancelledBy::Coach);
            assert_eq!(guard.data.slot(&source.id).unwrap().booking, None);
        }
    }

    #[test]
    fn coach_clocks_in_and_out_from_their_phone_page() {
        let data = crate::model::seed();
        let coach = data.coaches.first().unwrap().id.clone();
        let day = date_key(today());
        let shared = Arc::new(Mutex::new(Shared { data, version: 0 }));
        let port = 19013;
        let data_path = std::env::temp_dir().join("firstserve-clock-test.json");
        let status = start(shared.clone(), data_path.clone(), port);
        assert!(status.running, "test server should start: {:?}", status.error);
        let starting_punches = shared.lock().unwrap().data.punches.len();

        let page = http_request(port, "GET", &format!("/c/{}", url_encode(&coach)), "");
        assert!(page.contains("Your time clock"));
        assert!(page.contains("Clock In"));
        assert!(page.contains("Off Shift"));

        let post = |kind: &str| {
            http_request(
                port,
                "POST",
                "/coach/clock",
                &format!(
                    "coach={}&kind={}&tab=private&date={}",
                    url_encode(&coach),
                    kind,
                    url_encode(&day)
                ),
            )
        };

        let response = post("clock_in");
        assert!(response.contains("303"), "clock in redirects to the page");
        assert_eq!(
            shared.lock().unwrap().data.coach_shift_state(&coach),
            CoachShiftState::OnShift
        );

        let page = http_request(port, "GET", &format!("/c/{}", url_encode(&coach)), "");
        assert!(page.contains("On Shift"));
        assert!(page.contains("Clock Out"));
        assert!(page.contains("data-secs"), "the phone clock keeps ticking");
        let snapshot = shared.lock().unwrap().data.clone();
        let in_html = coach_page(&snapshot, Some(&coach), None, true, "private", today(), None);
        test_artifact("phone-clock-in.html", &in_html);

        post("break_start");
        let page = http_request(port, "GET", &format!("/c/{}", url_encode(&coach)), "");
        assert!(page.contains("On Break"));
        assert!(page.contains("End Break"));
        assert!(!page.contains("Clock Out"), "clock out waits for the break to end");
        let snapshot = shared.lock().unwrap().data.clone();
        let break_html = coach_page(&snapshot, Some(&coach), None, true, "private", today(), None);
        test_artifact("phone-clock-break.html", &break_html);

        let before = shared.lock().unwrap().data.punches.len();
        let refused = post("clock_out");
        assert!(refused.contains("303"));
        assert!(refused.contains("ok=0"));
        {
            let guard = shared.lock().unwrap();
            assert_eq!(
                guard.data.coach_shift_state(&coach),
                CoachShiftState::OnBreak,
                "an impossible tap is refused, not saved"
            );
            assert_eq!(guard.data.punches.len(), before);
        }

        post("break_end");
        assert_eq!(
            shared.lock().unwrap().data.coach_shift_state(&coach),
            CoachShiftState::OnShift
        );
        post("clock_out");
        assert_eq!(
            shared.lock().unwrap().data.coach_shift_state(&coach),
            CoachShiftState::OffShift
        );
        assert_eq!(
            shared.lock().unwrap().data.punches.len(),
            starting_punches + 4
        );

        let page = http_request(port, "GET", &format!("/c/{}", url_encode(&coach)), "");
        assert!(page.contains("Off Shift"));
        assert!(page.contains("Clock In"));

        // The punches are written to the same file the desktop app reloads.
        let saved = std::fs::read_to_string(&data_path).unwrap();
        assert!(saved.contains("clock_in"));
        assert!(saved.contains("clock_out"));
        let snapshot = shared.lock().unwrap().data.clone();
        let off_html = coach_page(&snapshot, Some(&coach), None, true, "private", today(), None);
        test_artifact("phone-clock.html", &off_html);
    }

    #[test]
    fn phone_pages_follow_the_gym_brand_and_logo() {
        let mut data = crate::model::seed();
        data.brand.gym_name = "Northside Academy".into();
        data.brand.tagline = Some("Private lessons, first come".into());
        data.brand.primary_color = [25, 51, 88];
        data.brand.accent_color = [198, 158, 74];
        let logo = std::env::temp_dir().join("firstserve-brand-logo.png");
        std::fs::write(&logo, b"PNG-logo-bytes").unwrap();
        data.brand.logo_path = Some(logo.clone());

        let html = slots_page(&data, None, None);
        assert!(html.contains("Northside Academy"), "gym name on the phone page");
        assert!(html.contains("Private lessons, first come"), "tagline on the phone page");
        assert!(html.contains("--green:#193358"), "custom palette override");
        assert!(html.contains("/brand/logo"), "logo is linked, not baked in");
        assert!(html.contains("theme-color\" content=\"#193358\""), "phone browser colour follows the brand");
        assert!(!html.contains("FirstServe"), "the placeholder name is gone when a gym names itself");
        test_artifact("branded-phone.html", &html);

        let shared = Arc::new(Mutex::new(Shared {
            data: data.clone(),
            version: 0,
        }));
        let port = 19031;
        let status = start(
            shared.clone(),
            std::env::temp_dir().join("firstserve-brand-data.json"),
            port,
        );
        assert!(status.running, "test server should start: {:?}", status.error);
        let logo_response = http_request(port, "GET", "/brand/logo", "");
        assert!(logo_response.contains("image/png"));
        assert!(logo_response.contains("PNG-logo-bytes"));

        // The switch is honest: turning it off restores the original page.
        let mut plain = data.clone();
        plain.brand.apply_to_qr_and_prints = false;
        let plain_html = slots_page(&plain, None, None);
        assert!(plain_html.contains("FirstServe"));
        assert!(!plain_html.contains("--green:#193358"));
        assert!(!plain_html.contains("/brand/logo"));
        shared.lock().unwrap().data = plain.clone();
        let plain_logo = http_request(port, "GET", "/brand/logo", "");
        assert!(plain_logo.contains("404"));
    }

    #[test]
    fn a_family_walks_and_a_coach_answers_on_the_phone() {
        let data = crate::model::seed();
        let today_key = date_key(today());
        let booking = data
            .bookings
            .iter()
            .find(|booking| {
                data.slot(&booking.slot_id)
                    .map(|slot| slot.date > today_key)
                    .unwrap_or(false)
            })
            .cloned()
            .expect("seed has a future booking");
        let code = booking.code();
        let coach = data.coaches.first().unwrap().id.clone();
        let day = date_key(today());
        let shared = Arc::new(Mutex::new(Shared { data, version: 0 }));
        let port = 19032;
        let data_path = std::env::temp_dir().join("firstserve-radio-test.json");
        let status = start(shared.clone(), data_path.clone(), port);
        assert!(status.running, "test server should start: {:?}", status.error);

        // The manage page carries the walkie button, in its own card.
        let page = http_request(
            port,
            "GET",
            &format!("/my?code={}", url_encode(&code)),
            "",
        );
        assert!(page.contains("I'm on my way"));
        assert!(page.contains("/my/onway"));
        test_artifact("phone-onway.html", &page);

        let body = format!(
            "code={}&note=Running%20five%20minutes%20late",
            url_encode(&code)
        );
        let response = http_request(port, "POST", "/my/onway", &body);
        assert!(response.contains("303"), "the walkie tap redirects");
        let call_id = {
            let guard = shared.lock().unwrap();
            assert_eq!(guard.data.pager_new_count(), 1);
            let call = guard
                .data
                .pager_latest_on_way(&booking.id)
                .expect("the call is saved")
                .clone();
            assert_eq!(call.note, "Running five minutes late");
            assert_eq!(call.status, "new");
            call.id
        };

        // A second tap updates the same alert instead of stacking one.
        let again = format!("code={}&note=Still%20coming", url_encode(&code));
        let _ = http_request(port, "POST", "/my/onway", &again);
        {
            let guard = shared.lock().unwrap();
            assert_eq!(guard.data.pager_new_count(), 1);
            assert_eq!(
                guard
                    .data
                    .pager_latest_on_way(&booking.id)
                    .unwrap()
                    .note,
                "Still coming"
            );
        }

        // The desk answers, and the family sees it when the page reloads.
        {
            let mut guard = shared.lock().unwrap();
            assert!(guard.data.pager_reply(&call_id, "On my way out", "desk"));
            guard.version += 1;
            let snapshot = guard.data.clone();
            drop(guard);
            let _ = save_to(&snapshot, &data_path);
        }
        let page = http_request(
            port,
            "GET",
            &format!("/my?code={}&onway=1", url_encode(&code)),
            "",
        );
        assert!(page.contains("The desk says"));
        assert!(page.contains("On my way out"));

        // A page appears on the coach's own phone page with four answers.
        let page_id = {
            let mut guard = shared.lock().unwrap();
            let id = guard
                .data
                .pager_page_coach(&coach, "Front desk needs you")
                .expect("a coach can be paged");
            guard.version += 1;
            id
        };
        let coach_html = coach_page(
            &shared.lock().unwrap().data.clone(),
            Some(&coach),
            None,
            false,
            "private",
            today(),
            None,
        );
        assert!(coach_html.contains("Front desk needs you"));
        assert!(coach_html.contains("Coming now"));
        assert!(
            coach_html.contains("?tab=radio"),
            "the compact card points at the Radio tab"
        );

        // The Radio tab is a real page of the QR interface. It names the page
        // even before it is answered, so a coach can always find the connection.
        let radio_html = coach_page(
            &shared.lock().unwrap().data.clone(),
            Some(&coach),
            None,
            false,
            "radio",
            today(),
            None,
        );
        assert!(radio_html.contains("Radio &middot; linked to the front desk"));
        assert!(radio_html.contains("Front desk needs you"));
        assert!(radio_html.contains("Coming now"));
        assert!(radio_html.contains("<b>Radio</b>"));
        assert!(radio_html.contains("?tab=radio"));
        assert!(
            radio_html.contains("setInterval(check,15000)"),
            "the Radio tab looks for a new page by itself"
        );

        let body = format!(
            "coach={}&page={}&reply=Coming%20now&tab=radio&date={}",
            url_encode(&coach),
            url_encode(&page_id),
            url_encode(&day)
        );
        let response = http_request(port, "POST", "/coach/page_reply", &body);
        assert!(response.contains("303"), "the coach answer redirects");
        assert!(
            response.contains("tab=radio"),
            "the coach comes back to the Radio tab"
        );
        {
            let guard = shared.lock().unwrap();
            assert!(guard.data.pager_pages_for_coach(&coach).is_empty());
            assert!(guard
                .data
                .pager_calls
                .iter()
                .any(|call| call.kind == "coach_reply"
                    && call.note == "Coming now"
                    && call.parent == guard.data.coach_name(&coach)));
        }

        // After the answer the tab stays visible and shows what was sent.
        let quiet_radio = coach_page(
            &shared.lock().unwrap().data.clone(),
            Some(&coach),
            None,
            false,
            "radio",
            today(),
            None,
        );
        assert!(quiet_radio.contains("No page from the desk right now"));
        assert!(quiet_radio.contains("Answers you sent"));
        assert!(quiet_radio.contains("Coming now"));
        assert!(quiet_radio.contains("linked to desk"));

        // The radio traffic is in the same file the desktop app reloads.
        let saved = std::fs::read_to_string(&data_path).unwrap();
        assert!(saved.contains("pager_calls"));
        assert!(saved.contains("Coming now"));

        // Two-way radio: the coach pages the desk from the same tab.
        let page_html = coach_page(
            &shared.lock().unwrap().data.clone(),
            Some(&coach),
            None,
            false,
            "radio",
            today(),
            None,
        );
        assert!(page_html.contains("Page the front desk"));
        assert!(page_html.contains("Need you at my court"));
        assert!(
            page_html.contains("action=\"/coach/call\""),
            "the coach can ring the desk"
        );
        test_artifact("phone-radio-two-way.html", &page_html);
        let response = http_request(
            port,
            "POST",
            "/coach/page_desk",
            &format!(
                "coach={}&note={}",
                url_encode(&coach),
                url_encode("Need you at my court")
            ),
        );
        assert!(response.contains("303"), "a coach page redirects");
        let desk_page_id = {
            let guard = shared.lock().unwrap();
            let pages = guard.data.pager_pages_from_coaches();
            assert_eq!(pages.len(), 1, "the desk has one waiting coach page");
            assert_eq!(pages[0].note, "Need you at my court");
            assert_eq!(pages[0].parent, guard.data.coach_name(&coach));
            pages[0].id.clone()
        };
        assert_eq!(shared.lock().unwrap().data.pager_new_count(), 1);

        // The desk answers it, and the coach reads the answer on their tab.
        {
            let mut guard = shared.lock().unwrap();
            assert!(guard.data.pager_reply(&desk_page_id, "On my way", "desk"));
            guard.version += 1;
            let snapshot = guard.data.clone();
            drop(guard);
            let _ = save_to(&snapshot, &data_path);
        }
        let answered = coach_page(
            &shared.lock().unwrap().data.clone(),
            Some(&coach),
            None,
            true,
            "radio",
            today(),
            None,
        );
        assert!(answered.contains("What you sent"));
        assert!(answered.contains("Desk said: On my way"));

        // One-tap calling: a saved number rings the desk and opens the dialer.
        {
            let mut guard = shared.lock().unwrap();
            guard.data.pager.call_link = "+1 555 123 4567".to_string();
        }
        let calling = http_request(
            port,
            "POST",
            "/coach/call",
            &format!("coach={}", url_encode(&coach)),
        );
        assert!(calling.contains("Ringing the front desk"));
        assert!(
            calling.contains("tel:+1 555 123 4567"),
            "the coach's phone gets a dialable link"
        );
        let ring_id = {
            let guard = shared.lock().unwrap();
            let ring = guard
                .data
                .pager_ringing_at_desk()
                .expect("the desk screen is ringing");
            assert_eq!(ring.from, "coach");
            ring.id.clone()
        };
        {
            let mut guard = shared.lock().unwrap();
            assert!(guard.data.pager_reply(&ring_id, "Calling you now", "desk"));
            assert!(guard.data.pager_done(&ring_id));
        }
        {
            let guard = shared.lock().unwrap();
            assert!(guard.data.pager_ringing_at_desk().is_none());
        }

        // The desk rings the coach, and the coach answers from the same tab.
        let desk_ring = {
            let mut guard = shared.lock().unwrap();
            guard
                .data
                .pager_call(&coach, "desk")
                .expect("the desk can ring a coach")
        };
        let coach_tab = coach_page(
            &shared.lock().unwrap().data.clone(),
            Some(&coach),
            None,
            false,
            "radio",
            today(),
            None,
        );
        assert!(coach_tab.contains("Front desk is calling you"));
        assert!(coach_tab.contains("talk right now"));
        test_artifact("phone-radio-ring.html", &coach_tab);
        let answer_call = http_request(
            port,
            "POST",
            "/coach/ring_reply",
            &format!(
                "coach={}&ring={}&reply={}",
                url_encode(&coach),
                url_encode(&desk_ring),
                url_encode("Coming now")
            ),
        );
        assert!(answer_call.contains("303"));
        {
            let guard = shared.lock().unwrap();
            assert!(guard.data.pager_ringing_for_coach(&coach).is_none());
            assert!(guard
                .data
                .pager_calls
                .iter()
                .any(|call| call.kind == "coach_reply" && call.note.contains("Coming now")));
        }
    }

    #[test]
    fn parent_page_never_offers_past_days_or_started_times() {
        let mut data = crate::model::seed();
        let now_day = today();
        let yesterday = now_day - chrono::Duration::days(1);
        let tomorrow = now_day + chrono::Duration::days(1);
        let coach = data.coaches.first().unwrap().id.clone();
        let make_slot = |id: &str, day: NaiveDate, start: u32, duration: u32| crate::model::Slot {
            id: id.into(),
            coach_id: coach.clone(),
            date: date_key(day),
            start,
            duration,
            price_cents: 4500,
            location: "Riverside Gym".into(),
            notes: String::new(),
            booking: None,
            auto: false,
        };
        // Yesterday, a time that already started today (00:00), and a late
        // time tomorrow that is safe to still be open whenever the suite runs.
        data.slots.push(make_slot("slot-past-day", yesterday, 10 * 60, 60));
        data.slots.push(make_slot("slot-past-today", now_day, 0, 30));
        data.slots.push(make_slot("slot-tomorrow-ok", tomorrow, 23 * 60 + 30, 30));

        let html = slots_page_month(&data, None, None, month_first(now_day), None);
        assert!(
            !html.contains("/book?slot=slot-past-day"),
            "yesterday's time must not be offered"
        );
        assert!(
            !html.contains("/book?slot=slot-past-today"),
            "a time that already started today must not be offered"
        );
        assert!(
            !html.contains(&format!("id=\"d-{}\"", date_key(yesterday))),
            "there must be no day list for yesterday"
        );
        assert!(
            html.contains("/book?slot=slot-tomorrow-ok"),
            "tomorrow's time is still bookable"
        );
        assert!(
            html.contains(&format!("?day={}", date_key(tomorrow))),
            "tomorrow stays tappable on the month grid"
        );

        // Even a bookmarked address for a past time cannot open or post.
        let shared = Arc::new(Mutex::new(Shared {
            data: data.clone(),
            version: 0,
        }));
        let port = 19061;
        let status = start(
            shared.clone(),
            std::env::temp_dir().join("firstserve-past-slot-test.json"),
            port,
        );
        assert!(status.running, "test server should start: {:?}", status.error);
        let page = http_request(port, "GET", "/book?slot=slot-past-day", "");
        assert!(
            page.contains("already passed"),
            "GET on a past time explains that it has passed"
        );
        assert!(
            !page.contains("name=\"parent\""),
            "no booking form for a past time"
        );
        let before = shared.lock().unwrap().data.bookings.len();
        let posted = http_request(
            port,
            "POST",
            "/book",
            "slot=slot-past-day&parent=Late&phone=555-0100",
        );
        assert!(posted.contains("already passed"), "POST on a past time is refused");
        assert_eq!(
            before,
            shared.lock().unwrap().data.bookings.len(),
            "no booking is saved for a past time"
        );
        assert!(shared
            .lock()
            .unwrap()
            .data
            .slot("slot-past-day")
            .unwrap()
            .booking
            .is_none());
    }

    #[test]
    fn injury_alert_rings_the_desk_and_leaves_the_emergency_call_one_tap_away() {
        // Settled design: a coach's Emergency tap rings the desk loudly and
        // puts the emergency call one tap away on every coach screen. The page
        // never auto-dials the emergency number by itself: phones block calls
        // without a tap anyway, and a mis-tap must not place a real call.
        let mut data = crate::model::seed();
        let coach = data.coach("coach-alex").unwrap().id.clone();
        assert_eq!(data.pager.emergency_link(), "tel:911");
        assert_eq!(data.pager.emergency_label(), "911");

        let before = coach_page(
            &data,
            Some(&coach),
            None,
            false,
            "radio",
            today(),
            None,
        );
        assert!(
            before.contains("href=\"tel:911\""),
            "911 is one tap away before an alert"
        );
        assert!(before.contains("Emergency &mdash; someone is hurt"));
        assert!(
            !before.contains("http-equiv=\"refresh\""),
            "the coach page never auto-dials 911 by itself"
        );

        assert!(
            data.pager_emergency(&coach, "Someone is hurt — send help").is_some(),
            "the coach's tap is saved as an open emergency"
        );
        assert!(
            data.pager_emergency_waiting().is_some(),
            "the desk gets the repeating alarm"
        );
        let after = coach_emergency_page(&data, data.coach(&coach));
        assert!(after.contains("The front desk is ringing"));
        assert!(after.contains("href=\"tel:911\""), "911 stays one tap away");
        assert!(after.contains("Call 911 now"));
        assert!(
            !after.contains("http-equiv=\"refresh\""),
            "after an alert the page still waits for a deliberate tap before dialing"
        );
        // The banner on the desk screen also carries the one-tap call button.
        let banner = coach_emergency_bar(&data, data.coach(&coach).unwrap());
        assert!(banner.contains("href=\"tel:911\""));
        assert!(!banner.contains("http-equiv=\"refresh\""));

        // A gym outside the US can save its own short code (for example 112
        // or 999) or a full number, and the red button follows it.
        data.pager.emergency_number = "112".into();
        assert_eq!(data.pager.emergency_link(), "tel:112");
        assert_eq!(data.pager.emergency_label(), "112");
        let lifeline = coach_emergency_page(&data, data.coach(&coach));
        assert!(lifeline.contains("href=\"tel:112\""));
        assert!(lifeline.contains("Call 112 now"));
        data.pager.emergency_number = "(555) 010-9999".into();
        assert_eq!(data.pager.emergency_link(), "tel:(555) 010-9999");
        data.pager.emergency_number = "not a number".into();
        assert_eq!(
            data.pager.emergency_link(),
            "tel:911",
            "a typo never becomes a broken dialer"
        );

        test_artifact("phone-emergency-sent.html", &after);
    }
}
