//! Finder sends kAEOpenDocuments, including when the app is already running.
//! Leave winit's NSApplicationDelegate in place. Only handle project files.
use eframe::egui::Context;
use objc2::{ClassType, define_class, msg_send, rc::Retained, sel};
use objc2_app_kit::{NSApplication, NSApplicationWillFinishLaunchingNotification};
use objc2_foundation::{
    MainThreadMarker, NSAppleEventDescriptor as Descriptor, NSAppleEventManager, NSObject,
};
use objc2_foundation::{NSNotification, NSNotificationCenter};
use std::{cell::RefCell, path::PathBuf};

// AppleEvents.h: kCoreEventClass, kAEOpenDocuments, keyDirectObject.
const CORE: u32 = u32::from_be_bytes(*b"aevt");
const OPEN: u32 = u32::from_be_bytes(*b"odoc");
const DIRECT: u32 = u32::from_be_bytes(*b"----");

thread_local! {
    static PENDING: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
    static CONTEXT: RefCell<Option<Context>> = const { RefCell::new(None) };
}

fn project(list: &Descriptor) -> Option<PathBuf> {
    // AppKit descriptor lists are one-based. AxisFrame edits one project at a time.
    (1..=list.numberOfItems()).find_map(|index| {
        let url = list.descriptorAtIndex(index)?.fileURLValue()?;
        let path = url.filePathURL()?.to_file_path()?;
        (url.isFileURL() && path.extension()?.eq_ignore_ascii_case("axisframe")).then_some(path)
    })
}

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "AxisFrameDocumentEvents"]
    pub(crate) struct DocumentEvents;

    impl DocumentEvents {
        // Register after AppKit installs its defaults but before it delivers
        // the opening event that launched the application.
        #[unsafe(method(willLaunch:))]
        fn will_launch(&self, _: &NSNotification) {
            // SAFETY: openDocuments:withReplyEvent: has the required two descriptor arguments.
            unsafe {
                NSAppleEventManager::sharedAppleEventManager()
                    .setEventHandler_andSelector_forEventClass_andEventID(
                        self, sel!(openDocuments:withReplyEvent:), CORE, OPEN,
                    );
            }
        }

        #[unsafe(method(openDocuments:withReplyEvent:))]
        fn open(&self, event: &Descriptor, _reply: Option<&Descriptor>) {
            if let Some(path) = event.paramDescriptorForKeyword(DIRECT).as_deref().and_then(project) {
                PENDING.set(Some(path));
                if let Some(ctx) = CONTEXT.with_borrow(Clone::clone) {
                    ctx.request_repaint();
                }
            }
        }
    }
);

pub(crate) fn install() -> Retained<DocumentEvents> {
    let mtm = MainThreadMarker::new().expect("AppKit runs on the main thread");
    let _app = NSApplication::sharedApplication(mtm);
    // SAFETY: DocumentEvents inherits NSObject's initializer and implements
    // the notification selector. main keeps it alive throughout run_native.
    unsafe {
        let receiver: Retained<DocumentEvents> = msg_send![DocumentEvents::class(), new];
        NSNotificationCenter::defaultCenter().addObserver_selector_name_object(
            &receiver,
            sel!(willLaunch:),
            Some(NSApplicationWillFinishLaunchingNotification),
            None,
        );
        receiver
    }
}

pub(crate) fn attach(ctx: &Context) {
    CONTEXT.set(Some(ctx.clone()));
}

pub(crate) fn take() -> Option<PathBuf> {
    PENDING.take()
}

#[cfg(test)]
mod tests {
    use super::*;
    use objc2_foundation::NSURL;
    #[test]
    fn finder_accepts_only_local_project_files() {
        let list = Descriptor::listDescriptor();
        for name in ["工程.json", "file.axisframe.zip", "readme.txt"] {
            let url = NSURL::from_file_path(std::env::temp_dir().join(name)).unwrap();
            list.insertDescriptor_atIndex(&Descriptor::descriptorWithFileURL(&url), 0);
        }
        assert!(project(&list).is_none());
        let file = std::env::temp_dir().join("中文 空格 #1.AxisFrame");
        let url = NSURL::from_file_path(&file).unwrap();
        list.insertDescriptor_atIndex(&Descriptor::descriptorWithFileURL(&url), 0);
        assert_eq!(project(&list), Some(file));
    }
}
