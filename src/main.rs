#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod ai;
mod app;
mod calendar;
mod csv_io;
mod mail;
mod model;
mod server;
mod shortcuts;
mod sound;
mod ui;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

fn main() {
    // A Windows program has no console, so a crash or a window that cannot open
    // would otherwise look like "nothing happened". Leave a short note behind.
    std::panic::set_hook(Box::new(|info| {
        report_failure(&format!(
            "The program stopped with an unexpected error.\n\n{info}"
        ));
    }));
    if let Err(err) = run() {
        // A computer can list DirectX 12 and still fail to open a window with
        // it (some virtual machines and remote-desktop sessions do). The other
        // drawing engine is tried once, in a fresh process, before giving up.
        if retry_with_other_graphics() {
            return;
        }
        report_failure(&format!(
            "The window could not open on this computer.\n\n{err}"
        ));
    }
}

/// Start the program once more with the other drawing engine.
///
/// The window engine can only be created once in a process, so the second try
/// has to be a new copy of the program. `FIRSTSERVE_GRAPHICS_RETRY` stops an
/// endless loop when both engines fail. Screenshot runs wait for the new copy
/// so the picture is finished before the program exits.
fn retry_with_other_graphics() -> bool {
    if std::env::var_os("FIRSTSERVE_GRAPHICS_RETRY").is_some() {
        return false;
    }
    let exe = match std::env::current_exe() {
        Ok(path) => path,
        Err(_) => return false,
    };
    let args: Vec<String> = std::env::args().skip(1).collect();
    let had_opengl = args.iter().any(|arg| arg == "--opengl");
    let wants_screenshot = args
        .iter()
        .any(|arg| arg == "--screenshot" || arg.starts_with("--screenshot="));
    let mut child_args: Vec<String> = args.into_iter().filter(|arg| arg != "--opengl").collect();
    if !had_opengl {
        child_args.push("--opengl".to_string());
    }
    let mut command = std::process::Command::new(exe);
    command
        .args(&child_args)
        .env("FIRSTSERVE_GRAPHICS_RETRY", "1");
    if wants_screenshot {
        match command.status() {
            Ok(status) => std::process::exit(status.code().unwrap_or(0)),
            Err(_) => false,
        }
    } else {
        command.spawn().is_ok()
    }
}

