//! Shared layout for drawing, hit testing and dragging in preview mode.
use crate::caption_layout::{RadioBand, ScreenRect, LYRICS_BOTTOM};
use crate::config::{ChannelDisplayMode, LeonidaConfig, MusicLyricsConfig, RadioCaptionConfig};

pub const MAX_LYRICS_LINE_SURFACE_W: u32 = 1536;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

pub type RadioViewport = Bounds;

impl Bounds {
    pub fn new(w: f32, h: f32, ui_scale: f32, radio: &RadioCaptionConfig) -> Self {
        let scale = ((w / 1920.0).min(h / 1080.0) * ui_scale).max(1e-3);
        let width = (radio.max_width_px.max(160.0) * scale).min(w * 0.58);
        let left = (w - width) * 0.5;
        let band = RadioBand::new(h, radio.bottom_margin_px);
        Self {
            left,
            right: left + width,
            top: band.top,
            bottom: band.baseline_bottom,
        }
        .shifted(w, h, radio.offset_x, radio.offset_y)
    }

    pub fn radio_clip_bottom(self, h: f32) -> f32 {
        let band = RadioBand::new(h, 142.0);
        (self.top + (band.clip_bottom - band.top)).min(h)
    }

    pub fn default_dispatch(w: f32, h: f32, ui_scale: f32, cfg: &LeonidaConfig) -> Self {
        let scale = ((w / 1920.0).min(h / 1080.0) * ui_scale).max(1e-3);
        let limit = if cfg.police.caption_max_width_px == 0.0 {
            cfg.radio.max_width_px
        } else {
            cfg.police.caption_max_width_px
        };
        let width = (limit.max(160.0) * scale).min(w * 0.58);
        let px = h / 1080.0;
        Self {
            left: (w - width) * 0.5,
            right: (w + width) * 0.5,
            top: h - 69.0 * px,
            bottom: h - cfg.police.caption_bottom_margin_px.clamp(7.0, 32.0) * px,
        }
    }

    pub fn dispatch(w: f32, h: f32, ui_scale: f32, cfg: &LeonidaConfig) -> Self {
        Self::default_dispatch(w, h, ui_scale, cfg).shifted(
            w,
            h,
            cfg.police.caption_offset_x,
            cfg.police.caption_offset_y,
        )
    }

    fn translation(self, w: f32, h: f32, x: f32, y: f32) -> (f32, f32) {
        (
            (x * w).clamp(-self.left, (w - self.right).max(-self.left)),
            (y * h).clamp(-self.top, (h - self.bottom).max(-self.top)),
        )
    }

    pub fn shifted(self, w: f32, h: f32, x: f32, y: f32) -> Self {
        let (dx, dy) = self.translation(w, h, x, y);
        Self {
            left: self.left + dx,
            right: self.right + dx,
            top: self.top + dy,
            bottom: self.bottom + dy,
        }
    }

    fn contains(self, x: f32, y: f32) -> bool {
        (self.left..=self.right).contains(&x) && (self.top..=self.bottom).contains(&y)
    }
}

impl From<Bounds> for ScreenRect {
    fn from(rect: Bounds) -> Self {
        Self {
            x: rect.left,
            y: rect.top,
            w: rect.right - rect.left,
            h: rect.bottom - rect.top,
        }
    }
}

pub struct LyricsViewport {
    pub hud_scale: f32,
    pub pad_x: f32,
    pub pad_y: f32,
    pub panel_x: f32,
    pub panel_w: f32,
    pub lyrics_y: f32,
    pub lyrics_h: f32,
    pub veil_left: f32,
    pub veil_right: f32,
    pub veil_top: f32,
    pub veil_bottom: f32,
}

