//! Phase 9.5: Kiểm thử Native File/Message Dialogs (`dialog.rs`) và System Tray/Menubar (`tray.rs`).

use std::path::PathBuf;

use uicraft_behaviors::{InputEvent, NodeId, Point, Size};
use uicraft_runtime::{
    App, DialogProvider, DialogResponse, FileDialogRequest, FileFilter, MessageDialogButtons,
    MessageDialogLevel, MessageDialogRequest, MockDialogProvider, NativeMenuBar, NativeMenuId,
    NativeMenuItem, PaintCx, RuntimeCx, TestHarness, TrayController, TraySpec,
};

#[test]
fn mock_dialog_provider_records_file_and_message_requests() {
    let mut provider = MockDialogProvider::new();
    provider.push_response(DialogResponse::Paths(vec![PathBuf::from(
        "/tmp/theme.toml",
    )]));
    provider.push_response(DialogResponse::Confirmed);

    let file_req = FileDialogRequest::open_file()
        .with_title("Open Theme")
        .with_directory("/tmp")
        .with_filter(FileFilter::new("Stylesheets", &["toml", "json"]));
    let file_res = provider.show_file_dialog(&file_req);
    assert_eq!(
        file_res,
        DialogResponse::Paths(vec![PathBuf::from("/tmp/theme.toml")])
    );

    let msg_req = MessageDialogRequest::new("Confirm Reset", "Reset all styles to default?")
        .with_level(MessageDialogLevel::Warning)
        .with_buttons(MessageDialogButtons::YesNo);
    let msg_res = provider.show_message_dialog(&msg_req);
    assert_eq!(msg_res, DialogResponse::Confirmed);

    assert_eq!(provider.recorded_file_requests().len(), 1);
    assert_eq!(provider.recorded_message_requests().len(), 1);
    assert_eq!(
        provider.show_message_dialog(&msg_req),
        DialogResponse::Cancelled
    );
}

#[derive(Default)]
struct TrayWakeApp {
    received_tags: Vec<u64>,
}

impl App for TrayWakeApp {
    fn layout(&mut self, _viewport: Size) {}
    fn hit_test(&self, _point: Point) -> Option<NodeId> {
        None
    }
    fn on_event(&mut self, event: InputEvent, _cx: &mut RuntimeCx) {
        if let InputEvent::UserWakeup(tag) = event {
            self.received_tags.push(tag);
        }
    }
    fn paint(&mut self, _cx: &mut PaintCx) {}
}

#[test]
fn native_menubar_and_tray_controller_dispatch_actions_via_event_proxy() {
    const ID_SHOW: NativeMenuId = NativeMenuId(101);
    const ID_AUTOSAVE: NativeMenuId = NativeMenuId(102);
    const ID_QUIT: NativeMenuId = NativeMenuId(103);

    let mut menubar = NativeMenuBar::new().with_submenu(
        "File",
        vec![
            NativeMenuItem::action(ID_SHOW, "Show Studio"),
            NativeMenuItem::checkbox(ID_AUTOSAVE, "Auto Save", false),
            NativeMenuItem::separator(),
            NativeMenuItem::action(ID_QUIT, "Quit"),
        ],
    );
    assert_eq!(menubar.action_count(), 3);
    assert!(menubar.set_checked(ID_AUTOSAVE, true));
    assert!(matches!(
        menubar.find_item(ID_AUTOSAVE),
        Some(NativeMenuItem::Checkbox { checked: true, .. })
    ));

    let mut harness = TestHarness::new(
        TrayWakeApp::default(),
        Size {
            width: 640.0,
            height: 480.0,
        },
    );

    let spec = TraySpec::new("UICraft Studio").with_menu(vec![
        NativeMenuItem::action(ID_SHOW, "Show Window"),
        NativeMenuItem::checkbox(ID_AUTOSAVE, "Live Hot-Reload", true),
        NativeMenuItem::separator(),
        NativeMenuItem::action(ID_QUIT, "Quit"),
    ]);

    let mut tray = TrayController::new(spec).with_event_proxy(harness.event_proxy());
    assert_eq!(tray.tooltip(), "UICraft Studio");
    assert!(tray.is_visible());

    // Kích hoạt action + checkbox trong tray -> tự động bật UserWakeup qua EventProxy!
    assert!(tray.trigger_action(ID_SHOW));
    assert!(tray.trigger_action(ID_AUTOSAVE));
    assert!(matches!(
        tray.find_item(ID_AUTOSAVE),
        Some(NativeMenuItem::Checkbox { checked: false, .. })
    ));

    // Tắt mục Quit -> trigger_action trả về false và không gửi wakeup.
    assert!(tray.set_enabled(ID_QUIT, false));
    assert!(!tray.trigger_action(ID_QUIT));

    let drained = harness.drain_wakeups();
    assert_eq!(drained, 2);
    assert_eq!(harness.app().received_tags, vec![ID_SHOW.0, ID_AUTOSAVE.0]);
    assert_eq!(tray.action_history(), &[ID_SHOW, ID_AUTOSAVE]);
}