fn run() -> eframe::Result<()> {
    let mut shot: Option<PathBuf> = None;
    let mut tab: Option<String> = None;
    let mut open_details = false;
    let mut add_booking = false;
    let mut open_calendar = false;
    let mut present = false;
    let mut wall_window = false;
    let mut edit_coach = false;
    let mut edit_ad = false;
    let mut big_codes = false;
    let mut big_code = false;
    let mut month_view = false;
    let mut sheet_view = false;
    let mut setup = false;
    let mut csv_preview = false;
    let mut starter_skills = false;
    let mut starter_departments = false;
    let mut starter_roles = false;
    let mut starter_extras = false;
    let mut starter_radio = false;
    let mut starter_reminders = false;
    let mut start_day: Option<String> = None;
    let mut start_coach: Option<String> = None;
    let mut start_role: Option<String> = None;
    let mut gen_minutes: Option<u32> = None;
    let mut force_opengl = false;
    let mut customize = false;
    // A throwaway desk for a check, without touching the person's saved desk.
    let mut data_folder: Option<String> = None;
    // Check helper: photograph the same screens at the smallest window the
    // program allows, so a layout that only fits a wide monitor is caught.
    let mut window_size: Option<(f32, f32)> = None;
    let args: Vec<String> = std::env::args().collect();
    let mut i = 1;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--screenshot" {
            if i + 1 < args.len() {
                shot = Some(PathBuf::from(&args[i + 1]));
                i += 1;
            }
        } else if let Some(rest) = arg.strip_prefix("--screenshot=") {
            shot = Some(PathBuf::from(rest));
        } else if arg == "--tab" {
            if i + 1 < args.len() {
                tab = Some(args[i + 1].clone());
                i += 1;
            }
        } else if let Some(rest) = arg.strip_prefix("--tab=") {
            tab = Some(rest.to_string());
        } else if arg == "--details" {
            open_details = true;
        } else if arg == "--add-booking" {
            add_booking = true;
        } else if arg == "--calendar" {
            open_calendar = true;
        } else if arg == "--present" {
            present = true;
        } else if arg == "--wall-window" {
            wall_window = true;
        } else if arg == "--flight-wall" || arg == "--lobby-wall" {
            // Lobby flight board, full-window, for the TV in the waiting area.
            tab = Some("flight".to_string());
            present = true;
        } else if arg == "--flight-window" || arg == "--lobby-window" {
            // Lobby flight board in its own drag-able window.
            tab = Some("flight".to_string());
            wall_window = true;
        } else if arg == "--edit-coach" {
            edit_coach = true;
        } else if arg == "--edit-ad" {
            edit_ad = true;
        } else if arg == "--big-codes" {
            big_codes = true;
        } else if arg == "--big-code" {
            big_code = true;
        } else if arg == "--month" {
            month_view = true;
        } else if arg == "--sheet" {
            sheet_view = true;
        } else if arg == "--customize" {
            // Check helper: open the Today screen already in layout edit mode,
            // so a screenshot can show the Move Up / Down / Hide controls.
            customize = true;
        } else if arg == "--setup" {
            setup = true;
        } else if arg == "--csv-preview" {
            csv_preview = true;
        } else if arg == "--starter-skills" {
            // Check helper: fill a throwaway desk with the starter sheets and a
            // few example ticks so screenshots show the real screens. Pair it
            // with FIRSTSERVE_DATA so a real desk is never changed.
            starter_skills = true;
        } else if arg == "--starter-departments" {
            // Check helper: fill a throwaway desk with a few routed notes,
            // safety records and team programs so every department snapshot has
            // something real to show. Pair it with FIRSTSERVE_DATA.
            starter_departments = true;
        } else if arg == "--starter-roles" {
            // Check helper: add three example jobs the gym named itself, so a
            // screenshot shows the role builder with real content. Pair it with
            // FIRSTSERVE_DATA so a real desk is never changed.
            starter_roles = true;
        } else if arg == "--starter-extras" {
            // Check helper: fill a throwaway desk with a party, two waitlist
            // families and two lost items so the extras screen has content.
            // Pair it with FIRSTSERVE_DATA so a real desk is never changed.
            starter_extras = true;
        } else if arg == "--starter-radio" {
            // Check helper: put a few real radio calls on a throwaway desk so
            // the Coach radio screen shows waiting families, open pages and a
            // coach answer. Pair it with FIRSTSERVE_DATA.
            starter_radio = true;
        } else if arg == "--starter-reminders" {
            // Check helper: put three families on tomorrow's reminder card,
            // one already reminded, so the picture shows both states. Pair it
            // with FIRSTSERVE_DATA.
            starter_reminders = true;
        } else if arg == "--day" {
            if i + 1 < args.len() {
                start_day = Some(args[i + 1].clone());
                i += 1;
            }
        } else if let Some(rest) = arg.strip_prefix("--day=") {
            start_day = Some(rest.to_string());
        } else if arg == "--coach" {
            if i + 1 < args.len() {
                start_coach = Some(args[i + 1].clone());
                i += 1;
            }
        } else if let Some(rest) = arg.strip_prefix("--coach=") {
            start_coach = Some(rest.to_string());
        } else if arg == "--role" {
            if i + 1 < args.len() {
                start_role = Some(args[i + 1].clone());
                i += 1;
            }
        } else if let Some(rest) = arg.strip_prefix("--role=") {
            start_role = Some(rest.to_string());
        } else if arg == "--length" {
            if i + 1 < args.len() {
                gen_minutes = args[i + 1].parse().ok();
                i += 1;
            }
        } else if let Some(rest) = arg.strip_prefix("--length=") {
            gen_minutes = rest.parse().ok();
        } else if arg == "--size" {
            if i + 1 < args.len() {
                window_size = parse_window_size(&args[i + 1]);
                i += 1;
            }
        } else if let Some(rest) = arg.strip_prefix("--size=") {
            window_size = parse_window_size(rest);
        } else if arg == "--data" {
            // Check helper: keep a throwaway desk in this folder instead of the
            // person's saved one, so a screenshot or test never touches it.
            if i + 1 < args.len() {
                data_folder = Some(args[i + 1].clone());
                i += 1;
            }
        } else if let Some(rest) = arg.strip_prefix("--data=") {
            data_folder = Some(rest.to_string());
        } else if arg == "--opengl" {
            // Escape hatch for an old PC where DirectX 12 is missing.
            force_opengl = true;
        }
        i += 1;
    }

    if let Some(folder) = data_folder {
        std::env::set_var("FIRSTSERVE_DATA", folder);
    }

    if big_codes {
        tab = Some("wall".to_string());
        present = true;
    }

    let path = model::data_path();
    let mut data = model::load_or_seed(&path);
    if starter_skills {
        if data.skill_sheets.is_empty() {
            data.add_starter_skill_sheets();
        }
        if data.rotation_schedules.is_empty() {
            data.add_starter_rotation();
        }
        if let Some(coach) = data.coaches.first_mut() {
            coach.is_team_coach = true;
            if coach.team_meet_fee_cents == 0 {
                coach.team_meet_fee_cents = 3500;
            }
            if coach.team_meet_payout_cents == 0 {
                coach.team_meet_payout_cents = 6000;
            }
        }
        let mut names: Vec<String> = Vec::new();
        for rule in &data.busy_rules {
            for student in &rule.roster {
                if !student.name.trim().is_empty() {
                    names.push(student.name.trim().to_string());
                }
            }
        }
        names.sort_by_key(|name| name.to_lowercase());
        names.dedup_by(|a, b| model::student_key(a) == model::student_key(b));
        let sheet_id = data
            .skill_sheets
            .first()
            .map(|sheet| sheet.id.clone())
            .unwrap_or_default();
        if !sheet_id.is_empty() {
            let sheet_skills: Vec<String> = data
                .skill_sheet(&sheet_id)
                .map(|sheet| sheet.skills.iter().map(|skill| skill.name.clone()).collect())
                .unwrap_or_default();
            for (index, name) in names.iter().take(12).enumerate() {
                data.assign_sheet(name, &sheet_id);
                for (skill_index, skill) in sheet_skills.iter().enumerate() {
                    let status = if index % 3 == 1 {
                        model::SkillStatus::Mastery
                    } else if index % 3 == 0 && skill_index >= 3 {
                        model::SkillStatus::AlmostThere
                    } else if index % 3 == 2 {
                        model::SkillStatus::NeedsWork
                    } else {
                        model::SkillStatus::Mastery
                    };
                    data.set_skill_status(
                        name,
                        skill,
                        status,
                        None,
                        &model::date_key(chrono::Local::now().date_naive()),
                    );
                }
            }
            if let Some(name) = names.get(1) {
                data.set_move_up_override(name, &sheet_id, true, "Ready for the next level");
            }
        }
        if data.expenses.is_empty() {
            if let Some(coach) = data.coaches.first() {
                let coach_id = coach.id.clone();
                let mileage_id = data.new_id("expense-");
                let meals_id = data.new_id("expense-");
                let today_key = model::date_key(chrono::Local::now().date_naive());
                data.expenses.push(model::Expense {
                    id: mileage_id,
                    coach_id: coach_id.clone(),
                    date: today_key.clone(),
                    kind: model::ExpenseKind::Mileage,
                    description: "Fuel to the away meet".into(),
                    amount_cents: 0,
                    miles: 42.0,
                    rate_cents_per_mile: model::DEFAULT_MILEAGE_RATE_CENTS,
                    status: model::ExpenseStatus::Pending,
                    note: "Highway miles".into(),
                });
                data.expenses.push(model::Expense {
                    id: meals_id,
                    coach_id,
                    date: today_key,
                    kind: model::ExpenseKind::Meals,
                    description: "Team lunch after the tournament".into(),
                    amount_cents: 2450,
                    miles: 0.0,
                    rate_cents_per_mile: 0,
                    status: model::ExpenseStatus::Approved,
                    note: String::new(),
                });
            }
        }
        let _ = model::save_to(&data, &path);
    }
    if starter_roles && data.custom_roles.is_empty() {
        let today_key = model::date_key(chrono::Local::now().date_naive());
        let samples = [
            (
                "Team director — East",
                "East team",
                "Runs the East team's classes, roster and meet-day check-ins.",
                model::DeskRole::BoysTeamDirector,
                model::RoleHome::Departments,
                Some(model::Department::BoysTeam),
            ),
            (
                "Front desk lead",
                "Desk lead",
                "Opens the day, approves requests and covers the desk.",
                model::DeskRole::FrontDesk,
                model::RoleHome::FrontDesk,
                Some(model::Department::FrontDesk),
            ),
            (
                "Meet-day helper",
                "Meet helper",
                "Sees the schedule and their own classes on meet day.",
                model::DeskRole::Coach,
                model::RoleHome::Schedule,
                None,
            ),
        ];
        for (name, short, purpose, base, home, department) in samples {
            let _ = data.add_custom_role(name, short, purpose, base, home, department, &today_key);
        }
        let _ = model::save_to(&data, &path);
    }
    if starter_extras {
        let today_key = model::date_key(chrono::Local::now().date_naive());
        data.seed_desk_extras(&today_key);
        let _ = model::save_to(&data, &path);
    }
    if starter_radio {
        let today_key = model::date_key(chrono::Local::now().date_naive());
        // A family already on the way with a short note.
        let onway_booking = data
            .bookings
            .iter()
            .find(|booking| {
                booking.status != "cancelled"
                    && data
                        .slot(&booking.slot_id)
                        .map(|slot| slot.date >= today_key)
                        .unwrap_or(false)
            })
            .cloned();
        if let Some(booking) = onway_booking {
            data.pager_on_way(&booking.id, "Running about 10 minutes late");
        }
        // One page still waiting on a coach, and one the coach already answered
        // so the traffic list has both states.
        let coach_ids: Vec<String> = data
            .coaches
            .iter()
            .take(2)
            .map(|coach| coach.id.clone())
            .collect();
        if let Some(first) = coach_ids.first() {
            data.pager_page_coach(first, "A parent is asking for you");
        }
        if let Some(second) = coach_ids.get(1) {
            if let Some(page_id) = data.pager_page_coach(second, "Please call the front desk") {
                data.pager_coach_reply(&page_id, second, "Coming now");
            }
        }
        // The other direction: a coach has paged the desk, and another coach is
        // ringing it, so the two-way radio has something real to photograph.
        if let Some(first) = coach_ids.first() {
            data.pager_page_desk(first, "Need you at my court");
        }
        if let Some(second) = coach_ids.get(1) {
            data.pager_call(second, "coach");
        }
        let _ = model::save_to(&data, &path);
    }
    if starter_reminders {
        let tomorrow_key =
            model::date_key(chrono::Local::now().date_naive() + chrono::Duration::days(1));
        data.seed_reminder_lessons(&tomorrow_key);
        let _ = model::save_to(&data, &path);
    }
    if starter_departments {
        let today_key = model::date_key(chrono::Local::now().date_naive());
        if data.department_items.is_empty() {
            let notes = [
                (
                    model::Department::Billing,
                    "Refund for Ava Blake",
                    "Card charged twice for the 4 PM lesson",
                    "Front desk",
                ),
                (
                    model::Department::HealthSafety,
                    "Wet floor by mat 2",
                    "Cone placed and the cleaner called",
                    "Coach Riley",
                ),
                (
                    model::Department::RecDirector,
                    "Winter schedule draft",
                    "Needs a second look before Friday",
                    "Front desk",
                ),
                (
                    model::Department::BoysTeam,
                    "Meet entries due",
                    "Three athletes still need paperwork",
                    "Coach Alex",
                ),
            ];
            for (department, title, detail, source) in notes {
                data.route_department_item(department, title, detail, source, &today_key);
            }
        }
        if data.safety_incidents.is_empty() {
            data.add_safety_incident(
                &today_key,
                "16:10",
                "Mat 2",
                "Slipped on a wet spot near the water fountain",
                model::IncidentSeverity::Medium,
                "Ava Blake",
                "Coach Riley",
            );
        }
        if data.safety_flags.is_empty() {
            data.set_safety_flag(
                "Ava Blake",
                model::SafetyFlagKind::Allergy,
                "Peanut allergy - inhaler in her bag",
                true,
            );
            data.set_safety_flag(
                "Jordan Blake",
                model::SafetyFlagKind::ReturnToPlay,
                "Cleared for light training this week",
                true,
            );
        }
        if data.billing_adjustments.is_empty() {
            data.add_billing_adjustment(
                "Ava Blake",
                model::BillingAdjustmentKind::Credit,
                2550,
                "Rained-out class",
                &today_key,
            );
        }
        for (index, program) in [
            model::TeamProgram::Boys,
            model::TeamProgram::Girls,
        ]
        .into_iter()
        .enumerate()
        {
            let Some(coach_id) = data.coaches.get(index).map(|coach| coach.id.clone()) else {
                break;
            };
            if let Some(coach) = data.coach_mut(&coach_id) {
                coach.is_team_coach = true;
            }
            data.set_team_program(&coach_id, program);
        }
        let _ = model::save_to(&data, &path);
    }
    // Every day is open by default. Fill the coming weeks before the window
    // opens, and save only when the picture actually changed.
    let (added, removed) = data.sync_auto_slots();
    if added > 0 || removed > 0 {
        let _ = model::save_to(&data, &path);
    }
    let port = data.port;
    // Draw with DirectX 12 on Windows. The old engine needed OpenGL 2.0, which
    // some PCs (and remote-desktop sessions) do not offer, so the window never
    // appeared there. A PC without DirectX 12 falls back to OpenGL, and
    // `--opengl` forces that fallback by hand.
    let renderer = if force_opengl {
        eframe::Renderer::Glow
    } else {
        preferred_renderer()
    };
    note_start(&path, port, renderer);
    let shared = Arc::new(Mutex::new(server::Shared {
        data: data.clone(),
        version: 0,
    }));

    let status = server::start(shared.clone(), path.clone(), port);

    let (window_width, window_height) = window_size.unwrap_or((1200.0, 800.0));
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([window_width, window_height])
        .with_min_inner_size([1040.0, 680.0])
        .with_title("FirstServe — Private lesson booking");

    if shot.is_some() {
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }

    #[allow(unused_mut)]
    let mut options = eframe::NativeOptions {
        viewport,
        renderer,
        ..Default::default()
    };

    #[cfg(target_os = "macos")]
    if shot.is_some() {
        options.event_loop_builder = Some(Box::new(|builder| {
            use eframe::winit::platform::macos::EventLoopBuilderExtMacOS;
            builder.with_activate_ignoring_other_apps(false);
        }));
    }

    eframe::run_native(
        "FirstServe",
        options,
        Box::new(move |cc| {
            Ok(Box::new(app::App::new(
                cc,
                shared,
                path,
                status,
                shot,
                tab,
                open_details,
                add_booking,
                open_calendar,
                present,
                wall_window,
                edit_coach,
                edit_ad,
                big_codes,
                big_code,
                month_view,
                sheet_view,
                gen_minutes,
                setup,
                start_day,
                start_coach,
                csv_preview,
                start_role,
                customize,
            )))
        }),
    )
}

