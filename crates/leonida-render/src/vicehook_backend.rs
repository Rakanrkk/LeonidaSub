use crate::hdr::DisplayColorInfo;
use crate::overhead::{
    compute_overhead_font_px, select_overhead_lines, solve_overhead_layout, OverheadAnimator,
    OverheadBoxInput, OverheadLayout, MAX_DISTANCE_SCALE,
};
use crate::police::PoliceView;
use crate::text::{outline_color, TextEngine};
use anyhow::{Context, Result};
use leonida_core::config::{LeonidaConfig, RenderBackend};
use leonida_core::snapshot::HudSnapshot;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use windows::core::{s, w, Interface};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1DeviceContext, ID2D1Factory, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_DEFAULT,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory,
    WICBitmapCacheOnDemand, WICBitmapLockRead, WICRect,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EnvironmentProbe {
    pub is_macos_fds: bool,
    pub is_macos_winmac: bool,
    pub is_wine: bool,
    pub vicehook_supports_pixel_textures: bool,
}

impl EnvironmentProbe {
    pub fn detect(vicehook_supports_pixel_textures: bool) -> Self {
        let is_macos_fds = std::env::var_os("FDS_MOD_HOST_API").is_some()
            || has_module_export(None, s!("FdsGetModHostApi"))
            || has_module_export(Some(w!("ViceHook.dll")), s!("FdsGetModHostApi"));

        let is_macos_winmac = std::env::vars_os()
            .any(|(k, _)| k.to_string_lossy().starts_with("WINMAC_"))
            || std::env::current_exe()
                .ok()
                .and_then(|p| {
                    p.file_name()
                        .map(|n| n.to_string_lossy().eq_ignore_ascii_case("winmac.exe"))
                })
                .unwrap_or(false);

        let is_wine = has_module_export(Some(w!("ntdll.dll")), s!("wine_get_version"));

        Self {
            is_macos_fds,
            is_macos_winmac,
            is_wine,
            vicehook_supports_pixel_textures,
        }
    }
}

fn has_module_export(
    module_name: Option<windows::core::PCWSTR>,
    export: windows::core::PCSTR,
) -> bool {
    unsafe {
        let Ok(module) = GetModuleHandleW(module_name.unwrap_or(windows::core::PCWSTR::null()))
        else {
            return false;
        };
        if module.is_invalid() {
            return false;
        }
        GetProcAddress(module, export).is_some()
    }
}

pub fn resolve_auto_backend(probe: &EnvironmentProbe) -> RenderBackend {
    if probe.is_macos_fds || probe.is_macos_winmac || probe.is_wine {
        if probe.vicehook_supports_pixel_textures {
            RenderBackend::Vicehook
        } else {
            RenderBackend::Layered
        }
    } else {
        RenderBackend::Dcomp
    }
}

pub fn backend_fallback_chain(
    requested: RenderBackend,
    probe: &EnvironmentProbe,
) -> Vec<RenderBackend> {
    let initial = match requested {
        RenderBackend::Auto => resolve_auto_backend(probe),
        other => other,
    };
    let mut chain = Vec::with_capacity(4);
    let mut push = |b: RenderBackend| {
        if !chain.contains(&b) {
            chain.push(b);
        }
    };
    match initial {
        RenderBackend::Dcomp => {
            push(RenderBackend::Dcomp);
            push(RenderBackend::SingleSwapchain);
            push(RenderBackend::Layered);
            if probe.vicehook_supports_pixel_textures {
                push(RenderBackend::Vicehook);
            }
        }
        RenderBackend::SingleSwapchain => {
            push(RenderBackend::SingleSwapchain);
            push(RenderBackend::Layered);
            if probe.vicehook_supports_pixel_textures {
                push(RenderBackend::Vicehook);
            }
        }
        RenderBackend::Layered => {
            push(RenderBackend::Layered);
            if probe.vicehook_supports_pixel_textures {
                push(RenderBackend::Vicehook);
            }
        }
        RenderBackend::Vicehook => {
            if probe.vicehook_supports_pixel_textures {
                push(RenderBackend::Vicehook);
            }
            push(RenderBackend::Layered);
        }
        RenderBackend::Auto => unreachable!(),
    }
    chain
}