impl LyricsViewport {
    pub fn new(
        w: f32,
        h: f32,
        ui_scale: f32,
        music: &MusicLyricsConfig,
        header: bool,
        has_lines: bool,
    ) -> Self {
        // Match the right-side HUD lane above the radio caption band.
        let top = (h * 0.26).ceil();
        let bottom = (h * LYRICS_BOTTOM).floor();
        let room = (bottom - top).max(1.0);
        let header_pad = if header { 104.0 } else { 24.0 };
        let footer_pad = 24.0;
        let desired = (w / 1920.0).min(h / 1080.0) * ui_scale.clamp(0.5, 2.5);
        let hud_scale = desired.min(room / (header_pad + 260.0 + footer_pad));
        let pad_x = (8.0 * hud_scale).ceil();
        let pad_y = (6.0 * hud_scale).ceil();
        let max_panel_w = (w * 0.33).min(MAX_LYRICS_LINE_SURFACE_W as f32) - 2.0 * pad_x;
        let panel_w = (music.width_px.max(280.0) * hud_scale)
            .min(max_panel_w)
            .max(1.0);
        let margin = (music.right_margin_px * hud_scale)
            .clamp(pad_x, (w * 0.33 - panel_w - pad_x).max(pad_x));
        let panel_x = w - margin - panel_w;
        let header_h = if header {
            // DirectWrite enforces an 8px font minimum, even at the smallest UI scale.
            (header_pad * hud_scale).max(2.0 * 8.0 * 2.4 + 27.0 * hud_scale)
        } else {
            header_pad * hud_scale
        };
        let lyrics_y = (h * 0.32)
            .min(bottom - (260.0 + footer_pad) * hud_scale)
            .max(top + header_h);
        let lyrics_h = if has_lines {
            (h * 0.34)
                .max(260.0 * hud_scale)
                .min(bottom - lyrics_y - footer_pad * hud_scale)
                .max(1.0)
        } else {
            0.0
        };
        let veil_left = (panel_x - 36.0 * hud_scale).max(0.0);
        let veil_top = (lyrics_y - header_h).max(top);
        let veil_bottom = (lyrics_y + lyrics_h + footer_pad * hud_scale).min(bottom);
        let bounds = Bounds {
            left: veil_left,
            top: veil_top,
            right: w,
            bottom: veil_bottom,
        };
        let (dx, dy) = bounds.translation(w, h, music.offset_x, music.offset_y);
        Self {
            hud_scale,
            pad_x,
            pad_y,
            panel_x: panel_x + dx,
            panel_w,
            lyrics_y: lyrics_y + dy,
            lyrics_h,
            veil_left: veil_left + dx,
            veil_right: w + dx,
            veil_top: veil_top + dy,
            veil_bottom: veil_bottom + dy,
        }
    }

