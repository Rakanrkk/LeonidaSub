//! Tactical status and priority events. Radio speech is drawn in the dialogue area.
mod paint;
use crate::hdr::DisplayColorInfo;
use crate::overhead::select_overhead_lines as select_caption_lines;
use crate::text::{TextAlign, TextEngine};
use anyhow::Result;
use leonida_core::config::{ChannelDisplayMode, OverlayAnchor, PoliceLayoutConfig};
use leonida_core::i18n::{Locale, Message};
use leonida_core::snapshot::{ClothingSnapshot, PoliceHudState, PoliceVisualState};
use leonida_core::{HudSnapshot, LeonidaConfig};
use paint::Painter;
use std::hash::{Hash, Hasher};
use windows::Win32::Graphics::Direct2D::ID2D1DeviceContext;
use windows::Win32::Graphics::DirectWrite::{IDWriteTextFormat, IDWriteTextLayout};

#[derive(Hash, Debug, Eq, PartialEq)]
struct ReportTimes {
    header: Option<u32>,
    historical: bool,
    separate_motion: bool,
    place: Option<u32>,
    motion: Option<u32>,
    tracker: Option<u32>,
}

impl ReportTimes {
    fn new(state: &PoliceHudState, cfg: &PoliceLayoutConfig) -> Self {
        let sighting = state.has_sighting();
        let quiet = state.report_age_sec >= cfg.status_idle_timeout_sec;
        let historical = if sighting {
            state.visual_age_sec >= cfg.fact_expire_sec.min(cfg.status_idle_timeout_sec)
        } else {
            quiet
        };
        let header = if sighting {
            Some(state.visual_age_sec)
        } else if quiet
            && (!state.suspects.is_empty()
                || state.suspects_count_label.is_some()
                || !state.threat_tags.is_empty())
        {
            Some(state.report_age_sec)
        } else {
            None
        };
        let detail = |visible: bool, age: f32| {
            (visible && age >= 5.0 && header.is_none_or(|h| (h - age).abs() >= 1.0))
                .then(|| display_seconds(age))
        };
        let has_place = present(&state.location_text);
        let has_motion = present(&state.mobility_text);
        let separate_motion = has_place
            && has_motion
            && (state.mobility_age_sec - state.location_age_sec).abs() >= 1.0;
        Self {
            header: header.map(display_seconds),
            historical: header.is_some() && historical,
            separate_motion,
            place: detail(has_place, state.location_age_sec),
            motion: detail(
                has_motion && (!has_place || separate_motion),
                state.mobility_age_sec,
            ),
            tracker: detail(present(&state.tracker_text), state.tracker_age_sec),
        }
    }
}

fn present(field: &Option<String>) -> bool {
    field.as_deref().is_some_and(|s| !s.trim().is_empty())
}

fn display_seconds(age: f32) -> u32 {
    let seconds = age as u32;
    if seconds < 60 {
        seconds
    } else {
        seconds / 60 * 60
    }
}

pub(crate) struct PoliceView<'a> {
    state: &'a PoliceHudState,
    locale: Locale,
    anchor: OverlayAnchor,
    times: ReportTimes,
    card_alpha: f32,
    event_alpha: f32,
    caption_alpha: f32,
    caption: (&'a str, Option<&'a str>),
}

impl<'a> PoliceView<'a> {
    pub(crate) fn from_hud(snap: &'a HudSnapshot, cfg: &LeonidaConfig) -> Self {
        let locale = Locale::resolve(&cfg.general.ui_language, "en");
        let mut view = Self::new_with_locale(&snap.police, &cfg.police, cfg.render.opacity, locale);
        if crate::lyrics::panel_visible(&snap.lyrics, &cfg.music, cfg.render.opacity) {
            view.anchor = match view.anchor {
                OverlayAnchor::TopRight | OverlayAnchor::BelowWanted => OverlayAnchor::TopLeft,
                OverlayAnchor::BottomRight => OverlayAnchor::BottomLeft,
                a => a,
            };
        }
        view
    }
    #[cfg(test)]
    pub(crate) fn new(state: &'a PoliceHudState, cfg: &PoliceLayoutConfig, opacity: f32) -> Self {
        Self::new_with_locale(state, cfg, opacity, Locale::ZhHans)
    }

