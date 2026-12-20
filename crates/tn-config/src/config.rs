//! User config schema. Mirrors the Windows Terminal model (see
//! docs/外部参考资料索引.md §7): nested `[font]`/`[appearance]`, profiles as data, and
//! key bindings split into an action table + a binding table.
//!
//! Every field is `#[serde(default)]` so a partial `config.toml` inherits the
//! built-in defaults field by field — change one color and keep the rest.

use serde::{Deserialize, Serialize};

use crate::color::Color;
use crate::quick_terminal::QuickTerminal;
use crate::theme::Backdrop;

/// The authoritative default `config.toml` (written on first run).
pub const DEFAULT_CONFIG_TOML: &str = include_str!("../../../config/config.toml");
pub const DEFAULT_SCROLLBACK_LINES: usize = 50_000;
pub const LEGACY_DEFAULT_SCROLLBACK_LINES: usize = 5_000;

/// Top-level configuration. Sections each default field-by-field.
#[derive(Clone, Debug, PartialEq, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub font: Font,
    pub appearance: Appearance,
    #[serde(default)]
    pub editor: Editor,
    #[serde(default)]
    pub quick_terminal: QuickTerminal,
    #[serde(default, deserialize_with = "deserialize_profiles")]
    pub profiles: Vec<Profile>,
    #[serde(default)]
    pub actions: Vec<Action>,
    #[serde(default)]
    pub keybindings: Vec<Keybinding>,
}

impl Config {
    /// Parse from TOML text.
    pub fn from_toml_str(s: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(s)
    }
}

/// Serialize `profiles` as one or more `[[profiles]]` TOML blocks — used to
/// **append** a saved connection to an existing `config.toml` (the in-app "save
/// as connection", A2) without rewriting (and thus losing the comments in) the
/// rest of the file. `None` fields are omitted by the TOML serializer, so a
/// minimal SSH profile emits just `name` / `kind` / `host` / `user`.
pub fn profiles_toml_fragment(profiles: &[Profile]) -> Result<String, toml::ser::Error> {
    #[derive(Serialize)]
    struct Fragment<'a> {
        profiles: &'a [Profile],
    }
    toml::to_string(&Fragment { profiles })
}

// 跳过旧版智能体配置，保留其他会话和用户设置。
fn deserialize_profiles<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<Profile>, D::Error> {
    Vec::<toml::Value>::deserialize(d)?
        .into_iter()
        .filter(|p| {
            p.get("kind").and_then(toml::Value::as_str) != Some("agent") && p.get("agent").is_none()
        })
        .map(|p| p.try_into().map_err(serde::de::Error::custom))
        .collect()
}

/// `[general]`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct General {
    /// Scrollback lines retained per session (the shell history you can wheel
    /// back through). Wired at `terminal_view`'s `Terminal::with_scrollback`. Grows
    /// lazily (memory scales with actual output, not the cap) and a backgrounded
    /// tab's grid is parked to disk (`swap_out_async`), so a generous default is
    /// affordable. This value *is* the bound (the engine retains exactly this many
    /// history lines); raise it in config for marathon runs.
    pub scrollback_lines: usize,
    /// Confirm before closing a session that is still running (not yet wired).
    pub confirm_close: bool,
}

impl Default for General {
    fn default() -> Self {
        Self {
            // 5k truncated long sessions (BUG: 历史「太长就看不到」). Lazy
            // allocation + disk-park of idle tabs make 50k affordable.
            scrollback_lines: DEFAULT_SCROLLBACK_LINES,
            confirm_close: true,
        }
    }
}

/// Editor animation level (`[editor] animations`). Drives the renderer's motion
/// policy; the actual effects (TnE-18) are separate. `subtle` is the default.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum EditorAnimations {
    /// No motion: the caret is an instant inverse block, no glide / settle.
    Off,
    /// Gentle, perf-gated typing feedback (caret glide, char settle).
    #[default]
    Subtle,
    /// All `subtle` effects without the conservative perf caps.
    Full,
}

/// The motion policy a renderer should actually apply this frame, after folding in
/// runtime conditions (OS reduced-motion, high render load). Anything other than
/// the user's plain setting collapses to [`EffectiveMotion::Instant`] so motion
/// never fights performance or accessibility — see [`Editor::effective_motion`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectiveMotion {
    /// Snap everything immediately (no animation). The TnE-12 baseline behavior.
    Instant,
    /// Apply the gentle, perf-capped effects.
    Subtle,
    /// Apply effects without the conservative caps.
    Full,
}

/// `[editor]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct Editor {
    /// Animation level for the editor / Quick Look renderer. Default `subtle`.
    pub animations: EditorAnimations,
}

impl Default for Editor {
    fn default() -> Self {
        Self {
            animations: EditorAnimations::default(),
        }
    }
}

