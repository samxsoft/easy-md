//! Safe PDF publishing around the native Markdown renderer.
//!
//! The rendering itself follows quiet-md's HTML → platform web view pipeline.
//! This module follows Quiet's export discipline by rendering into a staging
//! file, validating the PDF envelope, then publishing it atomically where the
//! platform permits. A failed export leaves an existing destination untouched.
//!
//! The publication flow is adapted from `references/quiet-md/src/export.rs`
//! under that project's MIT license.

use std::{
    fs,
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

fn staging_path(destination: &Path) -> PathBuf {
    let name = destination
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    destination.with_file_name(format!(".{name}.{}.{}.tmp", std::process::id(), stamp))
}

/// Check the header and trailer without loading a large PDF into memory.
fn complete_pdf(path: &Path) -> io::Result<bool> {
    let mut file = fs::File::open(path)?;
    let mut head = [0; 5];
    file.read_exact(&mut head)?;
    if &head != b"%PDF-" {
        return Ok(false);
    }
    let mut tail = [0; 1024];
    let len =
        usize::try_from(file.seek(SeekFrom::End(0))?.min(tail.len() as u64)).unwrap_or(tail.len());
    file.seek(SeekFrom::End(-i64::try_from(len).unwrap_or(0)))?;
    file.read_exact(&mut tail[..len])?;
    Ok(tail[..len].trim_ascii_end().ends_with(b"%%EOF"))
}

fn copy_new_pdf(tmp: &Path, destination: &Path) -> io::Result<()> {
    let mut source = fs::File::open(tmp)?;
    let mut target = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)?;
    let result = io::copy(&mut source, &mut target).and_then(|_| target.sync_all());
    drop(target);
    if result.is_err() {
        let _ = fs::remove_file(destination);
    }
    result
}

fn publish_new_pdf(tmp: &Path, destination: &Path) -> io::Result<()> {
    match fs::hard_link(tmp, destination) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Err(error),
        Err(_) => copy_new_pdf(tmp, destination),
    }
}

fn replace_existing_pdf(tmp: &Path, destination: &Path) -> io::Result<()> {
    let backup = destination.with_file_name(format!(
        ".{}.{}.bak",
        destination
            .file_name()
            .unwrap_or_default()
            .to_string_lossy(),
        std::process::id()
    ));
    if let Err(error) = fs::rename(destination, &backup) {
        // A few mounted Windows volumes reject rename entirely. The source has
        // already passed PDF validation, so use a direct copy as the fallback.
        return match fs::copy(tmp, destination) {
            Ok(_) => {
                let _ = fs::remove_file(tmp);
                Ok(())
            }
            Err(_) => Err(error),
        };
    }
    match fs::rename(tmp, destination) {
        Ok(()) => {
            let _ = fs::remove_file(backup);
            Ok(())
        }
        Err(error) => {
            // Some Windows volumes reject a cross-device rename even after the
            // destination has been reserved. Copying the already validated PDF
            // is the safe fallback, and the backup remains available if it fails.
            if fs::copy(tmp, destination).is_ok() {
                let _ = fs::remove_file(tmp);
                let _ = fs::remove_file(backup);
                Ok(())
            } else {
                let _ = fs::rename(&backup, destination);
                Err(error)
            }
        }
    }
}

fn finish_export(tmp: &Path, destination: &Path, replace: bool) -> io::Result<()> {
    let valid = complete_pdf(tmp)?;
    let publish_error = if valid {
        if replace {
            replace_existing_pdf(tmp, destination).err()
        } else {
            publish_new_pdf(tmp, destination).err()
        }
    } else {
        None
    };
    let published = valid && publish_error.is_none();
    if !replace || !published {
        let _ = fs::remove_file(tmp);
    }
    if published {
        Ok(())
    } else if let Some(error) = publish_error {
        Err(io::Error::new(
            error.kind(),
            format!("无法发布 PDF 文件：{error}"),
        ))
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "PDF 导出未生成完整文件",
        ))
    }
}

