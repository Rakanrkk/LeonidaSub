use crate::config::{AutoUpdateMode, RenderBackend};
use crate::controls::{Action, Chord};
use crate::i18n::{Locale, Message as M};
use crate::{
    ChannelDisplayMode as Mode, LeonidaConfig, NativeSubtitleSize as Size, OverlayAnchor,
    PoliceCaptionTrigger,
};
use std::collections::BTreeMap;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Item {
    Enabled,
    Interface,
    Language,
    Music,
    Radio,
    Npc,
    Police,
    Font,
    FollowSize,
    Scale,
    NpcScale,
    Outline,
    Opacity,
    Lines,
    SongInfo,
    Caption,
    Trigger,
    Board,
    Banner,
    KeepIntel,
    Anchor,
    EventTime,
    IntelTime,
    Backend,
    HideUnfocused,
    Sight,
    Distance,
    FadeDistance,
    Count,
    RequireAlt,
    Probe,
    ExportDiag,
    AutoUpdate,
    CheckUpdate,
    GamepadPanel,
    Binding(Action),
    Reset,
    EditLayout,
    RadioX,
    RadioY,
    RadioWidth,
    MusicX,
    MusicY,
    MusicWidth,
    MusicFont,
    MusicBackground,
    CaptionX,
    CaptionY,
    CaptionWidth,
    Restore(Layout),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layout {
    Radio,
    Music,
    Caption,
    All,
}

use Item::*;

const TABS: [M; 6] = [
    M::Channels,
    M::Style,
    M::Dispatch,
    M::Advanced,
    M::Keys,
    M::Layout,
];
const PAGES: [&[Item]; TABS.len()] = [
    &[Enabled, Interface, Language, Music, Radio, Npc, Police],
    &[
        Font, FollowSize, Scale, NpcScale, Outline, Opacity, Lines, SongInfo,
    ],
    &[
        Caption,
        Trigger,
        Board,
        Banner,
        KeepIntel,
        Anchor,
        EventTime,
        IntelTime,
        CaptionX,
        CaptionY,
        CaptionWidth,
        Restore(Layout::Caption),
    ],
    &[
        Backend,
        HideUnfocused,
        Sight,
        Distance,
        FadeDistance,
        Count,
        RequireAlt,
        Probe,
        ExportDiag,
        AutoUpdate,
        CheckUpdate,
    ],
    &[
        Binding(Action::Panel),
        GamepadPanel,
        Binding(Action::Toggle),
        Binding(Action::Bilingual),
        Binding(Action::Language),
        Binding(Action::Preview),
        Binding(Action::Reload),
        Binding(Action::Dump),
        Reset,
    ],
    &[
        EditLayout,
        RadioX,
        RadioY,
        RadioWidth,
        Restore(Layout::Radio),
        MusicX,
        MusicY,
        MusicWidth,
        MusicFont,
        MusicBackground,
        Restore(Layout::Music),
        Restore(Layout::All),
    ],
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    None,
    Changed,
    Preview,
    EditLayout,
    Reload,
    Dump,
    ExportDiag,
    CheckUpdate,
}

#[derive(Debug, Default)]
pub struct Settings {
    pub open: bool,
    page: usize,
    row: usize,
    capturing: bool,
    using_pad: bool,
    notice: Option<M>,
}

#[derive(Debug, Clone, Hash)]
pub struct Row {
    pub label: &'static str,
    pub language: String,
    pub value: String,
    pub switch: Option<bool>,
}

#[derive(Debug, Clone, Hash)]
pub struct PanelView {
    pub close_key: String,
    pub tabs: [&'static str; TABS.len()],
    pub page: usize,
    pub rows: Vec<Row>,
    pub selected: usize,
    pub capturing: bool,
    pub notice: Option<(&'static str, bool)>,
    pub hints: Vec<(&'static str, &'static str)>,
}

fn next<T: PartialEq>(values: &[T], current: &T, forward: bool) -> usize {
    let Some(index) = values.iter().position(|x| x == current) else {
        return 0;
    };
    (index + if forward { 1 } else { values.len() - 1 }) % values.len()
}

fn cycle<T: Copy + PartialEq>(current: &mut T, values: &[T], forward: bool) {
    *current = values[next(values, current, forward)];
}

fn advance_language(cfg: &mut LeonidaConfig, installed: &[String], forward: bool) {
    if !installed.is_empty() {
        let current = &mut cfg.general.language;
        *current = installed[next(installed, current, forward)].clone();
    }
}

fn cycle_bilingual(config: &mut LeonidaConfig) {
    for mode in [
        &mut config.npc.display,
        &mut config.radio.display,
        &mut config.police.display,
    ] {
        *mode = match *mode {
            Mode::TargetOnly => Mode::Bilingual,
            Mode::Bilingual => Mode::TargetOnly,
            other => other,
        };
    }
}

fn restore_layout(cfg: &mut LeonidaConfig, layout: Layout) {
    if matches!(layout, Layout::Music | Layout::All) {
        let defaults = crate::config::MusicLyricsConfig::default();
        cfg.music.offset_x = defaults.offset_x;
        cfg.music.offset_y = defaults.offset_y;
        cfg.music.width_px = defaults.width_px;
        cfg.music.font_scale = defaults.font_scale;
        cfg.music.background_opacity = defaults.background_opacity;
    }
    if matches!(layout, Layout::Radio | Layout::All) {
        let defaults = crate::config::RadioCaptionConfig::default();
        cfg.radio.offset_x = defaults.offset_x;
        cfg.radio.offset_y = defaults.offset_y;
        cfg.radio.max_width_px = defaults.max_width_px;
    }
    if matches!(layout, Layout::Caption | Layout::All) {
        let defaults = crate::config::PoliceLayoutConfig::default();
        cfg.police.caption_offset_x = defaults.caption_offset_x;
        cfg.police.caption_offset_y = defaults.caption_offset_y;
        cfg.police.caption_max_width_px = defaults.caption_max_width_px;
    }
}

fn reset(cfg: &mut LeonidaConfig) {
    let defaults = LeonidaConfig::default();
    restore_layout(cfg, Layout::All);
    cfg.general.enabled = defaults.general.enabled;
    cfg.general.language = defaults.general.language;
    cfg.general.ui_language = defaults.general.ui_language;
    cfg.general.hide_when_unfocused = defaults.general.hide_when_unfocused;
    cfg.general.probe_mode = defaults.general.probe_mode;
    cfg.general.auto_update = defaults.general.auto_update;
    cfg.music.display = defaults.music.display;
    cfg.music.show_header_card = defaults.music.show_header_card;
    cfg.radio.display = defaults.radio.display;
    cfg.npc.display = defaults.npc.display;
    cfg.police.display = defaults.police.display;
    cfg.police.show_caption = defaults.police.show_caption;
    cfg.police.caption_trigger = defaults.police.caption_trigger;
    cfg.police.show_status_card = defaults.police.show_status_card;
    cfg.police.show_major_event_banner = defaults.police.show_major_event_banner;
    cfg.police.keep_intel_until_clear = defaults.police.keep_intel_until_clear;
    cfg.police.anchor = defaults.police.anchor;
    cfg.police.major_event_duration_sec = defaults.police.major_event_duration_sec;
    cfg.police.fact_expire_sec = defaults.police.fact_expire_sec;
    cfg.npc.native_subtitle_size = defaults.npc.native_subtitle_size;
    cfg.npc.follow_native_subtitle_size = defaults.npc.follow_native_subtitle_size;
    cfg.npc.scale_multiplier = defaults.npc.scale_multiplier;
    cfg.npc.require_line_of_sight = defaults.npc.require_line_of_sight;
    cfg.npc.fade_start_distance_m = defaults.npc.fade_start_distance_m;
    cfg.render.backend = defaults.render.backend;
    cfg.render.ui_scale = defaults.render.ui_scale;
    cfg.render.outline = defaults.render.outline;
    cfg.render.opacity = defaults.render.opacity;
    cfg.npc.max_distance_m = defaults.npc.max_distance_m;
    cfg.npc.max_simultaneous = defaults.npc.max_simultaneous;
    cfg.music.max_visible_lines = defaults.music.max_visible_lines;
    cfg.hotkeys = defaults.hotkeys;
}

const VK_GAMEPAD_A: u32 = 0xc3;
const VK_GAMEPAD_B: u32 = 0xc4;
const VK_GAMEPAD_LEFT_SHOULDER: u32 = 0xc7;
const VK_GAMEPAD_RIGHT_SHOULDER: u32 = 0xc8;
const VK_GAMEPAD_DPAD_UP: u32 = 0xcb;
const VK_GAMEPAD_DPAD_DOWN: u32 = 0xcc;
const VK_GAMEPAD_DPAD_LEFT: u32 = 0xcd;
const VK_GAMEPAD_DPAD_RIGHT: u32 = 0xce;

fn is_gamepad_nav(vk: u32) -> bool {
    matches!(
        vk,
        VK_GAMEPAD_A
            | VK_GAMEPAD_B
            | VK_GAMEPAD_LEFT_SHOULDER
            | VK_GAMEPAD_RIGHT_SHOULDER
            | VK_GAMEPAD_DPAD_UP
            | VK_GAMEPAD_DPAD_DOWN
            | VK_GAMEPAD_DPAD_LEFT
            | VK_GAMEPAD_DPAD_RIGHT
    )
}

impl Settings {
    pub fn toggle_by_pad(&mut self) {
        if self.open {
            self.dismiss();
        } else {
            self.open = true;
            self.using_pad = true;
        }
    }

    pub fn dismiss(&mut self) {
        *self = Self::default();
    }

    pub fn save_failed(&mut self) {
        self.notice = Some(M::SaveError);
    }

    fn item(&self) -> Item {
        PAGES[self.page][self.row]
    }

    pub fn input(&mut self, key: Chord, cfg: &mut LeonidaConfig, installed: &[String]) -> Event {
        self.notice = None;
        self.using_pad = is_gamepad_nav(key.vk);
        if self.capturing {
            if (key.vk == 0xbd || key.vk == VK_GAMEPAD_B) && key.mods == 0 {
                self.capturing = false;
                return Event::None;
            }
            if is_gamepad_nav(key.vk) {
                return Event::None;
            }
            if let Binding(action) = self.item() {
                let key = if key.vk == 0xbb && key.mods == 0 {
                    Chord { vk: 0, mods: 0 }
                } else {
                    key
                };
                if cfg.hotkeys.bind(action, key) {
                    self.capturing = false;
                    return Event::Changed;
                }
                self.notice = Some(M::Conflict);
            }
            return Event::None;
        }
        if self.open {
            let len = PAGES[self.page].len();
            match (key.vk, key.mods) {
                (0x23 | VK_GAMEPAD_RIGHT_SHOULDER, 0) => {
                    self.page = next(&TABS, &TABS[self.page], true);
                    self.row = 0;
                }
                (VK_GAMEPAD_LEFT_SHOULDER, 0) => {
                    self.page = next(&TABS, &TABS[self.page], false);
                    self.row = 0;
                }
                (VK_GAMEPAD_B, 0) => self.dismiss(),
                (0x21 | VK_GAMEPAD_DPAD_UP, 0) => self.row = (self.row + len - 1) % len,
                (0x22 | VK_GAMEPAD_DPAD_DOWN, 0) => self.row = (self.row + 1) % len,
                (0xbd | 0xbb | VK_GAMEPAD_DPAD_LEFT | VK_GAMEPAD_DPAD_RIGHT | VK_GAMEPAD_A, 0) => {
                    let forward = matches!(key.vk, 0xbb | VK_GAMEPAD_DPAD_RIGHT | VK_GAMEPAD_A);
                    match self.item() {
                        Binding(_) if forward => self.capturing = true,
                        EditLayout if forward => {
                            self.dismiss();
                            return Event::EditLayout;
                        }
                        Restore(layout) if forward => {
                            restore_layout(cfg, layout);
                            self.notice = Some(M::Loaded);
                            return Event::Changed;
                        }
                        ExportDiag if forward => {
                            self.notice = Some(M::DiagSaved);
                            return Event::ExportDiag;
                        }
                        CheckUpdate if forward => {
                            self.notice = Some(M::UpdateChecking);
                            return Event::CheckUpdate;
                        }
                        Reset if forward => {
                            reset(cfg);
                            self.notice = Some(M::Loaded);
                            return Event::Changed;
                        }
                        Binding(_) | ExportDiag | CheckUpdate | Reset | Restore(_) | EditLayout => {
                        }
                        RequireAlt => {
                            let mut keys = cfg.hotkeys.clone();
                            keys.require_alt = !keys.require_alt;
                            if keys.validate().is_err() {
                                self.notice = Some(M::Conflict);
                                return Event::None;
                            }
                            cfg.hotkeys = keys;
                            return Event::Changed;
                        }
                        item => {
                            item.adjust(cfg, installed, forward);
                            return Event::Changed;
                        }
                    }
                }
                _ => return self.shortcut(key, cfg, installed),
            }
            return Event::None;
        }
        if is_gamepad_nav(key.vk) {
            return Event::None;
        }
        self.shortcut(key, cfg, installed)
    }

    fn shortcut(&mut self, key: Chord, cfg: &mut LeonidaConfig, installed: &[String]) -> Event {
        match cfg.hotkeys.action(key) {
            Some(Action::Panel) => {
                if self.open {
                    self.dismiss()
                } else {
                    self.open = true;
                }
                return Event::None;
            }
            Some(Action::Toggle) => cfg.general.enabled = !cfg.general.enabled,
            Some(Action::Bilingual) => cycle_bilingual(cfg),
            Some(Action::Language) => advance_language(cfg, installed, true),
            Some(Action::Preview) => return Event::Preview,
            Some(Action::Reload) => return Event::Reload,
            Some(Action::Dump) => return Event::Dump,
            None => return Event::None,
        }
        Event::Changed
    }

    pub fn view(
        &self,
        cfg: &LeonidaConfig,
        system: &str,
        channels: &BTreeMap<&str, String>,
    ) -> PanelView {
        let locale = Locale::resolve(&cfg.general.ui_language, system);
        let t = |id| locale.text(id);
        let mut rows = Vec::new();
        for &item in PAGES[self.page] {
            let mut row = item.row(cfg, locale, channels);
            if rows.len() == self.row && self.capturing {
                row.value = t(M::Capture).into();
            }
            rows.push(row);
        }
        let mut hints = vec![];
        if self.capturing {
            if self.item() != Binding(Action::Panel) {
                hints.push(("=", t(M::Clear)));
            }
            hints.push((if self.using_pad { "B" } else { "−" }, t(M::Cancel)));
        } else {
            let (page, select, confirm, adjust) = if self.using_pad {
                ("LB / RB", "↑ / ↓", "A", "← / →")
            } else {
                ("End", "PgUp / PgDn", "=", "− / =")
            };
            hints.push((page, t(M::Page)));
            hints.push((select, t(M::Move)));
            hints.push(
                if matches!(
                    self.item(),
                    Binding(_) | Reset | Restore(_) | EditLayout | ExportDiag | CheckUpdate
                ) {
                    (confirm, t(M::Assign))
                } else {
                    (adjust, t(M::Change))
                },
            );
        }
        PanelView {
            close_key: if self.using_pad {
                "B".into()
            } else {
                cfg.hotkeys.chord(Action::Panel).label()
            },
            tabs: TABS.map(t),
            page: self.page,
            rows,
            selected: self.row,
            capturing: self.capturing,
            notice: self.notice.map(|id| {
                (
                    t(id),
                    !matches!(id, M::Loaded | M::DiagSaved | M::UpdateChecking),
                )
            }),
            hints,
        }
    }
}

impl Item {
    fn adjust(self, cfg: &mut LeonidaConfig, installed: &[String], forward: bool) {
        let step = if forward { 1.0 } else { -1.0 };
        let scale = |value: f32| ((value * 10.).round() + step).clamp(5., 25.) / 10.;
        let offset = |value: f32| ((value * 100.).round() + step).clamp(-100., 100.) / 100.;
        let width = |value: f32, min: f32| (value.max(min) + step * 20.).max(min);
        let increment = |n: usize, limit| n.saturating_add_signed(step as isize).clamp(1, limit);
        let mode = |current: &mut Mode| {
            let values = [
                Mode::Off,
                Mode::TargetOnly,
                Mode::Bilingual,
                Mode::SourceOnly,
            ];
            cycle(current, &values, forward);
        };
        match self {
            Enabled => cfg.general.enabled = !cfg.general.enabled,
            Interface => {
                let mut locales = Vec::with_capacity(Locale::ALL.len() + 1);
                locales.push("auto");
                for loc in Locale::ALL {
                    locales.push(loc.bcp47());
                }
                cfg.general.ui_language =
                    locales[next(&locales, &cfg.general.ui_language.as_str(), forward)].into();
            }
            Language => advance_language(cfg, installed, forward),
            Music => mode(&mut cfg.music.display),
            Radio => mode(&mut cfg.radio.display),
            Npc => mode(&mut cfg.npc.display),
            Police => mode(&mut cfg.police.display),
            Font => cycle(
                &mut cfg.npc.native_subtitle_size,
                &[Size::Small, Size::Medium, Size::Large],
                forward,
            ),
            FollowSize => {
                cfg.npc.follow_native_subtitle_size = !cfg.npc.follow_native_subtitle_size
            }
            Scale => cfg.render.ui_scale = scale(cfg.render.ui_scale),
            NpcScale => cfg.npc.scale_multiplier = scale(cfg.npc.scale_multiplier),
            Outline => cfg.render.outline = !cfg.render.outline,
            Opacity => {
                cfg.render.opacity =
                    ((cfg.render.opacity * 10.0).round() + step).clamp(0.0, 10.0) / 10.0
            }
            SongInfo => cfg.music.show_header_card = !cfg.music.show_header_card,
            RadioX => cfg.radio.offset_x = offset(cfg.radio.offset_x),
            RadioY => cfg.radio.offset_y = offset(cfg.radio.offset_y),
            RadioWidth => cfg.radio.max_width_px = width(cfg.radio.max_width_px, 160.),
            MusicX => cfg.music.offset_x = offset(cfg.music.offset_x).min(0.),
            MusicY => cfg.music.offset_y = offset(cfg.music.offset_y),
            MusicWidth => cfg.music.width_px = width(cfg.music.width_px, 280.),
            MusicFont => {
                cfg.music.font_scale =
                    ((cfg.music.font_scale * 20.).round() + step).clamp(10., 40.) / 20.
            }
            MusicBackground => {
                cfg.music.background_opacity =
                    ((cfg.music.background_opacity * 20.).round() + step).clamp(0., 20.) / 20.
            }
            CaptionX => cfg.police.caption_offset_x = offset(cfg.police.caption_offset_x),
            CaptionY => cfg.police.caption_offset_y = offset(cfg.police.caption_offset_y),
            CaptionWidth => {
                let current = cfg.police.caption_max_width_px;
                cfg.police.caption_max_width_px = if !forward && current > 0. && current <= 160. {
                    0.
                } else {
                    width(
                        if current > 0. {
                            current
                        } else {
                            cfg.radio.max_width_px
                        },
                        160.,
                    )
                };
            }
            Caption => cfg.police.show_caption = !cfg.police.show_caption,
            Trigger => {
                use PoliceCaptionTrigger::*;
                cycle(
                    &mut cfg.police.caption_trigger,
                    &[Auto, WantedOnly, Always],
                    forward,
                );
            }
            Board => cfg.police.show_status_card = !cfg.police.show_status_card,
            Banner => cfg.police.show_major_event_banner = !cfg.police.show_major_event_banner,
            KeepIntel => cfg.police.keep_intel_until_clear = !cfg.police.keep_intel_until_clear,
            Anchor => {
                use OverlayAnchor::*;
                cycle(
                    &mut cfg.police.anchor,
                    &[
                        TopLeft,
                        TopRight,
                        BottomLeft,
                        BottomRight,
                        AboveMinimap,
                        BelowWanted,
                    ],
                    forward,
                );
            }
            EventTime => {
                cfg.police.major_event_duration_sec =
                    (cfg.police.major_event_duration_sec + step * 0.5).max(0.)
            }
            IntelTime => cfg.police.fact_expire_sec = (cfg.police.fact_expire_sec + step).max(0.),
            Backend => {
                use RenderBackend::*;
                cycle(
                    &mut cfg.render.backend,
                    &[Auto, Dcomp, SingleSwapchain, Layered, Vicehook],
                    forward,
                );
            }
            HideUnfocused => cfg.general.hide_when_unfocused = !cfg.general.hide_when_unfocused,
            Sight => cfg.npc.require_line_of_sight = !cfg.npc.require_line_of_sight,
            Distance | FadeDistance => {
                if self == Distance {
                    cfg.npc.max_distance_m = (cfg.npc.max_distance_m + step).max(0.);
                } else {
                    cfg.npc.fade_start_distance_m += step;
                }
                cfg.npc.fade_start_distance_m = cfg
                    .npc
                    .fade_start_distance_m
                    .clamp(0., cfg.npc.max_distance_m);
            }
            Probe => cfg.general.probe_mode = !cfg.general.probe_mode,
            AutoUpdate => {
                use AutoUpdateMode::*;
                cycle(
                    &mut cfg.general.auto_update,
                    &[Auto, NotifyOnly, Off],
                    forward,
                );
            }
            Count => cfg.npc.max_simultaneous = increment(cfg.npc.max_simultaneous, 4),
            Lines => cfg.music.max_visible_lines = increment(cfg.music.max_visible_lines, 9),
            GamepadPanel => {
                use crate::controls::PANEL_PAD_PRESETS;
                cycle(&mut cfg.hotkeys.panel_pad_mask, &PANEL_PAD_PRESETS, forward);
            }
            Binding(_) | Reset | Restore(_) | EditLayout | RequireAlt | ExportDiag
            | CheckUpdate => (),
        }
    }

    fn row(self, cfg: &LeonidaConfig, locale: Locale, channels: &BTreeMap<&str, String>) -> Row {
        let t = |id| locale.text(id);
        let offset = |value: f32| format!("{:+.1}%", value * 100.);
        let width = |value: f32| format!("{value:.0} px");
        let mut language = String::new();
        let mut switch = None;
        let mut toggle = |on| {
            switch = Some(on);
            t(if on { M::On } else { M::Off }).to_owned()
        };
        let mut channel = |name: &str, mode| {
            language = channels.get(name).cloned().unwrap_or_else(|| "—".into());
            t(match mode {
                Mode::Off => M::Off,
                Mode::TargetOnly => M::Target,
                Mode::SourceOnly => M::Source,
                Mode::Bilingual => M::Dual,
            })
            .to_owned()
        };
        let (label, value) = match self {
            Enabled => (M::Toggle, toggle(cfg.general.enabled)),
            Interface => (
                M::Interface,
                if cfg.general.ui_language.eq_ignore_ascii_case("auto") {
                    t(M::Auto)
                } else {
                    Locale::resolve(&cfg.general.ui_language, "en").native_name()
                }
                .into(),
            ),
            Language => (
                M::Language,
                match cfg.general.language.as_str() {
                    "zh-Hans" => "简体中文",
                    "zh-Hant" => "繁體中文",
                    "en" => "English",
                    tag => tag,
                }
                .into(),
            ),
            Music => (M::Music, channel("music", cfg.music.display)),
            Radio => (M::Radio, channel("radio", cfg.radio.display)),
            Npc => (M::Npc, channel("npc", cfg.npc.display)),
            Police => (M::Police, channel("police", cfg.police.display)),
            Font => (
                M::Font,
                match cfg.npc.native_subtitle_size {
                    Size::Small => t(M::Small).into(),
                    Size::Medium => t(M::Medium).into(),
                    Size::Large => t(M::Large).into(),
                    Size::Custom(n) => format!("{n}%"),
                },
            ),
            Scale => (M::Scale, format!("{:.0}%", cfg.render.ui_scale * 100.0)),
            FollowSize => (M::FollowSize, toggle(cfg.npc.follow_native_subtitle_size)),
            NpcScale => (
                M::NpcScale,
                format!("{:.0}%", cfg.npc.scale_multiplier * 100.),
            ),
            Outline => (M::Outline, toggle(cfg.render.outline)),
            Opacity => (M::Opacity, format!("{:.0}%", cfg.render.opacity * 100.0)),
            Distance => (M::Distance, format!("{} m", cfg.npc.max_distance_m)),
            FadeDistance => (
                M::FadeDistance,
                format!("{} m", cfg.npc.fade_start_distance_m),
            ),
            Count => (M::Count, cfg.npc.max_simultaneous.to_string()),
            Lines => (M::Lines, cfg.music.max_visible_lines.to_string()),
            SongInfo => (M::SongInfo, toggle(cfg.music.show_header_card)),
            EditLayout => (M::Preview, t(M::DragPanels).into()),
            RadioX => (M::RadioX, offset(cfg.radio.offset_x)),
            RadioY => (M::RadioY, offset(cfg.radio.offset_y)),
            RadioWidth => (M::RadioWidth, width(cfg.radio.max_width_px)),
            MusicX => (M::MusicX, offset(cfg.music.offset_x)),
            MusicY => (M::MusicY, offset(cfg.music.offset_y)),
            MusicWidth => (M::MusicWidth, width(cfg.music.width_px)),
            MusicFont => (M::MusicFont, format!("{:.0}%", cfg.music.font_scale * 100.)),
            MusicBackground => (
                M::MusicBackground,
                format!("{:.0}%", cfg.music.background_opacity * 100.),
            ),
            CaptionX => (M::CaptionX, offset(cfg.police.caption_offset_x)),
            CaptionY => (M::CaptionY, offset(cfg.police.caption_offset_y)),
            CaptionWidth => (
                M::CaptionWidth,
                if cfg.police.caption_max_width_px == 0. {
                    t(M::FollowRadio).into()
                } else {
                    width(cfg.police.caption_max_width_px)
                },
            ),
            Restore(layout) => (
                match layout {
                    Layout::Radio => M::RestoreRadio,
                    Layout::Music => M::RestoreMusic,
                    Layout::Caption => M::RestoreCaption,
                    Layout::All => M::RestoreLayout,
                },
                "↺".into(),
            ),
            Caption => (M::Caption, toggle(cfg.police.show_caption)),
            Trigger => (
                M::Trigger,
                t(match cfg.police.caption_trigger {
                    PoliceCaptionTrigger::Auto => M::Automatic,
                    PoliceCaptionTrigger::WantedOnly => M::WantedOnly,
                    PoliceCaptionTrigger::Always => M::Always,
                })
                .into(),
            ),
            Board => (M::Board, toggle(cfg.police.show_status_card)),
            Banner => (M::Banner, toggle(cfg.police.show_major_event_banner)),
            KeepIntel => (M::KeepIntel, toggle(cfg.police.keep_intel_until_clear)),
            Anchor => (
                M::Anchor,
                t(match cfg.police.anchor {
                    OverlayAnchor::TopLeft => M::TopLeft,
                    OverlayAnchor::TopRight => M::TopRight,
                    OverlayAnchor::BottomLeft => M::BottomLeft,
                    OverlayAnchor::BottomRight => M::BottomRight,
                    OverlayAnchor::AboveMinimap => M::AboveMinimap,
                    OverlayAnchor::BelowWanted => M::BelowWanted,
                })
                .into(),
            ),
            EventTime => (
                M::EventTime,
                format!("{} s", cfg.police.major_event_duration_sec),
            ),
            IntelTime => (M::IntelTime, format!("{} s", cfg.police.fact_expire_sec)),
            Backend => (
                M::Backend,
                match cfg.render.backend {
                    RenderBackend::Auto => t(M::BackendAuto),
                    RenderBackend::Dcomp => "DirectComposition",
                    RenderBackend::SingleSwapchain => t(M::SingleSwapchain),
                    RenderBackend::Layered => t(M::Layered),
                    RenderBackend::Vicehook => t(M::BackendVicehook),
                }
                .into(),
            ),
            HideUnfocused => (M::HideUnfocused, toggle(cfg.general.hide_when_unfocused)),
            Sight => (M::Sight, toggle(cfg.npc.require_line_of_sight)),
            RequireAlt => (M::RequireAlt, toggle(cfg.hotkeys.require_alt)),
            Probe => (M::Probe, toggle(cfg.general.probe_mode)),
            ExportDiag => (M::ExportDiag, "↗".into()),
            AutoUpdate => (
                M::AutoUpdate,
                t(match cfg.general.auto_update {
                    AutoUpdateMode::Auto => M::AutoUpdateAuto,
                    AutoUpdateMode::NotifyOnly => M::AutoUpdateNotify,
                    AutoUpdateMode::Off => M::Off,
                })
                .into(),
            ),
            CheckUpdate => (M::CheckUpdate, "↗".into()),
            GamepadPanel => (
                M::GamepadPanel,
                if cfg.hotkeys.panel_pad_mask == 0 {
                    t(M::Off).into()
                } else {
                    crate::controls::format_pad_chord(cfg.hotkeys.panel_pad_mask)
                },
            ),
            Binding(action) => (
                match action {
                    Action::Panel => M::Panel,
                    Action::Toggle => M::Toggle,
                    Action::Bilingual => M::Bilingual,
                    Action::Language => M::Cycle,
                    Action::Preview => M::Preview,
                    Action::Reload => M::Reload,
                    Action::Dump => M::Dump,
                },
                cfg.hotkeys.chord(action).label(),
            ),
            Reset => (M::Reset, "↺".into()),
        };
        Row {
            label: t(label),
            value,
            language,
            switch,
        }
    }
}