impl Editor {
    /// Resolve the motion policy a renderer should apply, given runtime conditions.
    /// `off`, OS reduced-motion, or a high render load all force
    /// [`EffectiveMotion::Instant`] so the caret stays exact and input never lags
    /// (the renderer must behave exactly like TnE-12 in that case). Otherwise the
    /// user's `subtle` / `full` choice passes through.
    pub fn effective_motion(&self, reduced_motion: bool, high_load: bool) -> EffectiveMotion {
        if reduced_motion || high_load {
            return EffectiveMotion::Instant;
        }
        match self.animations {
            EditorAnimations::Off => EffectiveMotion::Instant,
            EditorAnimations::Subtle => EffectiveMotion::Subtle,
            EditorAnimations::Full => EffectiveMotion::Full,
        }
    }
}

/// `[font]`. `line_height` is a multiple of `size`.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Font {
    pub family: String,
    pub size: f32,
    pub line_height: f32,
    /// CJK / emoji fallback families (schema reserved; not yet applied).
    pub fallback: Vec<String>,
}

impl Default for Font {
    fn default() -> Self {
        Self {
            family: "JetBrainsMono Nerd Font".to_string(),
            size: 14.0,
            line_height: 1.3,
            fallback: Vec::new(),
        }
    }
}

impl Font {
    /// Pixel line height = `size * line_height`.
    pub fn line_height_px(&self) -> f32 {
        self.size * self.line_height
    }
}

/// `[appearance]`. Picks the active theme by name; `opacity`/`backdrop` override
/// the theme's window chrome when set (not yet applied).
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Appearance {
    pub theme: String,
    pub opacity: Option<f32>,
    pub backdrop: Option<Backdrop>,
    /// Flash the pane briefly when the terminal rings the bell (BEL / `\x07`).
    /// On by default — a quiet visual cue, no sound.
    pub visual_bell: bool,
    /// Also play the system beep on bell. Off by default (audible bells are
    /// widely disliked); opt in for parity with classic terminals.
    pub audio_bell: bool,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            theme: "Tn Dark".to_string(),
            opacity: None,
            backdrop: None,
            visual_bell: true,
            audio_bell: false,
        }
    }
}

/// What kind of session a [`Profile`] launches.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ProfileKind {
    #[default]
    Shell,
    Wsl,
    Ssh,
}

/// A session launcher entry (`[[profiles]]`). Consumed by the M4 command
/// palette; parsed and preserved now. Only `name` is required.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Profile {
    pub name: String,
    #[serde(default)]
    pub kind: ProfileKind,
    #[serde(default)]
    pub command: Option<String>,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub cwd: Option<String>,
    #[serde(default)]
    pub distro: Option<String>,
    #[serde(default)]
    pub host: Option<String>,
    #[serde(default)]
    pub user: Option<String>,
    #[serde(default)]
    pub accent: Option<Color>,
    #[serde(default)]
    pub glyph: Option<String>,
}

/// A named action (`[[actions]]`): `{ id, command }`. A command may carry args
/// in later revisions; for now it's the action name.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Action {
    pub id: String,
    pub command: String,
}

