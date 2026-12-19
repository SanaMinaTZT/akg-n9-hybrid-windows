//! Dynamic 32x32 RGBA Windows System Tray icon renderer showing live battery %
//! (pure Rust, zero external image crates required).

const SIZE: usize = 32;

// Clean 5x7 bitmap digits '0'..'9' and '-'
const GLYPHS: [[u8; 7]; 11] = [
    [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110], // 0
    [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110], // 1
    [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111], // 2
    [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110], // 3
    [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010], // 4
    [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110], // 5
    [0b01110, 0b10000, 0b11110, 0b10001, 0b10001, 0b10001, 0b01110], // 6
    [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000], // 7
    [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110], // 8
    [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00001, 0b01110], // 9
    [0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000], // -
];

fn set_px(buf: &mut [u8], x: i32, y: i32, rgba: [u8; 4]) {
    if x < 0 || y < 0 || x >= SIZE as i32 || y >= SIZE as i32 {
        return;
    }
    let idx = ((y as usize) * SIZE + (x as usize)) * 4;
    buf[idx..idx + 4].copy_from_slice(&rgba);
}

fn draw_glyph(buf: &mut [u8], ch: char, x0: i32, y0: i32, scale: i32, rgba: [u8; 4]) {
    let g_idx = match ch {
        '0'..='9' => (ch as u8 - b'0') as usize,
        _ => 10,
    };
    let rows = GLYPHS[g_idx];
    for (ry, row) in rows.iter().enumerate() {
        for rx in 0..5 {
            if (row >> (4 - rx)) & 1 == 1 {
                for sy in 0..scale {
                    for sx in 0..scale {
                        set_px(buf, x0 + rx * scale + sx, y0 + (ry as i32) * scale + sy, rgba);
                    }
                }
            }
        }
    }
}

/// Render a crisp 32x32 RGBA tray icon showing live battery percentage and connection accent ring.
pub fn render_battery_tray_rgba(battery: Option<u8>, connection_mode: &str) -> Vec<u8> {
    let mut buf = vec![0u8; SIZE * SIZE * 4];

    let (accent, text_color) = match battery {
        Some(b) if b <= 20 => ([239, 68, 68, 255], [254, 202, 202, 255]), // Red low-battery
        Some(_) if connection_mode == "bluetooth" => ([56, 189, 248, 255], [240, 249, 255, 255]), // Cyan-blue BT
        Some(_) => ([245, 166, 35, 255], [255, 248, 232, 255]), // AKG Amber 2.4GHz
        None => ([100, 110, 125, 255], [160, 170, 185, 255]), // Standby muted
    };
    let bg = [18, 21, 27, 255];

    // Draw rounded square badge (30x30 centered, radius 6)
    for y in 1..31 {
        for x in 1..31 {
            let dx = if x < 7 {
                7 - x
            } else if x > 24 {
                x - 24
            } else {
                0
            };
            let dy = if y < 7 {
                7 - y
            } else if y > 24 {
                y - 24
            } else {
                0
            };
            let dist2 = dx * dx + dy * dy;
            if dist2 <= 36 {
                let is_border = x == 1 || x == 30 || y == 1 || y == 30 || dist2 >= 25;
                set_px(&mut buf, x, y, if is_border { accent } else { bg });
            }
        }
    }

    // Bottom progress bar inside badge
    if let Some(b) = battery {
        let filled = ((b as i32).clamp(0, 100) * 22) / 100;
        for x in 5..27 {
            let col = if x - 5 < filled {
                accent
            } else {
                [45, 52, 64, 255]
            };
            set_px(&mut buf, x, 26, col);
            set_px(&mut buf, x, 27, col);
        }
    }

    // Draw centered text ("100" at 1x, "88"/"--" at 2x scale)
    let text = match battery {
        Some(b) => b.min(100).to_string(),
        None => "--".to_string(),
    };
    let chars: Vec<char> = text.chars().collect();
    if chars.len() >= 3 {
        // "100" -> 3 chars * 5px + 2 * 2px gap = 19px wide, scale=1, double-bold vertically
        let start_x = 6;
        for (i, ch) in chars.iter().enumerate() {
            draw_glyph(&mut buf, *ch, start_x + (i as i32) * 7, 10, 1, text_color);
            draw_glyph(&mut buf, *ch, start_x + (i as i32) * 7 + 1, 10, 1, text_color);
        }
    } else {
        // 1 or 2 chars at 2x scale (each char 10x14, gap 2px -> 22px total)
        let scale = 2;
        let char_w = 5 * scale;
        let gap = 2;
        let total_w = (chars.len() as i32) * char_w + ((chars.len() as i32 - 1).max(0)) * gap;
        let start_x = (SIZE as i32 - total_w) / 2;
        let start_y = 8;
        for (i, ch) in chars.iter().enumerate() {
            draw_glyph(
                &mut buf,
                *ch,
                start_x + (i as i32) * (char_w + gap),
                start_y,
                scale,
                text_color,
            );
        }
    }

    buf
}
