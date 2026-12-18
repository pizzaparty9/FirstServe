# FirstServe

**Private-lesson booking for coaches and small gyms — one self-contained desktop app plus a phone-friendly web page on your own Wi-Fi.**

FirstServe is a booking desk for coaches who sell one-to-one lessons (basketball, tennis, swim, soccer and so on). The coach or front desk runs the day from a native Windows program; families and coaches scan a QR code or open a link on their phones to book, manage, check in and print posters. There is no account to create, no cloud service to pay for, and no internet connection required — everything is stored in one local data file you own.

![FirstServe front desk](docs/desk-front.png)

## What it does

The desktop app is organised into five hubs in the left sidebar. Every screen is reachable in a couple of clicks, and the top bar keeps an emergency dial and a live "Phone booking is live / Booking page is off" light always visible.

| Hub | Screens | What you do there |
| --- | --- | --- |
| **Today** | Front desk · Coach radio · Desk extras · AI desk helper · Attendance & arrivals · Missed / makeups | Run the day: see the floor at a glance, accept or decline waiting requests, check players in, handle reminders, makeups, waitlists, parties, lost & found, and talk to coaches on the radio. |
| **Schedule** | Calendar / week · Classes & rosters · Skill sheets · Time off | Set open hours and recurring weeks, build classes and rosters, track student skill sheets, and mark time off or closures. |
| **Money** | Bookings & payments · Shop · Gym supplies · Gym fees & expenses | Track lesson fees and gym fees, mark paid/due, run a small pro shop with tills and stock warnings, track consumables and record expenses/mileage. |
| **Team & walls** | Coaches · Roles & access · Time clock & punches · Share & pay · Floor sheet QR · Coaches wall · Lobby flight board · Departments | Manage coaches, staff time clock, QR share links, a second-screen coaches wall with scan-to-book codes, a read-only lobby flight board, custom roles, and department snapshots (safety, billing, teams). |
| **Settings** | Gym setup · Features & modules · Front desk layout · Controls & shortcuts · Ads & flyers · Flyers · CSV & backups · Demo guide | Branding, colour themes (light or dark), feature switches, panel layout, keyboard/mouse shortcuts, gym ads and flyers, spreadsheet exports and backups. |

### Highlights

- **Front desk at a glance** — summary cards for classes, private lessons, coaches clocked in, open makeups, low stock and today's sales; waiting requests, today's floor and tomorrow's reminders on one screen.
- **Phone booking on your Wi-Fi** — families pick a day and time on their phone, request it, and get a short lesson code to manage or cancel it. Coaches get their own check-in page to accept or decline requests and mark present/no-show.
- **Payments without a payment processor** — lesson fees, gym fees, cash/card sales at the shop, credits and adjustments, and Venmo/PayPal QR hand-offs to the coach's own account. FirstServe never touches card numbers.
- **Coaches wall & lobby flight board** — put a second window on a TV: a wall of QR codes (coach scan-to-accept, family scan-to-book, about, Venmo) and a live read-only board for the lobby.
- **Printable coach posters** — one page per coach (A4 or US Letter) with a QR code that books that coach, ready for the gym wall. The preview prints from the browser (or save as PDF).
- **Classes, skill sheets and attendance** — weekly classes with rosters and present counts, skill sheets with ticks and notes, and private-lesson attendance.
- **Coach radio** — quick one-tap calls and paging between the desk and coaches' phones, including an emergency dial on the top bar.
- **AI desk helper (optional, read-only)** — answers questions from your saved desk data. The default "On this PC" mode has built-in answers and never touches the internet; self-hosted (Ollama, LM Studio) and paid OpenAI-compatible services are optional. It can never change a booking, payment or setting, and hides player and parent names from online models unless you tick a box.
- **Reports & backups** — CSV exports for payroll hours, punch logs, class attendance, private lessons, missed/makeups and more, plus full-file backups, automatic safety snapshots before bulk actions, and a guarded "Erase everything" reset.
- **Roles for a shared desk PC** — a "Using as" switch for owner, front desk, coach, team directors, safety, billing, board, plus custom roles a gym adds itself. Roles choose which screens open; they are a hand-over switch, not a password login.

## Screenshots

| Bookings & payments | Coaches |
| --- | --- |
| ![Bookings](docs/desk-bookings.png) | ![Coaches](docs/desk-coaches.png) |

| Phone booking | Manage a lesson | Coach check-in | Poster preview on a phone |
| --- | --- | --- | --- |
| ![Phone booking](docs/phone-booking.png) | ![Manage a lesson](docs/phone-manage.png) | ![Coach check-in](docs/phone-coach.png) | ![Poster preview](docs/poster-preview.png) |

## Running FirstServe

FirstServe is a Rust desktop program. You can run a prebuilt `firstserve.exe` (if one is attached to a Release) or build it yourself.

### Build from source

