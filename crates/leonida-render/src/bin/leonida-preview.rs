//! Standalone offline DirectComposition HDR10/SDR overlay preview & smoke test.

use anyhow::{bail, ensure, Context, Result};
use leonida_core::config::{ChannelDisplayMode, HdrWhiteLevelMode, LeonidaConfig, RenderBackend};
use leonida_core::snapshot::{
    ClothingSnapshot, DeploymentItem, HudSnapshot, LyricsLine, LyricsPanelState, MajorEventBanner,
    NativeSubtitleSize, OverheadCaption, PoliceHudState, PoliceSuspectCard, PoliceVisualState,
    RadioCaptionState,
};
use leonida_render::{OverlayHost, OverlayHostOptions};
use parking_lot::RwLock;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;

struct CliArgs {
    smoke: bool,
    duration_sec: Option<f32>,
    hdr_nits: Option<f32>,
    force_sdr: bool,
    backend: Option<RenderBackend>,
}

fn parse_args(mut args: impl Iterator<Item = String>) -> Result<CliArgs> {
    let mut out = CliArgs {
        smoke: false,
        duration_sec: None,
        hdr_nits: None,
        force_sdr: false,
        backend: None,
    };
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--smoke" => {
                out.smoke = true;
                out.duration_sec = Some(1.0);
            }
            "--sdr" => out.force_sdr = true,
            "--backend" => {
                let value = args
                    .next()
                    .with_context(|| format!("Missing value for {arg}"))?;
                out.backend = Some(match value.as_str() {
                    "dcomp" => RenderBackend::Dcomp,
                    "single_swapchain" => RenderBackend::SingleSwapchain,
                    "layered" => RenderBackend::Layered,
                    _ => bail!(
                        "Invalid value for --backend: {value} (expected dcomp, single_swapchain, or layered)"
                    ),
                });
            }
            "--duration-sec" | "--hdr-nits" => {
                let value = args
                    .next()
                    .with_context(|| format!("Missing value for {arg}"))?;
                let number = value
                    .parse::<f32>()
                    .with_context(|| format!("Invalid value for {arg}"))?;
                ensure!(
                    number.is_finite() && number > 0.0,
                    "{arg} requires a positive finite value"
                );
                if arg == "--duration-sec" {
                    out.duration_sec = Some(number);
                } else {
                    out.hdr_nits = Some(number);
                }
            }
            _ => bail!("Unknown option {arg}. Use --help for usage."),
        }
    }
    Ok(out)
}

