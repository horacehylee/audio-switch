use tauri::{
    image::Image,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle,
};
use tiny_skia::{FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke, Transform};

use crate::panel;

const TRAY_ID: &str = "audio-switch-tray";
const ICON: &[u8] = include_bytes!("../icons/icon.png");

type Rgb = (u8, u8, u8);

const SIZE: u32 = 32;
const STROKE: f32 = 3.2;
/// V4 sizing: popup glyphs live on a 24 grid centered at (12, 12). Each is
/// normalized to a 28.8-unit span on the 32 canvas so the 3.2 stroke reaches
/// the canvas edge: full-bleed, zero padding.
const SPEAKER_SCALE: f32 = 28.8 / 19.0;
const HEADPHONES_SCALE: f32 = 28.8 / 18.0;

/// Maps a popup-grid coordinate to the 32 canvas, scaled and centered.
fn g(v: f32, s: f32) -> f32 {
    16.0 + (v - 12.0) * s
}

/// Which tray glyph to show: the icon shape itself signals the default device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    Speaker,
    Headphones,
}

/// Mirrors the popup's `isHeadphones` regex: `head(set|phone|band)|ear(phone|bud)`.
pub fn classify(name: &str) -> Glyph {
    let name = name.to_lowercase();
    if ["headset", "headphone", "headband", "earphone", "earbud"]
        .into_iter()
        .any(|part| name.contains(part))
    {
        Glyph::Headphones
    } else {
        Glyph::Speaker
    }
}

/// Renders the popup's device glyph in shutd's tray style: monochrome, 32px
/// canvas, 2.4 stroke, near-black on a light taskbar and white on a dark one.
pub fn render_glyph(glyph: Glyph, light_taskbar: bool) -> Image<'static> {
    let foreground = foreground_color(light_taskbar);
    let mut pixmap = Pixmap::new(SIZE, SIZE).expect("tray icon dimensions are valid");
    match glyph {
        Glyph::Speaker => draw_speaker(&mut pixmap, foreground),
        Glyph::Headphones => draw_headphones(&mut pixmap, foreground),
    }
    Image::new_owned(pixmap.take_demultiplied(), SIZE, SIZE)
}

fn foreground_color(light_taskbar: bool) -> Rgb {
    if light_taskbar {
        (26, 26, 26)
    } else {
        (255, 255, 255)
    }
}

fn draw_speaker(pixmap: &mut Pixmap, color: Rgb) {
    let s = SPEAKER_SCALE;
    let mut builder = PathBuilder::new();
    // Cabinet: popup rect(4, 2.5, 16, 19, rx 3).
    rounded_rect(&mut builder, g(4.0, s), g(2.5, s), 16.0 * s, 19.0 * s, 3.0 * s);
    // Driver ring: popup circle(12, 14.5, r 3.2).
    polyline(&mut builder, &circle_points(g(12.0, s), g(14.5, s), 3.2 * s, 64));
    builder.close();
    if let Some(path) = builder.finish() {
        stroke_path(pixmap, color, &path);
    }
    // Tweeter dot: popup filled circle(12, 6.8, r 1.4).
    fill_circle(pixmap, color, g(12.0, s), g(6.8, s), 1.4 * s);
}

fn draw_headphones(pixmap: &mut Pixmap, color: Rgb) {
    let s = HEADPHONES_SCALE;
    let mut builder = PathBuilder::new();
    // Band: popup M4 14 v-2 a8 8 0 0 1 16 0 v2, an arc over the top.
    let mut band = vec![(g(4.0, s), g(14.0, s)), (g(4.0, s), g(12.0, s))];
    band.extend(arc_points(16.0, 16.0, 8.0 * s, 180.0, 360.0, 64)[1..].iter());
    band.push((g(20.0, s), g(14.0, s)));
    polyline(&mut builder, &band);
    // Ear cups: popup rects(3, 14, 4, 6, rx 1.6) and (17, 14, 4, 6, rx 1.6).
    rounded_rect(&mut builder, g(3.0, s), g(14.0, s), 4.0 * s, 6.0 * s, 1.6 * s);
    rounded_rect(&mut builder, g(17.0, s), g(14.0, s), 4.0 * s, 6.0 * s, 1.6 * s);
    if let Some(path) = builder.finish() {
        stroke_path(pixmap, color, &path);
    }
}

fn rounded_rect(builder: &mut PathBuilder, x: f32, y: f32, w: f32, h: f32, r: f32) {
    let k = 0.5523 * r;
    builder.move_to(x + r, y);
    builder.line_to(x + w - r, y);
    builder.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    builder.line_to(x + w, y + h - r);
    builder.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    builder.line_to(x + r, y + h);
    builder.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    builder.line_to(x, y + r);
    builder.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    builder.close();
}

fn circle_points(cx: f32, cy: f32, r: f32, steps: usize) -> Vec<(f32, f32)> {
    arc_points(cx, cy, r, 0.0, 360.0, steps)
}

fn arc_points(
    cx: f32,
    cy: f32,
    r: f32,
    start_deg: f32,
    end_deg: f32,
    steps: usize,
) -> Vec<(f32, f32)> {
    (0..=steps)
        .map(|step| {
            let angle =
                (start_deg + (end_deg - start_deg) * (step as f32 / steps as f32)).to_radians();
            (cx + r * angle.cos(), cy + r * angle.sin())
        })
        .collect()
}