    pub fn bounds(&self) -> Bounds {
        Bounds {
            left: self.veil_left,
            right: self.veil_right,
            top: self.veil_top,
            bottom: self.veil_bottom,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Pointer {
    pub x: f32,
    pub y: f32,
    pub left: bool,
    pub right: bool,
}

impl Pointer {
    pub fn cursor(self) -> Option<(f32, f32)> {
        ((0.0..=1.0).contains(&self.x) && (0.0..=1.0).contains(&self.y)).then_some((self.x, self.y))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Channel {
    Music,
    Radio,
    Dispatch,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    channel: Channel,
    x: f32,
    y: f32,
}

impl Placement {
    pub fn apply(self, cfg: &mut LeonidaConfig) {
        match self.channel {
            Channel::Music => (cfg.music.offset_x, cfg.music.offset_y) = (self.x, self.y),
            Channel::Radio => (cfg.radio.offset_x, cfg.radio.offset_y) = (self.x, self.y),
            Channel::Dispatch => {
                (cfg.police.caption_offset_x, cfg.police.caption_offset_y) = (self.x, self.y)
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Drag {
    channel: Channel,
    start: (f32, f32),
    grab: (f32, f32),
}

#[derive(Default)]
pub struct LayoutEditor {
    buttons: Option<(bool, bool)>,
    drag: Option<Drag>,
}

#[derive(Debug, PartialEq)]
pub enum Edit {
    Idle,
    Preview(Placement),
    Save(Placement),
    Cancel,
}

impl LayoutEditor {
    pub fn discard_drag(&mut self) {
        self.drag = None;
    }

    pub fn cancel(&mut self) -> Edit {
        self.buttons = None;
        if self.drag.take().is_some() {
            Edit::Cancel
        } else {
            Edit::Idle
        }
    }

    pub fn update_preview(
        &mut self,
        cfg: &LeonidaConfig,
        pointer: Pointer,
        size: (f32, f32),
    ) -> Edit {
        let (w, h) = size;
        if !w.is_finite()
            || !h.is_finite()
            || w < 1.0
            || h < 1.0
            || !pointer.x.is_finite()
            || !pointer.y.is_finite()
        {
            return self.cancel();
        }
        if self.drag.is_none() && self.buttons == Some((pointer.left, pointer.right)) {
            return Edit::Idle;
        }
        let scale = cfg.render.ui_scale;
        let music = MusicLyricsConfig {
            offset_x: 0.0,
            offset_y: 0.0,
            ..cfg.music.clone()
        };
        let radio = RadioCaptionConfig {
            offset_x: 0.0,
            offset_y: 0.0,
            ..cfg.radio.clone()
        };
        self.update(
            cfg,
            pointer,
            size,
            LyricsViewport::new(w, h, scale, &music, music.show_header_card, true).bounds(),
            RadioViewport::new(w, h, scale, &radio),
            Bounds::default_dispatch(w, h, scale, cfg),
        )
    }

    fn update(
        &mut self,
        cfg: &LeonidaConfig,
        pointer: Pointer,
        size: (f32, f32),
        music: Bounds,
        radio: Bounds,
        dispatch: Bounds,
    ) -> Edit {
        let (w, h) = size;
        let Some((left, right)) = self.buttons.replace((pointer.left, pointer.right)) else {
            return Edit::Idle;
        };
        if let Some(drag) = self.drag {
            let original = match drag.channel {
                Channel::Music => music,
                Channel::Radio => radio,
                Channel::Dispatch => dispatch,
            };
            let (dx, dy) = original.translation(
                w,
                h,
                drag.start.0 + (pointer.x - drag.grab.0),
                drag.start.1 + (pointer.y - drag.grab.1),
            );
            let placement = Placement {
                channel: drag.channel,
                x: dx / w,
                y: dy / h,
            };
            return if pointer.left {
                Edit::Preview(placement)
            } else {
                self.drag = None;
                if (pointer.x, pointer.y) == drag.grab {
                    Edit::Cancel
                } else {
                    Edit::Save(placement)
                }
            };
        }
        if !(pointer.left && !left || pointer.right && !right) || pointer.cursor().is_none() {
            return Edit::Idle;
        }
        let candidates = [
            (
                Channel::Music,
                music,
                cfg.music.display,
                cfg.music.offset_x,
                cfg.music.offset_y,
            ),
            (
                Channel::Radio,
                radio,
                cfg.radio.display,
                cfg.radio.offset_x,
                cfg.radio.offset_y,
            ),
            (
                Channel::Dispatch,
                dispatch,
                if cfg.police.show_caption {
                    cfg.police.display
                } else {
                    ChannelDisplayMode::Off
                },
                cfg.police.caption_offset_x,
                cfg.police.caption_offset_y,
            ),
        ];
        let hits = candidates
            .into_iter()
            .filter_map(|(channel, original, display, x, y)| {
                let bounds = original.shifted(w, h, x, y);
                if display == ChannelDisplayMode::Off
                    || !bounds.contains(pointer.x * w, pointer.y * h)
                {
                    return None;
                }
                let start = (
                    (bounds.left - original.left) / w,
                    (bounds.top - original.top) / h,
                );
                let distance = (pointer.x * w - (bounds.left + bounds.right) * 0.5)
                    .hypot(pointer.y * h - bounds.top);
                Some((
                    distance,
                    (bounds.right - bounds.left) * (bounds.bottom - bounds.top),
                    Drag {
                        channel,
                        start,
                        grab: (pointer.x, pointer.y),
                    },
                ))
            });
        let Some((_, _, drag)) =
            hits.min_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)))
        else {
            return Edit::Idle;
        };
        if pointer.right && !right {
            return Edit::Save(Placement {
                channel: drag.channel,
                x: 0.0,
                y: 0.0,
            });
        }
        self.drag = Some(drag);
        Edit::Idle
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ConfigWatcher;

    fn cursor(x: f32, y: f32, left: bool) -> Pointer {
        Pointer {
            x,
            y,
            left,
            right: false,
        }
    }

    #[test]
    fn legacy_config_keeps_comments_and_drag_survives_resize_and_reload() -> anyhow::Result<()> {
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("LeonidaSub.toml");
        std::fs::write(
            &path,
            "[radio]\nbottom_margin_px=180.0 # custom\n[other]\nkeep=true\n",
        )?;
        let mut watcher = ConfigWatcher::new(path.clone());
        let initial = watcher.reload()?;
        let mut editor = LayoutEditor::default();
        let size = (1920., 1080.);
        editor.update_preview(&initial, cursor(0.5, 0.74, false), size);
        editor.update_preview(&initial, cursor(0.5, 0.74, true), size);
        let next = (3440., 1440.);
        let Edit::Preview(change) = editor.update_preview(&initial, cursor(0.8, 0.14, true), next)
        else {
            panic!()
        };
        let mut cfg = initial.clone();
        change.apply(&mut cfg);
        assert_eq!(watcher.reload()?.radio.offset_y, 0.0);
        let Edit::Save(change) = editor.update_preview(&initial, cursor(0.8, 0.14, false), next)
        else {
            panic!()
        };
        change.apply(&mut cfg);
        watcher.persist(&initial, &cfg)?;
        let disk = watcher.reload()?;
        assert!((disk.radio.offset_y + 0.60).abs() < 1e-6);
        assert_eq!(disk.music.offset_y, 0.0);
        assert_eq!(disk.police.caption_offset_x, 0.0);
        let text = std::fs::read_to_string(path)?;
        assert!(text.contains("# custom") && text.contains("keep=true"));
        Ok(())
    }

    #[test]
    fn relocated_panels_stay_reachable_at_all_display_edges() {
        let mut cfg = LeonidaConfig::default();
        for (w, h) in [
            (800., 600.),
            (1280., 720.),
            (1920., 1080.),
            (3440., 1440.),
            (3840., 2160.),
        ] {
            for scale in [0.5, 1., 2.5] {
                for (x, y) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)] {
                    cfg.music.offset_x = x;
                    cfg.music.offset_y = y;
                    cfg.radio.offset_x = x;
                    cfg.radio.offset_y = y;
                    cfg.police.caption_offset_x = x;
                    cfg.police.caption_offset_y = y;
                    for rect in [
                        LyricsViewport::new(w, h, scale, &cfg.music, true, true).bounds(),
                        Bounds::new(w, h, scale, &cfg.radio),
                        Bounds::dispatch(w, h, scale, &cfg),
                    ] {
                        assert!(
                            rect.left >= 0.0
                                && rect.right <= w + 0.001
                                && rect.top >= 0.0
                                && rect.bottom <= h + 0.001,
                            "{rect:?}"
                        );
                        assert!(rect.left < rect.right && rect.top < rect.bottom);
                    }
                }
            }
        }
    }

    #[test]
    fn reentry_ignores_held_buttons_and_hidden_channels() {
        let mut cfg = LeonidaConfig::default();
        let mut editor = LayoutEditor::default();
        let size = (1920., 1080.);
        for p in [
            cursor(0.5, 0.74, true),
            cursor(0.2, 0.20, true),
            cursor(0.2, 0.20, false),
        ] {
            assert_eq!(editor.update_preview(&cfg, p, size), Edit::Idle);
        }
        cfg.radio.display = ChannelDisplayMode::Off;
        for p in [cursor(0.5, 0.74, true), cursor(0.2, 0.20, false)] {
            assert_eq!(editor.update_preview(&cfg, p, size), Edit::Idle);
        }
        editor.update_preview(&cfg, cursor(0.8, 0.5, true), size);
        assert_eq!(
            editor.update_preview(&cfg, cursor(f32::NAN, 0.5, false), size),
            Edit::Cancel
        );
        assert_eq!(
            editor.update_preview(&cfg, cursor(0.1, 0.1, false), size),
            Edit::Idle
        );
    }
}
