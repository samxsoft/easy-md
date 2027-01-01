use super::{Color, El, Paint, RIGHT, col, el, icons::LEFT, row, spacer};
use crate::preview::Pdf;
use rune::{Key, SurfaceFit};
use std::path::Path;

const FOOTER: f32 = 30.;

fn footer(pdf: &Pdf, path: &Path, p: Paint) -> El {
    let page = if pdf.count == 0 {
        "— / —".into()
    } else {
        format!("{} / {}", pdf.page + 1, pdf.count)
    };
    let l = p.lang;
    let zoom = 100 + i16::from(pdf.steps) * 25;
    let fit = if pdf.fit_width {
        l.t("整页", "Fit Page")
    } else {
        l.t("适宽", "Fit Width")
    };
    row()
        .key("pdf-controls")
        .w_full()
        .h(FOOTER)
        .px(14.)
        .gap(3.)
        .center_y()
        .child(
            p.tool(
                "pdf-prev",
                l.t("上一页  Page Up", "Previous page  Page Up"),
                &LEFT,
                |s, _| {
                    s.pdf_key(&Key::PageUp);
                },
            )
            .size(26., 26.)
            .opacity(if pdf.page == 0 { 0.32 } else { 1. }),
        )
        .child(p.label(page, 12.5, 520.).key("pdf-number").px(2.))
        .child(
            p.tool(
                "pdf-next",
                l.t("下一页  Page Down", "Next page  Page Down"),
                &RIGHT,
                |s, _| {
                    s.pdf_key(&Key::PageDown);
                },
            )
            .size(26., 26.)
            .opacity(if pdf.page + 1 >= pdf.count { 0.32 } else { 1. }),
        )
        .child(el().size(1., 14.).mx(6.).fill(p.line))
        .child(
            p.button("pdf-minus", "−", false, |s, _| {
                s.pdf_key(&Key::Command('-'));
            })
            .h(26.)
            .help(l.t("缩小  Ctrl+−", "Zoom out  Ctrl+−")),
        )
        .child(
            p.button("pdf-zoom", &format!("{zoom}%"), false, |s, _| {
                s.pdf_key(&Key::Command('0'));
            })
            .h(26.)
            .help(l.t("重置缩放  Ctrl+0", "Reset zoom  Ctrl+0")),
        )
        .child(
            p.button("pdf-plus", "＋", false, |s, _| {
                s.pdf_key(&Key::Command('+'));
            })
            .h(26.)
            .help(l.t("放大  Ctrl++", "Zoom in  Ctrl++")),
        )
        .child(
            p.button("pdf-fit", fit, pdf.fit_width, |s, _| {
                if let Some(pdf) = s.active.and_then(|i| s.tabs[i].pdf.as_mut()) {
                    pdf.fit_width = !pdf.fit_width;
                    pdf.steps = 0;
                }
            })
            .h(26.),
        )
        .child(spacer())
        .child(
            p.label(l.t("只读预览  ·  PDF", "Read-only  ·  PDF"), 12., 450.)
                .color(p.muted)
                .help(path.display().to_string()),
        )
}

#[allow(
    clippy::too_many_lines,
    reason = "Keep the declarative PDF viewer shell together."
)]
pub(super) fn viewer(pdf: &Pdf, path: &Path, p: Paint, width: f32, height: f32) -> El {
    let card_w = (width - 8.).max(1.);
    let card_h = (height - FOOTER - 8.).max(1.);
    let frame = col()
        .key("pdf-card")
        .grow(1.)
        .min_w(0.)
        .h_full()
        .min_h(0.)
        .shrink()
        .radius(14.)
        .fill(p.page)
        .border(1., p.line)
        .clip_rounded(14.);
    let wrap = |content: El| {
        col()
            .key("pdf-preview")
            .w_full()
            .grow(1.)
            .shrink()
            .min_h(0.)
            .child(
                col()
                    .key("pdf-page-wrap")
                    .grow(1.)
                    .min_w(0.)
                    .min_h(0.)
                    .padding(4.)
                    .child(frame.child(content)),
            )
            .child(footer(pdf, path, p))
    };
    let l = p.lang;
    let status = col().size(card_w, card_h).center().gap(10.).px(28.);
    let image = match &pdf.frame {
        Some(Ok(image)) => image,
        None => {
            return wrap(
                status.child(
                    p.label(l.t("正在加载 PDF…", "Loading PDF…"), 14., 480.)
                        .color(p.muted),
                ),
            );
        }
        Some(Err(message)) => {
            return wrap(
                status
                    .child(
                        p.label(l.t("无法预览 PDF", "Unable to preview PDF"), 17., 600.)
                            .key("pdf-error"),
                    )
                    .child(
                        p.label(message, 13., 420.)
                            .color(p.muted)
                            .wrap()
                            .max_lines(4),
                    )
                    .child(p.button("pdf-retry", l.t("重试", "Retry"), true, |s, _| {
                        s.reload_pdf();
                    })),
            );
        }
    };
    let Some([w, h]) = image.intrinsic_size() else {
        return wrap(
            status.child(
                p.label(l.t("正在显示页面…", "Rendering page…"), 14., 480.)
                    .color(p.muted),
            ),
        );
    };
    let scale = (card_w - 32.).max(1.) / w;
    let scale = if pdf.fit_width {
        scale
    } else {
        scale.min((card_h - 32.).max(1.) / h)
    };
    let scale = scale * (1. + f32::from(pdf.steps) * 0.25);
    let (w, h) = (w * scale, h * scale);
    let paper = el()
        .key("pdf-page")
        .size(w, h)
        .radius(6.)
        .clip_rounded(6.)
        .fill(Color::WHITE)
        .border(0.5, p.line)
        .shadow(
            4.,
            16.,
            Color::BLACK.alpha(if p.night { 0.34 } else { 0.14 }),
        )
        .pixels_fit(image.pixels(), SurfaceFit::Fit);
    wrap(
        col()
            .key(format!("pdf-scroll-{}", pdf.page))
            .size(card_w, card_h)
            .scroll_xy()
            .scroll_mouse_drag(true)
            .child(
                col()
                    .size(card_w.max(w + 32.), card_h.max(h + 32.))
                    .center()
                    .child(paper),
            ),
    )
}