/// Render to a staging file and publish only after the PDF envelope is valid.
pub(crate) fn write_pdf_export_with_theme(
    note: &Path,
    source: &str,
    destination: &Path,
    theme: &easy_md_theme::DocTheme,
) -> io::Result<()> {
    let temporary = staging_path(destination);
    let result = write_quiet_pdf_raw(note, source, &temporary, theme)
        .and_then(|()| finish_export(&temporary, destination, destination.exists()));
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

#[cfg(target_os = "windows")]
fn write_quiet_pdf_raw(
    note: &Path,
    source: &str,
    destination: &Path,
    theme: &easy_md_theme::DocTheme,
) -> io::Result<()> {
    webview2::write_pdf(
        &crate::quiet_html::render_with_theme(note, source, theme),
        destination,
    )
}

#[cfg(not(target_os = "windows"))]
fn write_quiet_pdf_raw(
    _note: &Path,
    _source: &str,
    _destination: &Path,
    _theme: &easy_md_theme::DocTheme,
) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "quiet-md 的 WebView2 PDF 导出仅支持 Windows",
    ))
}

#[cfg(target_os = "windows")]
mod webview2 {
    //! Windows backend copied from quiet-md's `WebView2` printing path.
    //!
    //! Rune does not expose GPUI's `AsyncApp`, so the same callbacks are
    //! driven by a small nested Win32 message pump while `PrintToPdf` runs.
    //! The `WebView2` setup, A4 settings, navigation wait, and `PrintToPdf`
    //! callback flow are adapted from `references/quiet-md/src/printing.rs`
    //! under quiet-md's MIT license.
    use super::{Path, SystemTime, UNIX_EPOCH, fs, io};
    use std::{
        cell::RefCell,
        fmt::Write as _,
        rc::Rc,
        thread,
        time::{Duration, Instant},
    };
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_PRINT_ORIENTATION_PORTRAIT, CreateCoreWebView2EnvironmentWithOptions,
        ICoreWebView2_7, ICoreWebView2Controller, ICoreWebView2Environment,
        ICoreWebView2Environment6, ICoreWebView2EnvironmentOptions,
    };
    use webview2_com::{
        CreateCoreWebView2ControllerCompletedHandler,
        CreateCoreWebView2EnvironmentCompletedHandler, NavigationCompletedEventHandler,
        PrintToPdfCompletedHandler,
    };
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, DispatchMessageW, MSG, PM_REMOVE, PeekMessageW,
        TranslateMessage, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
    };
    use windows::core::{HSTRING, Interface, PCWSTR, w};

    const PAPER: (f64, f64) = (595.28 / 72., 841.89 / 72.);
    const MARGIN_X: f64 = 48. / 72.;
    const MARGIN_Y: f64 = 40. / 72.;
    const LOAD_TIMEOUT: Duration = Duration::from_secs(20);

    type Slot<T> = Rc<RefCell<Option<T>>>;

    fn pump_messages() {
        let mut message = MSG::default();
        unsafe {
            while PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&raw const message);
                let _ = DispatchMessageW(&raw const message);
            }
        }
    }

    fn wait<T>(slot: &Slot<T>, timeout: Duration) -> Option<T> {
        let started = Instant::now();
        loop {
            if let Some(value) = slot.borrow_mut().take() {
                return Some(value);
            }
            if started.elapsed() > timeout {
                return None;
            }
            pump_messages();
            thread::sleep(Duration::from_millis(15));
        }
    }

    fn file_url(path: &Path) -> String {
        let mut url = String::from("file:///");
        for byte in path.to_string_lossy().replace('\\', "/").bytes() {
            if byte.is_ascii_alphanumeric() || b"/:-_.~".contains(&byte) {
                url.push(byte as char);
            } else {
                let _ = write!(url, "%{byte:02X}");
            }
        }
        url
    }

    fn controller(
        host: HWND,
    ) -> Result<(ICoreWebView2Environment, ICoreWebView2Controller), String> {
        let data = dirs::data_local_dir()
            .unwrap_or_else(std::env::temp_dir)
            .join("EasyMD")
            .join("WebView2");
        let env_slot: Slot<windows::core::Result<ICoreWebView2Environment>> = Rc::default();
        let env_result = env_slot.clone();
        unsafe {
            CreateCoreWebView2EnvironmentWithOptions(
                PCWSTR::null(),
                &HSTRING::from(data.as_os_str()),
                None::<&ICoreWebView2EnvironmentOptions>,
                &CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |hr, env| {
                    *env_result.borrow_mut() = Some(hr.and_then(|()| {
                        env.ok_or_else(|| {
                            windows::core::Error::from(windows::Win32::Foundation::E_POINTER)
                        })
                    }));
                    Ok(())
                })),
            )
            .map_err(|error| error.to_string())?;
        }
        let environment = wait(&env_slot, LOAD_TIMEOUT)
            .ok_or_else(|| "WebView2 初始化超时".to_owned())?
            .map_err(|error| error.to_string())?;

        let controller_slot: Slot<windows::core::Result<ICoreWebView2Controller>> = Rc::default();
        let controller_result = controller_slot.clone();
        unsafe {
            environment
                .CreateCoreWebView2Controller(
                    host,
                    &CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
                        move |hr, controller| {
                            *controller_result.borrow_mut() = Some(hr.and_then(|()| {
                                controller.ok_or_else(|| {
                                    windows::core::Error::from(
                                        windows::Win32::Foundation::E_POINTER,
                                    )
                                })
                            }));
                            Ok(())
                        },
                    )),
                )
                .map_err(|error| error.to_string())?;
        }
        let controller = wait(&controller_slot, LOAD_TIMEOUT)
            .ok_or_else(|| "WebView2 控制器初始化超时".to_owned())?
            .map_err(|error| error.to_string())?;
        Ok((environment, controller))
    }

    fn print_with(
        environment: &ICoreWebView2Environment,
        controller: &ICoreWebView2Controller,
        page: &Path,
        destination: &Path,
    ) -> Result<(), String> {
        let web = unsafe {
            let _ = controller.SetBounds(RECT {
                left: 0,
                top: 0,
                right: 800,
                bottom: 1000,
            });
            let _ = controller.SetIsVisible(true);
            controller
                .CoreWebView2()
                .map_err(|error| error.to_string())?
        };
        let navigation: Slot<bool> = Rc::default();
        let navigation_result = navigation.clone();
        let mut token = 0_i64;
        unsafe {
            web.add_NavigationCompleted(
                &NavigationCompletedEventHandler::create(Box::new(move |_, args| {
                    let mut ok = windows::core::BOOL(0);
                    if let Some(arguments) = args {
                        let _ = arguments.IsSuccess(&raw mut ok);
                    }
                    *navigation_result.borrow_mut() = Some(ok.as_bool());
                    Ok(())
                })),
                &raw mut token,
            )
            .map_err(|error| error.to_string())?;
            web.Navigate(&HSTRING::from(file_url(page)))
                .map_err(|error| error.to_string())?;
        }
        match wait(&navigation, LOAD_TIMEOUT) {
            Some(true) => {}
            Some(false) => return Err("WebView2 页面加载失败".to_owned()),
            None => return Err("WebView2 页面加载超时".to_owned()),
        }
        let settled = Instant::now();
        while settled.elapsed() < Duration::from_millis(300) {
            pump_messages();
            thread::sleep(Duration::from_millis(15));
        }
        let settings = unsafe {
            let environment6: ICoreWebView2Environment6 =
                environment.cast().map_err(|error| error.to_string())?;
            let settings = environment6
                .CreatePrintSettings()
                .map_err(|error| error.to_string())?;
            let _ = settings.SetOrientation(COREWEBVIEW2_PRINT_ORIENTATION_PORTRAIT);
            let _ = settings.SetPageWidth(PAPER.0);
            let _ = settings.SetPageHeight(PAPER.1);
            let _ = settings.SetMarginLeft(MARGIN_X);
            let _ = settings.SetMarginRight(MARGIN_X);
            let _ = settings.SetMarginTop(MARGIN_Y);
            let _ = settings.SetMarginBottom(MARGIN_Y);
            let _ = settings.SetScaleFactor(1.);
            let _ = settings.SetShouldPrintBackgrounds(true);
            let _ = settings.SetShouldPrintHeaderAndFooter(false);
            settings
        };
        let done: Slot<bool> = Rc::default();
        let done_result = done.clone();
        unsafe {
            let web7: ICoreWebView2_7 = web.cast().map_err(|error| error.to_string())?;
            web7.PrintToPdf(
                &HSTRING::from(destination.as_os_str()),
                &settings,
                &PrintToPdfCompletedHandler::create(Box::new(move |hr, ok| {
                    *done_result.borrow_mut() = Some(hr.is_ok() && ok);
                    Ok(())
                })),
            )
            .map_err(|error| error.to_string())?;
        }
        match wait(&done, Duration::from_secs(120)) {
            Some(true) => Ok(()),
            Some(false) => Err("WebView2 PDF 生成失败".to_owned()),
            None => Err("WebView2 PDF 生成超时".to_owned()),
        }
    }

    pub(super) fn write_pdf(html: &str, destination: &Path) -> io::Result<()> {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |value| value.as_nanos());
        let page =
            std::env::temp_dir().join(format!("easy-md-print-{}-{stamp}.html", std::process::id()));
        fs::write(&page, html)?;
        let parent = HWND(crate::main_hwnd() as *mut std::ffi::c_void);
        let host = match unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                w!("STATIC"),
                PCWSTR::null(),
                WS_POPUP,
                -20_000,
                -20_000,
                800,
                1000,
                (!parent.0.is_null()).then_some(parent),
                None,
                None,
                None,
            )
        } {
            Ok(host) => host,
            Err(error) => {
                let _ = fs::remove_file(&page);
                return Err(io::Error::other(error.to_string()));
            }
        };
        let result = controller(host)
            .and_then(|(environment, controller)| {
                let result = print_with(&environment, &controller, &page, destination);
                unsafe {
                    let _ = controller.Close();
                }
                result
            })
            .map_err(io::Error::other);
        unsafe {
            let _ = DestroyWindow(host);
        }
        let _ = fs::remove_file(page);
        result
    }
}

