//! The front desk's little radio chirp. It uses Windows' own small system
//! sounds rather than shipping an audio file, so the download stays one exe
//! and a locked-down PC still has a way to call the desk. A silent choice
//! makes no sound at all.

use crate::model::PagerSound;

/// Play the desk's chosen alert. The sound runs on a short-lived thread so a
/// new "I'm on my way" never pauses the picture or the buttons.
pub fn play(kind: PagerSound) {
    match kind {
        PagerSound::Off => {}
        PagerSound::Chirp => steps(&[0x0000_0040, 0x0000_0040], 120),
        // A hand/stop system sound is a firmer single call than the chirp.
        PagerSound::Beep => steps(&[0x0000_0010], 0),
    }
}

/// The injury alarm. Three firm critical-stop sounds in a row, repeated by the
/// caller while the call is unanswered. It ignores the quiet-office choice on
/// purpose: a hurt child is the one thing the desk must never miss.
pub fn play_emergency() {
    emergency_steps();
}

#[cfg(target_os = "windows")]
fn emergency_steps() {
    std::thread::spawn(|| {
        for index in 0..3 {
            if index > 0 {
                std::thread::sleep(std::time::Duration::from_millis(260));
            }
            unsafe {
                message_beep(0x0000_0010);
            }
        }
    });
}

#[cfg(not(target_os = "windows"))]
fn emergency_steps() {
    print!("\x07\x07\x07");
}

#[cfg(target_os = "windows")]
fn steps(tones: &[u32], gap_ms: u64) {
    let tones: Vec<u32> = tones.to_vec();
    std::thread::spawn(move || {
        for (index, tone) in tones.iter().enumerate() {
            if index > 0 && gap_ms > 0 {
                std::thread::sleep(std::time::Duration::from_millis(gap_ms));
            }
            unsafe {
                message_beep(*tone);
            }
        }
    });
}

#[cfg(target_os = "windows")]
extern "system" {
    #[link_name = "MessageBeep"]
    fn message_beep(kind: u32) -> i32;
}

#[cfg(not(target_os = "windows"))]
fn steps(_tones: &[u32], _gap_ms: u64) {
    // Other desktops keep the terminal bell as a quiet fallback. The app is a
    // Windows program in normal use, so this path is only for development.
    print!("\x07");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silent_choice_never_starts_a_sound() {
        // Off is a valid choice and must return without spawning anything.
        play(PagerSound::Off);
    }
}