/// "1040x680" from the `--size` check helper. Widths and heights below the
/// window's own minimum are clamped by the window itself, so a smaller number
/// still produces a usable picture.
fn parse_window_size(text: &str) -> Option<(f32, f32)> {
    let (width, height) = text.split_once(['x', 'X'])?;
    let width: f32 = width.trim().parse().ok()?;
    let height: f32 = height.trim().parse().ok()?;
    if width < 400.0 || height < 300.0 {
        return None;
    }
    Some((width, height))
}

/// Pick the engine that is most likely to open a window on this PC.
///
/// DirectX 12 is built into Windows 10 and 11 and also works in remote-desktop
/// and virtual-machine sessions, where OpenGL is often missing. If no DirectX
/// adapter can be found, use the old OpenGL path so very old PCs still work.
fn preferred_renderer() -> eframe::Renderer {
    #[cfg(target_os = "windows")]
    if !directx_available() {
        return eframe::Renderer::Glow;
    }
    eframe::Renderer::Wgpu
}

/// Ask Windows whether it can give us a DirectX 12 adapter. This is a quick
/// look, not a window: the real adapter is created when the window opens.
#[cfg(target_os = "windows")]
fn directx_available() -> bool {
    use std::sync::OnceLock;
    static AVAILABLE: OnceLock<bool> = OnceLock::new();
    *AVAILABLE.get_or_init(|| {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::DX12,
            ..Default::default()
        });
        !instance
            .enumerate_adapters(wgpu::Backends::DX12)
            .is_empty()
    })
}

