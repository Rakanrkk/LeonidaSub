use leonida_core::config::{HdrWhiteLevelMode, NpcOverheadConfig};
use leonida_core::snapshot::{NativeSubtitleSize, OverheadCaption};
use leonida_render::lyrics::{solve_lyrics_layout, LyricMeasureInput};
use leonida_render::radio::sanitize_speaker_label;
use leonida_render::{
    compute_overhead_font_px, compute_white_scale, resolve_paper_white_nits, solve_overhead_layout,
    srgb_to_linear, DisplayColorInfo, OverheadAnimator, OverheadBoxInput,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R16G16B16A16_FLOAT,
};

#[test]
fn lyrics_layout_multi_resolution_and_dpi_zero_overlap() {
    let viewports = [
        (1920.0f32, 1080.0f32, 1.0f32),
        (2560.0, 1440.0, 1.0),
        (3840.0, 2160.0, 1.0),
        (5120.0, 1440.0, 1.0), // 32:9 super-ultrawide
        (2560.0, 1440.0, 1.5), // 150% DPI scale
    ];

    // Consecutive 2-line and 3-line wrapped EN+ZH stanzas
    let items = [
        LyricMeasureInput {
            index: 0,
            height: 64.0,
        },
        LyricMeasureInput {
            index: 1,
            height: 96.0,
        },
        LyricMeasureInput {
            index: 2,
            height: 72.0,
        },
        LyricMeasureInput {
            index: 3,
            height: 108.0,
        },
        LyricMeasureInput {
            index: 4,
            height: 68.0,
        },
        LyricMeasureInput {
            index: 5,
            height: 92.0,
        },
    ];

    for (w, h, dpi) in viewports {
        let hud_scale = (w / 1920.0).min(h / 1080.0) * dpi;
        let active_gap = 22.0 * hud_scale;
        let inactive_gap = 14.0 * hud_scale;
        let scaled_items: Vec<LyricMeasureInput> = items
            .iter()
            .map(|it| LyricMeasureInput {
                index: it.index,
                height: it.height * hud_scale,
            })
            .collect();

        for active_idx in [0usize, 2, 5] {
            let placed =
                solve_lyrics_layout(&scaled_items, active_idx, h, active_gap, inactive_gap);
            assert_eq!(placed.len(), scaled_items.len());

            // Active line centered on 0.46 * viewport_h anchor
            let active = placed.iter().find(|p| p.index == active_idx).unwrap();
            assert!(active.is_active);
            assert!((active.target_opacity - 1.0).abs() < 1e-4);
            let center_y = active.top + active.height * 0.5;
            assert!(
                (center_y - h * 0.46).abs() < 1.0,
                "active line not centered at {w}x{h} dpi={dpi}: center={center_y}, expected={}",
                h * 0.46
            );

            // Zero vertical overlap invariant
            for pair in placed.windows(2) {
                let prev = &pair[0];
                let next = &pair[1];
                let expected_min_gap = if prev.is_active || next.is_active {
                    active_gap
                } else {
                    inactive_gap
                };
                assert!(
                    next.top - prev.bottom() >= expected_min_gap - 0.5,
                    "overlap at {w}x{h} dpi={dpi} active={active_idx}: next_top={} prev_bottom={} min_gap={expected_min_gap}",
                    next.top,
                    prev.bottom()
                );
            }

            // Edge fade monotonicity away from active line
            let active_pos = placed.iter().position(|p| p.index == active_idx).unwrap();
            for i in (active_pos + 1)..placed.len() {
                assert!(
                    placed[i].target_opacity <= placed[i - 1].target_opacity + 1e-5,
                    "downward opacity not monotonic at {w}x{h}"
                );
            }
            for i in (0..active_pos).rev() {
                assert!(
                    placed[i].target_opacity <= placed[i + 1].target_opacity + 1e-5,
                    "upward opacity not monotonic at {w}x{h}"
                );
            }
        }
    }
}

