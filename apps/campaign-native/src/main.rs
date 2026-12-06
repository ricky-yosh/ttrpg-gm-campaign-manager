//! First native Rune feasibility proof, not the production campaign editor.
//! Creates an unsaved synthetic campaign and uses the real campaign CLI host.
#![forbid(unsafe_code)]

mod client;

use client::{Client, NpcRecord, PublicNpcCard};
use rune::{
    AppSpec, Cx, El, TextEdit, WindowHandle, WindowSpec, col, color::hex, el, row, text,
    text_input, tok::type_,
};
use rune_kit::{Button, ButtonVariant, Kit};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

const FIXTURES: [(&str, &str, &str); 2] = [
    (
        "Mira of the Lantern",
        "A patient cartographer with ink-stained hands and a brass compass.",
        "PRIVATE_FIXTURE_MIRA: The map contains a counterfeit route.",
    ),
    (
        "Ivo Reed",
        "A cheerful ferryman who knows every bend of the river.",
        "PRIVATE_FIXTURE_IVO: The ferryman has a hidden passenger.",
    ),
];

#[derive(Clone)]
struct NpcSummary {
    id: String,
    name: String,
}

struct Selection {
    record: NpcRecord,
    card: Option<PublicNpcCard>,
}

struct State {
    host: Option<Client>,
    npcs: Vec<NpcSummary>,
    selected: Option<Selection>,
    revision: u64,
    description: TextEdit,
    status: String,
    player: Option<WindowHandle>,
    player_open: Arc<AtomicBool>,
}

impl State {
    fn new() -> Self {
        let mut state = Self {
            host: None,
            npcs: Vec::new(),
            selected: None,
            revision: 0,
            description: TextEdit::new(""),
            status: "Connecting to campaign host…".into(),
            player: None,
            player_open: Arc::new(AtomicBool::new(false)),
        };
        match state.seed() {
            Ok(()) => {}
            Err(error) => state.status = error,
        }
        state
    }

    fn seed(&mut self) -> Result<(), String> {
        let mut host = Client::start()?;
        self.revision = host.new_fixture()?.revision;
        for (name, description, note) in FIXTURES {
            let created = host.create_npc(name, self.revision, description, note)?;
            self.revision = created.revision;
            self.npcs.push(NpcSummary {
                id: created.npc.id,
                name: created.npc.name,
            });
        }
        self.host = Some(host);
        self.select(0)
    }

    fn dirty(&self) -> bool {
        self.selected.as_ref().is_some_and(|selection| {
            selection.record.presentation["playerDescription"]
                .as_str()
                .unwrap_or("")
                != self.description.text.as_str()
        })
    }

    fn select(&mut self, index: usize) -> Result<(), String> {
        if self.dirty() {
            return Err("Apply or discard the current description draft first.".into());
        }
        let id = self.npcs.get(index).ok_or("NPC not found.")?.id.clone();
        let host = self.host.as_mut().ok_or("Host unavailable.")?;
        let selected = host.npc(&id)?;
        let card = host.public_card(&id)?;
        self.revision = selected.revision;
        self.description = TextEdit::new(card.description.clone());
        self.selected = Some(Selection {
            record: selected.npc,
            card: Some(card),
        });
        self.status = "Selected via npc.get and presentation.npc.".into();
        Ok(())
    }

    fn apply(&mut self) -> Result<(), String> {
        let selected = self.selected.as_mut().ok_or("Select an NPC first.")?;
        let host = self.host.as_mut().ok_or("Host unavailable.")?;
        let updated = host.update_description(
            &selected.record,
            self.revision,
            self.description.text.as_str(),
            None,
        )?;
        self.revision = updated.revision;
        selected.record = updated.npc;
        selected.card = None;
        self.description = TextEdit::new(
            selected.record.presentation["playerDescription"]
                .as_str()
                .unwrap_or("")
                .to_owned(),
        );
        // A committed edit is not rolled back if projection refresh fails.
        selected.card = Some(host.public_card(&selected.record.id)?);
        self.status = "Description committed through npc.update.".into();
        Ok(())
    }

    fn discard_draft(&mut self) {
        if let Some(selected) = &self.selected {
            self.description = TextEdit::new(
                selected.record.presentation["playerDescription"]
                    .as_str()
                    .unwrap_or("")
                    .to_owned(),
            );
            self.status = "Uncommitted description discarded.".into();
        }
    }

