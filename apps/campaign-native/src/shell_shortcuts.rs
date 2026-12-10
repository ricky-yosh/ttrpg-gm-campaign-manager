//! Pure GM shell keyboard routing and help from one table. Do not install
//! application capture shortcuts: use late AppSpec::on_key and actual Tx
//! text focus, repeat and modifier state. Local palette arrow/Enter/Escape
//! may use a scoped element key-preview handler; IME retains first refusal.
//! No domain actions or player-window controls are invoked here.
use rune::{Chord, ChordKey, ChordMod, KeyEvent, KeyPlatform, Tx};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    Gm,
    Presenter,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Surface {
    None,
    #[allow(dead_code)] // palette integration remains a separate shell milestone
    LayoutSwitcher,
    #[allow(dead_code)]
    SearchPalette,
    Help,
    OtherModal,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    CloseGmTab,
    ReopenGmTab,
    GmBack,
    GmForward,
    ClosePresenterTab,
    ReopenPresenterTab,
    PresenterBack,
    PresenterForward,
    Search,
    LayoutSwitcher,
    ToggleMode,
    Save,
    Undo,
    Redo,
    Help,
    CancelDock,
    PalettePrevious,
    PaletteNext,
    PaletteChoose,
    CloseSurface,
}
/// Features actually integrated by the caller. Help never advertises
/// planned mode/history/palette commands before the adapter wires them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Capabilities {
    pub gm_tabs: bool,
    pub gm_navigation: bool,
    pub presenter_tabs: bool,
    pub presenter_reopen: bool,
    pub presenter_navigation: bool,
    pub search_palette: bool,
    pub layout_switcher: bool,
    pub mode_toggle: bool,
    pub save: bool,
    pub saved_history: bool,
    pub help: bool,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Available {
    pub focused_tab: bool,
    pub reopen: bool,
    pub back: bool,
    pub forward: bool,
    pub undo: bool,
    pub redo: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Context {
    pub mode: Mode,
    pub surface: Surface,
    pub features: Capabilities,
    pub available: Available,
    pub campaign_ready: bool,
    /// Any working UI draft that navigation/saved history could disturb.
    pub dirty: bool,
    pub blocked: bool,
    pub dragging: bool,
    pub text_focused: bool,
    pub composing: bool,
    pub repeat: bool,
    /// AltGr must never be confused with a platform Ctrl+Alt shortcut.
    pub alt_graph: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Route {
    /// Leave input to its existing focused editor/modal/native route.
    Pass,
    /// Recognized but unavailable shell chord outside editors. The adapter
    /// may consume it without doing anything (e.g. Ctrl+W must not close the
    /// main GM window when the focused tab is unavailable or a draft is held).
    Suppressed,
    Dispatch(Action),
}
#[derive(Clone, Copy)]
struct Binding {
    chord: Chord,
    action: Action,
    description: &'static str,
}
const fn key(k: ChordKey) -> Chord {
    Chord::new(k)
}
const fn primary(c: char) -> Chord {
    key(ChordKey::Char(c)).with(ChordMod::Primary)
}
const fn shift(c: Chord) -> Chord {
    c.with(ChordMod::Shift)
}
const fn alt(c: Chord) -> Chord {
    c.with(ChordMod::Alt)
}
fn bindings(platform: KeyPlatform, mode: Mode, features: Capabilities) -> Vec<Binding> {
    let mut rows = Vec::with_capacity(10);
    let mut add = |chord, action, description| {
        rows.push(Binding {
            chord,
            action,
            description,
        })
    };
    let (back, forward) = if platform == KeyPlatform::Mac {
        (primary('['), primary(']'))
    } else {
        (alt(key(ChordKey::Left)), alt(key(ChordKey::Right)))
    };
    match mode {
        Mode::Gm => {
            if features.gm_tabs {
                add(
                    primary('w'),
                    Action::CloseGmTab,
                    "Close the focused GM tab (never the main window)",
                );
                add(
                    shift(primary('t')),
                    Action::ReopenGmTab,
                    "Reopen the most recently closed GM tab",
                );
            }
            if features.gm_navigation {
                add(back, Action::GmBack, "GM visit history: Back");
                add(forward, Action::GmForward, "GM visit history: Forward");
            }
            if features.search_palette {
                add(primary('k'), Action::Search, "Open global search");
            }
            if features.layout_switcher {
                add(
                    shift(primary('l')),
                    Action::LayoutSwitcher,
                    "Open the named-layout switcher",
                );
            }
            if features.saved_history {
                add(
                    primary('z'),
                    Action::Undo,
                    "Undo a campaign edit (outside editors)",
                );
                add(
                    shift(primary('z')),
                    Action::Redo,
                    "Redo a campaign edit (outside editors)",
                );
                if platform != KeyPlatform::Mac {
                    add(
                        primary('y'),
                        Action::Redo,
                        "Redo a campaign edit (outside editors)",
                    );
                }
            }
        }
        Mode::Presenter => {
            if features.presenter_tabs {
                add(
                    primary('w'),
                    Action::ClosePresenterTab,
                    "Close the focused Presenter tab",
                );
            }
            if features.presenter_reopen {
                add(
                    shift(primary('t')),
                    Action::ReopenPresenterTab,
                    "Reopen the most recently closed Presenter tab",
                );
            }
            if features.presenter_navigation {
                add(back, Action::PresenterBack, "Presenter view history: Back");
                add(
                    forward,
                    Action::PresenterForward,
                    "Presenter view history: Forward",
                );
            }
        }
    }
    if features.save {
        add(
            primary('s'),
            Action::Save,
            "Save campaign (outside text editors; ordinary Save guards apply)",
        );
    }
    if features.mode_toggle {
        add(
            alt(primary('p')),
            Action::ToggleMode,
            "Switch GM / Presenter workspace without starting or stopping output",
        );
    }
    if features.help {
        add(
            key(ChordKey::Function(1)),
            Action::Help,
            "Show implemented keyboard help",
        );
    }
    rows
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct HelpRow {
    pub keys: String,
    pub description: &'static str,
}
pub(crate) fn help(platform: KeyPlatform, mode: Mode, features: Capabilities) -> Vec<HelpRow> {
    let mut rows: Vec<_> = bindings(platform, mode, features)
        .into_iter()
        .map(|b| HelpRow {
            keys: rune::Keybind::new(&b.chord.to_string()).label_on(platform),
            description: b.description,
        })
        .collect();
    if mode == Mode::Gm && (features.search_palette || features.layout_switcher) {
        rows.extend([
            HelpRow {
                keys: "Up / Down".into(),
                description: "In the open search/layout selector: change highlighted result",
            },
            HelpRow {
                keys: "Enter".into(),
                description: "In the open search/layout selector: choose highlighted result",
            },
            HelpRow {
                keys: "Escape".into(),
                description: "Close the open search/layout selector",
            },
        ]);
    }
    rows
}
fn available(c: &Context, action: Action) -> bool {
    if action == Action::Help {
        return true;
    }
    if !c.campaign_ready {
        return false;
    }
    match action {
        Action::CloseGmTab | Action::ClosePresenterTab => c.available.focused_tab,
        Action::ReopenGmTab | Action::ReopenPresenterTab => c.available.reopen,
        Action::GmBack | Action::PresenterBack => c.available.back,
        Action::GmForward | Action::PresenterForward => c.available.forward,
        Action::Undo => c.available.undo,
        Action::Redo => c.available.redo,
        Action::Search | Action::LayoutSwitcher | Action::ToggleMode | Action::Save => true,
        _ => false,
    }
}
fn route_with(platform: KeyPlatform, c: Context, matches: impl Fn(Chord) -> bool) -> Route {
    // Modal/surface-specific routing is separate. Never allow global Ctrl+W,
    // navigation or undo behind a confirmation or active input composition.
    if c.surface != Surface::None || c.text_focused || c.composing || c.alt_graph {
        // On macOS an unclaimed Cmd+W reaches Rune's standard Window > Close
        // fallback, which closes the real GM window. Never let an editor or
        // confirmation's declined tab-close chord escalate to window close.
        // Text/IME handling still has first refusal before this late route.
        return if platform == KeyPlatform::Mac && matches(primary('w')) {
            Route::Suppressed
        } else {
            Route::Pass
        };
    }
    // A drag can be canceled locally even while a pending host operation has
    // made other controls inert. No mutation or host call results.
    if c.dragging && matches(key(ChordKey::Escape)) && !c.repeat {
        return Route::Dispatch(Action::CancelDock);
    }
    let Some(binding) = bindings(platform, c.mode, c.features)
        .into_iter()
        .find(|b| matches(b.chord))
    else {
        // Reserved even before a mode's close-tab route is integrated:
        // Ctrl/Cmd+W never means closing the main window.
        return if matches(primary('w')) {
            Route::Suppressed
        } else {
            Route::Pass
        };
    };
    let draft_guarded_action = matches!(
        binding.action,
        Action::CloseGmTab
            | Action::ReopenGmTab
            | Action::GmBack
            | Action::GmForward
            | Action::ToggleMode
            | Action::Save
    );
    if c.blocked
        || c.dirty && !draft_guarded_action
        || c.dragging
        || c.repeat
        || !available(&c, binding.action)
    {
        return Route::Suppressed;
    }
    Route::Dispatch(binding.action)
}
#[cfg(test)]
pub(crate) fn route(event: &KeyEvent, platform: KeyPlatform, c: Context) -> Route {
    route_with(platform, c, |chord| chord.matches_on(event, platform))
}
/// Production adapter uses Rune's actual focused editable field and key
/// modifier state; normal on_key runs after focused editor handling as well.
pub(crate) fn route_tx(event: &KeyEvent, tx: &Tx, mut c: Context) -> Route {
    c.text_focused |= tx.text_focused();
    c.repeat |= tx.key_repeat();
    c.alt_graph |= tx.key_modifier_state().alt_graph();
    let platform = KeyPlatform::current();
    route_with(platform, c, |chord| chord.matches_tx(event, tx))
}
/// Guard a declined key in local Settings, help or palette routes. Native
/// Window > Close clicks and remapped equivalents arrive as the same logical
/// Cmd+W. The GM window's title-bar close and Cmd+Q keep their own lifecycle
/// callbacks; this only prevents the reserved tab chord's native fallback.
pub(crate) fn reserved_close_tx(event: &KeyEvent, tx: &Tx) -> bool {
    KeyPlatform::current() == KeyPlatform::Mac && primary('w').matches_tx(event, tx)
}
/// Local surface keyboard behavior; must only be called from the currently
/// open scope's own handler, not a global capture that steals edit keys.
pub(crate) fn route_surface(event: &KeyEvent, c: Context) -> Route {
    if c.composing || c.alt_graph || matches!(c.surface, Surface::None | Surface::OtherModal) {
        return Route::Pass;
    }
    if key(ChordKey::Escape).matches(event) && !c.repeat {
        return Route::Dispatch(Action::CloseSurface);
    }
    if !matches!(c.surface, Surface::LayoutSwitcher | Surface::SearchPalette) {
        return Route::Pass;
    }
    if key(ChordKey::Up).matches(event) {
        return Route::Dispatch(Action::PalettePrevious);
    }
    if key(ChordKey::Down).matches(event) {
        return Route::Dispatch(Action::PaletteNext);
    }
    if key(ChordKey::Enter).matches(event) {
        return if c.blocked || c.dirty || c.dragging || c.repeat {
            Route::Suppressed
        } else {
            Route::Dispatch(Action::PaletteChoose)
        };
    }
    Route::Pass
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Key, Mods};
    fn features() -> Capabilities {
        Capabilities {
            gm_tabs: true,
            gm_navigation: true,
            presenter_tabs: true,
            presenter_reopen: true,
            presenter_navigation: true,
            search_palette: true,
            layout_switcher: true,
            mode_toggle: true,
            save: true,
            saved_history: true,
            help: true,
        }
    }
    fn context() -> Context {
        Context {
            mode: Mode::Gm,
            surface: Surface::None,
            features: features(),
            available: Available {
                focused_tab: true,
                reopen: true,
                back: true,
                forward: true,
                undo: true,
                redo: true,
            },
            campaign_ready: true,
            dirty: false,
            blocked: false,
            dragging: false,
            text_focused: false,
            composing: false,
            repeat: false,
            alt_graph: false,
        }
    }
    fn command(c: char, shift: bool, alt: bool, _mac: bool) -> KeyEvent {
        KeyEvent {
            key: Key::Command(c),
            mods: Mods {
                cmd: true,
                // Bare primary is Rune's platform-independent scripted
                // modifier; real physical flags are covered below.
                shift,
                alt,
                ..Default::default()
            },
        }
    }
    fn bare(key: Key) -> KeyEvent {
        KeyEvent {
            key,
            mods: Mods::default(),
        }
    }
    #[test]
    fn gm_linux_and_mac_routes_exactly_and_never_quit() {
        let c = context();
        for (event, expected) in [
            (command('w', false, false, false), Action::CloseGmTab),
            (command('t', true, false, false), Action::ReopenGmTab),
            (command('k', false, false, false), Action::Search),
            (command('l', true, false, false), Action::LayoutSwitcher),
            (command('z', false, false, false), Action::Undo),
            (command('z', true, false, false), Action::Redo),
            (command('y', false, false, false), Action::Redo),
            (command('p', false, true, false), Action::ToggleMode),
        ] {
            assert_eq!(
                route(&event, KeyPlatform::Linux, c),
                Route::Dispatch(expected)
            );
        }
        for (k, action) in [(Key::Left, Action::GmBack), (Key::Right, Action::GmForward)] {
            assert_eq!(
                route(
                    &KeyEvent {
                        key: k,
                        mods: Mods {
                            alt: true,
                            ..Default::default()
                        }
                    },
                    KeyPlatform::Linux,
                    c
                ),
                Route::Dispatch(action)
            );
        }
        for (k, action) in [('[', Action::GmBack), (']', Action::GmForward)] {
            assert_eq!(
                route(&command(k, false, false, true), KeyPlatform::Mac, c),
                Route::Dispatch(action)
            );
        }
        let native = KeyPlatform::current();
        let native_mods = Mods {
            cmd: true,
            ctrl: native != KeyPlatform::Mac,
            logo: native == KeyPlatform::Mac,
            ..Default::default()
        };
        assert_eq!(
            route(
                &KeyEvent {
                    key: Key::Command('w'),
                    mods: native_mods
                },
                native,
                c
            ),
            Route::Dispatch(Action::CloseGmTab)
        );
        assert_eq!(
            route(&command('q', false, false, false), KeyPlatform::Linux, c),
            Route::Pass
        );
        assert_eq!(
            route(&command('w', true, false, false), KeyPlatform::Linux, c),
            Route::Pass
        );
        assert_eq!(
            route(
                &command('w', false, false, false),
                KeyPlatform::Linux,
                Context {
                    available: Available::default(),
                    ..c
                }
            ),
            Route::Suppressed
        );
    }
    #[test]
    fn editable_focus_ime_modal_altgr_and_dirty_drag_busy_repeat_suppress_global() {
        let c = context();
        let event = command('w', false, false, false);
        for ctx in [
            Context {
                text_focused: true,
                ..c
            },
            Context {
                composing: true,
                ..c
            },
            Context {
                surface: Surface::OtherModal,
                ..c
            },
            Context {
                surface: Surface::LayoutSwitcher,
                ..c
            },
            Context {
                alt_graph: true,
                ..c
            },
        ] {
            assert_eq!(route(&event, KeyPlatform::Linux, ctx), Route::Pass);
        }
        for ctx in [
            Context { blocked: true, ..c },
            Context {
                dragging: true,
                ..c
            },
            Context { repeat: true, ..c },
            Context {
                campaign_ready: false,
                ..c
            },
        ] {
            assert_eq!(route(&event, KeyPlatform::Linux, ctx), Route::Suppressed);
        }
        assert_eq!(
            route(&event, KeyPlatform::Linux, Context { dirty: true, ..c }),
            Route::Dispatch(Action::CloseGmTab)
        );
        let drag = Context {
            dragging: true,
            ..c
        };
        assert_eq!(
            route(&bare(Key::Escape), KeyPlatform::Linux, drag),
            Route::Dispatch(Action::CancelDock)
        );
        assert_eq!(
            route(
                &bare(Key::Escape),
                KeyPlatform::Linux,
                Context {
                    text_focused: true,
                    ..drag
                }
            ),
            Route::Pass
        );
        for k in ['z', 'y', 'k'] {
            assert_eq!(
                route(
                    &command(k, false, false, false),
                    KeyPlatform::Linux,
                    Context {
                        text_focused: true,
                        ..c
                    }
                ),
                Route::Pass
            )
        }
    }
    #[test]
    fn save_routes_only_one_explicit_guarded_action_outside_text_editors() {
        let c = context();
        for platform in [KeyPlatform::Linux, KeyPlatform::Mac] {
            let event = command('s', false, false, platform == KeyPlatform::Mac);
            assert_eq!(route(&event, platform, c), Route::Dispatch(Action::Save));
            assert_eq!(
                route(&event, platform, Context { dirty: true, ..c }),
                Route::Dispatch(Action::Save)
            );
            for ctx in [
                Context { blocked: true, ..c },
                Context {
                    dragging: true,
                    ..c
                },
                Context { repeat: true, ..c },
                Context {
                    campaign_ready: false,
                    ..c
                },
            ] {
                assert_eq!(route(&event, platform, ctx), Route::Suppressed);
            }
            for ctx in [
                Context {
                    text_focused: true,
                    ..c
                },
                Context {
                    composing: true,
                    ..c
                },
                Context {
                    surface: Surface::OtherModal,
                    ..c
                },
                Context {
                    alt_graph: true,
                    ..c
                },
                Context {
                    features: Capabilities {
                        save: false,
                        ..c.features
                    },
                    ..c
                },
            ] {
                assert_eq!(route(&event, platform, ctx), Route::Pass);
            }
            assert_eq!(
                route(&command('s', true, false, false), platform, c),
                Route::Pass
            );
            assert_eq!(
                route(&command('s', false, true, false), platform, c),
                Route::Pass
            );
            assert_eq!(
                route(
                    &event,
                    platform,
                    Context {
                        mode: Mode::Presenter,
                        ..c
                    }
                ),
                Route::Dispatch(Action::Save)
            );
            assert!(
                help(platform, Mode::Gm, c.features)
                    .iter()
                    .any(|row| { row.description.starts_with("Save campaign") })
            );
        }
    }

    #[test]
    fn mac_tab_close_cannot_fall_through_to_native_window_close() {
        let c = context();
        let close = command('w', false, false, true);
        for ctx in [
            Context {
                text_focused: true,
                ..c
            },
            Context {
                composing: true,
                ..c
            },
            Context {
                surface: Surface::OtherModal,
                ..c
            },
            Context {
                surface: Surface::Help,
                ..c
            },
            Context {
                surface: Surface::SearchPalette,
                ..c
            },
            Context { repeat: true, ..c },
            Context { blocked: true, ..c },
            Context {
                campaign_ready: false,
                ..c
            },
        ] {
            assert_eq!(route(&close, KeyPlatform::Mac, ctx), Route::Suppressed);
            for key in ['q', 'm', 'z'] {
                assert_eq!(
                    route(
                        &command(key, false, false, true),
                        KeyPlatform::Mac,
                        Context {
                            text_focused: true,
                            ..ctx
                        }
                    ),
                    Route::Pass
                );
            }
        }
        assert_eq!(
            route(&close, KeyPlatform::Mac, Context { dirty: true, ..c }),
            Route::Dispatch(Action::CloseGmTab)
        );
        assert_eq!(
            route(&command('q', false, false, true), KeyPlatform::Mac, c),
            Route::Pass
        );
    }

    #[test]
    fn presenter_routes_distinct_actions_no_gm_history_and_help_matches_capability() {
        let c = Context {
            mode: Mode::Presenter,
            ..context()
        };
        assert_eq!(
            route(&command('w', false, false, false), KeyPlatform::Linux, c),
            Route::Dispatch(Action::ClosePresenterTab)
        );
        assert_eq!(
            route(&command('t', true, false, false), KeyPlatform::Linux, c),
            Route::Dispatch(Action::ReopenPresenterTab)
        );
        assert_eq!(
            route(&command('z', false, false, false), KeyPlatform::Linux, c),
            Route::Pass
        );
        let no_nav = Context {
            features: Capabilities {
                presenter_reopen: false,
                presenter_navigation: false,
                ..c.features
            },
            ..c
        };
        assert_eq!(
            route(
                &command('t', true, false, false),
                KeyPlatform::Linux,
                no_nav
            ),
            Route::Pass
        );
        let rows = help(KeyPlatform::Linux, Mode::Presenter, no_nav.features);
        assert!(
            !rows
                .iter()
                .any(|r| r.description.contains("history") || r.description.contains("Reopen"))
        );
        assert!(
            rows.iter()
                .any(|r| r.description.contains("without starting or stopping"))
        );
        assert!(help(KeyPlatform::Linux, Mode::Gm, Capabilities::default()).is_empty());
    }
    #[test]
    fn local_surface_arrows_enter_escape_are_explicit_and_ime_safe() {
        let c = Context {
            surface: Surface::LayoutSwitcher,
            text_focused: true,
            ..context()
        };
        assert_eq!(
            route_surface(&bare(Key::Up), c),
            Route::Dispatch(Action::PalettePrevious)
        );
        assert_eq!(
            route_surface(&bare(Key::Down), c),
            Route::Dispatch(Action::PaletteNext)
        );
        assert_eq!(
            route_surface(&bare(Key::Enter), c),
            Route::Dispatch(Action::PaletteChoose)
        );
        assert_eq!(
            route_surface(&bare(Key::Escape), c),
            Route::Dispatch(Action::CloseSurface)
        );
        assert_eq!(
            route_surface(
                &bare(Key::Enter),
                Context {
                    composing: true,
                    ..c
                }
            ),
            Route::Pass
        );
        assert_eq!(
            route_surface(
                &bare(Key::Escape),
                Context {
                    composing: true,
                    ..c
                }
            ),
            Route::Pass
        );
        assert_eq!(
            route_surface(&bare(Key::Enter), Context { dirty: true, ..c }),
            Route::Suppressed
        );
        assert_eq!(
            route_surface(&command('w', false, false, false), c),
            Route::Pass
        );
    }
}