#[test]
fn lyrics_layout_edge_cases_empty_and_single_line() {
    assert!(solve_lyrics_layout(&[], 0, 1080.0, 22.0, 14.0).is_empty());
    assert!(solve_lyrics_layout(
        &[LyricMeasureInput {
            index: 0,
            height: 40.0
        }],
        0,
        0.0,
        22.0,
        14.0
    )
    .is_empty());

    let single = solve_lyrics_layout(
        &[LyricMeasureInput {
            index: 0,
            height: 50.0,
        }],
        0,
        1080.0,
        22.0,
        14.0,
    );
    assert_eq!(single.len(), 1);
    assert!(single[0].is_active);
    assert!((single[0].target_opacity - 1.0).abs() < 1e-5);
}

#[test]
fn overhead_multi_speaker_reticle_and_safe_band_stress() {
    let viewports = [
        (1920.0f32, 1080.0f32),
        (3840.0, 2160.0),
        (2560.0, 1080.0), // 21:9 ultrawide
    ];

    for (w, h) in viewports {
        let gap_px = 6.0 * (h / 1080.0);
        // 4 colliding speakers clustered around center reticle and bottom native subtitle band
        let inputs = vec![
            OverheadBoxInput {
                entity_id: 1,
                anchor_x: w * 0.50,
                anchor_y: h * 0.50, // dead center reticle
                width: w * 0.14,
                height: h * 0.05,
                distance_m: 4.0,
            },
            OverheadBoxInput {
                entity_id: 2,
                anchor_x: w * 0.51,
                anchor_y: h * 0.51,
                width: w * 0.14,
                height: h * 0.05,
                distance_m: 6.0,
            },
            OverheadBoxInput {
                entity_id: 3,
                anchor_x: w * 0.49,
                anchor_y: h * 0.85, // inside bottom 22% native subtitle zone
                width: w * 0.15,
                height: h * 0.05,
                distance_m: 8.0,
            },
            OverheadBoxInput {
                entity_id: 4,
                anchor_x: w * 0.50,
                anchor_y: h * 0.48,
                width: w * 0.14,
                height: h * 0.05,
                distance_m: 10.0,
            },
        ];

        let placed = solve_overhead_layout(&inputs, w, h, gap_px);
        assert_eq!(placed.len(), 4);

        let safe_bottom = h * 0.78;
        let safe_top = h * 0.04;
        for b in &placed {
            assert!(
                b.rect.y >= safe_top - 0.5,
                "box {} violated top margin at {w}x{h}: y={}",
                b.entity_id,
                b.rect.y
            );
            assert!(
                b.rect.y + b.rect.h <= safe_bottom + 0.5,
                "box {} intruded into bottom 22% native subtitle band at {w}x{h}: bottom={}, safe_bottom={safe_bottom}",
                b.entity_id,
                b.rect.y + b.rect.h
            );
        }

        // Verify no pairwise overlap among placed boxes
        for i in 0..placed.len() {
            for j in (i + 1)..placed.len() {
                assert!(
                    !placed[i].rect.intersects(&placed[j].rect, 0.0),
                    "boxes {} and {} overlapped at {w}x{h}",
                    placed[i].entity_id,
                    placed[j].entity_id
                );
            }
        }
    }
}

