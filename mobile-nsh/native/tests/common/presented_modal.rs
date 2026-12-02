use nsh_core::{NodeId, ViewKind};
use nsh_testing::Headless;
use std::time::Duration;

pub struct PresentedModal(NodeId);

impl PresentedModal {
    /// Capture the native modal containing the control the user can press.
    #[track_caller]
    pub fn capture(app: &Headless, control: &str) -> Self {
        let mut id = app
            .screen()
            .press_target(control)
            .unwrap()
            .unwrap_or_else(|| panic!("no pressable control matches {control:?}"));

        // Layout nodes are in tree order, with every parent before its children.
        for node in app.screen().layout_nodes().into_iter().rev() {
            if node.id == id {
                if node.kind == ViewKind::Modal {
                    return Self(id);
                }
                id = node.parent;
            }
        }
        panic!("no presented native modal contains {control:?}");
    }

    #[track_caller]
    pub fn wait_for_dismissal(self, app: &mut Headless, timeout: Duration) {
        app.wait_until("native modal dismissed", timeout, |screen| {
            screen.layout_nodes().iter().all(|node| node.id != self.0)
        })
        .unwrap();
    }
}