fn build_demo_snapshot(t: f32, native_size: NativeSubtitleSize, revision: u64) -> HudSnapshot {
    // 1. Scrolling bilingual radio lyrics (includes wrapped multi-line stanzas to exercise dynamic layout)
    let lyric_entries = [
        (
            "Cruising down the Vice City boulevard tonight with every neon palm reflection glowing on the wet asphalt",
            "今晚沿着罪恶都市大道一路巡航，潮湿柏油路上每一道霓虹棕榈倒影都在夜色里闪烁",
        ),
        (
            "Neon reflections dancing in the summer rain while the ocean breeze rolls through the open convertible roof",
            "霓虹倒影在夏夜雨幕中起舞，海风正顺着敞篷车顶源源不断地吹进莱昂尼达的夜色里",
        ),
        ("Turn the radio up, let the Leonida breeze roll in", "把电台声调大，让莱昂尼达的晚风吹进来"),
        ("Palm trees glowing under violet horizon skies", "棕榈树在紫罗兰色天际线下泛着微光"),
        ("We own the highway till the morning light arrives", "直到晨曦降临前，这条公路都属于我们"),
        ("Shadows fading fast in the rearview mirror glow", "后视镜微光里的暗影正飞速退去"),
    ];
    let active_idx = ((t / 2.2) as usize) % lyric_entries.len();
    let lines: Vec<LyricsLine> = lyric_entries
        .iter()
        .enumerate()
        .map(|(i, (en, zh))| LyricsLine {
            index: i,
            start_sec: i as f32 * 2.2,
            end_sec: (i + 1) as f32 * 2.2,
            source: (*en).to_string(),
            translated: (*zh).to_string(),
            is_active: i == active_idx,
            progress: if i == active_idx {
                (t % 2.2) / 2.2
            } else {
                0.0
            },
        })
        .collect();

    let lyrics = LyricsPanelState {
        visible: true,
        station_name: "Vice FM 104.5".to_string(),
        track_title: "Midnight Leonida".to_string(),
        artist: "The Flamingo Syndicate".to_string(),
        position_sec: t % (lyric_entries.len() as f32 * 2.2),
        duration_sec: lyric_entries.len() as f32 * 2.2,
        active_index: Some(active_idx),
        lines,
        alpha: 1.0,
    };

    // 2. Bottom radio program caption
    let radio_caption = RadioCaptionState {
        visible: true,
        station_name: "电台".to_string(),
        program_name: "Vice Night Talk".to_string(),
        speaker: Some("DJ".to_string()),
        source: "Traffic is backed up near Ocean Beach — watch out for speed traps!".to_string(),
        translated: "海滨大道附近交通堵成一片，大家开车当心测速埋伏！".to_string(),
        alpha: 1.0,
    };

    // 3. Minimalist GTA VI native-style 3D overhead pedestrian captions (drifting + zooming smoothly)
    let drift = (t * 0.8).sin() * 0.035;
    let scale_wave = (0.88 + 0.14 * (t * 1.1).sin()).clamp(0.65, 1.05);
    let fade_wave = (0.75 + 0.25 * (t * 1.4).sin()).clamp(0.0, 1.0);
    let overhead_captions = vec![
        OverheadCaption {
            entity_id: 101,
            screen_x: 0.34 + drift,
            screen_y: 0.42,
            distance_m: 6.5,
            distance_scale: scale_wave,
            alpha: 1.0,
            source: if ((t / 3.5) as u32).is_multiple_of(2) {
                "Hey! Watch where you're driving that thing!".to_string()
            } else {
                "Whoa, slow down! You almost clipped me!".to_string()
            },
            translated: if ((t / 3.5) as u32).is_multiple_of(2) {
                "喂！开这破车看点路行不行！".to_string()
            } else {
                "慢点开！差点就擦到我了！".to_string()
            },
        },
        OverheadCaption {
            entity_id: 102,
            screen_x: 0.56 - drift * 0.7,
            screen_y: 0.46,
            distance_m: 11.2,
            distance_scale: 0.88,
            alpha: fade_wave,
            source: "Did you see how fast that coupe just took the corner?".to_string(),
            translated: "你看见刚才那辆双门跑车过弯有多快了吗？".to_string(),
        },
        OverheadCaption {
            entity_id: 103,
            screen_x: 0.57 - drift * 0.6,
            screen_y: 0.48,
            distance_m: 13.8,
            distance_scale: 0.82,
            alpha: 0.92,
            source: "Cops are already all over the pier.".to_string(),
            translated: "码头那边已经全是条子了。".to_string(),
        },
    ];

    // Dispatch board and lower radio line
    let police = PoliceHudState {
        visible: true,
        wanted_level: 3,
        visual_state: if ((t as u32) / 4).is_multiple_of(2) {
            PoliceVisualState::VisualConfirmed
        } else {
            PoliceVisualState::VisualLost
        },
        visual_headline: String::new(),
        visual_age_sec: t % 4.0,
        report_age_sec: t % 4.0,
        mobility_age_sec: t % 4.0,
        tracker_age_sec: t % 10.0,
        mobility_text: Some("银色双门跑车".to_string()),
        location_text: Some("海滨大道北段".to_string()),
        location_age_sec: t % 8.0,
        tracker_text: Some("收到追踪器通报".to_string()),
        threat_tags: vec!["持械".to_string(), "高速逃逸".to_string()],
        suspects_count_label: Some("2 名嫌疑人".to_string()),
        suspects: vec![
            PoliceSuspectCard {
                label: "嫌疑人 A".to_string(),
                appearance: "短发 · 墨镜".to_string(),
                clothing: ClothingSnapshot {
                    top: Some("白衬衫".to_string()),
                    top_color_hex: Some(0xEAEAEA),
                    bottom: Some("深蓝牛仔裤".to_string()),
                    bottom_color_hex: Some(0x28456E),
                    full_body: None,
                    headgear: None,
                },
            },
            PoliceSuspectCard {
                label: "嫌疑人 B".to_string(),
                appearance: "长发 · 中等身材".to_string(),
                clothing: ClothingSnapshot {
                    top: Some("灰色夹克".to_string()),
                    top_color_hex: Some(0x979997),
                    headgear: Some("棒球帽".to_string()),
                    ..Default::default()
                },
            },
        ],
        deployments: vec![
            DeploymentItem {
                unit_label: "空中支援 1 号".to_string(),
                stage_label: "已就位".to_string(),
                direction: Some("东南方向".to_string()),
                age_sec: t % 18.0,
                remaining_sec: (18.0 - (t % 18.0)).max(1.0),
                is_urgent: true,
            },
            DeploymentItem {
                unit_label: "路障拦截组".to_string(),
                stage_label: "正在部署".to_string(),
                direction: Some("主桥出口".to_string()),
                age_sec: t % 12.0,
                remaining_sec: (12.0 - (t % 12.0)).max(1.0),
                is_urgent: false,
            },
        ],
        major_event: MajorEventBanner {
            visible: true,
            title: "警用直升机已介入追捕".to_string(),
            detail: "海滨大道北段空中锁定中".to_string(),
            alpha: 1.0,
        },
        caption_source: "All units, suspect heading north on Ocean Drive at high speed."
            .to_string(),
        caption_translated: "各单位注意，嫌犯正沿海洋大道向北高速逃窜。".to_string(),
        caption_visible: true,
        card_alpha: 1.0,
        caption_alpha: 1.0,
    };

    HudSnapshot {
        settings: None,
        layout_cursor: None,
        revision,
        visible: true,
        native_subtitle_size: native_size,
        lyrics,
        radio_caption,
        overhead_captions,
        police,
        probe_status: Some(format!("LeonidaSub Preview | NativeSize={native_size:?}")),
    }
}