    pub(crate) fn new_with_locale(
        state: &'a PoliceHudState,
        cfg: &PoliceLayoutConfig,
        opacity: f32,
        locale: Locale,
    ) -> Self {
        let enabled = state.visible && cfg.display != ChannelDisplayMode::Off;
        let alpha = |show: bool, a: f32| {
            let value = (a * opacity.clamp(0.0, 1.0)).clamp(0.0, 1.0);
            if enabled && show && value > 0.01 {
                value
            } else {
                0.0
            }
        };
        let caption = select_caption_lines(
            &state.caption_source,
            &state.caption_translated,
            cfg.display,
        );
        Self {
            state,
            locale,
            anchor: cfg.anchor,
            times: ReportTimes::new(state, cfg),
            card_alpha: alpha(
                cfg.show_status_card && state.has_dispatch_facts(),
                state.card_alpha,
            ),
            event_alpha: alpha(
                cfg.show_major_event_banner
                    && state.major_event.visible
                    && (!state.major_event.title.trim().is_empty()
                        || !state.major_event.detail.trim().is_empty()),
                state.major_event.alpha,
            ),
            caption_alpha: alpha(
                cfg.show_caption && state.caption_visible && !caption.0.is_empty(),
                state.caption_alpha,
            ),
            caption,
        }
    }

    pub(crate) fn locale(&self) -> Locale {
        self.locale
    }

    pub(crate) fn anchor(&self) -> OverlayAnchor {
        self.anchor
    }

    pub(crate) fn visible(&self) -> bool {
        self.card_alpha > 0.0 || self.event_alpha > 0.0 || self.caption_alpha > 0.0
    }

    pub(crate) fn speech(&self) -> ((&'a str, Option<&'a str>), f32) {
        (self.caption, self.caption_alpha)
    }

    pub(crate) fn layers(&self) -> (bool, bool, bool) {
        (
            self.card_alpha > 0.0,
            self.event_alpha > 0.0,
            self.caption_alpha > 0.0,
        )
    }

    pub(crate) fn pulsing(&self) -> bool {
        self.card_alpha > 0.0
            && !self.times.historical
            && self.state.visual_state == PoliceVisualState::VisualLost
    }
}

impl Hash for PoliceView<'_> {
    fn hash<H: Hasher>(&self, h: &mut H) {
        let state = self.state;
        self.locale.hash(h);
        if self.card_alpha > 0.0 || self.event_alpha > 0.0 {
            (self.anchor as u8).hash(h);
        }
        self.card_alpha.to_bits().hash(h);
        self.event_alpha.to_bits().hash(h);
        self.caption_alpha.to_bits().hash(h);
        if self.caption_alpha > 0.0 {
            self.caption.hash(h);
        }
        if self.event_alpha > 0.0 {
            state.major_event.title.hash(h);
            state.major_event.detail.hash(h);
        }
        if self.card_alpha > 0.0 {
            if state.has_sighting() {
                (state.visual_state as u8).hash(h);
                state.visual_headline.hash(h);
            }
            self.times.hash(h);
            state.location_text.hash(h);
            state.mobility_text.hash(h);
            state.tracker_text.hash(h);
            state.threat_tags.hash(h);
            state.suspects_count_label.hash(h);
            for suspect in &state.suspects {
                suspect.label.hash(h);
                suspect.appearance.hash(h);
                for item in clothing_items(&suspect.clothing) {
                    item.hash(h);
                }
            }
            for dep in &state.deployments {
                dep.unit_label.hash(h);
                dep.stage_label.hash(h);
                dep.direction.hash(h);
                dep.is_urgent.hash(h);
                display_seconds(dep.age_sec).hash(h);
                (dep.remaining_sec > 0.0).hash(h);
            }
        }
    }
}

const TEXT: u32 = 0xffffff;
const BODY: u32 = 0xf1f2f4;
const SUBTLE: u32 = 0xc9cbd3;
const TEAL: u32 = 0x98d8cc;
const AMBER: u32 = 0xffcf68;
const CORAL: u32 = 0xff8588;
const BASE: u32 = 0x090b11;
const WIDTH: f32 = 372.0;
const PAD: f32 = 16.0;
const CONTENT: f32 = 42.0;
const GAP: f32 = 8.0;
const FIELD_SEPARATOR: &str = " · ";

#[derive(Clone, Copy)]
enum Icon {
    Signal(f32),
    Pin,
    Motion,
    Clock,
    Track,
    Person,
    Unit,
    Warning,
}

enum Element {
    Text(IDWriteTextLayout, u32),
    Icon(Icon, u32),
    Divider(f32),
    Tag(f32, f32),
    Swatch(u32),
}

struct Item {
    x: f32,
    y: f32,
    element: Element,
}

struct Panel {
    background: u32,
    alpha: f32,
    width: f32,
    height: f32,
    items: Vec<Item>,
}

struct Label {
    layout: IDWriteTextLayout,
    width: f32,
    height: f32,
    lines: u32,
}

struct Fonts<'a> {
    text: &'a TextEngine,
    heading: IDWriteTextFormat,
    body: IDWriteTextFormat,
    meta: IDWriteTextFormat,
}