pub trait VicehookTextureOps: Send {
    fn create_texture_from_pixels(&mut self, bgra: &[u32], width: i32, height: i32) -> Option<i32>;
    fn set_texture_pixels(&mut self, texture: i32, bgra: &[u32], width: i32, height: i32) -> bool;
    fn release_texture(&mut self, texture: i32);
    fn draw_image(&mut self, texture: i32, x: f32, y: f32, w: f32, h: f32, opacity: f32);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SlotKey {
    RadioCaption,
    PoliceCaption,
    PoliceCard,
    PoliceBanner,
    LyricsPanel,
    SettingsPanel,
    Overhead(u32),
}

struct TextureSlot {
    texture_id: i32,
    content_hash: u64,
    width: u32,
    height: u32,
}

fn align16(v: u32) -> u32 {
    v.max(1).div_ceil(16) * 16
}

fn hash_str(h: &mut std::collections::hash_map::DefaultHasher, s: &str) {
    s.hash(h);
    0u8.hash(h);
}

pub struct VicehookRenderer<O: VicehookTextureOps> {
    ops: O,
    wic: IWICImagingFactory,
    d2d: ID2D1Factory,
    text: TextEngine,
    display: DisplayColorInfo,
    slots: HashMap<SlotKey, TextureSlot>,
    overhead_animator: OverheadAnimator,
    width: u32,
    height: u32,
}

impl<O: VicehookTextureOps> VicehookRenderer<O> {
    pub fn new(ops: O, width: u32, height: u32, cfg: &LeonidaConfig) -> Result<Self> {
        let wic: IWICImagingFactory =
            unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
                .context("CoCreateInstance(WICImagingFactory) failed")?;
        let d2d: ID2D1Factory =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }
                .context("D2D1CreateFactory failed")?;
        let text = TextEngine::new(
            cfg.render
                .native_font_path
                .as_deref()
                .map(std::path::Path::new),
            cfg.render.native_font_family.as_deref(),
            cfg.render.ui_font_family.as_deref(),
        )?;
        Ok(Self {
            ops,
            wic,
            d2d,
            text,
            display: DisplayColorInfo::sdr(),
            slots: HashMap::new(),
            overhead_animator: OverheadAnimator::default(),
            width: width.max(1),
            height: height.max(1),
        })
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.width = width.max(1);
        self.height = height.max(1);
    }

    pub fn ops(&self) -> &O {
        &self.ops
    }

    pub fn ops_mut(&mut self) -> &mut O {
        &mut self.ops
    }

    pub fn native_font_family(&self) -> &str {
        self.text.native_family()
    }

    pub fn ui_font_family(&self) -> &str {
        self.text.ui_family()
    }

    pub fn display_info(&self) -> DisplayColorInfo {
        self.display
    }

