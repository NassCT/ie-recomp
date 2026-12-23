// The window's size when it opens. The launcher keeps no size between runs: it opens at a share
// of the screen's work area (the screen without the taskbar), centred on it, never smaller than
// the minimum size of tauri.conf.json and never larger than the work area.

/// The share of the work area's width and height the window takes when it opens (on a
/// 1920 × 1080 screen with a 40 px taskbar: about 1500 × 885).
pub const SHARE: (f64, f64) = (0.78, 0.85);

/// The window's size in logical pixels, for a work area of `work` logical pixels: at least `usual`
/// (the size of the config) when the screen has the room, and never under the minimum `min`.
pub fn first_size(work: (f64, f64), usual: (f64, f64), min: (f64, f64)) -> (f64, f64) {
    let side = |work: f64, share: f64, usual: f64, min: f64| (work * share).round().max(usual).min(work.floor()).max(min);
    (side(work.0, SHARE.0, usual.0, min.0), side(work.1, SHARE.1, usual.1, min.1))
}

/// The size for the window of `config`, on the screen it opens on (the primary one: Tauri centres
/// the window on its work area). None when the screen is unknown: the size of the config stays.
pub fn initial_size(app: &tauri::AppHandle, config: &tauri::utils::config::WindowConfig) -> Option<(f64, f64)> {
    let monitor = app.primary_monitor().ok().flatten()?;
    let scale = monitor.scale_factor();
    let area = monitor.work_area().size.to_logical::<f64>(scale);
    if area.width <= 0.0 || area.height <= 0.0 {
        return None;
    }
    let min = (config.min_width.unwrap_or(config.width), config.min_height.unwrap_or(config.height));
    Some(first_size((area.width, area.height), (config.width, config.height), min))
}

#[cfg(test)]
mod tests {
    use super::*;

    const USUAL: (f64, f64) = (1100.0, 680.0);
    const MIN: (f64, f64) = (960.0, 600.0);

    #[test]
    fn full_hd_gets_most_of_the_screen() {
        // 1920 × 1080 with a 40 px taskbar.
        assert_eq!(first_size((1920.0, 1040.0), USUAL, MIN), (1498.0, 884.0));
    }

    #[test]
    fn large_screens_scale_up() {
        let (w, h) = first_size((2560.0, 1400.0), USUAL, MIN);
        assert_eq!((w, h), (1997.0, 1190.0));
    }

    #[test]
    fn a_small_screen_is_never_overflowed() {
        // 1366 × 768 at 125 % (1093 × 582 logical): under the minimum height only.
        assert_eq!(first_size((1093.0, 582.0), USUAL, MIN), (1093.0, 600.0));
        assert_eq!(first_size((1024.0, 640.0), USUAL, MIN), (1024.0, 640.0));
    }

    #[test]
    fn never_below_the_usual_size() {
        // 1366 × 768 at 100 %, and 1920 × 1080 at 150 % (1280 × 693 logical).
        assert_eq!(first_size((1366.0, 728.0), USUAL, MIN), (1100.0, 680.0));
        assert_eq!(first_size((1280.0, 693.0), USUAL, MIN), (1100.0, 680.0));
    }

    #[test]
    fn never_above_the_work_area() {
        let (w, h) = first_size((1500.0, 900.0), USUAL, MIN);
        assert!(w <= 1500.0 && h <= 900.0);
    }
}
