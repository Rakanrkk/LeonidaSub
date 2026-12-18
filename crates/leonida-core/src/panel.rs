use crate::controls::{Action, Chord};
use crate::i18n::{Locale, Message as M};
use crate::{ChannelDisplayMode as Mode, LeonidaConfig, NativeSubtitleSize as Size};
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
    Scale,
    Outline,
    Opacity,
    Distance,
    Count,
    Lines,
    Binding(Action),
    Reset,
}

use Item::*;

const TABS: [M; 3] = [M::Channels, M::Style, M::Keys];
const PAGES: [&[Item]; 3] = [
    &[Enabled, Interface, Language, Music, Radio, Npc, Police],
    &[Font, Scale, Outline, Opacity, Distance, Count, Lines],
    &[
        Binding(Action::Panel),
        Binding(Action::Toggle),
        Binding(Action::Bilingual),
        Binding(Action::Language),
        Binding(Action::Preview),
        Binding(Action::Reload),
        Binding(Action::Dump),
        Reset,
    ],
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    None,
    Changed,
    Preview,
    Reload,
    Dump,
}

#[derive(Debug, Default)]
pub struct Settings {
    pub open: bool,
    page: usize,
    row: usize,
    capturing: bool,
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
    pub tabs: [&'static str; 3],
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

fn reset(cfg: &mut LeonidaConfig) {
    let defaults = LeonidaConfig::default();
    cfg.general.enabled = defaults.general.enabled;
    cfg.general.language = defaults.general.language;
    cfg.general.ui_language = defaults.general.ui_language;
    cfg.music.display = defaults.music.display;
    cfg.radio.display = defaults.radio.display;
    cfg.npc.display = defaults.npc.display;
    cfg.police.display = defaults.police.display;
    cfg.npc.native_subtitle_size = defaults.npc.native_subtitle_size;
    cfg.render.ui_scale = defaults.render.ui_scale;
    cfg.render.outline = defaults.render.outline;
    cfg.render.opacity = defaults.render.opacity;
    cfg.npc.max_distance_m = defaults.npc.max_distance_m;
    cfg.npc.max_simultaneous = defaults.npc.max_simultaneous;
    cfg.music.max_visible_lines = defaults.music.max_visible_lines;
    cfg.hotkeys = defaults.hotkeys;
}

impl Settings {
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
        if self.capturing {
            if key.vk == 0xbd && key.mods == 0 {
                self.capturing = false;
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
                (0x23, 0) => {
                    self.page = next(&TABS, &TABS[self.page], true);
                    self.row = 0;
                }
                (0x21, 0) => self.row = (self.row + len - 1) % len,
                (0x22, 0) => self.row = (self.row + 1) % len,
                (0xbd | 0xbb, 0) => match self.item() {
                    Binding(_) if key.vk == 0xbb => self.capturing = true,
                    Reset if key.vk == 0xbb => {
                        reset(cfg);
                        self.notice = Some(M::Loaded);
                        return Event::Changed;
                    }
                    Binding(_) | Reset => (),
                    item => {
                        item.adjust(cfg, installed, key.vk == 0xbb);
                        return Event::Changed;
                    }
                },
                _ => return self.shortcut(key, cfg, installed),
            }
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
            hints.push(("−", t(M::Cancel)));
        } else {
            hints.push(("End", t(M::Page)));
            hints.push(("PgUp / PgDn", t(M::Move)));
            hints.push(if self.page == 2 {
                ("=", t(M::Assign))
            } else {
                ("− / =", t(M::Change))
            });
        }
        PanelView {
            close_key: cfg.hotkeys.chord(Action::Panel).label(),
            tabs: TABS.map(t),
            page: self.page,
            rows,
            selected: self.row,
            capturing: self.capturing,
            notice: self.notice.map(|id| (t(id), id != M::Loaded)),
            hints,
        }
    }
}

impl Item {
    fn adjust(self, cfg: &mut LeonidaConfig, installed: &[String], forward: bool) {
        let step = if forward { 1.0 } else { -1.0 };
        let increment = |n: usize, limit| n.saturating_add_signed(step as isize).clamp(1, limit);
        let mode = |current: &mut Mode| {
            let values = [
                Mode::Off,
                Mode::TargetOnly,
                Mode::Bilingual,
                Mode::SourceOnly,
            ];
            *current = values[next(&values, current, forward)];
        };
        match self {
            Enabled => cfg.general.enabled = !cfg.general.enabled,
            Interface => {
                let locales = ["auto", "en", "zh-Hans"];
                cfg.general.ui_language =
                    locales[next(&locales, &cfg.general.ui_language.as_str(), forward)].into();
            }
            Language => advance_language(cfg, installed, forward),
            Music => mode(&mut cfg.music.display),
            Radio => mode(&mut cfg.radio.display),
            Npc => mode(&mut cfg.npc.display),
            Police => mode(&mut cfg.police.display),
            Font => {
                let sizes = [Size::Small, Size::Medium, Size::Large];
                cfg.npc.native_subtitle_size =
                    sizes[next(&sizes, &cfg.npc.native_subtitle_size, forward)];
            }
            Scale => {
                cfg.render.ui_scale =
                    ((cfg.render.ui_scale * 10.0).round() + step).clamp(5.0, 25.0) / 10.0
            }
            Outline => cfg.render.outline = !cfg.render.outline,
            Opacity => {
                cfg.render.opacity =
                    ((cfg.render.opacity * 10.0).round() + step).clamp(0.0, 10.0) / 10.0
            }
            Distance => cfg.npc.max_distance_m = (cfg.npc.max_distance_m + step).max(0.0),
            Count => cfg.npc.max_simultaneous = increment(cfg.npc.max_simultaneous, 4),
            Lines => cfg.music.max_visible_lines = increment(cfg.music.max_visible_lines, 9),
            Binding(_) | Reset => (),
        }
    }

    fn row(self, cfg: &LeonidaConfig, locale: Locale, channels: &BTreeMap<&str, String>) -> Row {
        let t = |id| locale.text(id);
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
                match cfg.general.ui_language.as_str() {
                    "auto" => t(M::Auto),
                    "zh-Hans" => "简体中文",
                    _ => "English",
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
            Outline => (M::Outline, toggle(cfg.render.outline)),
            Opacity => (M::Opacity, format!("{:.0}%", cfg.render.opacity * 100.0)),
            Distance => (M::Distance, format!("{} m", cfg.npc.max_distance_m)),
            Count => (M::Count, cfg.npc.max_simultaneous.to_string()),
            Lines => (M::Lines, cfg.music.max_visible_lines.to_string()),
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