    fn rasterize_slot<F>(&self, width: u32, height: u32, draw: F) -> Result<Vec<u32>>
    where
        F: FnOnce(&ID2D1DeviceContext) -> Result<()>,
    {
        let w = width.clamp(1, 8192);
        let h = height.clamp(1, 8192);
        unsafe {
            let bitmap = self
                .wic
                .CreateBitmap(w, h, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnDemand)
                .context("WIC CreateBitmap failed")?;
            let props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            };
            let rt = self
                .d2d
                .CreateWicBitmapRenderTarget(&bitmap, &props)
                .context("CreateWicBitmapRenderTarget failed")?;
            let ctx: ID2D1DeviceContext = rt.cast().context("ID2D1DeviceContext cast failed")?;
            ctx.BeginDraw();
            ctx.Clear(Some(&D2D1_COLOR_F::default()));
            let res = draw(&ctx);
            ctx.EndDraw(None, None)?;
            res?;

            let lock_rect = WICRect {
                X: 0,
                Y: 0,
                Width: w as i32,
                Height: h as i32,
            };
            let lock = bitmap.Lock(&lock_rect, WICBitmapLockRead.0 as u32)?;
            let stride = lock.GetStride()? as usize;
            let mut buf_size = 0u32;
            let mut ptr = std::ptr::null_mut();
            lock.GetDataPointer(&mut buf_size, &mut ptr)?;
            let mut pixels = vec![0u32; (w as usize) * (h as usize)];
            for row in 0..(h as usize) {
                let src =
                    std::slice::from_raw_parts(ptr.add(row * stride).cast::<u32>(), w as usize);
                pixels[row * (w as usize)..(row + 1) * (w as usize)].copy_from_slice(src);
            }
            Ok(pixels)
        }
    }

    fn sync_slot<F>(
        &mut self,
        key: SlotKey,
        content_hash: u64,
        raw_w: u32,
        raw_h: u32,
        draw: F,
    ) -> Result<Option<(i32, u32, u32)>>
    where
        F: FnOnce(&ID2D1DeviceContext) -> Result<()>,
    {
        let w = align16(raw_w).min(8192);
        let h = align16(raw_h).min(8192);
        if let Some(slot) = self.slots.get(&key) {
            if slot.content_hash == content_hash && slot.width == w && slot.height == h {
                return Ok(Some((slot.texture_id, slot.width, slot.height)));
            }
        }
        let pixels = self.rasterize_slot(w, h, draw)?;
        if let Some(slot) = self.slots.get_mut(&key) {
            if slot.width == w
                && slot.height == h
                && self
                    .ops
                    .set_texture_pixels(slot.texture_id, &pixels, w as i32, h as i32)
            {
                slot.content_hash = content_hash;
                return Ok(Some((slot.texture_id, w, h)));
            }
            self.ops.release_texture(slot.texture_id);
        }
        let Some(tex_id) = self
            .ops
            .create_texture_from_pixels(&pixels, w as i32, h as i32)
        else {
            self.slots.remove(&key);
            return Ok(None);
        };
        self.slots.insert(
            key,
            TextureSlot {
                texture_id: tex_id,
                content_hash,
                width: w,
                height: h,
            },
        );
        Ok(Some((tex_id, w, h)))
    }

    fn release_inactive(&mut self, active: &HashSet<SlotKey>) {
        let stale: Vec<SlotKey> = self
            .slots
            .keys()
            .copied()
            .filter(|k| !active.contains(k))
            .collect();
        for key in stale {
            if let Some(slot) = self.slots.remove(&key) {
                self.ops.release_texture(slot.texture_id);
            }
        }
    }

    pub fn render_frame(
        &mut self,
        snap: &HudSnapshot,
        cfg: &LeonidaConfig,
        dt_sec: f32,
    ) -> Result<()> {
        let mut active = HashSet::new();
        let sw = self.width as f32;
        let sh = self.height as f32;
        let hud_scale = (sw / 1920.0).min(sh / 1080.0) * cfg.render.ui_scale;
        let opacity = cfg.render.opacity.clamp(0.0, 1.0);

        if snap.visible && cfg.npc.display != leonida_core::config::ChannelDisplayMode::Off {
            self.overhead_animator
                .step(&snap.overhead_captions, &cfg.npc, dt_sec);
            let resolved = self.overhead_animator.resolved_captions();
            let max_box_w = (320.0 * hud_scale).clamp(160.0, sw * 0.42);
            let mut inputs = Vec::new();
            let mut layouts = Vec::new();
            for cap in resolved.into_iter().take(cfg.npc.max_simultaneous) {
                let lines = select_overhead_lines(&cap.source, &cap.translated, cfg.npc.display);
                if lines.0.is_empty() {
                    continue;
                }
                let alpha = (cap.alpha * opacity).clamp(0.0, 1.0);
                if alpha <= 0.01 {
                    continue;
                }
                let font_px = compute_overhead_font_px(
                    sw,
                    sh,
                    cfg.render.ui_scale,
                    snap.native_subtitle_size,
                    &cfg.npc,
                    cap.distance_scale.min(MAX_DISTANCE_SCALE),
                );
                let layout = OverheadLayout::new(
                    &self.text,
                    lines,
                    font_px,
                    max_box_w,
                    sh,
                    hud_scale,
                    MAX_DISTANCE_SCALE,
                )?;
                inputs.push(OverheadBoxInput {
                    entity_id: cap.entity_id,
                    anchor_x: cap.screen_x * sw,
                    anchor_y: cap.screen_y * sh,
                    width: layout.width,
                    height: layout.height,
                    distance_m: cap.distance_m,
                });
                layouts.push((cap, alpha, layout));
            }
            let placed = solve_overhead_layout(&inputs, sw, sh, 10.0 * hud_scale);
            for p_box in placed {
                let Some((cap, alpha, layout)) = layouts
                    .iter()
                    .find(|(c, _, _)| c.entity_id == p_box.entity_id)
                else {
                    continue;
                };
                let key = SlotKey::Overhead(cap.entity_id);
                let pad = 8u32;
                let bw = (layout.width.ceil() as u32) + pad * 2;
                let bh = (layout.height.ceil() as u32) + pad * 2;
                let mut hasher = std::collections::hash_map::DefaultHasher::new();
                hash_str(&mut hasher, &cap.source);
                hash_str(&mut hasher, &cap.translated);
                (cfg.npc.display as u8).hash(&mut hasher);
                (layout.font_px.round() as u32).hash(&mut hasher);
                let hash = hasher.finish();
                let outline_r = (layout.font_px * 0.065).clamp(1.2, 2.4);
                let shadow_y = (layout.font_px * 0.08).clamp(1.2, 2.8);
                let draw_x = pad as f32 - (max_box_w - layout.width) * 0.5;
                let draw_y = pad as f32;
                let display = self.display;
                let primary = layout.primary.clone();
                let secondary = layout.secondary.clone();
                let secondary_y = layout.secondary_y;
                let text_ptr: *const TextEngine = &self.text;
                if let Some((tex_id, tw, th)) = self.sync_slot(key, hash, bw, bh, |ctx| {
                    let text = unsafe { &*text_ptr };
                    text.draw_outlined_layout(
                        ctx,
                        &primary,
                        draw_x,
                        draw_y,
                        display.hex(0xFAFAFA, 1.0),
                        outline_color(&display, 0.92),
                        outline_r,
                        shadow_y,
                    )?;
                    if let Some(ref sl) = secondary {
                        text.draw_outlined_layout(
                            ctx,
                            sl,
                            draw_x,
                            draw_y + secondary_y,
                            display.hex(0xE2E2E6, 0.90),
                            outline_color(&display, 0.86),
                            (outline_r * 0.85).max(1.0),
                            shadow_y * 0.75,
                        )?;
                    }
                    Ok(())
                })? {
                    active.insert(key);
                    let nx = (p_box.rect.x - pad as f32) / sw;
                    let ny = (p_box.rect.y - pad as f32) / sh;
                    self.ops
                        .draw_image(tex_id, nx, ny, tw as f32 / sw, th as f32 / sh, *alpha);
                }
            }
        } else {
            self.overhead_animator.step(&[], &cfg.npc, dt_sec);
        }

        if let Some(ref view) = snap.settings {
            let key = SlotKey::SettingsPanel;
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            view.page.hash(&mut hasher);
            view.selected.hash(&mut hasher);
            view.capturing.hash(&mut hasher);
            view.notice.hash(&mut hasher);
            for row in &view.rows {
                hash_str(&mut hasher, row.label);
                hash_str(&mut hasher, &row.value);
                row.switch.hash(&mut hasher);
            }
            let hash = hasher.finish();
            let display = self.display;
            let text_ptr: *const TextEngine = &self.text;
            if let Some((tex_id, tw, th)) =
                self.sync_slot(key, hash, self.width, self.height, |ctx| {
                    let text = unsafe { &*text_ptr };
                    crate::settings::draw(ctx, text, &display, view, sw, sh)
                })?
            {
                active.insert(key);
                self.ops
                    .draw_image(tex_id, 0.0, 0.0, tw as f32 / sw, th as f32 / sh, 1.0);
            }
        }

        let police_view = PoliceView::from_hud(snap, cfg);
        let (has_card, has_banner, has_caption) = police_view.layers();
        if snap.visible && (has_card || has_banner) {
            let key = SlotKey::PoliceCard;
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            police_view.hash(&mut hasher);
            let hash = hasher.finish();
            let display = self.display;
            let text_ptr: *const TextEngine = &self.text;
            if let Some((tex_id, tw, th)) =
                self.sync_slot(key, hash, self.width, self.height, |ctx| {
                    let text = unsafe { &*text_ptr };
                    crate::police::draw_tactical_board(
                        ctx,
                        text,
                        &display,
                        &police_view,
                        sw,
                        sh,
                        cfg.render.ui_scale,
                        0.0,
                    )
                })?
            {
                active.insert(key);
                self.ops
                    .draw_image(tex_id, 0.0, 0.0, tw as f32 / sw, th as f32 / sh, 1.0);
            }
        }

        if snap.visible && (snap.radio_caption.visible || has_caption) {
            let key = SlotKey::RadioCaption;
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            snap.radio_caption.visible.hash(&mut hasher);
            hash_str(&mut hasher, &snap.radio_caption.source);
            hash_str(&mut hasher, &snap.radio_caption.translated);
            has_caption.hash(&mut hasher);
            hash_str(&mut hasher, &snap.police.caption_source);
            hash_str(&mut hasher, &snap.police.caption_translated);
            let hash = hasher.finish();
            let display = self.display;
            let text_ptr: *const TextEngine = &self.text;
            if let Some((tex_id, tw, th)) =
                self.sync_slot(key, hash, self.width, self.height, |ctx| {
                    let text = unsafe { &*text_ptr };
                    let broadcasts = crate::radio::Broadcasts {
                        ctx,
                        text,
                        display: &display,
                        width: sw,
                        height: sh,
                        ui_scale: cfg.render.ui_scale,
                        native_size: snap.native_subtitle_size,
                        cfg: &cfg.radio,
                    };
                    broadcasts.radio(&snap.radio_caption, opacity)?;
                    broadcasts.dispatch(&police_view, cfg.police.caption_bottom_margin_px)?;
                    Ok(())
                })?
            {
                active.insert(key);
                self.ops
                    .draw_image(tex_id, 0.0, 0.0, tw as f32 / sw, th as f32 / sh, 1.0);
            }
        }

        self.release_inactive(&active);
        Ok(())
    }
}