#[cfg(test)]
mod tests {
    use super::{complete_pdf, finish_export};
    use std::fs;

    #[test]
    fn validates_pdf_and_preserves_old_destination_on_failure() {
        let directory = tempfile::tempdir().unwrap();
        let temporary = directory.path().join("staged.pdf");
        let destination = directory.path().join("saved.pdf");
        fs::write(&destination, b"previous").unwrap();

        fs::write(&temporary, b"invalid").unwrap();
        assert!(!complete_pdf(&temporary).unwrap());
        assert!(finish_export(&temporary, &destination, true).is_err());
        assert_eq!(fs::read(&destination).unwrap(), b"previous");
        assert!(!temporary.exists());
    }

    #[test]
    fn publishes_a_new_complete_pdf() {
        let directory = tempfile::tempdir().unwrap();
        let temporary = directory.path().join("staged.pdf");
        let destination = directory.path().join("saved.pdf");
        fs::write(&temporary, b"%PDF-1.7\ncontent\n%%EOF\n").unwrap();

        finish_export(&temporary, &destination, false).unwrap();
        assert!(complete_pdf(&destination).unwrap());
        assert!(!temporary.exists());
    }

    #[test]
    fn replaces_an_existing_complete_pdf_after_validation() {
        let directory = tempfile::tempdir().unwrap();
        let temporary = directory.path().join("staged.pdf");
        let destination = directory.path().join("saved.pdf");
        fs::write(&destination, b"old").unwrap();
        fs::write(&temporary, b"%PDF-1.7\nnew\n%%EOF\n").unwrap();

        let result = finish_export(&temporary, &destination, true);
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(fs::read(&destination).unwrap(), b"%PDF-1.7\nnew\n%%EOF\n");
        assert!(!temporary.exists());
    }
}
