use campaign_file_picker_harness::file_picker::{self, FilePicker, Guard, Hints, Outcome, Purpose};
use rune::{AppSpec, Cx, El, Tx, WindowSpec, col, row, text};
use rune_kit::{Button, Kit};
use std::path::PathBuf;
struct Demo {
    picker: FilePicker,
    guard: Guard,
    open: String,
    save: String,
    copy: String,
    image: String,
    status: String,
}
impl Default for Demo {
    fn default() -> Self {
        Self {
            picker: FilePicker::default(),
            guard: Guard {
                host_generation: 1,
                campaign_id: Some("synthetic".into()),
                campaign_revision: 3,
                active_path: None,
                editor_target: Some("map:draft".into()),
                draft_generation: 1,
            },
            open: String::new(),
            save: String::new(),
            copy: String::new(),
            image: String::new(),
            status: "Ready — candidates only".into(),
        }
    }
}
impl Demo {
    fn ask(&mut self, purpose: Purpose, tx: &mut Tx) {
        let ticket = match self.picker.begin(purpose, self.guard.clone()) {
            Ok(ticket) => ticket,
            Err(e) => {
                self.status = e;
                return;
            }
        };
        let options = file_picker::options(
            purpose,
            Hints {
                directory: Some(std::env::temp_dir()),
                campaign_name: Some("Lantern Crossing"),
            },
        );
        file_picker::show(
            tx,
            ticket,
            options,
            |s: &mut Self, ticket, result, _| match s.picker.complete(ticket, &s.guard, result) {
                Outcome::Selected(selection) => {
                    let path = selection.text().to_owned();
                    match selection.purpose {
                        Purpose::OpenCampaign => s.open = path,
                        Purpose::FirstSave => s.save = path,
                        Purpose::SaveCopy => s.copy = path,
                        Purpose::Image => s.image = path,
                    }
                    s.status = "Selected candidate — no host command submitted".into();
                }
                Outcome::Canceled => s.status = "Canceled — retained previous candidate".into(),
                Outcome::Stale => s.status = "Stale answer ignored".into(),
                Outcome::Failed(e) => s.status = e,
            },
        );
    }
}
fn view(s: &Demo, _: &mut Cx<Demo>) -> El {
    let k = Kit::neutral(true);
    let button = |key: &str, label: &str, purpose: Purpose| {
        Button::new(label)
            .on_press_tx(move |s: &mut Demo, tx| s.ask(purpose, tx))
            .build(&k)
            .key(key)
    };
    col()
        .w_full()
        .h_full()
        .gap(12.)
        .padding(20.)
        .child(text("Native picker proof (synthetic only)").font(rune::TextStyle::new(20., 600.)))
        .child(
            row()
                .gap(6.)
                .child(button(
                    "open-picker",
                    "Choose package",
                    Purpose::OpenCampaign,
                ))
                .child(text(&s.open).key("open-path").wrap()),
        )
        .child(
            row()
                .gap(6.)
                .child(button(
                    "save-picker",
                    "Choose first-save destination",
                    Purpose::FirstSave,
                ))
                .child(text(&s.save).key("save-path").wrap()),
        )
        .child(
            Button::new("Simulate accepted saved source")
                .on_press(|s: &mut Demo| {
                    s.guard.active_path = Some(PathBuf::from(&s.open));
                    s.status = "Test context changed, no host command".into();
                })
                .build(&k)
                .key("mock-saved"),
        )
        .child(
            row()
                .gap(6.)
                .child(button(
                    "copy-picker",
                    "Choose Save Copy destination",
                    Purpose::SaveCopy,
                ))
                .child(text(&s.copy).key("copy-path").wrap()),
        )
        .child(
            row()
                .gap(6.)
                .child(button("image-picker", "Choose image", Purpose::Image))
                .child(text(&s.image).key("image-path").wrap()),
        )
        .child(text(&s.status).key("status").wrap())
        .child(text(
            "No Save, Copy, Open, or Import action exists in this harness.",
        ))
}
fn main() {
    rune::run_windows(|_| {
        vec![WindowSpec::new(
            "gm",
            AppSpec::new(
                "Campaign File Picker Proof",
                (960., 460.),
                Demo::default,
                view,
            ),
        )]
    });
}
