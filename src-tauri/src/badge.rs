//! The red badge when something needs you (Mission 08 §6.5): the number of
//! offers waiting for an answer, on the Dock icon (macOS, Tauri's badge
//! count) or the taskbar button (Windows, an overlay icon drawn here: a red
//! circle with the number). It clears once they're answered.

use std::sync::atomic::{AtomicUsize, Ordering};

use tauri::{AppHandle, Manager};

static SHOWN: AtomicUsize = AtomicUsize::new(0);

/// Offers waiting for an answer here (not ones already accepted and setting up).
pub fn waiting(s: &portal_core::events::Snapshot) -> usize {
    use portal_core::events::{Direction, TransferPhase};
    s.transfers
        .iter()
        .filter(|t| t.direction == Direction::In && t.phase == TransferPhase::Offered && !t.accepting)
        .count()
}

/// Shows `n` (0: no badge). Main thread only.
pub fn set(app: &AppHandle, n: usize) {
    if SHOWN.swap(n, Ordering::SeqCst) == n {
        return;
    }
    let Some(w) = app.get_webview_window(crate::shell::MAIN) else { return };
    #[cfg(not(windows))]
    let _ = w.set_badge_count((n > 0).then_some(n as i64));
    #[cfg(windows)]
    let _ = w.set_overlay_icon((n > 0).then(|| tauri::image::Image::new_owned(overlay(n), SIZE, SIZE)));
}

#[cfg(any(windows, test))]
const SIZE: u32 = 32;

/// A 32 px red circle with the number in white (9+ above nine), RGBA.
#[cfg(any(windows, test))]
fn overlay(n: usize) -> Vec<u8> {
    // 3 × 5 digits, a row a byte (the low three bits, left to right)
    const DIGITS: [[u8; 5]; 10] = [
        [7, 5, 5, 5, 7],
        [2, 6, 2, 2, 7],
        [7, 1, 7, 4, 7],
        [7, 1, 3, 1, 7],
        [5, 5, 7, 1, 1],
        [7, 4, 7, 1, 7],
        [7, 4, 7, 5, 7],
        [7, 1, 1, 2, 2],
        [7, 5, 7, 5, 7],
        [7, 5, 7, 1, 7],
    ];
    const PLUS: [u8; 5] = [0, 2, 7, 2, 0];
    let size = SIZE as usize;
    let mut px = vec![0u8; size * size * 4];
    let c = (size as f32 - 1.0) / 2.0;
    for y in 0..size {
        for x in 0..size {
            let d = ((x as f32 - c).powi(2) + (y as f32 - c).powi(2)).sqrt();
            // Antialiased edge
            let a = (c + 0.5 - d).clamp(0.0, 1.0);
            let i = (y * size + x) * 4;
            px[i..i + 4].copy_from_slice(&[0xe5, 0x48, 0x4d, (a * 255.0) as u8]);
        }
    }
    let glyphs: Vec<[u8; 5]> = if n > 9 { vec![DIGITS[9], PLUS] } else { vec![DIGITS[n]] };
    let scale = if glyphs.len() == 1 { 4 } else { 3 };
    let gap = scale;
    let width = glyphs.len() * 3 * scale + (glyphs.len() - 1) * gap;
    let (x0, y0) = ((size - width) / 2, (size - 5 * scale) / 2);
    for (g, rows) in glyphs.iter().enumerate() {
        for (row, bits) in rows.iter().enumerate() {
            for col in 0..3 {
                if bits & (4 >> col) == 0 {
                    continue;
                }
                for dy in 0..scale {
                    for dx in 0..scale {
                        let x = x0 + g * (3 * scale + gap) + col * scale + dx;
                        let y = y0 + row * scale + dy;
                        let i = (y * size + x) * 4;
                        px[i..i + 4].copy_from_slice(&[255, 255, 255, 255]);
                    }
                }
            }
        }
    }
    px
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_overlay_is_a_red_circle_with_a_white_number() {
        for n in [1, 3, 9, 12] {
            let px = super::overlay(n);
            assert_eq!(px.len(), 32 * 32 * 4);
            let at = |x: usize, y: usize| &px[(y * 32 + x) * 4..(y * 32 + x) * 4 + 4];
            assert_eq!(at(0, 0)[3], 0, "transparent outside the circle");
            assert!(px.chunks(4).any(|p| p == [0xe5, 0x48, 0x4d, 255]), "red");
            assert!(px.chunks(4).any(|p| p == [255, 255, 255, 255]), "a white number");
        }
    }
}