impl<O: VicehookTextureOps> Drop for VicehookRenderer<O> {
    fn drop(&mut self) {
        let keys: Vec<SlotKey> = self.slots.keys().copied().collect();
        for key in keys {
            if let Some(slot) = self.slots.remove(&key) {
                self.ops.release_texture(slot.texture_id);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use leonida_core::snapshot::OverheadCaption;
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

    #[derive(Default)]
    struct MockOps {
        next_id: i32,
        creates: usize,
        updates: usize,
        releases: usize,
        draws: usize,
    }

    impl VicehookTextureOps for MockOps {
        fn create_texture_from_pixels(
            &mut self,
            _bgra: &[u32],
            _width: i32,
            _height: i32,
        ) -> Option<i32> {
            self.creates += 1;
            self.next_id += 1;
            Some(self.next_id)
        }

        fn set_texture_pixels(
            &mut self,
            _texture: i32,
            _bgra: &[u32],
            _width: i32,
            _height: i32,
        ) -> bool {
            self.updates += 1;
            true
        }

        fn release_texture(&mut self, _texture: i32) {
            self.releases += 1;
        }

        fn draw_image(&mut self, _texture: i32, _x: f32, _y: f32, _w: f32, _h: f32, _opacity: f32) {
            self.draws += 1;
        }
    }

    #[test]
    fn auto_backend_matrix_selects_expected_backends() {
        let win11 = EnvironmentProbe {
            vicehook_supports_pixel_textures: true,
            ..Default::default()
        };
        assert_eq!(resolve_auto_backend(&win11), RenderBackend::Dcomp);
        assert_eq!(
            backend_fallback_chain(RenderBackend::Auto, &win11),
            vec![
                RenderBackend::Dcomp,
                RenderBackend::SingleSwapchain,
                RenderBackend::Layered,
                RenderBackend::Vicehook,
            ]
        );

        let wine_modern = EnvironmentProbe {
            is_wine: true,
            vicehook_supports_pixel_textures: true,
            ..Default::default()
        };
        assert_eq!(resolve_auto_backend(&wine_modern), RenderBackend::Vicehook);

        let wine_legacy = EnvironmentProbe {
            is_wine: true,
            vicehook_supports_pixel_textures: false,
            ..Default::default()
        };
        assert_eq!(resolve_auto_backend(&wine_legacy), RenderBackend::Layered);

        let mac_fds = EnvironmentProbe {
            is_macos_fds: true,
            vicehook_supports_pixel_textures: true,
            ..Default::default()
        };
        assert_eq!(resolve_auto_backend(&mac_fds), RenderBackend::Vicehook);

        let mac_winmac = EnvironmentProbe {
            is_macos_winmac: true,
            vicehook_supports_pixel_textures: true,
            ..Default::default()
        };
        assert_eq!(resolve_auto_backend(&mac_winmac), RenderBackend::Vicehook);
    }

    #[test]
    fn moving_overhead_caption_uploads_texture_only_once_across_60_frames() -> Result<()> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let cfg = LeonidaConfig::default();
        let mut renderer = VicehookRenderer::new(MockOps::default(), 1920, 1080, &cfg)?;
        let mut snap = HudSnapshot {
            visible: true,
            overhead_captions: vec![OverheadCaption {
                entity_id: 7,
                screen_x: 0.30,
                screen_y: 0.35,
                distance_m: 5.0,
                distance_scale: 1.0,
                alpha: 1.0,
                source: "Hey there!".into(),
                translated: "嗨，你好！".into(),
            }],
            ..Default::default()
        };

        for frame in 0..60 {
            snap.overhead_captions[0].screen_x = 0.30 + frame as f32 * 0.004;
            renderer.render_frame(&snap, &cfg, 0.016)?;
        }

        assert_eq!(renderer.ops().creates, 1);
        assert_eq!(renderer.ops().updates, 0);
        assert_eq!(renderer.ops().draws, 60);

        snap.overhead_captions.clear();
        for _ in 0..30 {
            renderer.render_frame(&snap, &cfg, 0.05)?;
        }
        assert_eq!(renderer.ops().releases, 1);
        Ok(())
    }
}
