use super::{database, put, Scanner};
use anyhow::{Context, Result};
use leonida_core::{ChannelDisplayMode, PoliceHudState, PoliceLayoutConfig};
use leonida_db::PoliceIndex;
use leonida_render::{police::draw_police_hud, text::TextEngine, DisplayColorInfo};
use std::path::Path;
use windows::core::Interface;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateDevice, D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_CPU_READ,
    D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1, D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
    D2D1_MAP_OPTIONS_READ,
};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_WARP;
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::Dxgi::IDXGIDevice;

#[derive(Default, Debug)]
struct Ink {
    nontransparent: usize,
    title: usize,
    stars: usize,
    caption: usize,
}

fn offscreen_hud() -> Result<impl Fn(&PoliceHudState, &PoliceLayoutConfig) -> Result<Ink>> {
    let text = TextEngine::new(None, None, None)?;
    let display = DisplayColorInfo::sdr();
    // Only the top-left crop of the virtual 1080p viewport is needed.
    let size = D2D_SIZE_U {
        width: 416,
        height: 256,
    };
    let (ctx, target, readback) = unsafe {
        let mut device = None;
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_WARP,
            None,
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            None,
        )?;
        let dxgi: IDXGIDevice = device.context("WARP device missing")?.cast()?;
        let ctx =
            D2D1CreateDevice(&dxgi, None)?.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
        let mut props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: display.swapchain_format,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET,
            ..Default::default()
        };
        let target = ctx.CreateBitmap(size, None, 0, &props)?;
        props.bitmapOptions = D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW;
        let readback = ctx.CreateBitmap(size, None, 0, &props)?;
        (ctx, target, readback)
    };

    Ok(
        move |state: &PoliceHudState, cfg: &PoliceLayoutConfig| unsafe {
            ctx.SetTarget(&target);
            ctx.BeginDraw();
            ctx.Clear(Some(&D2D1_COLOR_F::default()));
            let drawn = draw_police_hud(
                &ctx, &text, &display, state, cfg, 1920.0, 1080.0, 1.0, 1.0, 0.0,
            );
            ctx.EndDraw(None, None)?;
            ctx.SetTarget(None);
            drawn?;
            readback.CopyFromBitmap(None, &target, None)?;
            let mapped = readback.Map(D2D1_MAP_OPTIONS_READ)?;
            let mut ink = Ink::default();
            for y in 0..size.height as usize {
                let row = std::slice::from_raw_parts(
                    mapped.bits.add(y * mapped.pitch as usize),
                    size.width as usize * 4,
                );
                for (x, bgra) in row.chunks_exact(4).enumerate() {
                    ink.nontransparent += usize::from(bgra[3] != 0);
                    // Exclude the border and rail, and require bright glyphs, not just a dark plate.
                    if bgra[1] < 128 || !(40..388).contains(&x) {
                        continue;
                    }
                    match y {
                        32..=69 if x < 310 => ink.title += 1,
                        32..=69 => ink.stars += 1,
                        85.. => ink.caption += 1,
                        _ => {}
                    }
                }
            }
            readback.Unmap()?;
            Ok(ink)
        },
    )
}

#[test]
fn police_wanted_and_scanner_frames_draw_and_clear() -> Result<()> {
    let render = offscreen_hud()?;
    let mut cfg = PoliceLayoutConfig::default();
    let mut scanner = Scanner::new();
    let card = render(scanner.tick(2, None, 0.08), &cfg)?;
    assert!(
        card.title > 0 && card.stars > 0 && card.caption == 0,
        "{card:?}"
    );

    let mut db = database();
    db.police.tracks[0].ui_annotation = None;
    if let Some(root) = std::env::var_os("LEONIDASUB_TEST_DB_DIR") {
        db.police = PoliceIndex::load(&Path::new(&root).join("police"), "zh-Hans")?;
    }
    let snap = scanner.tick(2, Some(&db), 0.08);
    assert!(!snap.caption_translated.trim().is_empty());
    let combined = render(snap, &cfg)?;
    assert!(
        combined.title > 0 && combined.stars > 0 && combined.caption > 0,
        "{combined:?}"
    );

    assert_eq!(
        render(scanner.tick(0, Some(&db), 0.08), &cfg)?.nontransparent,
        0
    );
    put(&mut scanner.player, 0x1c8, 2_169_256u32.to_le_bytes());
    let snap = scanner.tick(0, Some(&db), 0.08);
    assert!(snap.visible && snap.caption_visible && snap.card_alpha == 0.0);
    let standalone = render(snap, &cfg)?;
    assert!(
        standalone.title > 0 && standalone.caption == 0,
        "{standalone:?}"
    );
    cfg.display = ChannelDisplayMode::Off;
    assert_eq!(render(snap, &cfg)?.nontransparent, 0);
    println!("card={card:?} combined={combined:?} standalone={standalone:?}");
    Ok(())
}