fn renderer_name(renderer: eframe::Renderer) -> &'static str {
    match renderer {
        eframe::Renderer::Wgpu => "DirectX 12",
        _ => "OpenGL",
    }
}

/// The folder that holds the lessons file; startup notes go beside it.
fn data_folder(path: &Path) -> PathBuf {
    path.parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Leave one short line per launch, so a copy that starts on another PC can be
/// told apart from one that never got that far.
fn note_start(path: &Path, port: u16, renderer: eframe::Renderer) {
    use std::io::Write;
    let folder = data_folder(path);
    let _ = std::fs::create_dir_all(&folder);
    let note = folder.join("startup-notes.txt");
    if std::fs::metadata(&note)
        .map(|m| m.len() > 64_000)
        .unwrap_or(false)
    {
        let _ = std::fs::write(&note, "");
    }
    let exe = std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_default();
    let line = format!(
        "{}  FirstServe {} started.  self-contained: {}  graphics: {}  port: {}  exe: {}  data: {}\n",
        chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
        env!("CARGO_PKG_VERSION"),
        cfg!(target_feature = "crt-static"),
        renderer_name(renderer),
        port,
        exe,
        path.display()
    );
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&note)
    {
        let _ = file.write_all(line.as_bytes());
    }
}

/// Write the reason somewhere a person can find it: beside the program first,
/// then the data folder, then the temporary folder.
fn report_failure(message: &str) {
    let text = format!(
        "FirstServe could not start on this computer.\n\n{}\n\nWhen: {}\nSystem: {} {}\n\nIf the message mentions OpenGL or a graphics driver, close FirstServe and start it again with --opengl added to the end of the program name. Send this whole file if you need help.\n",
        message,
        chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
        std::env::consts::OS,
        std::env::consts::ARCH,
    );
    let mut places: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(folder) = exe.parent() {
            places.push(folder.join("FirstServe-could-not-start.txt"));
        }
    }
    if let Ok(appdata) = std::env::var("APPDATA") {
        places.push(
            PathBuf::from(appdata)
                .join("FirstServe")
                .join("could-not-start.txt"),
        );
    }
    places.push(std::env::temp_dir().join("FirstServe-could-not-start.txt"));
    for place in places {
        if let Some(folder) = place.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        if std::fs::write(&place, &text).is_ok() {
            break;
        }
    }
}