impl<'a> Fonts<'a> {
    fn new(text: &'a TextEngine, locale: Locale) -> Result<Self> {
        let bcp47 = locale.bcp47();
        let ui = |size, weight| {
            text.create_format_for_locale(
                text.ui_family(),
                size,
                weight,
                false,
                TextAlign::Left,
                true,
                false,
                bcp47,
            )
        };
        Ok(Self {
            text,
            heading: ui(17.0, TextEngine::weight_semibold())?,
            body: ui(15.0, TextEngine::weight_medium())?,
            meta: ui(13.5, TextEngine::weight_normal())?,
        })
    }

    fn label(&self, value: &str, format: &IDWriteTextFormat, width: f32) -> Result<Label> {
        let layout = self.text.create_layout(value, format, width, f32::MAX)?;
        let mut metrics = Default::default();
        unsafe {
            layout.GetMetrics(&mut metrics)?;
        }
        Ok(Label {
            layout,
            width: metrics.widthIncludingTrailingWhitespace.max(metrics.width),
            height: metrics.height,
            lines: metrics.lineCount,
        })
    }

    fn report(&self, value: &str, width: f32) -> Result<Label> {
        let natural = self.label(value, &self.body, width)?;
        // Replacing a separator can also pull a trailing third line back onto the second.
        if !matches!(natural.lines, 2 | 3) || value.contains(['\r', '\n']) {
            return Ok(natural);
        }
        let mut best = natural;
        let mut available = width;
        for (split, separator) in value.match_indices(FIELD_SEPARATOR) {
            let pair = format!("{}\n{}", &value[..split], &value[split + separator.len()..]);
            let candidate = self.label(&pair, &self.body, width)?;
            if candidate.lines == 2
                && candidate.height <= best.height
                && candidate.width <= available
            {
                available = candidate.width;
                best = candidate;
            }
        }
        Ok(best)
    }
}

impl Panel {
    fn new(background: u32, alpha: f32, width: f32) -> Self {
        Self {
            background,
            alpha,
            width,
            height: 0.0,
            items: Vec::new(),
        }
    }

    fn item(&mut self, x: f32, y: f32, element: Element) {
        self.items.push(Item { x, y, element });
    }

    fn label(&mut self, label: Label, x: f32, center_y: f32, rgb: u32) {
        self.item(
            x,
            center_y - label.height * 0.5,
            Element::Text(label.layout, rgb),
        );
    }

    fn divider(&mut self) {
        if self.items.is_empty() {
            return;
        }
        self.height += 8.0;
        self.item(PAD, self.height, Element::Divider(self.width - 2.0 * PAD));
        self.height += 9.0;
    }

    fn row(
        &mut self,
        fonts: &Fonts,
        icon: Icon,
        value: &str,
        suffix: Option<(&str, u32)>,
    ) -> Result<()> {
        let right = self.width - PAD;
        let width = right - CONTENT;
        let meta = suffix
            .map(|(s, rgb)| fonts.label(s, &fonts.meta, width * 0.45).map(|l| (l, rgb)))
            .transpose()?;
        let free = width - meta.as_ref().map_or(0.0, |(l, _)| l.width + 12.0);
        let label = fonts.report(value, free)?;
        let h = label
            .height
            .max(meta.as_ref().map_or(0.0, |(l, _)| l.height))
            .max(21.0);
        let cy = self.height + h * 0.5;
        self.item(23.0, cy, Element::Icon(icon, SUBTLE));
        self.label(label, CONTENT, cy, BODY);
        if let Some((l, rgb)) = meta {
            let x = right - l.width;
            self.label(l, x, cy, rgb);
        }
        self.height += h;
        Ok(())
    }

    fn report_row(
        &mut self,
        fonts: &Fonts,
        locale: Locale,
        icon: Icon,
        value: &str,
        age: Option<u32>,
    ) -> Result<()> {
        let suffix = age.map(|s| age_text(s, locale));
        self.row(fonts, icon, value, suffix.as_deref().map(|s| (s, SUBTLE)))
    }

    fn tags(&mut self, fonts: &Fonts, tags: &[String]) -> Result<()> {
        let mut x = CONTENT;
        let mut row_h = 0.0f32;
        let end = self.width - PAD;
        for tag in tags.iter().map(|t| t.trim()).filter(|t| !t.is_empty()) {
            let label = fonts.label(tag, &fonts.meta, end - CONTENT - 16.0)?;
            let w = label.width.ceil() + 16.0;
            let h = label.height + 3.0;
            if x > CONTENT && x + w > end {
                x = CONTENT;
                self.height += row_h + 4.0;
                row_h = 0.0;
            }
            self.item(x, self.height, Element::Tag(w, h));
            self.label(label, x + 8.0, self.height + h * 0.5, 0xffb8b6);
            row_h = row_h.max(h);
            x += w + 6.0;
        }
        self.height += row_h;
        Ok(())
    }