You need [Rust](https://rustup.rs/) with the MSVC toolchain and the Visual Studio C++ Build Tools on Windows.

```powershell
cd app
cargo build --release
```

The program is written to `target\release\firstserve.exe`. The build links the C runtime statically (see `.cargo/config.toml`), so that single `.exe` runs on a normal Windows PC without installing the Visual C++ Redistributable.

Then double-click `firstserve.exe` or run it from a terminal:

```powershell
.\target\release\firstserve.exe
```

The desktop window opens and the phone page starts on port **8787** (changeable in Settings). The top bar shows a green **Phone booking is live** chip when the local server is up; if the port is busy it turns amber and says **Booking page is off**.

- If the window does not appear or graphics fail on an older machine, add `--opengl` to fall back to OpenGL.
- On first launch a welcome card walks through the gym name and basics; data starts with sensible defaults and a demo guide is always available under Settings → Demo guide.

### Phone pages

Phones must be on the **same Wi-Fi / local network** as the computer running FirstServe. The app shows the booking link and QR codes; the default address is `http://<this-computer's-LAN-IP>:8787/`.

| Page | Purpose |
| --- | --- |
| `/` | Family booking: pick a day and time, request the lesson, see open spots update live. |
| `/my` | Manage a lesson with the short code (move, cancel, or tap "I'm on my way" to tell the front desk). |
| `/coach`, `/c/<coach id>` | Coach check-in: accept or decline requests, see today's lessons, clock in, radio replies. `/c/<coach id>/schedule` is the coach's own schedule editor. |
| `/poster`, `/poster/<coach id>?paper=letter` | Printable coach poster preview with a scan-to-book QR code (A4 or US Letter). |
| `/flyers` | Parents' page listing active gym ads and flyers. |
| `/supplies` | Quick supply restock/check sheet. |
| `/health` | Returns `ok` when the local server is responding. |

### Your data

Everything lives in one folder outside the program:

- Windows: `%APPDATA%\FirstServe\`
- Other systems: `~/.firstserve/`

Inside are `data.json` (the desk), `snapshots/` (automatic safety copies, newest 12 kept) and `pictures/` (logo, ad images). Backups and CSV exports are saved wherever you choose in the app.

To run against a different folder — for testing, a second gym, or a USB copy — set the `FIRSTSERVE_DATA` environment variable or pass `--data <folder>`.

### Reset for another coach

Settings → **Erase everything** is the guarded start-over. It clears the desk but keeps the port, Wi-Fi address and email settings, and reopens the welcome card.

## Privacy & security notes

FirstServe is designed to keep a small gym's data on the gym's own computer. A few things worth knowing before you rely on it:

- **Local network only.** The phone pages are served on your LAN with plain HTTP and there is no account system or internet hosting. Anyone on the same network who knows the address can open the booking page; treat the network as trusted (a home or gym Wi-Fi, not public Wi-Fi).
- **Roles are a hand-over switch, not a login.** Anyone at the shared desk computer can change the "Using as" role. Staff passwords are not part of this version.
- **Your data file is private.** `data.json` holds bookings, parent contact details, notes, and — if you set them up — email (SMTP) settings and any AI service API key in plain text. Keep `data.json` and its folder out of version control and off shared drives. This repository's `.gitignore` already ignores local data, logs and scratch screenshots.
- **Payments are hand-offs.** FirstServe records fees and shows Venmo/PayPal links and QR codes for the coach's own accounts; it is not a payment processor and never handles card numbers.
- **PHI/medical and safety notes.** Safety incidents, athlete flags and lesson notes are stored in the same local file; protect that computer and its backups accordingly.
- **AI helper is read-only and optional.** "On this PC" mode sends nothing anywhere. Self-hosted and paid modes send the question plus a short desk summary to the service you configure; player and parent names are hidden unless you tick "Include player and parent names".
- **Email is optional.** Request alerts are in the in-app list; email needs your own SMTP details.
- **No warranty.** This is a small, actively shaped tool released under the MIT License. Keep backups (Settings → CSV & backups).

## Project structure

```
app/
├─ Cargo.toml, Cargo.lock     Rust package and locked dependency versions
├─ .cargo/config.toml         Static C runtime link flags for Windows builds
├─ src/
│  ├─ main.rs                 Entry point, command-line flags, graphics fallback
│  ├─ app.rs                  egui desktop UI: hubs, screens, dialogs
│  ├─ model.rs                Data types, defaults, persistence, backups, rules
│  ├─ server.rs               Local HTTP server and phone/coach/poster pages
│  ├─ ai.rs                   Read-only desk helper (built-in, self-hosted, paid)
│  ├─ csv_io.rs               CSV import/export and report builders
│  ├─ mail.rs                 Optional email sending (SMTP / mail hand-offs)
│  ├─ calendar.rs             Calendar helpers and .ics hand-off
│  ├─ shortcuts.rs            Keyboard and mouse shortcut bindings
│  ├─ sound.rs                Desk alert sounds
│  └─ ui.rs                   Shared colours, widgets and visual style
├─ docs/                      Screenshots used in this README
├─ LICENSE                    MIT License
└─ README.md
```

## Testing and developer checks

```powershell
cargo test
```

The suite currently has 165 tests covering the data model, booking rules, phone pages, poster layout, reports, helper and more. A few tests save HTML copies of the pages they check; these go to `target/test-output/`, which is ignored by Git.

For visual checks there is a screenshot mode:

```powershell
.\target\debug\firstserve.exe --screenshot checks\front.png --tab front --data checks\sample-data
```

`--screenshot <file.png>` draws the requested screen (pick one with `--tab <name>`, for example `front`, `bookings`, `coaches`, `settings`, `assistant`, `reports`, `wall`, `poster`) and exits without stealing focus. Combine it with `--data <folder>` and any starter flags (`--starter-skills`, `--starter-roles`, `--starter-extras`, `--starter-departments`, `--starter-reminders`, `--starter-radio`) so checks never touch a real desk. The flag names and their aliases are listed near the top of `src/main.rs`.

## License

[MIT](LICENSE) © 2026 FirstServe contributors.