fn is_key_pressed(vk: i32) -> bool {
    unsafe { (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 }
}

fn main() -> Result<()> {
    if std::env::args().any(|a| matches!(a.as_str(), "-h" | "--help")) {
        println!(
            "leonida-preview [--smoke] [--duration-sec SECONDS] [--sdr] [--hdr-nits NITS] [--backend dcomp|single_swapchain|layered]"
        );
        return Ok(());
    }
    let args = parse_args(std::env::args().skip(1))?;

    let mut cfg = LeonidaConfig::default();
    if let Some(nits) = args.hdr_nits {
        cfg.render.hdr_white_level = HdrWhiteLevelMode::FixedNits(nits);
    }

    let config = Arc::new(RwLock::new(cfg));
    let snapshot = Arc::new(RwLock::new(build_demo_snapshot(
        0.0,
        NativeSubtitleSize::Medium,
        1,
    )));

    let mut host = OverlayHost::start(
        Arc::clone(&snapshot),
        Arc::clone(&config),
        OverlayHostOptions {
            target_hwnd: 0,
            force_sdr: args.force_sdr,
            backend_override: args.backend,
        },
    )?;

    let report = host.init_report().clone();
    println!(
        "[leonida-preview] Backend={} initialized: {}x{} | mode={} | format={:?} | paper_white={:.1} nits (white_scale={:.3}, os_sdr_white={:.1} nits)",
        report.backend.as_str(),
        report.width,
        report.height,
        if report.display_info.is_hdr { "HDR10 scRGB" } else { "SDR" },
        report.display_info.swapchain_format,
        report.display_info.paper_white_nits,
        report.display_info.white_scale,
        report.os_sdr_white_nits
    );
    println!(
        "[leonida-preview] Fonts: native=\"{}\" | ui=\"{}\"",
        report.native_font_family, report.ui_font_family
    );
    if !args.smoke {
        println!("[leonida-preview] Controls: [Esc] Quit | [S] Native Subtitle Size | [H] HDR White Level | [B] Bilingual/TargetOnly");
    }

    let start = Instant::now();
    let mut revision = 1u64;
    let mut native_size = NativeSubtitleSize::Medium;
    let mut hdr_preset = 0usize; // 0=Auto, 1=250, 2=500
    let mut bilingual_all = false;
    let mut prev_s = false;
    let mut prev_h = false;
    let mut prev_b = false;

    loop {
        let elapsed = start.elapsed().as_secs_f32();
        if let Some(max_sec) = args.duration_sec {
            if elapsed >= max_sec {
                break;
            }
        }

        if !args.smoke {
            if is_key_pressed(0x1B) {
                // VK_ESCAPE
                break;
            }
            let cur_s = is_key_pressed('S' as i32);
            if cur_s && !prev_s {
                native_size = match native_size {
                    NativeSubtitleSize::Small => NativeSubtitleSize::Medium,
                    NativeSubtitleSize::Medium => NativeSubtitleSize::Large,
                    _ => NativeSubtitleSize::Small,
                };
                println!("[leonida-preview] NativeSubtitleSize -> {native_size:?}");
            }
            prev_s = cur_s;

            let cur_h = is_key_pressed('H' as i32);
            if cur_h && !prev_h {
                hdr_preset = (hdr_preset + 1) % 3;
                let mode = match hdr_preset {
                    0 => HdrWhiteLevelMode::Auto,
                    1 => HdrWhiteLevelMode::FixedNits(250.0),
                    _ => HdrWhiteLevelMode::FixedNits(500.0),
                };
                config.write().render.hdr_white_level = mode;
                println!("[leonida-preview] HDR White Level -> {mode:?}");
            }
            prev_h = cur_h;

            let cur_b = is_key_pressed('B' as i32);
            if cur_b && !prev_b {
                bilingual_all = !bilingual_all;
                let mode = if bilingual_all {
                    ChannelDisplayMode::Bilingual
                } else {
                    ChannelDisplayMode::TargetOnly
                };
                let mut c = config.write();
                c.radio.display = mode;
                c.npc.display = mode;
                c.police.display = mode;
                println!("[leonida-preview] Radio/NPC/Police display -> {mode:?}");
            }
            prev_b = cur_b;
        }

        revision += 1;
        *snapshot.write() = build_demo_snapshot(elapsed, native_size, revision);
        thread::sleep(Duration::from_millis(16));
    }

    host.stop();
    println!(
        "[leonida-preview] Clean exit after {:.2}s ({} ticks).",
        start.elapsed().as_secs_f32(),
        revision
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_preview_arguments_cannot_start_an_unbounded_test() {
        for bad in [
            "--smok",
            "--duration-sec",
            "--hdr-nits -20",
            "--duration-sec nan",
            "--duration-sec inf",
            "--backend",
            "--backend vulkan",
        ] {
            assert!(parse_args(bad.split_whitespace().map(String::from)).is_err());
        }
        let ok = parse_args(
            ["--smoke", "--sdr", "--backend", "layered"]
                .into_iter()
                .map(String::from),
        )
        .unwrap();
        assert_eq!(ok.backend, Some(RenderBackend::Layered));
    }
    #[test]
    fn sample_timing_and_suspect_count_agree_with_the_panel() {
        let snap = build_demo_snapshot(3.2, NativeSubtitleSize::Medium, 1);
        assert_eq!(snap.lyrics.active_index, Some(1));
        assert_eq!(snap.police.suspects.len(), 2);
        assert!(snap.police.suspects_count_label.unwrap().starts_with('2'));
    }
}