/// A key binding (`[[keybindings]]`): `{ keys, id }` referencing an action id.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Keybinding {
    pub keys: String,
    pub id: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_has_sane_font_and_theme() {
        let c = Config::default();
        assert_eq!(c.font.family, "JetBrainsMono Nerd Font");
        assert_eq!(c.font.size, 14.0);
        assert!((c.font.line_height_px() - 18.2).abs() < 1e-4);
        assert_eq!(c.appearance.theme, "Tn Dark");
        assert!(c.profiles.is_empty()); // defaults carry no profiles
    }

    #[test]
    fn bundled_default_config_parses() {
        let c = Config::from_toml_str(DEFAULT_CONFIG_TOML).expect("default config.toml parses");
        assert_eq!(c.font.family, "JetBrainsMono Nerd Font");
        assert_eq!(c.appearance.theme, "Tn Dark");
        // Template ships the default keybindings.
        assert!(c.keybindings.iter().any(|k| k.id == "new_tab"));
        assert_eq!(
            c.general.scrollback_lines, 50_000,
            "bundled first-run config must not freeze new installs at the old 5k history cap"
        );
        // Quick Terminal section parses and matches its documented defaults.
        assert!(c.quick_terminal.enabled);
        assert_eq!(c.quick_terminal.hotkey, "ctrl+alt+space");
        assert_eq!(c.quick_terminal.position, crate::QuickTermPosition::Top);
    }

    #[test]
    fn quick_terminal_defaults_when_section_absent() {
        // A config with no [quick_terminal] still gets the built-in defaults.
        let c = Config::from_toml_str("[font]\nsize = 16.0\n").expect("partial parses");
        assert_eq!(c.quick_terminal, crate::QuickTerminal::default());
        assert!(c.quick_terminal.enabled);
    }

    #[test]
    fn editor_animations_default_subtle_and_parse() {
        // Absent section → subtle.
        let c = Config::from_toml_str("[font]\nsize = 16.0\n").expect("partial parses");
        assert_eq!(c.editor.animations, EditorAnimations::Subtle);
        // Explicit values parse (lowercase).
        for (toml, want) in [
            ("off", EditorAnimations::Off),
            ("subtle", EditorAnimations::Subtle),
            ("full", EditorAnimations::Full),
        ] {
            let c = Config::from_toml_str(&format!("[editor]\nanimations = \"{toml}\"\n"))
                .expect("editor parses");
            assert_eq!(c.editor.animations, want);
        }
    }

    #[test]
    fn editor_effective_motion_degrades_for_off_reduced_and_load() {
        let subtle = Editor {
            animations: EditorAnimations::Subtle,
        };
        // Plain conditions pass the user's choice through.
        assert_eq!(
            subtle.effective_motion(false, false),
            EffectiveMotion::Subtle
        );
        // Reduced-motion or high load → instant, regardless of setting.
        assert_eq!(
            subtle.effective_motion(true, false),
            EffectiveMotion::Instant
        );
        assert_eq!(
            subtle.effective_motion(false, true),
            EffectiveMotion::Instant
        );

        let full = Editor {
            animations: EditorAnimations::Full,
        };
        assert_eq!(full.effective_motion(false, false), EffectiveMotion::Full);
        assert_eq!(full.effective_motion(false, true), EffectiveMotion::Instant);

        let off = Editor {
            animations: EditorAnimations::Off,
        };
        // Off is always instant — the TnE-12 baseline.
        assert_eq!(off.effective_motion(false, false), EffectiveMotion::Instant);
    }

    #[test]
    fn partial_config_inherits_defaults() {
        let c = Config::from_toml_str("[font]\nsize = 16.0\n").expect("partial parses");
        assert_eq!(c.font.size, 16.0); // overridden
        assert_eq!(c.font.family, "JetBrainsMono Nerd Font"); // inherited
        assert_eq!(c.appearance.theme, "Tn Dark"); // whole section inherited
    }

    #[test]
    fn bell_defaults_visual_on_audio_off_and_override() {
        // Default: quiet visual flash on, system beep off.
        let c = Config::default();
        assert!(c.appearance.visual_bell);
        assert!(!c.appearance.audio_bell);
        // Both are overridable from [appearance]; other fields inherit.
        let c = Config::from_toml_str("[appearance]\nvisual_bell = false\naudio_bell = true\n")
            .expect("appearance bell keys parse");
        assert!(!c.appearance.visual_bell);
        assert!(c.appearance.audio_bell);
        assert_eq!(c.appearance.theme, "Tn Dark"); // inherited
    }

    #[test]
    fn ssh_profile_fragment_roundtrips() {
        // A2: a saved SSH connection serialized to a `[[profiles]]` block must
        // parse back identically — incl. a CJK name, a `host:port`, and an accent.
        let p = Profile {
            name: "我的服务器".into(),
            kind: ProfileKind::Ssh,
            command: None,
            args: Vec::new(),
            cwd: None,
            distro: None,
            host: Some("ex.com:2222".into()),
            user: Some("ubuntu".into()),
            accent: Some(Color::new(0x7A, 0xA2, 0xF7)),
            glyph: None,
        };
        let frag = profiles_toml_fragment(std::slice::from_ref(&p)).expect("serializes");
        assert!(frag.contains("[[profiles]]"));
        let parsed = Config::from_toml_str(&frag).expect("fragment is valid toml");
        let q = &parsed.profiles[0];
        assert_eq!(q.name, "我的服务器");
        assert_eq!(q.kind, ProfileKind::Ssh);
        assert_eq!(q.host.as_deref(), Some("ex.com:2222"));
        assert_eq!(q.user.as_deref(), Some("ubuntu"));
        assert_eq!(q.accent, Some(Color::new(0x7A, 0xA2, 0xF7)));
    }

    #[test]
    fn unknown_keys_are_ignored() {
        let c = Config::from_toml_str("[font]\nfamily = \"JetBrains Mono\"\nweird = 3\n")
            .expect("unknown keys tolerated");
        assert_eq!(c.font.family, "JetBrains Mono");
    }

    #[test]
    fn legacy_profiles_do_not_replace_user_settings() {
        let cfg = Config::from_toml_str(
            r#"
[font]
size = 21.0
[[agents]]
id = "old"
[[profiles]]
name = "old"
kind = "agent"
command = "old"
[[profiles]]
name = "remote"
kind = "ssh"
host = "example.org"
"#,
        )
        .unwrap();
        assert_eq!(cfg.font.size, 21.0);
        assert_eq!(cfg.profiles.len(), 1);
        assert_eq!(cfg.profiles[0].kind, ProfileKind::Ssh);
    }
}