    fn clothing(&mut self, fonts: &Fonts, clothing: &ClothingSnapshot) -> Result<()> {
        let mut x = CONTENT;
        let mut row_h = 0.0f32;
        let end = self.width - PAD;
        for (item, rgb) in clothing_items(clothing) {
            let swatch = if rgb.is_some() { 17.0 } else { 0.0 };
            let label = fonts.label(item, &fonts.meta, end - CONTENT - swatch)?;
            if x > CONTENT && x + swatch + label.width > end {
                x = CONTENT;
                self.height += row_h + 3.0;
                row_h = 0.0;
            }
            let h = label.height.max(16.0);
            if let Some(color) = rgb {
                self.item(x, self.height + (h - 11.0) * 0.5, Element::Swatch(color));
            }
            let start = x + swatch;
            x = start + label.width + 16.0;
            self.label(label, start, self.height + h * 0.5, SUBTLE);
            row_h = row_h.max(h);
        }
        self.height += row_h;
        Ok(())
    }
}

fn join_fields<'a>(fields: impl IntoIterator<Item = Option<&'a str>>) -> String {
    fields
        .into_iter()
        .flatten()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(FIELD_SEPARATOR)
}

fn status_panel(view: &PoliceView, fonts: &Fonts, width: f32, elapsed: f32) -> Result<Panel> {
    let state = view.state;
    let times = &view.times;
    let mobility = state.mobility_text.as_deref();
    let location = join_fields([
        state.location_text.as_deref(),
        mobility.filter(|_| !times.separate_motion),
    ]);
    let tracker = state.tracker_text.as_deref().unwrap_or_default().trim();
    let count = state
        .suspects_count_label
        .as_deref()
        .unwrap_or_default()
        .trim();
    let details = !location.is_empty() || !tracker.is_empty() || !state.threat_tags.is_empty();
    let people = !state.suspects.is_empty() || !count.is_empty();
    let compact = !details && !people && state.deployments.is_empty();
    let mut panel = Panel::new(BASE, view.card_alpha, width);
    panel.height = 10.0;
    if let Some(seconds) = times.header {
        let available = width - CONTENT - PAD;
        let age = fonts.label(
            &age_text(seconds, view.locale),
            &fonts.meta,
            available * 0.43,
        )?;
        let age_w = age.width + 18.0;
        let headline = if state.has_sighting() {
            status_headline(state, view.locale)
        } else {
            last_report_label(view.locale)
        };
        let title = fonts.label(headline, &fonts.heading, available - age_w)?;
        if compact {
            panel.width = (CONTENT + title.width + age_w + PAD).ceil().min(width);
        }
        let (icon, color) = if times.historical {
            (Icon::Clock, SUBTLE)
        } else if view.pulsing() {
            (
                Icon::Signal(0.78 + 0.22 * (elapsed * std::f32::consts::TAU).cos()),
                AMBER,
            )
        } else if state.visual_state == PoliceVisualState::VisualConfirmed {
            (Icon::Signal(1.0), CORAL)
        } else {
            (Icon::Signal(1.0), AMBER)
        };
        let header_h = title.height.max(age.height).max(22.0);
        let cy = panel.height + header_h * 0.5;
        panel.item(23.0, cy, Element::Icon(icon, color));
        let x = panel.width - PAD - age.width;
        panel.label(age, x, cy, SUBTLE);
        panel.label(title, CONTENT, cy, TEXT);
        panel.height += header_h;
        if details {
            panel.height += 6.0;
        }
    }
    if details {
        if !location.is_empty() {
            let (icon, age) = if present(&state.location_text) {
                (Icon::Pin, times.place)
            } else {
                (Icon::Motion, times.motion)
            };
            panel.report_row(fonts, view.locale, icon, &location, age)?;
            if times.separate_motion {
                panel.height += 4.0;
                panel.report_row(
                    fonts,
                    view.locale,
                    Icon::Motion,
                    mobility.unwrap_or_default().trim(),
                    times.motion,
                )?;
            }
        }
        if !tracker.is_empty() {
            if !location.is_empty() {
                panel.height += 4.0;
            }
            panel.report_row(fonts, view.locale, Icon::Track, tracker, times.tracker)?;
        }
        if !state.threat_tags.is_empty() {
            if !location.is_empty() || !tracker.is_empty() {
                panel.height += 6.0;
            }
            panel.tags(fonts, &state.threat_tags)?;
        }
    }
    if people {
        panel.divider();
        if state.suspects.is_empty() {
            panel.row(fonts, Icon::Person, count, None)?;
        }
        for (i, suspect) in state.suspects.iter().enumerate() {
            if i > 0 {
                panel.height += 7.0;
            }
            let single = state.suspects.len() == 1
                && (suspect.label == "嫌疑人"
                    || suspect.label == view.locale.text(Message::TagSuspect))
                && !count.is_empty();
            let label = if single { count } else { &suspect.label };
            let title = join_fields([Some(label), Some(&suspect.appearance)]);
            let total = (!single && i == 0 && !count.is_empty()).then_some((count, SUBTLE));
            panel.row(fonts, Icon::Person, &title, total)?;
            if clothing_items(&suspect.clothing).next().is_some() {
                panel.height += 3.0;
                panel.clothing(fonts, &suspect.clothing)?;
            }
        }
    }
    if !state.deployments.is_empty() {
        panel.divider();
        for (i, unit) in state.deployments.iter().enumerate() {
            if i > 0 {
                panel.height += 5.0;
            }
            let name = join_fields([
                (!unit.stage_label.contains(&unit.unit_label)).then_some(unit.unit_label.as_str()),
                Some(unit.stage_label.as_str()),
                unit.direction.as_deref(),
            ]);
            let age = age_text(display_seconds(unit.age_sec), view.locale);
            let (icon, rgb) = if unit.remaining_sec <= 0.0 {
                (Icon::Clock, SUBTLE)
            } else if unit.is_urgent {
                (Icon::Unit, CORAL)
            } else {
                (Icon::Unit, TEAL)
            };
            panel.row(fonts, icon, &name, Some((&age, rgb)))?;
        }
    }
    panel.height += if compact { 10.0 } else { 13.0 };
    Ok(panel)
}

