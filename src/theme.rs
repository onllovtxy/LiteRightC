use std::cell::Cell;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};

thread_local! {
    static LAST_CHECK: Cell<Option<(Instant, bool)>> = const { Cell::new(None) };
}

pub fn is_dark_theme() -> bool {
    LAST_CHECK.with(|cell| {
        if let Some((ts, dark)) = cell.get() {
            if ts.elapsed() < Duration::from_secs(3) {
                return dark;
            }
        }
        let dark = detect_dark_theme();
        cell.set(Some((Instant::now(), dark)));
        dark
    })
}

fn detect_dark_theme() -> bool {
    if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") {
        let path = PathBuf::from(local_app_data)
            .join("Packages")
            .join("Microsoft.WindowsTerminal_8wekyb3d8bbwe")
            .join("LocalState")
            .join("settings.json");

        if let Ok(content) = fs::read_to_string(&path) {
            if let Some(theme) = extract_theme_name(&content) {
                let lower = theme.to_ascii_lowercase();
                if lower == "light" || lower.contains("latte") || lower.contains("light") {
                    return false;
                }
                if lower == "dark"
                    || lower.contains("mocha")
                    || lower.contains("macchiato")
                    || lower.contains("frappe")
                    || lower.contains("dark")
                {
                    return true;
                }
            }
        }
    }

    let mut val = 1u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut val as *mut u32 as *mut _),
            Some(&mut size),
        )
    };
    if status.is_ok() {
        return val == 0;
    }

    false
}

fn extract_theme_name(json: &str) -> Option<&str> {
    let idx = json.find("\"theme\"")?;
    let rest = &json[idx + 7..];
    let colon = rest.find(':')?;
    let after_colon = rest[colon + 1..].trim_start();
    let after_quote = after_colon.strip_prefix('"')?;
    let end_quote = after_quote.find('"')?;
    Some(&after_quote[..end_quote])
}
