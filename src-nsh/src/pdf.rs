// An NSH native component. Transfer the validated bytes across threads once,
// without copying a large PDF into a JSON prop or giving PDFKit filesystem access.
use crate::{runtime, ui::*, workspace::Ui};
use nsh_core::prelude::*;
use nsh_platform_macos::{
    ComponentContext, Components, NativeComponent,
    objc2::rc::Retained,
    objc2_app_kit::NSView,
    objc2_foundation::{NSData, NSString},
};
use serde_json::{Value, json};
use std::{ffi::c_void, rc::Rc, sync::Mutex};
use uuid::Uuid;

static LOADING: Mutex<Option<(Uuid, Vec<u8>)>> = Mutex::new(None);
const NAME: &str = "paper.pdf";

unsafe extern "C" {
    fn paper_pdf_thumbnail(bytes: *const u8, len: usize) -> *mut NSData;
    fn paper_reader_create(
        context: *const c_void,
        report: extern "C" fn(
            *const c_void,
            usize,
            usize,
            &NSString,
            &NSString,
            usize,
            f64,
            f64,
            f64,
        ),
    ) -> *mut NSView;
    fn paper_reader_detach(view: &NSView);
    fn paper_reader_load(view: &NSView, data: &NSData, page: usize) -> bool;
    fn paper_reader_command(view: &NSView, action: &NSString, json: &NSData);
}

pub fn thumbnail(data: &[u8]) -> Option<Vec<u8>> {
    // SAFETY: Core Graphics releases the provider before the slice expires.
    // The factory hands ownership of its +1 result to this Retained.
    unsafe { Retained::from_raw(paper_pdf_thumbnail(data.as_ptr(), data.len())) }
        .map(|image| image.to_vec())
}

struct Pdf {
    view: Retained<NSView>,
    context: Box<ComponentContext>,
}
extern "C" fn report(
    context: *const c_void,
    page: usize,
    total: usize,
    text: &NSString,
    selection: &NSString,
    start: usize,
    x: f64,
    top: f64,
    bottom: f64,
) {
    // SAFETY: retained by Pdf at a stable address until detach on this same thread.
    let context = unsafe { &*context.cast::<ComponentContext>() };
    context.emit(
        "page",
        json!({
            "page":page,
            "total":total,
            "text":text.to_string(),
            "selected":selection.to_string(),
            "start":start,"x":x,"top":top,"bottom":bottom,
        }),
    )
}
pub fn register(components: &Components) {
    components.register(
        NAME,
        Rc::new(|ctx| {
            let context = Box::new(ctx);
            // SAFETY: the NSH factory runs on the main thread. The +1 view is
            // returned by an NS_RETURNS_RETAINED factory and adopted here.
            let view = unsafe {
                Retained::from_raw(paper_reader_create(
                    (&*context as *const ComponentContext).cast(),
                    report,
                ))
            }
            .expect("无法建立 PDF 阅读器");
            Box::new(Pdf { view, context })
        }),
    );
}
impl Drop for Pdf {
    fn drop(&mut self) {
        // SAFETY: no callbacks can outlive the component.
        unsafe { paper_reader_detach(&self.view) }
    }
}
impl NativeComponent for Pdf {
    fn view(&self) -> Retained<NSView> {
        self.view.clone()
    }
    fn set_prop(&mut self, name: &str, value: Option<&Value>) {
        let Some(v) = value else { return };
        if name == "marks" {
            self.command("marks", v);
            return;
        }
        if name != "document" {
            return;
        }
        let Some(token) = v["token"].as_str().and_then(|s| Uuid::parse_str(s).ok()) else {
            return;
        };
        let Some((_, bytes)) = LOADING.lock().unwrap().take_if(|(id, _)| *id == token) else {
            return;
        };
        let data = NSData::with_bytes(&bytes);
        // SAFETY: view was allocated by paper_reader_create and inputs live for the call.
        if !unsafe {
            paper_reader_load(&self.view, &data, v["page"].as_u64().unwrap_or(1) as usize)
        } {
            self.context.emit("error", Value::Null)
        }
    }
    fn command(&mut self, name: &str, args: &Value) {
        let data = NSData::with_bytes(args.to_string().as_bytes());
        // SAFETY: all commands are synchronous and use our main-thread PDFView.
        unsafe { paper_reader_command(&self.view, &NSString::from_str(name), &data) }
    }
}

pub fn view_pdf(ui: Ui, id: Uuid) -> View {
    let Some((project, path, version)) = ui.with_volume(|l| {
        let l = l?;
        Some((
            l.id.clone(),
            l.active.clone(),
            l.docs.get(&l.active)?.version.clone(),
        ))
    }) else {
        return view();
    };
    let doc = signal(Value::Null);
    let error = signal(String::new());
    let token = Uuid::new_v4();
    let page = ui.reading().page;
    let services = ui.services();
    spawn(async move {
        match runtime()
            .spawn_blocking(move || services.projects.pdf(&project, &path, &version))
            .await
        {
            Ok(Ok(bytes)) => {
                LOADING.lock().unwrap().replace((token, bytes));
                doc.set(json!({"token":token.to_string(),"page":page}));
            }
            Ok(Err(e)) => error.set(e),
            Err(_) => error.set("读取 PDF 失败".into()),
        }
    });
    cleanup(move || {
        LOADING.lock().unwrap().take_if(|(key, _)| *key == token);
    });
    view()
        .flex_1()
        .child(dynamic(move || {
            (!error.get().is_empty()).then(|| label(error.get(), 14., WARN).p(px(20.)))
        }))
        .child(
            native(NAME)
                .test_id("pdf")
                .element_ref(&ui.pdf)
                .flex_1()
                .prop("document", doc)
                .prop("marks", move || {
                    ui.notes.get();
                    // Pass only drawing data to PDFKit, never the user's thoughts.
                    let reading=ui.reading();
                    json!(reading.marks.iter().filter(|m|!m.bookmark).map(|m|
                        json!({"page":m.page,"start":m.start,"quote":m.quote,"style":m.appearance()}))
                        .collect::<Vec<_>>())
                })
                .on_native_event(move |event: &NativeEvent| {
                    if ui.file.get_untracked().map(|v| v.0) != Some(id) {
                        return;
                    }
                    if &*event.name == "error" {
                        error.set("PDF 已损坏或加密，无法打开".into());
                        return;
                    }
                    let v = &event.data;
                    let page = v["page"].as_u64().unwrap_or_default() as usize;
                    let total = v["total"].as_u64().unwrap_or_default() as usize;
                    ui.page_text
                        .replace(v["text"].as_str().unwrap_or_default().to_owned());
                    ui.selected.replace((
                        v["selected"].as_str().unwrap_or_default().to_owned(),
                        v["start"].as_u64().unwrap_or_default() as u32,
                    ));
                    let coordinate=|k:&str|v[k].as_f64().unwrap_or_default() as f32;
                    let top=coordinate("top");
                    let bottom=coordinate("bottom");
                    ui.selection_rect.set((!ui.selected.get().0.is_empty() && bottom>top)
                        .then(||(coordinate("x"),top,bottom)));
                    if ui.page.get_untracked() != (page, total) {
                        ui.page.set((page, total));
                        ui.change_reading(|r| {
                            r.page = page;
                            r.progress = page as f32 / total.max(1) as f32;
                        });
                    }
                }),
        )
}