fn polyline(builder: &mut PathBuilder, points: &[(f32, f32)]) {
    let mut iter = points.iter();
    if let Some((x, y)) = iter.next() {
        builder.move_to(*x, *y);
    }
    for (x, y) in iter {
        builder.line_to(*x, *y);
    }
}

fn stroke_path(pixmap: &mut Pixmap, color: Rgb, path: &tiny_skia::Path) {
    let mut paint = Paint::default();
    paint.set_color_rgba8(color.0, color.1, color.2, 255);
    paint.anti_alias = true;
    pixmap.stroke_path(
        path,
        &paint,
        &Stroke {
            width: STROKE,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Default::default()
        },
        Transform::identity(),
        None,
    );
}

fn fill_circle(pixmap: &mut Pixmap, color: Rgb, cx: f32, cy: f32, r: f32) {
    let mut builder = PathBuilder::new();
    polyline(&mut builder, &circle_points(cx, cy, r, 32));
    builder.close();
    let Some(path) = builder.finish() else {
        return;
    };
    let mut paint = Paint::default();
    paint.set_color_rgba8(color.0, color.1, color.2, 255);
    paint.anti_alias = true;
    pixmap.fill_path(&path, &paint, FillRule::EvenOdd, Transform::identity(), None);
}

/// Reads the taskbar theme; the tray icon lives on the taskbar, which follows
/// the system theme rather than the app theme.
pub fn taskbar_uses_light_theme() -> bool {
    #[cfg(target_os = "windows")]
    {
        use windows::core::PCWSTR;
        use windows::Win32::System::Registry::{
            RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD,
        };

        let wide = |value: &str| {
            value
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect::<Vec<_>>()
        };
        let subkey = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
        let value_name = wide("SystemUsesLightTheme");
        let mut value = 0_u32;
        let mut size = u32::try_from(size_of_val(&value)).expect("DWORD size is valid");
        let result = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey.as_ptr()),
                PCWSTR(value_name.as_ptr()),
                RRF_RT_REG_DWORD,
                None,
                Some(std::ptr::from_mut(&mut value).cast()),
                Some(&mut size),
            )
        };
        result.is_ok() && value == 1
    }
    #[cfg(not(target_os = "windows"))]
    {
        true
    }
}

pub fn install(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&separator, &quit])?;

    let icon = tauri::image::Image::from_bytes(ICON)?;
    TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .menu(&menu)
        .tooltip("Audio Switch")
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| {
            if event.id.as_ref() == "quit" {
                app.exit(0);
            }
        })
        .on_tray_icon_event(|tray, event| {
            tauri_plugin_positioner::on_tray_event(tray.app_handle(), &event);
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                panel::toggle(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

/// Syncs tray icon and tooltip to the current default device. Runs on the
/// main thread alongside the COM audio objects.
pub fn update_tray(app: &AppHandle, state: &crate::AppState) {
    let default = state
        .audio
        .list()
        .ok()
        .and_then(|eps| eps.into_iter().find(|e| e.is_default));
    let glyph = default
        .as_ref()
        .map(|e| classify(&e.name))
        .unwrap_or(Glyph::Speaker);
    let tooltip = default
        .map(|e| format!("Audio Switch \u{2014} {}", e.name))
        .unwrap_or_else(|| "Audio Switch".into());
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_icon(Some(render_glyph(glyph, taskbar_uses_light_theme())));
        let _ = tray.set_tooltip(Some(tooltip.as_str()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn colored_pixels(image: &Image) -> usize {
        image
            .rgba()
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[3] > 40)
            .count()
    }

    fn strongest_pixel(image: &Image) -> [u8; 3] {
        image
            .rgba()
            .as_chunks::<4>()
            .0
            .iter()
            .max_by_key(|p| p[3])
            .map(|p| [p[0], p[1], p[2]])
            .expect("image has pixels")
    }

    #[test]
    fn classifies_like_the_popup() {
        assert_eq!(classify("Headphones (WH-1000XM5)"), Glyph::Headphones);
        assert_eq!(classify("Sony Headset"), Glyph::Headphones);
        assert_eq!(classify("AirPods Pro"), Glyph::Speaker);
        assert_eq!(classify("Speakers (Realtek Audio)"), Glyph::Speaker);
        assert_eq!(classify("Dell U2723QE"), Glyph::Speaker);
    }

    #[test]
    fn renders_visible_glyph_on_both_themes() {
        for glyph in [Glyph::Speaker, Glyph::Headphones] {
            for light in [true, false] {
                let image = render_glyph(glyph, light);
                assert_eq!(image.width(), SIZE);
                assert_eq!(image.height(), SIZE);
                assert!(colored_pixels(&image) > 100, "{glyph:?} light={light}");
            }
        }
    }

    #[test]
    fn foreground_matches_taskbar_theme() {
        let light = render_glyph(Glyph::Speaker, true);
        let dark = render_glyph(Glyph::Speaker, false);
        assert_eq!(strongest_pixel(&light), [26, 26, 26]);
        assert_eq!(strongest_pixel(&dark), [255, 255, 255]);
    }

    #[test]
    fn glyphs_differ_per_kind() {
        let speaker = render_glyph(Glyph::Speaker, false);
        let headphones = render_glyph(Glyph::Headphones, false);
        assert_ne!(speaker.rgba(), headphones.rgba());
    }

}