fn event_panel(view: &PoliceView, fonts: &Fonts, width: f32) -> Result<Panel> {
    let event = &view.state.major_event;
    let mut panel = Panel::new(0x241015, view.event_alpha, width);
    let (title, detail) = if event.title.trim().is_empty() {
        (event.detail.trim(), "")
    } else {
        (event.title.trim(), event.detail.trim())
    };
    let inner = width - PAD - CONTENT;
    let label = fonts.label(title, &fonts.heading, inner)?;
    let h = label.height.max(22.0);
    let cy = 9.0 + h * 0.5;
    panel.item(23.0, cy, Element::Icon(Icon::Warning, CORAL));
    panel.height = h + 18.0;
    if !detail.is_empty() && detail != title {
        let sub = fonts.label(detail, &fonts.body, inner)?;
        if label.width + 16.0 + sub.width <= inner && sub.height <= h {
            let x = width - PAD - sub.width;
            panel.label(sub, x, cy, 0xffcbca);
        } else {
            let y = panel.height - 9.0 + sub.height * 0.5;
            panel.height += sub.height;
            panel.label(sub, CONTENT, y, 0xffcbca);
        }
    }
    panel.label(label, CONTENT, cy, TEXT);
    Ok(panel)
}

fn panels(view: &PoliceView, fonts: &Fonts, width: f32, elapsed: f32) -> Result<Vec<Panel>> {
    let mut panels = Vec::with_capacity(2);
    if view.card_alpha > 0.0 {
        panels.push(status_panel(view, fonts, width, elapsed)?);
    }
    if view.event_alpha > 0.0 {
        panels.push(event_panel(view, fonts, width)?);
    }
    Ok(panels)
}

fn stack_height(panels: &[Panel]) -> f32 {
    panels.iter().map(|p| p.height).sum::<f32>() + GAP * panels.len().saturating_sub(1) as f32
}

struct Placement {
    scale: f32,
    top: f32,
    edge: f32,
    right: bool,
}

impl Placement {
    fn new(
        anchor: OverlayAnchor,
        w: f32,
        h: f32,
        desired: f32,
        stack_h: f32,
        stack_w: f32,
    ) -> Self {
        let right = matches!(
            anchor,
            OverlayAnchor::TopRight | OverlayAnchor::BottomRight | OverlayAnchor::BelowWanted
        );
        let margin = 32.0 * (w / 1920.0).min(h / 1080.0);
        let top = h * if right { 0.26 } else { 0.155 };
        let end = h * if anchor == OverlayAnchor::AboveMinimap {
            0.655
        } else {
            0.69
        };
        let scale = desired
            .min((end - top).max(1.0) / stack_h.max(1e-3))
            .min((w * 0.33 - margin).max(1.0) / stack_w.max(1e-3))
            .max(1e-3);
        let bottom = matches!(
            anchor,
            OverlayAnchor::BottomLeft | OverlayAnchor::BottomRight | OverlayAnchor::AboveMinimap
        );
        let y = if bottom { end - stack_h * scale } else { top };
        let edge = if right { w - margin } else { margin };
        Self {
            scale,
            top: y,
            edge,
            right,
        }
    }

