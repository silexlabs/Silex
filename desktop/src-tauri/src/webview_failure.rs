/*
 * Silex website builder - desktop app.
 * Copyright (c) 2023 lexoyo and Silex Labs foundation
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU Affero General Public License as published by
 * the Free Software Foundation, version 3 of the License.
 */

//! What to tell when WebView2 does not start: there is no window to say it in

use windows::core::HSTRING;
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_SETFOREGROUND};

use crate::integrations::common::run::open_detached;
use crate::locales::{tr, WEBVIEW_BLOCKED, WEBVIEW_FAILED, WEBVIEW_MISSING};

const DOWNLOAD_PAGE: &str = "https://developer.microsoft.com/microsoft-edge/webview2/";

/// ERROR_ACCESS_DISABLED_BY_POLICY
const BLOCKED: &str = "0x800704EC";

pub fn quit(error: &str) -> ! {
    let missing = tauri::webview_version().is_err();
    let (cause, message) = if missing {
        ("is missing", WEBVIEW_MISSING)
    } else if error.contains(BLOCKED) {
        ("is blocked", WEBVIEW_BLOCKED)
    } else {
        ("failed", WEBVIEW_FAILED)
    };
    tracing::error!(detail = error, "Silex could not start: WebView2 {cause}");
    // Sent before the dialog, which the user can leave open or kill
    if let Some(client) = sentry::Hub::main().client() {
        client.flush(Some(std::time::Duration::from_secs(2)));
    }
    let message = HSTRING::from(tr(message).replace("{error}", error));
    let title = HSTRING::from("Silex");
    unsafe { MessageBoxW(None, &message, &title, MB_ICONERROR | MB_SETFOREGROUND) };
    if missing {
        let _ = open_detached(DOWNLOAD_PAGE);
    }
    std::process::exit(1)
}