    fn show_player(&mut self) {
        let Some(card) = self
            .selected
            .as_ref()
            .and_then(|selected| selected.card.clone())
        else {
            self.status = "No public projection available.".into();
            return;
        };
        if self.player_open.load(Ordering::Acquire) {
            if let Some(window) = &self.player {
                window.focus();
            }
            self.status =
                "Player window is already showing its snapshot; close it to publish another."
                    .into();
            return;
        }
        self.player_open.store(true, Ordering::Release);
        let spec = WindowSpec::new(
            "player",
            AppSpec::new(
                "Player preview",
                (720.0, 520.0),
                PlayerWindow::default,
                player_view,
            ),
        )
        .state(PlayerWindow {
            card: Some(card),
            open: Arc::clone(&self.player_open),
        })
        .on_close(|player, _| {
            player.open.store(false, Ordering::Release);
        });
        self.player = Some(rune::open_window(spec));
        self.status = "Opened an independent public-only player snapshot.".into();
    }

    fn close_player(&mut self) {
        if let Some(player) = self.player.take() {
            player.close();
        }
        self.status = "Player snapshot close requested.".into();
    }

    fn report(&mut self, action: impl FnOnce(&mut Self) -> Result<(), String>) {
        if let Err(error) = action(self) {
            self.status = error;
        }
    }

    fn private_note(&self) -> String {
        self.selected
            .as_ref()
            .and_then(|selection| selection.record.notes.pointer("/0/children/0/text"))
            .and_then(|note| note.as_str())
            .unwrap_or("")
            .to_owned()
    }
}

#[derive(Default)]
struct PlayerWindow {
    card: Option<PublicNpcCard>,
    // Lifecycle signal, never GM record state.
    open: Arc<AtomicBool>,
}

fn tint(code: &str) -> rune::Color {
    hex(code).expect("static hex color")
}

fn heading(label: &str) -> El {
    text(label)
        .font(rune::TextStyle::new(20.0, 600.0))
        .color(tint("#e8e3d8"))
}

fn muted(label: impl Into<String>) -> El {
    text(label).font(type_::LABEL).color(tint("#9ca8b0")).wrap()
}

fn action_button(
    kit: &Kit,
    key: &str,
    label: &str,
    primary: bool,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    Button::new(label)
        .variant(if primary {
            ButtonVariant::Contrast
        } else {
            ButtonVariant::Ghost
        })
        .on_press(on_press)
        .build(kit)
        .key(key)
}

fn card_view(card: Option<&PublicNpcCard>) -> El {
    let name = card.map_or("No character selected", |card| card.name.as_str());
    let description = card.map_or("", |card| card.description.as_str());
    col()
        .key("public-card")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(20.0)
        .padding(28.0)
        .center()
        .radius(14.0)
        .fill(tint("#202d34"))
        .border(1.0, tint("#566c69"))
        .child(
            el().size(72.0, 72.0)
                .radius(36.0)
                .fill(tint("#344e52"))
                .center()
                .child(text("NPC").font(type_::TITLE).color(tint("#edcf94"))),
        )
        .child(
            text(name)
                .key("public-name")
                .font(type_::TITLE)
                .color(tint("#f2e5cd"))
                .wrap(),
        )
        .child(
            text(description)
                .key("public-description")
                .font(type_::BODY)
                .color(tint("#e5ebe9"))
                .wrap(),
        )
}

fn player_view(state: &PlayerWindow, _: &mut Cx<PlayerWindow>) -> El {
    col()
        .key("player-window")
        .w_full()
        .h_full()
        .padding(40.0)
        .gap(22.0)
        .fill(tint("#131b20"))
        .child(muted("LANTERN CROSSING"))
        .child(card_view(state.card.as_ref()))
}

