//! The main window: its size, its theme and the moment when it appears.

use std::sync::Mutex;
use std::time::Duration;

use fg_data::user::{Setting, Theme, UserData, WindowSize};
use tauri::{AppHandle, LogicalSize, Manager, Runtime, WebviewWindowBuilder, WindowEvent};

/// Name of the main window in `tauri.conf.json`.
const MAIN: &str = "main";
/// The interface shows the window when its first colors and texts are right. If it never does, the window
/// appears after this time, so that an error is visible.
const LONGEST_WAIT: Duration = Duration::from_secs(3);

/// The last size that the window had while it did not fill the screen.
#[derive(Debug, Default)]
struct FreeSize(Mutex<Option<LogicalSize<u32>>>);

impl FreeSize {
    fn get(&self) -> Option<LogicalSize<u32>> {
        *self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn set(&self, size: LogicalSize<u32>) {
        *self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(size);
    }
}

/// Creates the main window with the size and the theme of the last time. It stays hidden until [`show`].
///
/// # Errors
///
/// Fails if the configuration has no main window or the system cannot create it.
pub fn create(app: &AppHandle, theme: Theme, last: Option<WindowSize>) -> tauri::Result<()> {
    let config = app
        .config()
        .app
        .windows
        .iter()
        .find(|window| window.label == MAIN)
        .ok_or(tauri::Error::WindowNotFound)?
        .clone();
    let mut builder = WebviewWindowBuilder::from_config(app, &config)?.theme(native_theme(theme));
    let screen = app
        .primary_monitor()?
        .or(app.available_monitors()?.into_iter().next())
        .map(|monitor| monitor.size().to_logical::<f64>(monitor.scale_factor()));
    app.manage(FreeSize::default());
    if let Some(size) = last {
        let least = (config.min_width, config.min_height);
        let (width, height) = fitting(size, screen.map(|size| (size.width, size.height)), least);
        app.state::<FreeSize>()
            .set(LogicalSize::new(size.width, size.height));
        builder = builder.inner_size(width, height).maximized(size.maximized);
    }
    let window = builder.build()?;
    let handle = app.clone();
    window.on_window_event(move |event| match event {
        WindowEvent::Resized(_) => remember(&handle),
        WindowEvent::CloseRequested { .. } => save(&handle),
        _ => {}
    });
    let handle = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(LONGEST_WAIT);
        // The app may already be closing. Then there is nothing to show.
        let _ = show(&handle);
    });
    Ok(())
}

/// Shows the main window. A second call changes nothing.
///
/// # Errors
///
/// Fails if the window does not exist any more.
pub fn show<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let window = app
        .get_webview_window(MAIN)
        .ok_or(tauri::Error::WindowNotFound)?;
    if !window.is_visible()? {
        window.show()?;
        window.set_focus()?;
    }
    Ok(())
}

/// Gives the parts that the system draws, such as the dialog for a file, the theme of the interface.
///
/// # Errors
///
/// Fails if the window does not exist any more.
pub fn set_theme<R: Runtime>(app: &AppHandle<R>, theme: Theme) -> tauri::Result<()> {
    app.get_webview_window(MAIN)
        .ok_or(tauri::Error::WindowNotFound)?
        .set_theme(native_theme(theme))
}

fn native_theme(theme: Theme) -> Option<tauri::Theme> {
    match theme {
        Theme::System => None,
        Theme::Light => Some(tauri::Theme::Light),
        Theme::Dark => Some(tauri::Theme::Dark),
    }
}

/// Limits a stored size to the screen, which can be another one than the last time.
fn fitting(
    size: WindowSize,
    screen: Option<(f64, f64)>,
    least: (Option<f64>, Option<f64>),
) -> (f64, f64) {
    let limit = |value: u32, most: Option<f64>, least: Option<f64>| {
        f64::from(value)
            .min(most.unwrap_or(f64::MAX))
            .max(least.unwrap_or(1.0))
    };
    (
        limit(size.width, screen.map(|(width, _)| width), least.0),
        limit(size.height, screen.map(|(_, height)| height), least.1),
    )
}

/// Tells whether the window fills the screen.
fn fills(app: &AppHandle) -> tauri::Result<bool> {
    let window = app
        .get_webview_window(MAIN)
        .ok_or(tauri::Error::WindowNotFound)?;
    Ok(window.is_maximized()? || window.is_fullscreen()?)
}

/// Reads the size of the window without the density of the screen. A window that fills the screen or is
/// minimized has no size of its own. Windows reports zero for a minimized one.
fn free_size(app: &AppHandle) -> tauri::Result<Option<LogicalSize<u32>>> {
    let window = app
        .get_webview_window(MAIN)
        .ok_or(tauri::Error::WindowNotFound)?;
    if fills(app)? || window.is_minimized()? {
        return Ok(None);
    }
    let size: LogicalSize<u32> = window.inner_size()?.to_logical(window.scale_factor()?);
    Ok((size.width > 0 && size.height > 0).then_some(size))
}

fn remember(app: &AppHandle) {
    if let Ok(Some(size)) = free_size(app) {
        app.state::<FreeSize>().set(size);
    }
}

/// Stores the size of the window when it closes. A size that is lost is not worth a message.
fn save(app: &AppHandle) {
    remember(app);
    let Some(size) = app.state::<FreeSize>().get() else {
        return;
    };
    let setting = Setting::Window(WindowSize {
        width: size.width,
        height: size.height,
        maximized: fills(app).unwrap_or(false),
    });
    let data = app.state::<UserData>();
    if let Err(error) = tauri::async_runtime::block_on(data.save(setting)) {
        eprintln!("The size of the window was not stored: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stored_size_fits_the_screen_of_today() {
        let size = WindowSize {
            width: 2400,
            height: 300,
            maximized: false,
        };
        let least = (Some(800.0), Some(560.0));
        assert_eq!(fitting(size, Some((1280.0, 800.0)), least), (1280.0, 560.0));
        assert_eq!(fitting(size, None, least), (2400.0, 560.0));
        assert_eq!(fitting(size, Some((640.0, 480.0)), least), (800.0, 560.0));
    }
}
