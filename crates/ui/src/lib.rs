//! Native Rune window and Markdown workspace.
mod editor;
mod export;
mod i18n;
mod media;
mod organize;
mod pdf;
mod preview;
mod quiet_html;
mod search;
#[cfg(test)]
mod starter;
mod state;
mod view;
use editor::Mode;
use rune::{App, AppSpec, CloseResponse, ImageCache, Key, KeyEvent, QuitResponse, Tx};
use state::{Dialog, State};
use std::sync::OnceLock;
use std::{env, path::PathBuf};

static MAIN_WINDOW: OnceLock<rune::WindowHandle> = OnceLock::new();

/// Return the current native owner window as a Win32 HWND when the app is
/// running on Windows. The handle is captured through Rune's public window
/// lifecycle hook so PDF export can create quiet-md's hidden `WebView2` host.
#[cfg(target_os = "windows")]
pub(crate) fn main_hwnd() -> usize {
    use rune::raw_window_handle::RawWindowHandle;
    MAIN_WINDOW
        .get()
        .and_then(|window| {
            window
                .with_raw_handle(|handle| match handle.as_raw() {
                    RawWindowHandle::Win32(value) => Some(value.hwnd.get().cast_unsigned()),
                    _ => None,
                })
                .ok()
                .flatten()
        })
        .unwrap_or_default()
}

fn init() -> State {
    let home = env::var_os("EASY_MD_HOME")
        .map(PathBuf::from)
        .or_else(|| dirs::data_local_dir().map(|p| p.join("EasyMD")))
        .unwrap_or_else(|| PathBuf::from(".easy-md"));
    let path = env::args_os()
        .nth(1)
        .filter(|p| !p.to_string_lossy().starts_with('-'))
        .map(PathBuf::from);
    match State::load(home, path) {
        Ok(s) => s,
        Err(err) => {
            eprintln!("无法打开 Markdown 工作区 · {err}");
            rfd::MessageDialog::new()
                .set_title("Easy MD")
                .set_description(err.to_string())
                .show();
            std::process::exit(1)
        }
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "Keep global shortcuts in one routing table."
)]
fn keys(s: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    if tx.focused() == Some("body")
        && let Some(i) = s.active
    {
        if s.tabs[i].edit.is_composing() {
            return false;
        }
        if event.key == Key::Escape && s.tabs[i].slash_range().is_some() {
            s.tabs[i].dismiss_slash();
            return true;
        }
    }
    if event.key == Key::Escape {
        s.message.clear();
        if s.dialog.take().is_none() {
            if s.searching {
                s.searching = false;
            } else if let Some(i) = s.active {
                if s.tabs[i].mode == Mode::Live && s.tabs[i].editing {
                    s.tabs[i].finish();
                } else {
                    s.go(&s.prefs.current.clone());
                }
            } else {
                return false;
            }
        }
        tx.blur();
        return true;
    }
    if s.dialog.is_some() {
        return false;
    }
    if tx.focused() != Some("sidebar-search") && s.pdf_key(&event.key) {
        return true;
    }
    if s.searching {
        if event.key == Key::Enter
            && event.mods.shift
            && s.active.is_some()
            && tx.focused() == Some("query")
        {
            s.find_previous();
            return true;
        }
        if matches!(tx.focused(), Some("query" | "replacement")) {
            return false;
        }
        if tx.focused().is_none()
            && let Key::Text(value) = &event.key
            && !event.mods.ctrl
            && !event.mods.cmd
            && !event.mods.alt
        {
            if s.active.is_some() {
                s.query.insert(value);
            } else {
                s.workspace_query.insert(value);
            }
            return true;
        }
    }
    let shift = event.mods.shift;
    match event.key {
        Key::Tab if event.mods.ctrl => {
            let Some(i) = s.active else {
                return false;
            };
            let len = s.tabs.len();
            let next = if shift {
                (i + len - 1) % len
            } else {
                (i + 1) % len
            };
            s.go(&s.tabs[next].path.clone());
        }
        Key::Command('s') => {
            if let Some(i) = s.active {
                s.save(i, shift);
            }
        }
        Key::Command('z') if !shift && s.active.is_none() && !s.searching => s.undo_move(),
        Key::Command('z') if !shift && !s.searching => {
            if let Some(i) = s.active
                && s.tabs[i].mode != Mode::Read
                && !s.tabs[i].edit.is_composing()
            {
                s.tabs[i].edit.undo();
                true
            } else {
                false
            };
        }
        Key::Command('y') if !s.searching => {
            if let Some(i) = s.active
                && s.tabs[i].mode != Mode::Read
                && !s.tabs[i].edit.is_composing()
            {
                s.tabs[i].edit.redo();
                true
            } else {
                false
            };
        }
        Key::Command('w') => {
            if let Some(i) = s.active {
                s.close(i);
            }
        }
        Key::Command('n') => s.prompt(Dialog::New(shift), tx),
        Key::Command('o') => pick(s, shift),
        Key::Command('f') => s.search(tx),
        Key::Command('j' | 'k') => {
            s.active = None;
            s.searching = false;
            s.search(tx);
        }
        Key::Command('e') => {
            if let Some(i) = s.active {
                s.mode(
                    if s.tabs[i].mode == Mode::Source {
                        Mode::Live
                    } else {
                        Mode::Source
                    },
                    tx,
                );
            }
        }
        Key::Command('1') => s.sidebar = !s.sidebar,
        _ => {
            return s.active.is_some_and(|i| {
                tx.focused() == Some("body") && s.tabs[i].editing && s.tabs[i].key(event)
            });
        }
    }
    true
}

fn pick(s: &mut State, folder: bool) {
    let l = s.lang();
    let picker = rfd::FileDialog::new();
    let dest = if folder {
        picker
            .set_title(l.t("选择要打开的文件夹", "Choose a Folder to Open"))
            .pick_folder()
    } else {
        picker
            .set_title(l.t("打开 Markdown 或 PDF 文件", "Open Markdown or PDF File"))
            .add_filter(
                l.t("Markdown 和 PDF", "Markdown and PDF"),
                &["md", "markdown", "pdf"],
            )
            .add_filter("Markdown", &["md", "markdown"])
            .add_filter("PDF", &["pdf"])
            .pick_file()
    };
    if let Some(p) = dest {
        s.add(&p);
    }
}

fn spec() -> AppSpec<State> {
    AppSpec {
        setup: Some(|s, waker| {
            s.math.set_waker(waker.clone());
            s.waker = Some(waker.clone());
            s.cache = Some(std::sync::Arc::new(ImageCache::new(waker)));
            s.load_images();
            s.request_pdf();
        }),
        poll: Some(|s, _, tx| s.poll(tx)),
        ..AppSpec::new("Easy MD", (1320., 840.), init, view::window)
    }
}

/// Start the native event loop or Rune's headless snapshot runner.
pub fn run() {
    let _ = rune::set_app_icon(include_bytes!("../assets/app-icon.png").to_vec());
    App::new(spec())
        .settle_ready(std::time::Duration::from_secs(10), |s| {
            s.active_pdf().is_none_or(|pdf| pdf.frame.is_some())
        })
        .on_window(|window| {
            let _ = MAIN_WINDOW.set(window.clone());
        })
        .on_key_capture(keys)
        .on_close_request(|s, _| {
            if s.flush() {
                CloseResponse::Close
            } else {
                CloseResponse::Defer
            }
        })
        .on_quit_request(|s, _| {
            if s.flush() {
                QuitResponse::Quit
            } else {
                QuitResponse::Defer
            }
        })
        .titlebar(view::TITLEBAR)
        .run();
}
#[cfg(test)]
mod tests;