fn view(state: &State, _: &mut Cx<State>) -> El {
    let kit = Kit::neutral(true);
    let selected = state.selected.as_ref();
    let mut roster = col().gap(8.0).w_full();
    for (index, npc) in state.npcs.iter().enumerate() {
        roster = roster.child(action_button(
            &kit,
            &format!("npc-{index}"),
            &npc.name,
            selected.is_some_and(|selected| selected.record.id == npc.id),
            move |s| s.report(|s| s.select(index)),
        ));
    }

    let roster = col()
        .w(228.0)
        .h_full()
        .padding(18.0)
        .gap(14.0)
        .fill(tint("#172128"))
        .child(heading("Characters"))
        .child(muted("SYNTHETIC CAMPAIGN"))
        .child(roster)
        .child(muted(
            "No campaign files are opened or saved by this proof.",
        ));

    let mut editor = col().grow(1.0).min_w(0.0).h_full().padding(22.0).gap(14.0);
    if let Some(selection) = selected {
        editor = editor
            .child(heading(&selection.record.name))
            .child(muted("Description shown to players"))
            .child(
                text_input(&state.description, type_::BODY)
                    .key("description-field")
                    .label("Public description")
                    .w_full()
                    .min_h(92.0)
                    .padding(12.0)
                    .radius(8.0)
                    .fill(tint("#263239"))
                    .border(1.0, tint("#677b80"))
                    .color(tint("#f2e5cd"))
                    .on_edit(|s: &mut State| &mut s.description),
            )
            .child(
                row()
                    .gap(10.0)
                    .center_y()
                    .child(action_button(
                        &kit,
                        "apply",
                        "Apply description",
                        true,
                        |s| s.report(State::apply),
                    ))
                    .child(action_button(
                        &kit,
                        "discard",
                        "Discard draft",
                        false,
                        State::discard_draft,
                    )),
            )
            .child(muted(if state.dirty() {
                "Uncommitted draft • public preview remains unchanged"
            } else {
                "Public description is committed to the host"
            }))
            .child(
                col()
                    .w_full()
                    .gap(8.0)
                    .padding(16.0)
                    .radius(8.0)
                    .fill(tint("#332d2c"))
                    .child(text("GM ONLY").font(type_::LABEL).color(tint("#f0b59f")))
                    .child(
                        text(state.private_note())
                            .key("private-note")
                            .font(type_::BODY)
                            .color(tint("#e6cebf"))
                            .wrap(),
                    ),
            );
    } else {
        editor = editor.child(heading("No NPC available"));
    }

    let preview = col()
        .w(350.0)
        .h_full()
        .padding(18.0)
        .gap(14.0)
        .fill(tint("#172128"))
        .child(heading("Player preview"))
        .child(muted("Committed public-only projection"))
        .child(card_view(
            selected.and_then(|selection| selection.card.as_ref()),
        ))
        .child(action_button(
            &kit,
            "open-player",
            "Open player window",
            true,
            State::show_player,
        ))
        .child(action_button(
            &kit,
            "close-player",
            "Close player window",
            false,
            State::close_player,
        ));

    col()
        .key("gm-window")
        .w_full()
        .h_full()
        .fill(tint("#1c262d"))
        .child(
            row()
                .w_full()
                .gap(16.0)
                .padding(22.0)
                .center_y()
                .fill(tint("#101b22"))
                .child(heading("Lantern Crossing"))
                .child(muted("NATIVE RUNE • FEASIBILITY PROOF")),
        )
        .child(
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .child(roster)
                .child(editor)
                .child(preview),
        )
        .child(
            row()
                .w_full()
                .padding(14.0)
                .fill(tint("#101b22"))
                .gap(15.0)
                .child(muted(format!("Revision {}", state.revision)))
                .child(muted(state.status.clone()).key("status")),
        )
}

fn main() {
    rune::run_windows(|_| {
        vec![
            WindowSpec::new(
                "gm",
                AppSpec::new(
                    "Campaign Manager — Native proof",
                    (1100.0, 680.0),
                    State::new,
                    view,
                ),
            )
            .on_close(|state, _| state.close_player()),
        ]
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    #[test]
    fn runtime_click_selects_real_host_npc_and_keeps_gm_note_private() {
        let mut runtime = Runtime::new(
            State::new(),
            view,
            (1100.0, 680.0),
            Env {
                system_dark: true,
                scale: 1.0,
            },
        );
        runtime.frame(0.0);
        assert_eq!(
            runtime.state.selected.as_ref().unwrap().record.name,
            FIXTURES[0].0
        );
        let (x, y) = runtime.find("npc-1").unwrap();
        runtime.pointer_down(x, y);
        runtime.pointer_up(x, y);
        runtime.frame(1.0 / 60.0);
        let selected = runtime.state.selected.as_ref().unwrap();
        assert_eq!(selected.card.as_ref().unwrap().name, FIXTURES[1].0);
        assert_eq!(selected.card.as_ref().unwrap().description, FIXTURES[1].1);
        assert!(runtime.state.private_note().contains("PRIVATE_FIXTURE_IVO"));
    }
}
