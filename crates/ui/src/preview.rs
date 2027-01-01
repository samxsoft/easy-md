//! Read-only PDF tabs. Only the active page needs a raster, even for long documents.
use crate::state::{BgEvent, State};
use rune::{Image, Key};
use std::{path::Path, sync::Arc};

#[derive(Default)]
pub struct Pdf {
    pub page: u32,
    pub count: u32,
    /// Zoom steps relative to the selected fit mode.
    pub steps: i8,
    pub fit_width: bool,
    pub frame: Option<Result<Image, String>>,
    // A closed or reloaded tab must never accept a previous render.
    request: Arc<()>,
}

pub struct Rendered {
    request: Arc<()>,
    result: Result<(u32, u32, Image), String>,
}

struct Page {
    number: u32,
    count: u32,
    png: Vec<u8>,
}

impl State {
    pub fn active_pdf(&self) -> Option<&Pdf> {
        self.tabs.get(self.active?)?.pdf.as_ref()
    }

    pub fn pdf_key(&mut self, key: &Key) -> bool {
        let Some(pdf) = self.active.and_then(|i| self.tabs[i].pdf.as_mut()) else {
            return false;
        };
        let last = pdf.count.saturating_sub(1);
        let next = match key {
            Key::PageUp | Key::Left => pdf.page.saturating_sub(1),
            Key::PageDown | Key::Right => pdf.page.saturating_add(1).min(last),
            Key::Home => 0,
            Key::End => last,
            Key::Command('+' | '=' | '-' | '0') => {
                pdf.steps = match key {
                    Key::Command('0') => 0,
                    Key::Command('-') => (pdf.steps - 1).max(-3),
                    _ => (pdf.steps + 1).min(12),
                };
                return true;
            }
            Key::Command('s' | 'e' | 'f') => return true,
            _ => return false,
        };
        if next != pdf.page {
            pdf.page = next;
            self.reload_pdf();
        }
        true
    }

    pub fn reload_pdf(&mut self) {
        if let Some(pdf) = self.active.and_then(|i| self.tabs[i].pdf.as_mut()) {
            pdf.frame = None;
            pdf.request = Arc::default();
            self.request_pdf();
        }
    }

    pub fn request_pdf(&mut self) {
        // Coalesce fast page turns. When the worker returns we request only the latest page.
        if self.pdf_busy || self.active_pdf().is_none_or(|pdf| pdf.frame.is_some()) {
            return;
        }
        let Some(i) = self.active else { return };
        let tab = &self.tabs[i];
        let (Some(pdf), Some(wake), Some(cache)) =
            (&tab.pdf, self.waker.clone(), self.cache.clone())
        else {
            return;
        };
        let path = tab.path.clone();
        let number = pdf.page;
        let request = pdf.request.clone();
        let sender = self.bg_tx.clone();
        self.pdf_busy = true;
        std::thread::spawn(move || {
            let result = render(&path, number).and_then(|page| {
                let image = cache.load(page.png);
                image.wait().map_err(|_| "页面图像解码失败".to_owned())?;
                Ok((page.number, page.count, image))
            });
            let _ = sender.send(BgEvent::Pdf(Rendered { request, result }));
            wake();
        });
    }

    pub fn receive_pdf(&mut self, rendered: Rendered) {
        self.pdf_busy = false;
        if let Some(pdf) = self.active.and_then(|i| self.tabs[i].pdf.as_mut())
            && Arc::ptr_eq(&rendered.request, &pdf.request)
        {
            pdf.frame = Some(rendered.result.map(|(number, count, image)| {
                pdf.page = number;
                pdf.count = count;
                image
            }));
        }
        self.request_pdf();
    }
}

#[cfg(not(target_os = "windows"))]
fn render(_: &Path, _: u32) -> Result<Page, String> {
    Err("当前仅支持在 Windows 上预览 PDF".into())
}

#[cfg(target_os = "windows")]
fn render(path: &Path, number: u32) -> Result<Page, String> {
    use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize};
    // SAFETY: This dedicated worker initializes and balances its own WinRT apartment.
    unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.map_err(|e| e.to_string())?;
    let result = render_windows(path, number);
    unsafe { RoUninitialize() };
    result.map_err(|e| format!("请检查文件是否损坏、已加密或无法访问。{e}"))
}

#[cfg(target_os = "windows")]
fn render_windows(path: &Path, number: u32) -> windows::core::Result<Page> {
    use windows::{
        Data::Pdf::{PdfDocument, PdfPageRenderOptions},
        Storage::{
            FileAccessMode,
            Streams::{DataReader, FileRandomAccessStream, InMemoryRandomAccessStream},
        },
        core::{Error, HSTRING},
    };
    let file =
        FileRandomAccessStream::OpenAsync(&HSTRING::from(path.as_os_str()), FileAccessMode::Read)?
            .get()?;
    let doc = PdfDocument::LoadFromStreamAsync(&file)?.get()?;
    let count = doc.PageCount()?;
    let number = number.min(count.checked_sub(1).ok_or_else(Error::empty)?);
    let page = doc.GetPage(number)?;
    let size = page.Size()?;
    // Bound the long edge, including landscape pages and oversized posters.
    let options = PdfPageRenderOptions::new()?;
    if size.Width >= size.Height {
        options.SetDestinationWidth(2560)?;
    } else {
        options.SetDestinationHeight(2560)?;
    }
    let stream = InMemoryRandomAccessStream::new()?;
    page.RenderWithOptionsToStreamAsync(&stream, &options)?
        .get()?;
    page.Close()?;
    let length = u32::try_from(stream.Size()?).map_err(|_| Error::empty())?;
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
    if length == 0 || length > 32 * 1024 * 1024 || reader.LoadAsync(length)?.get()? != length {
        return Err(Error::empty());
    }
    let mut png = vec![0; length as usize];
    reader.ReadBytes(&mut png)?;
    Ok(Page { number, count, png })
}
