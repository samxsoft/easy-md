//! Platform-native window controls sharing the draggable titlebar.
//!
//! macOS places traffic-light buttons on the top-left (Close, Minimize, Zoom);
//! Windows and other platforms place caption buttons on the top-right
//! (Minimize, Maximize/Restore, Close).
#[cfg(target_os = "macos")]
use super::Icon;
use super::{Color, El, Paint, State, Tx, color, el, icon, icons, row};
use rune::Titlebar;

pub(super) const HEIGHT: f32 = 44.;
pub(crate) const TITLEBAR: Titlebar = Titlebar::new(HEIGHT).controls(false).own_frame(true);

#[cfg(target_os = "macos")]
const MAC_LEFT: f32 = 15.;
#[cfg(target_os = "macos")]
const MAC_BUTTON: f32 = 22.;
#[cfg(target_os = "macos")]
const MAC_GAP: f32 = 0.5;
#[cfg(target_os = "macos")]
const MAC_CONTROLS_END: f32 = MAC_LEFT + MAC_BUTTON * 3. + MAC_GAP * 2.;

#[cfg(not(target_os = "macos"))]
const WIN_BUTTON_W: f32 = 38.;
#[cfg(not(target_os = "macos"))]
const WIN_CONTROLS_W: f32 = WIN_BUTTON_W * 3.;

/// Horizontal padding to leave on the left edge of the titlebar for macOS traffic lights.
#[cfg(target_os = "macos")]
pub(super) const LEFT_INSET: f32 = MAC_CONTROLS_END + 6.;
/// Horizontal padding to leave on the left edge of the titlebar on Windows/Linux.
#[cfg(not(target_os = "macos"))]
pub(super) const LEFT_INSET: f32 = 14.;

/// Horizontal padding to leave on the right edge of the titlebar on macOS.
#[cfg(target_os = "macos")]
pub(super) const RIGHT_INSET: f32 = 8.;
/// Horizontal padding to leave on the right edge of the titlebar for Windows caption buttons.
#[cfg(not(target_os = "macos"))]
pub(super) const RIGHT_INSET: f32 = WIN_CONTROLS_W + 4.;

#[cfg(target_os = "macos")]
fn mac_light(
    key: &'static str,
    label: &'static str,
    fill: Color,
    mark: &'static Icon,
    action: fn(&mut Tx),
) -> El {
    el().key(key)
        .role("button")
        .label(label)
        .help(label)
        .focusable(true)
        .size(MAC_BUTTON, MAC_BUTTON)
        .center()
        .press_group()
        .on_press(move |_: &mut State, tx: &mut Tx| action(tx))
        .child(
            el().size(14., 14.)
                .radius(7.)
                .center()
                .fill(fill)
                .border(0.6, Color::BLACK.alpha(0.13))
                .group_press()
                .press_brightness(0.8)
                .child(
                    icon(mark, 12.)
                        .color(Color::BLACK.alpha(0.62))
                        .group_opacity(0., 1.),
                ),
        )
}

#[cfg(not(target_os = "macos"))]
fn win_button(
    key: &'static str,
    label: &'static str,
    mark: &'static rune::Icon,
    p: Paint,
    danger: bool,
    action: fn(&mut Tx),
) -> El {
    let base = el()
        .key(key)
        .role("button")
        .label(label)
        .help(label)
        .focusable(true)
        .size(WIN_BUTTON_W, HEIGHT)
        .center()
        .hover(if danger { color("#e81123") } else { p.hover })
        .on_press(move |_: &mut State, tx: &mut Tx| action(tx));
    if danger {
        base.hover_group()
            .child(icon(mark, 14.).color(p.ink).group_opacity(1., 0.))
            .child(
                icon(mark, 14.)
                    .color(Color::WHITE)
                    .group_opacity(0., 1.)
                    .absolute((WIN_BUTTON_W - 14.) * 0.5, (HEIGHT - 14.) * 0.5),
            )
    } else {
        base.child(icon(mark, 14.).color(p.ink))
    }
}

#[cfg(target_os = "macos")]
pub(super) fn controls(maximized: bool, p: Paint, _width: f32) -> El {
    let l = p.lang;
    row()
        .key("window-controls")
        .absolute(MAC_LEFT, (HEIGHT - MAC_BUTTON) / 2.)
        .gap(MAC_GAP)
        .no_window_drag()
        .hover_group()
        // User-initiated close must run the same save guard as Cmd+Q.
        .child(mac_light(
            "window-close",
            l.t("关闭窗口", "Close window"),
            color("#ff5f57"),
            &icons::CLOSE,
            Tx::request_user_close,
        ))
        .child(mac_light(
            "window-minimize",
            l.t("最小化", "Minimize"),
            color("#ffbd2e"),
            &icons::MINIMIZE,
            Tx::minimize,
        ))
        .child(mac_light(
            "window-zoom",
            if maximized {
                l.t("还原窗口", "Restore")
            } else {
                l.t("最大化", "Maximize")
            },
            color("#28c840"),
            if maximized {
                &icons::RESTORE
            } else {
                &icons::MAXIMIZE
            },
            Tx::toggle_maximized,
        ))
}

#[cfg(not(target_os = "macos"))]
pub(super) fn controls(maximized: bool, p: Paint, width: f32) -> El {
    let l = p.lang;
    row()
        .key("window-controls")
        .absolute((width - WIN_CONTROLS_W).max(0.), 0.)
        .gap(0.)
        .no_window_drag()
        .child(win_button(
            "window-minimize",
            l.t("最小化", "Minimize"),
            &icons::MINIMIZE,
            p,
            false,
            Tx::minimize,
        ))
        .child(win_button(
            "window-zoom",
            if maximized {
                l.t("还原窗口", "Restore")
            } else {
                l.t("最大化", "Maximize")
            },
            if maximized {
                &icons::WIN_RESTORE
            } else {
                &icons::WIN_MAXIMIZE
            },
            p,
            false,
            Tx::toggle_maximized,
        ))
        // User-initiated close must run the same save guard as Alt+F4.
        .child(win_button(
            "window-close",
            l.t("关闭窗口", "Close window"),
            &icons::CLOSE,
            p,
            true,
            Tx::request_user_close,
        ))
}
