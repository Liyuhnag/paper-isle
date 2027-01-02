// Register the editor and paged reader as NSH native components. Each
// instance owns one AppKit view and its callback for exactly the same lifetime.
use nsh_platform_macos::{
    ComponentContext, Components, FocusDirection, NativeComponent,
    objc2::rc::Retained,
    objc2_app_kit::NSView,
    objc2_foundation::{NSData, NSString},
};
use serde_json::Value;
use std::{ffi::c_void, rc::Rc};

type Emit = extern "C" fn(*const c_void, &NSString, &NSData);
type Create = unsafe extern "C" fn(*const c_void, Emit) -> *mut NSView;
#[derive(Clone, Copy)]
struct Hooks {
    create: Create,
    detach: unsafe extern "C" fn(&NSView),
    command: unsafe extern "C" fn(&NSView, &NSString, &NSData),
    focus: unsafe extern "C" fn(&NSView) -> bool,
}
unsafe extern "C" {
    fn paper_references_create(ctx: *const c_void, callback: Emit) -> *mut NSView;
    fn paper_references_detach(v: &NSView);
    fn paper_references_command(v: &NSView, name: &NSString, data: &NSData);
    fn paper_references_focus(v: &NSView) -> bool;
    fn paper_editor_create(ctx: *const c_void, callback: Emit) -> *mut NSView;
    fn paper_book_create(ctx: *const c_void, callback: Emit) -> *mut NSView;
    fn paper_book_detach(v: &NSView);
    fn paper_book_command(v: &NSView, name: &NSString, data: &NSData);
    fn paper_book_focus(v: &NSView) -> bool;
    fn paper_editor_detach(v: &NSView);
    fn paper_editor_command(v: &NSView, name: &NSString, data: &NSData);
    fn paper_editor_focus(v: &NSView) -> bool;
}

struct TextHost {
    hooks: Hooks,
    view: Retained<NSView>,
    _context: Box<ComponentContext>,
}
extern "C" fn emit(context: *const c_void, name: &NSString, bytes: &NSData) {
    // SAFETY: the stable box is owned by TextHost, which unregisters this
    // synchronous callback before dropping the view on the main thread.
    let context = unsafe { &*context.cast::<ComponentContext>() };
    if let Ok(payload) = serde_json::from_slice(&bytes.to_vec()) {
        context.emit(&name.to_string(), payload);
    }
}
pub fn register(components: &Components) {
    for (name, hooks) in [
        (
            crate::prose::NAME,
            Hooks {
                create: paper_editor_create,
                detach: paper_editor_detach,
                command: paper_editor_command,
                focus: paper_editor_focus,
            },
        ),
        (
            "paper.references",
            Hooks {
                create: paper_references_create,
                detach: paper_references_detach,
                command: paper_references_command,
                focus: paper_references_focus,
            },
        ),
        (
            crate::book::NAME,
            Hooks {
                create: paper_book_create,
                detach: paper_book_detach,
                command: paper_book_command,
                focus: paper_book_focus,
            },
        ),
    ] {
        components.register(
            name,
            Rc::new(move |ctx| {
                let context = Box::new(ctx);
                // SAFETY: the NSH factory runs on AppKit's main thread and adopts
                // the +1 view returned by either factory.
                let view = unsafe {
                    Retained::from_raw((hooks.create)(
                        (&*context as *const ComponentContext).cast(),
                        emit,
                    ))
                }
                .expect("无法创建原生文稿视图");
                Box::new(TextHost {
                    hooks,
                    view,
                    _context: context,
                })
            }),
        );
    }
}
impl Drop for TextHost {
    fn drop(&mut self) {
        // SAFETY: disconnect delegates and callbacks before releasing their context.
        unsafe { (self.hooks.detach)(&self.view) }
    }
}
impl NativeComponent for TextHost {
    fn view(&self) -> Retained<NSView> {
        self.view.clone()
    }
    fn set_prop(&mut self, name: &str, value: Option<&Value>) {
        if let Some(v) = value {
            self.command(name, v)
        }
    }
    fn focus(&mut self, _: FocusDirection) -> bool {
        // SAFETY: AppKit owns the first responder while this retained view is mounted.
        unsafe { (self.hooks.focus)(&self.view) }
    }
    fn command(&mut self, name: &str, value: &Value) {
        let bytes = NSData::with_bytes(value.to_string().as_bytes());
        // SAFETY: the hooks are paired by the factory and arguments are
        // borrowed only for this synchronous main-thread call.
        unsafe { (self.hooks.command)(&self.view, &NSString::from_str(name), &bytes) }
    }
}