#[test]
fn overhead_animator_fade_and_deadzone_stability() {
    let mut anim = OverheadAnimator::default();
    let cfg = NpcOverheadConfig::default();

    let cap = OverheadCaption {
        entity_id: 42,
        screen_x: 0.5000,
        screen_y: 0.4000,
        alpha: 1.0,
        distance_m: 5.0,
        source: "Hey!".to_string(),
        translated: "嗨！".to_string(),
        distance_scale: 1.0,
    };

    // Frame 1: fade-in starts
    anim.step(std::slice::from_ref(&cap), &cfg, 0.05);
    assert!(anim.has_any());
    assert!(anim.is_animating());

    // Micro-jitter (< 0.75 px at 1080p) must NOT move anchor
    let mut jittered = cap.clone();
    jittered.screen_x += 0.2 / 1920.0;
    jittered.screen_y += 0.2 / 1920.0;
    for _ in 0..10 {
        anim.step(&[jittered.clone()], &cfg, 0.05);
    }
    let resolved = anim.resolved_captions();
    assert_eq!(resolved.len(), 1);
    assert!((resolved[0].screen_x - 0.5000).abs() < 1e-6);
    assert!((resolved[0].screen_y - 0.4000).abs() < 1e-6);
    assert!((resolved[0].alpha - 1.0).abs() < 1e-3);

    // Fade-out when speaker disappears
    for _ in 0..30 {
        anim.step(&[], &cfg, 0.05);
    }
    assert!(!anim.has_any());

    // Font scale sanity check
    let px_1080 =
        compute_overhead_font_px(1920.0, 1080.0, 1.0, NativeSubtitleSize::Medium, &cfg, 1.0);
    let px_4k =
        compute_overhead_font_px(3840.0, 2160.0, 1.0, NativeSubtitleSize::Medium, &cfg, 1.0);
    assert!((px_4k - px_1080 * 2.0).abs() < 0.5);
}

#[test]
fn radio_speaker_label_sanitization() {
    assert_eq!(
        sanitize_speaker_label(Some("Lazlow"), "V-Rock"),
        Some("Lazlow")
    );
    assert_eq!(sanitize_speaker_label(Some("  "), "V-Rock"), None);
    assert_eq!(sanitize_speaker_label(Some("OFF"), "V-Rock"), None);
    assert_eq!(sanitize_speaker_label(Some("ST#1234"), "V-Rock"), None);
    assert_eq!(sanitize_speaker_label(Some("0x5869FB39"), "V-Rock"), None);
    assert_eq!(sanitize_speaker_label(Some("5869FB39"), "V-Rock"), None);
    assert_eq!(sanitize_speaker_label(Some("DJ_VROCK_01"), "V-Rock"), None);
    assert_eq!(sanitize_speaker_label(None, "V-Rock"), None);
}

#[test]
fn hdr_and_sdr_display_color_invariants() {
    let sdr = DisplayColorInfo::sdr();
    assert!(!sdr.is_hdr);
    assert_eq!(sdr.swapchain_format, DXGI_FORMAT_B8G8R8A8_UNORM);
    // Hot-reloading FixedNits on BGRA8 SDR must NEVER promote to scRGB or overexpose
    let sdr_reloaded = sdr.with_white_mode(HdrWhiteLevelMode::FixedNits(400.0), 240.0);
    assert_eq!(sdr_reloaded, sdr);
    let sdr_white = sdr.hex(0xFFFFFF, 1.0);
    assert!((sdr_white.r - 1.0).abs() < 1e-5);

    let hdr = DisplayColorInfo::hdr(240.0);
    assert!(hdr.is_hdr);
    assert_eq!(hdr.swapchain_format, DXGI_FORMAT_R16G16B16A16_FLOAT);
    assert!((compute_white_scale(240.0) - 3.0).abs() < 1e-5);
    assert!((resolve_paper_white_nits(HdrWhiteLevelMode::Auto, 200.0) - 200.0).abs() < 1e-5);
    assert!(
        (resolve_paper_white_nits(HdrWhiteLevelMode::FixedNits(320.0), 200.0) - 320.0).abs() < 1e-5
    );
    let hdr_white = hdr.hex(0xFFFFFF, 0.8);
    assert!((hdr_white.r - 3.0).abs() < 1e-4);
    assert!((hdr_white.a - 0.8).abs() < 1e-5);
    assert!((srgb_to_linear(0.0) - 0.0).abs() < 1e-6);
    assert!((srgb_to_linear(1.0) - 1.0).abs() < 1e-6);
}