    fn x(&self, width: f32) -> f32 {
        if self.right {
            self.edge / self.scale - width
        } else {
            self.edge / self.scale
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_tactical_board(
    ctx: &ID2D1DeviceContext,
    text: &TextEngine,
    display: &DisplayColorInfo,
    view: &PoliceView,
    width: f32,
    height: f32,
    ui_scale: f32,
    elapsed_sec: f32,
) -> Result<()> {
    if (view.card_alpha == 0.0 && view.event_alpha == 0.0) || width < 16.0 || height < 16.0 {
        return Ok(());
    }
    let fonts = Fonts::new(text, view.locale)?;
    let desired = (width / 1920.0).min(height / 1080.0) * ui_scale.clamp(0.5, 2.5);
    let mut stack = panels(view, &fonts, WIDTH, elapsed_sec)?;
    let mut placement = Placement::new(
        view.anchor,
        width,
        height,
        desired,
        stack_height(&stack),
        WIDTH,
    );
    if placement.scale < desired {
        let wider = (width * 0.31 / desired).clamp(WIDTH, WIDTH * 1.6);
        if wider > WIDTH {
            stack = panels(view, &fonts, wider, elapsed_sec)?;
            placement = Placement::new(
                view.anchor,
                width,
                height,
                desired,
                stack_height(&stack),
                wider,
            );
        }
    }
    let mut painter = Painter::new(ctx, display)?;
    let scale = placement.scale;
    crate::text::with_scale(ctx, scale, || {
        let mut y = placement.top / scale;
        stack.iter().try_for_each(|panel| {
            painter.paint(panel, placement.x(panel.width), y)?;
            y += panel.height + GAP;
            Ok(())
        })
    })
}

fn status_headline(state: &PoliceHudState, locale: Locale) -> &str {
    if !state.visual_headline.trim().is_empty() {
        return state.visual_headline.trim();
    }
    match state.visual_state {
        PoliceVisualState::VisualConfirmed => locale.text(Message::PoliceSightConfirmed),
        PoliceVisualState::VisualLost => locale.text(Message::PoliceSightLost),
        PoliceVisualState::Searching | PoliceVisualState::None => "",
    }
}

fn last_report_label(locale: Locale) -> &'static str {
    match locale {
        Locale::En => "Last report",
        Locale::ZhHans => "上次通报",
        Locale::ZhHant => "上次通報",
        Locale::Ja => "最終通報",
        Locale::Ko => "마지막 보고",
        Locale::Ru => "Последний отчёт",
        Locale::Fr => "Dernier rapport",
        Locale::De => "Letzte Meldung",
        Locale::It => "Ultimo rapporto",
        Locale::Pl => "Ostatni raport",
        Locale::PtBr => "Último relato",
        Locale::Es | Locale::Es419 => "Último informe",
        Locale::Th => "รายงานล่าสุด",
        Locale::Tr => "Son rapor",
    }
}

fn age_text(seconds: u32, locale: Locale) -> String {
    match seconds {
        0 => match locale {
            Locale::En => "Just now",
            Locale::ZhHans => "刚刚",
            Locale::ZhHant => "剛剛",
            Locale::Ja => "たった今",
            Locale::Ko => "방금",
            Locale::Ru => "Только что",
            Locale::Fr => "À l'instant",
            Locale::De => "Gerade eben",
            Locale::It => "Adesso",
            Locale::Pl => "Przed chwilą",
            Locale::PtBr => "Agora",
            Locale::Es | Locale::Es419 => "Ahora",
            Locale::Th => "เมื่อสักครู่",
            Locale::Tr => "Az önce",
        }
        .to_owned(),
        1..=59 => match locale {
            Locale::ZhHans | Locale::ZhHant => format!("{seconds} 秒前"),
            Locale::Ja => format!("{seconds}秒前"),
            Locale::Ko => format!("{seconds}초 전"),
            Locale::Ru => format!("{seconds} с назад"),
            Locale::Fr => format!("il y a {seconds} s"),
            Locale::De => format!("vor {seconds} s"),
            Locale::It => format!("{seconds} s fa"),
            Locale::Pl => format!("{seconds} s temu"),
            Locale::PtBr => format!("há {seconds} s"),
            Locale::Es | Locale::Es419 => format!("hace {seconds} s"),
            Locale::Th => format!("{seconds} วินาทีที่แล้ว"),
            Locale::Tr => format!("{seconds} sn önce"),
            Locale::En => format!("{seconds}s ago"),
        },
        _ => {
            let mins = seconds / 60;
            match locale {
                Locale::ZhHans => format!("{mins} 分钟前"),
                Locale::ZhHant => format!("{mins} 分鐘前"),
                Locale::Ja => format!("{mins}分前"),
                Locale::Ko => format!("{mins}분 전"),
                Locale::Ru => format!("{mins} мин назад"),
                Locale::Fr => format!("il y a {mins} min"),
                Locale::De => format!("vor {mins} Min."),
                Locale::It => format!("{mins} min fa"),
                Locale::Pl => format!("{mins} min temu"),
                Locale::PtBr => format!("há {mins} min"),
                Locale::Es | Locale::Es419 => format!("hace {mins} min"),
                Locale::Th => format!("{mins} นาทีที่แล้ว"),
                Locale::Tr => format!("{mins} dk önce"),
                Locale::En => format!("{mins}m ago"),
            }
        }
    }
}

fn clothing_items(clothing: &ClothingSnapshot) -> impl Iterator<Item = (&str, Option<u32>)> {
    [
        (clothing.top.as_deref(), clothing.top_color_hex),
        (clothing.bottom.as_deref(), clothing.bottom_color_hex),
        (clothing.full_body.as_deref(), None),
        (clothing.headgear.as_deref(), None),
    ]
    .into_iter()
    .map(|(text, color)| (text.unwrap_or_default().trim(), color))
    .filter(|(text, color)| !text.is_empty() || color.is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dispatch_rows_break_between_fields_without_adding_lines() -> Result<()> {
        for family in [None, Some("Segoe UI"), Some("Microsoft YaHei UI")] {
            check_report_wrapping(family)?;
        }
        Ok(())
    }

    fn check_report_wrapping(family: Option<&str>) -> Result<()> {
        use windows::Win32::Graphics::DirectWrite::DWRITE_LINE_METRICS;
        let text = TextEngine::new(None, None, family)?;
        let fonts = Fonts::new(&text, Locale::ZhHans)?;
        let line_lengths = |layout: IDWriteTextLayout| -> Result<Vec<(u32, u32)>> {
            let mut metrics = Default::default();
            unsafe {
                layout.GetMetrics(&mut metrics)?;
            }
            let mut lines = vec![DWRITE_LINE_METRICS::default(); metrics.lineCount as usize];
            let mut count = 0;
            unsafe {
                layout.GetLineMetrics(Some(&mut lines), &mut count)?;
            }
            Ok(lines
                .iter()
                .map(|line| (line.length, line.newlineLength))
                .collect())
        };
        for (left, right) in [
            ("驾车 · 灰色 · 2000年代", "轿车 · 冒险家猛牛"),
            (
                "Driving · Silver gray · 2000s",
                "Four-door sedan · Hurricane GT 350",
            ),
            ("Northbound · Route 101", "Unit 2026 · Plate 123456"),
        ] {
            let value = format!("{left} · {right}");
            let measured = |s| fonts.label(s, &fonts.body, 1000.).map(|l| l.width);
            let width = measured(left)?.max(measured(right)?) + 1.;
            let mut row = Panel::new(BASE, 1., width + PAD + CONTENT);
            row.row(&fonts, Icon::Motion, &value, None)?;
            let Element::Text(layout, _) = row.items.pop().unwrap().element else {
                panic!()
            };
            assert_eq!(
                line_lengths(layout)?,
                vec![
                    (left.encode_utf16().count() as u32 + 1, 1),
                    (right.encode_utf16().count() as u32, 0)
                ],
                "{family:?}: {value}"
            );
        }
        for (text, width) in [
            ("Gray · 2000s · GT 350", 315.),
            (
                "Airport Highway northbound near exit 101 on route 2026",
                171.,
            ),
            ("第一行\n第二行 · 第三段", 160.),
            (
                "Northbound near exit 101 · Silver gray · Four-door sedan · Hurricane GT 350",
                88.,
            ),
        ] {
            let automatic = fonts.label(text, &fonts.body, width)?;
            let report = fonts.report(text, width)?;
            assert_eq!(
                line_lengths(automatic.layout)?,
                line_lengths(report.layout)?,
                "{text}"
            );
        }
        Ok(())
    }

    #[test]
    fn only_dispatch_facts_surface_without_a_wanted_mirror() {
        let cfg = PoliceLayoutConfig::default();
        let mut state = PoliceHudState {
            visible: true,
            wanted_level: 3,
            card_alpha: 1.0,
            ..Default::default()
        };
        assert!(!PoliceView::new(&state, &cfg, 1.0).visible());
        state.visual_state = PoliceVisualState::Searching;
        assert!(!PoliceView::new(&state, &cfg, 1.0).visible());
        let status_age = |s: &PoliceHudState| {
            ReportTimes::new(s, &cfg)
                .header
                .map(|sec| age_text(sec, Locale::ZhHans))
        };
        assert_eq!(status_age(&state), None);
        state.suspects_count_label = Some("2 名嫌疑人".into());
        assert!(PoliceView::new(&state, &cfg, 1.0).visible());
        assert_eq!(status_headline(&state, Locale::ZhHans), "");
        state.visual_state = PoliceVisualState::VisualConfirmed;
        assert_eq!(status_age(&state).as_deref(), Some("刚刚"));
        state.visual_age_sec = 2.5;
        assert_eq!(status_age(&state).as_deref(), Some("2 秒前"));
        state.visual_age_sec = 62.0;
        assert_eq!(status_age(&state).as_deref(), Some("1 分钟前"));
    }

    #[test]
    fn old_reports_keep_their_context_without_looping_the_loss_beacon() {
        let cfg = PoliceLayoutConfig::default();
        let mut state = PoliceHudState {
            visible: true,
            card_alpha: 1.0,
            visual_state: PoliceVisualState::VisualLost,
            location_text: Some("海洋大道".into()),
            mobility_text: Some("银色双门跑车".into()),
            tracker_text: Some("追踪信号中断".into()),
            ..Default::default()
        };
        assert!(PoliceView::new(&state, &cfg, 1.0).pulsing());
        state.visual_age_sec = 31.0;
        state.report_age_sec = 31.0;
        assert!(!PoliceView::new(&state, &cfg, 1.0).pulsing());
        state.report_age_sec = 0.0;
        state.suspects_count_label = Some("一名嫌疑人".into());
        assert!(!PoliceView::new(&state, &cfg, 1.0).pulsing());
        state.visual_age_sec = 47.0;
        state.location_age_sec = 47.0;
        state.mobility_age_sec = 14.0;
        state.tracker_age_sec = 78.5;
        let old = PoliceView::new(&state, &cfg, 1.0);
        assert!(old.visible() && !old.pulsing());
        assert!(old.times.historical && old.times.separate_motion);
        assert_eq!(old.times.header, Some(47));
        assert_eq!(old.times.place, None);
        assert_eq!(old.times.motion, Some(14));
        assert_eq!(old.times.tracker, Some(60));
        state.visual_state = PoliceVisualState::None;
        state.mobility_age_sec = 47.0;
        state.report_age_sec = 47.0;
        let report = ReportTimes::new(&state, &cfg);
        assert_eq!(report.header, Some(47));
        assert!(report.historical && !report.separate_motion);
        assert!(report.place.is_none() && report.motion.is_none());
    }

    #[test]
    fn captions_survive_missing_translations_and_disabled_cards() {
        let mut cfg = PoliceLayoutConfig {
            show_status_card: false,
            ..Default::default()
        };
        let mut state = PoliceHudState {
            visible: true,
            wanted_level: 1,
            card_alpha: 1.0,
            visual_state: PoliceVisualState::VisualLost,
            caption_visible: true,
            caption_alpha: 1.0,
            caption_source: " All units ".into(),
            ..Default::default()
        };
        let view = PoliceView::new(&state, &cfg, 1.0);
        assert!(view.visible());
        assert!(!view.pulsing());
        assert_eq!(view.caption, ("All units", None));
        cfg.display = ChannelDisplayMode::Bilingual;
        state.caption_translated = "各单位注意".into();
        assert_eq!(
            PoliceView::new(&state, &cfg, 1.0).caption,
            ("各单位注意", Some("All units"))
        );
        state.caption_source.clear();
        cfg.display = ChannelDisplayMode::SourceOnly;
        assert_eq!(
            PoliceView::new(&state, &cfg, 1.0).caption,
            ("各单位注意", None)
        );
        cfg.show_status_card = true;
        assert!(PoliceView::new(&state, &cfg, 1.0).pulsing());
        cfg.display = ChannelDisplayMode::Off;
        let hidden = PoliceView::new(&state, &cfg, 1.0);
        assert!(!hidden.visible());
        assert!(!hidden.pulsing());
    }

    #[test]
    fn outfits_and_headgear_do_not_require_separate_top_or_bottom() {
        let clothing = ClothingSnapshot {
            full_body: Some("连体衣".into()),
            headgear: Some("棒球帽".into()),
            ..Default::default()
        };
        assert_eq!(
            clothing_items(&clothing).collect::<Vec<_>>(),
            [("连体衣", None), ("棒球帽", None)]
        );
        let colored = ClothingSnapshot {
            top_color_hex: Some(0x123456),
            ..Default::default()
        };
        assert_eq!(clothing_items(&colored).next(), Some(("", Some(0x123456))));
    }
}
