//! Global hotkeys: they work while a game or Discord has focus.
//!
//! Each sound can have a shortcut, plus one for "Parar tudo". Shortcuts are
//! registered with Windows (`RegisterHotKey` through tauri-plugin-global-shortcut),
//! so the key press is taken by SoundPad and not passed to the game. That is why bare
//! letters and digits are refused: they would stop working everywhere else.

use std::collections::HashMap;
use std::str::FromStr;

use tauri::{AppHandle, Runtime};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut};

/// What a shortcut does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Sound(String),
    StopAll,
}

/// Key used in error maps for the "Parar tudo" shortcut.
pub const STOP_ALL: &str = "stopAll";

/// Parses and checks a shortcut typed by the capture box ("Ctrl+Alt+Shift+1", "F13").
pub fn parse(accelerator: &str) -> Result<Shortcut, String> {
    let shortcut =
        Shortcut::from_str(accelerator).map_err(|_| format!("atalho inválido: {accelerator}"))?;
    let has_modifier = shortcut
        .mods
        .intersects(Modifiers::CONTROL | Modifiers::ALT | Modifiers::SHIFT | Modifiers::SUPER);
    if !has_modifier && !is_function_key(shortcut.key) && !is_numpad(shortcut.key) {
        return Err("use Ctrl, Alt ou Shift junto com essa tecla, ou uma tecla de F1 a F24".into());
    }
    if shortcut.mods == Modifiers::SHIFT && !is_function_key(shortcut.key) {
        return Err("Shift sozinho com essa tecla atrapalha a digitação: junte Ctrl ou Alt".into());
    }
    Ok(shortcut)
}

fn is_function_key(code: Code) -> bool {
    use Code::*;
    matches!(
        code,
        F1 | F2
            | F3
            | F4
            | F5
            | F6
            | F7
            | F8
            | F9
            | F10
            | F11
            | F12
            | F13
            | F14
            | F15
            | F16
            | F17
            | F18
            | F19
            | F20
            | F21
            | F22
            | F23
            | F24
    )
}

fn is_numpad(code: Code) -> bool {
    format!("{code:?}").starts_with("Numpad")
}

/// The shortcuts to register, and an error for every one that can't be.
#[derive(Debug, Default)]
pub struct Plan {
    pub bindings: Vec<(Shortcut, Action)>,
    /// Keyed by sound id, or `STOP_ALL`.
    pub errors: HashMap<String, String>,
}

/// Works out the bindings: invalid shortcuts and duplicates get an error instead of
/// being registered. "Parar tudo" wins a tie, then sounds in grid order.
pub fn plan<'a>(
    stop_all: Option<&str>,
    sounds: impl IntoIterator<Item = (&'a str, &'a str, Option<&'a str>)>,
) -> Plan {
    let mut plan = Plan::default();
    let mut owner: HashMap<u32, String> = HashMap::new();

    let mut add =
        |plan: &mut Plan, key: String, label: String, accel: &str, action: Action| match parse(
            accel,
        ) {
            Ok(shortcut) => {
                if let Some(other) = owner.get(&shortcut.id()) {
                    plan.errors
                        .insert(key, format!("{accel} já é usado por \"{other}\""));
                } else {
                    owner.insert(shortcut.id(), label);
                    plan.bindings.push((shortcut, action));
                }
            }
            Err(e) => {
                plan.errors.insert(key, e);
            }
        };

    if let Some(accel) = stop_all {
        add(
            &mut plan,
            STOP_ALL.into(),
            "Parar tudo".into(),
            accel,
            Action::StopAll,
        );
    }
    for (id, name, hotkey) in sounds {
        if let Some(accel) = hotkey {
            add(
                &mut plan,
                id.into(),
                name.into(),
                accel,
                Action::Sound(id.into()),
            );
        }
    }
    plan
}

/// Replaces every registered shortcut with `plan`. Returns the actions by shortcut id
/// for the press handler, and adds an error for shortcuts Windows refused (usually
/// because another program already uses them).
pub fn apply<R: Runtime>(app: &AppHandle<R>, plan: &mut Plan) -> HashMap<u32, Action> {
    let gs = app.global_shortcut();
    if let Err(e) = gs.unregister_all() {
        log::warn!("could not unregister shortcuts: {e}");
    }
    let mut actions = HashMap::new();
    for (shortcut, action) in &plan.bindings {
        match gs.register(*shortcut) {
            Ok(()) => {
                actions.insert(shortcut.id(), action.clone());
            }
            Err(e) => {
                log::warn!("could not register {shortcut}: {e}");
                let key = match action {
                    Action::Sound(id) => id.clone(),
                    Action::StopAll => STOP_ALL.into(),
                };
                plan.errors.insert(
                    key,
                    "outro programa já usa esse atalho; escolha outro".into(),
                );
            }
        }
    }
    actions
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_combos_and_f_keys() {
        assert!(parse("Ctrl+Alt+Shift+1").is_ok());
        assert!(parse("Ctrl+Alt+Shift+Digit1").is_ok());
        assert!(parse("F13").is_ok());
        assert!(parse("F24").is_ok());
        assert!(parse("Alt+KeyQ").is_ok());
        assert!(parse("Numpad5").is_ok());
        assert_eq!(
            parse("Ctrl+Alt+Shift+1").unwrap().id(),
            parse("shift+control+alt+Digit1").unwrap().id(),
            "same keys, same shortcut"
        );
    }

    #[test]
    fn refuses_keys_that_would_break_typing() {
        assert!(parse("A").is_err());
        assert!(parse("1").is_err());
        assert!(parse("Space").is_err());
        assert!(parse("Shift+A").is_err());
        assert!(parse("Escape").is_err());
        assert!(parse("NotAKey").is_err());
    }

    #[test]
    fn duplicates_get_an_error_and_stop_all_wins() {
        let sounds = [
            ("a", "Aplauso", Some("F13")),
            ("b", "Bruh", Some("F13")),
            ("c", "Coin", Some("Ctrl+Alt+Shift+0")),
            ("d", "Drum", None),
            ("e", "Erro", Some("E")),
        ];
        let plan = plan(Some("Ctrl+Alt+Shift+0"), sounds);
        assert_eq!(plan.bindings.len(), 2);
        assert_eq!(plan.bindings[0].1, Action::StopAll);
        assert_eq!(plan.bindings[1].1, Action::Sound("a".into()));
        assert!(plan.errors["b"].contains("Aplauso"));
        assert!(plan.errors["c"].contains("Parar tudo"));
        assert!(plan.errors.contains_key("e"));
        assert!(!plan.errors.contains_key("d"));
    }
}
