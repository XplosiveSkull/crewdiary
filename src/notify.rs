//! Local notifications (push-style, no cloud).
//!
//! Daemon alerts can pop a desktop notification using tools already on
//! the machine: notify-send (Linux), osascript (macOS), PowerShell
//! toast (Windows). Off unless the user turns it on (`crewdiary notify
//! on`). True phone push (APNs/FCM) needs a hosted relay — see
//! docs/MOBILE.md for the optional self-hosted design; the PWA uses
//! web notifications while open instead.

use crate::db;
use crate::paint;
use anyhow::Result;
use rusqlite::Connection;

pub fn enabled(conn: &Connection) -> bool {
    db::setting(conn, "notify").as_deref() == Some("on")
}

pub fn set_enabled(conn: &Connection, on: bool) -> Result<()> {
    db::set_setting(conn, "notify", if on { "on" } else { "off" })?;
    println!(
        "{} desktop notifications {}",
        paint("32", "✓"),
        if on {
            "ON (daemon alerts will pop up)"
        } else {
            "off"
        }
    );
    Ok(())
}

pub fn status(conn: &Connection) {
    println!(
        "desktop notifications: {}",
        if enabled(conn) { "on" } else { "off" }
    );
    println!("  turn on:  crewdiary notify on    test:  crewdiary notify test");
    println!("  phone:    PWA web notifications while open (docs/MOBILE.md)");
}

/// Best-effort desktop pop-up. Never errors the caller; text is passed
/// as argv (never through a shell), so agent text cannot inject.
pub fn desktop(title: &str, body: &str) -> bool {
    let title = db::clean_line(title);
    let body = db::clean_line(body);
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("notify-send")
            .args(["-a", "crewdiary", &title, &body])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
    #[cfg(target_os = "macos")]
    {
        let script = format!(
            "display notification \"{}\" with title \"{}\"",
            body.replace('\\', "\\\\").replace('"', "\\\""),
            title.replace('\\', "\\\\").replace('"', "\\\"")
        );
        std::process::Command::new("osascript")
            .args(["-e", &script])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
    #[cfg(target_os = "windows")]
    {
        let ps = format!(
            "[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType=WindowsRuntime] > $null; \
             $t=[Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastText02); \
             $x=$t.GetElementsByTagName('text'); $x.Item(0).AppendChild($t.CreateTextNode('{}'))>$null; \
             $x.Item(1).AppendChild($t.CreateTextNode('{}'))>$null; \
             [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('crewdiary').Show([Windows.UI.Notifications.ToastNotification]::new($t))",
            title.replace('\'', "''"),
            body.replace('\'', "''")
        );
        std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", &ps])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        let _ = (title, body);
        false
    }
}

pub fn test(conn: &Connection) -> Result<()> {
    if desktop("crewdiary", "Notifications work — your crew can reach you.") {
        println!("{} test notification sent", paint("32", "✓"));
    } else {
        println!(
            "No desktop notifier found on this machine (notify-send / osascript / PowerShell)."
        );
        println!("Alerts still land in the daemon log, brief, widget and phone PWA.");
    }
    let _ = conn;
    Ok(())
}
