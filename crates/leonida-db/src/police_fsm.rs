use leonida_core::{
    ClothingSnapshot, DeploymentItem, MajorEventBanner, PoliceHudState, PoliceLayoutConfig,
    PoliceSuspectCard, PoliceVisualState,
};
use serde_json::Value;

#[derive(Debug, Clone)]
struct DeploymentEntry {
    unit_label: String,
    stage_label: String,
    direction: Option<String>,
    remaining_sec: f32,
    is_urgent: bool,
}

#[derive(Debug, Clone)]
pub struct PoliceDispatchFsm {
    cfg: PoliceLayoutConfig,
    wanted_level: u8,
    visual_state: PoliceVisualState,
    visual_headline: String,
    visual_age_sec: f32,
    mobility_text: Option<String>,
    mobility_age_sec: f32,
    location_text: Option<String>,
    location_age_sec: f32,
    threat_tags: Vec<(String, f32)>,
    suspects_count_label: Option<String>,
    suspects: Vec<PoliceSuspectCard>,
    suspects_age_sec: f32,
    deployments: Vec<DeploymentEntry>,
    major_event_title: String,
    major_event_detail: String,
    major_event_remaining_sec: f32,
    caption_source: String,
    caption_translated: String,
    caption_remaining_sec: f32,
    idle_age_sec: f32,
}

impl Default for PoliceDispatchFsm {
    fn default() -> Self {
        Self::new(PoliceLayoutConfig::default())
    }
}

impl PoliceDispatchFsm {
    pub fn new(cfg: PoliceLayoutConfig) -> Self {
        Self {
            cfg,
            wanted_level: 0,
            visual_state: PoliceVisualState::None,
            visual_headline: String::new(),
            visual_age_sec: 0.0,
            mobility_text: None,
            mobility_age_sec: 0.0,
            location_text: None,
            location_age_sec: 0.0,
            threat_tags: Vec::new(),
            suspects_count_label: None,
            suspects: Vec::new(),
            suspects_age_sec: 0.0,
            deployments: Vec::new(),
            major_event_title: String::new(),
            major_event_detail: String::new(),
            major_event_remaining_sec: 0.0,
            caption_source: String::new(),
            caption_translated: String::new(),
            caption_remaining_sec: 0.0,
            idle_age_sec: 0.0,
        }
    }

    pub fn set_config(&mut self, cfg: PoliceLayoutConfig) {
        self.cfg = cfg;
    }

    /// Update native wanted level; when `wanted_level == 0`, immediately clear all tactical state.
    pub fn set_wanted_level(&mut self, wanted_level: u8) {
        self.wanted_level = wanted_level;
        if wanted_level == 0 {
            self.clear();
        }
    }

    pub fn clear(&mut self) {
        self.visual_state = PoliceVisualState::None;
        self.visual_headline.clear();
        self.visual_age_sec = 0.0;
        self.mobility_text = None;
        self.mobility_age_sec = 0.0;
        self.location_text = None;
        self.location_age_sec = 0.0;
        self.threat_tags.clear();
        self.suspects_count_label = None;
        self.suspects.clear();
        self.suspects_age_sec = 0.0;
        self.deployments.clear();
        self.major_event_title.clear();
        self.major_event_detail.clear();
        self.major_event_remaining_sec = 0.0;
        self.caption_source.clear();
        self.caption_translated.clear();
        self.caption_remaining_sec = 0.0;
        self.idle_age_sec = 0.0;
    }

    /// Advance timers by `dt_sec`.
    pub fn tick(&mut self, dt_sec: f32) {
        if dt_sec <= 0.0 {
            return;
        }
        self.idle_age_sec += dt_sec;

        if self.visual_state != PoliceVisualState::None {
            self.visual_age_sec += dt_sec;
            if self.visual_age_sec >= self.cfg.fact_expire_sec {
                self.visual_state = PoliceVisualState::None;
                self.visual_headline.clear();
            }
        }

        if self.mobility_text.is_some() {
            self.mobility_age_sec += dt_sec;
            if self.mobility_age_sec >= self.cfg.fact_expire_sec {
                self.mobility_text = None;
            }
        }

        if self.location_text.is_some() {
            self.location_age_sec += dt_sec;
            if self.location_age_sec >= self.cfg.fact_expire_sec {
                self.location_text = None;
            }
        }

        self.threat_tags.retain_mut(|(_, age)| {
            *age += dt_sec;
            *age < self.cfg.fact_expire_sec
        });

        if !self.suspects.is_empty() || self.suspects_count_label.is_some() {
            self.suspects_age_sec += dt_sec;
            if self.suspects_age_sec >= self.cfg.fact_expire_sec {
                self.suspects.clear();
                self.suspects_count_label = None;
            }
        }

        self.deployments.retain_mut(|d| {
            d.remaining_sec -= dt_sec;
            d.remaining_sec > 0.0
        });

        if self.major_event_remaining_sec > 0.0 {
            self.major_event_remaining_sec = (self.major_event_remaining_sec - dt_sec).max(0.0);
        }

        if self.caption_remaining_sec > 0.0 {
            self.caption_remaining_sec = (self.caption_remaining_sec - dt_sec).max(0.0);
            if self.caption_remaining_sec == 0.0 {
                self.caption_source.clear();
                self.caption_translated.clear();
            }
        }
    }

    /// Apply a `ui_annotation` JSON payload (from `police-metadata.sqlite` or live dispatch event)
    /// plus optional subtitle caption text and duration.
    pub fn apply_annotation(
        &mut self,
        ui_annotation_json: &str,
        caption_source: Option<&str>,
        caption_translated: Option<&str>,
        caption_duration_sec: f32,
    ) {
        self.idle_age_sec = 0.0;

        if let (Some(src), Some(zh)) = (caption_source, caption_translated) {
            if !src.is_empty() || !zh.is_empty() {
                self.caption_source = src.to_string();
                self.caption_translated = zh.to_string();
                self.caption_remaining_sec = caption_duration_sec.max(1.5);
            }
        }

        let Ok(v) = serde_json::from_str::<Value>(ui_annotation_json) else {
            return;
        };

        // Support both full `audio_metadata.metadata_json` wrapper (`{ "ui_annotation": { "effects": [...] } }`)
        // and direct `ui_annotation` / legacy flat JSON payloads.
        let ua = v.get("ui_annotation").unwrap_or(&v);
        if let Some(effects) = ua.get("effects").and_then(|x| x.as_array()) {
            self.apply_structured_effects(effects);
            return;
        }

        if v.get("clear").and_then(|x| x.as_bool()) == Some(true) {
            self.clear();
            return;
        }

        if let Some(vis) = v.get("visual") {
            if let Some(st) = vis.get("state").and_then(|x| x.as_str()) {
                self.visual_state = match st {
                    "confirmed" | "visual_confirmed" => PoliceVisualState::VisualConfirmed,
                    "lost" | "visual_lost" => PoliceVisualState::VisualLost,
                    "searching" => PoliceVisualState::Searching,
                    _ => PoliceVisualState::None,
                };
                self.visual_age_sec = 0.0;
            }
            if let Some(hl) = vis.get("headline").and_then(|x| x.as_str()) {
                self.visual_headline = hl.to_string();
            }
        }

        if let Some(mob) = v.get("mobility").and_then(|x| x.as_str()) {
            self.mobility_text = Some(mob.to_string());
            self.mobility_age_sec = 0.0;
        }

        if let Some(loc) = v.get("location").and_then(|x| x.as_str()) {
            self.location_text = Some(loc.to_string());
            self.location_age_sec = 0.0;
        }

        if let Some(tags) = v.get("threat_tags").and_then(|x| x.as_array()) {
            for t in tags.iter().filter_map(|x| x.as_str()) {
                if let Some(existing) = self.threat_tags.iter_mut().find(|(name, _)| name == t) {
                    existing.1 = 0.0;
                } else {
                    self.threat_tags.push((t.to_string(), 0.0));
                }
            }
        }

        if let Some(cnt) = v.get("suspects_count_label").and_then(|x| x.as_str()) {
            self.suspects_count_label = Some(cnt.to_string());
            self.suspects_age_sec = 0.0;
        }

        if let Some(arr) = v.get("suspects").and_then(|x| x.as_array()) {
            self.suspects = arr
                .iter()
                .map(|s| {
                    let clothing = s.get("clothing").map(parse_clothing).unwrap_or_default();
                    PoliceSuspectCard {
                        label: s.get("label").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
                        appearance: s.get("appearance").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
                        clothing,
                    }
                })
                .collect();
            self.suspects_age_sec = 0.0;
        }

        if let Some(deps) = v.get("deployments").and_then(|x| x.as_array()) {
            for d in deps {
                let unit = d.get("unit_label").and_then(|x| x.as_str()).unwrap_or_default().to_string();
                let stage = d.get("stage_label").and_then(|x| x.as_str()).unwrap_or_default().to_string();
                let direction = d.get("direction").and_then(|x| x.as_str()).map(|s| s.to_string());
                let is_urgent = d.get("is_urgent").and_then(|x| x.as_bool()).unwrap_or(false);

                if let Some(existing) = self.deployments.iter_mut().find(|e| e.unit_label == unit) {
                    existing.stage_label = stage;
                    if direction.is_some() {
                        existing.direction = direction;
                    }
                    existing.is_urgent = is_urgent;
                    // Extend same unit by 5s, capped at configured deployment_duration_sec
                    existing.remaining_sec = (existing.remaining_sec + 5.0).min(self.cfg.deployment_duration_sec);
                } else if !unit.is_empty() {
                    self.deployments.push(DeploymentEntry {
                        unit_label: unit,
                        stage_label: stage,
                        direction,
                        remaining_sec: self.cfg.deployment_duration_sec,
                        is_urgent,
                    });
                }
            }
        }

        if let Some(me) = v.get("major_event") {
            let title = me.get("title").and_then(|x| x.as_str()).unwrap_or_default();
            let detail = me.get("detail").and_then(|x| x.as_str()).unwrap_or_default();
            if !title.is_empty() || !detail.is_empty() {
                self.major_event_title = title.to_string();
                self.major_event_detail = detail.to_string();
                self.major_event_remaining_sec = self.cfg.major_event_duration_sec;
            }
        }
    }

    fn apply_structured_effects(&mut self, effects: &[Value]) {
        for eff in effects {
            let target = eff.get("target").and_then(|x| x.as_str()).unwrap_or_default();
            let op = eff.get("operation").and_then(|x| x.as_str()).unwrap_or("set");
            let vals = eff.get("values");

            match target {
                "visual" => {
                    if op == "clear" {
                        self.visual_state = PoliceVisualState::None;
                        self.visual_headline.clear();
                    } else if let Some(st) = vals.and_then(|v| v.get("state")).and_then(|x| x.as_str()) {
                        let (next_state, headline) = match st {
                            "confirmed" | "sighted" | "visual_confirmed" | "locked" => {
                                (PoliceVisualState::VisualConfirmed, "警方目击锁定")
                            }
                            "lost" | "visual_lost" => (PoliceVisualState::VisualLost, "目击丢失"),
                            "searching" => (PoliceVisualState::Searching, "正在搜捕"),
                            "reported" => (PoliceVisualState::Searching, "接警通报"),
                            _ => (PoliceVisualState::Searching, "警情动态"),
                        };
                        self.visual_state = next_state;
                        self.visual_headline = headline.to_string();
                        self.visual_age_sec = 0.0;
                    }
                }
                "search" => {
                    if op == "clear" && self.visual_state == PoliceVisualState::Searching {
                        self.visual_state = PoliceVisualState::None;
                        self.visual_headline.clear();
                    } else if op != "clear" && self.visual_state != PoliceVisualState::VisualConfirmed {
                        self.visual_state = PoliceVisualState::Searching;
                        self.visual_headline = "正在搜捕".to_string();
                        self.visual_age_sec = 0.0;
                    }
                }
                "wantedPhase" => {
                    let st = vals
                        .and_then(|v| v.get("state"))
                        .and_then(|x| x.as_str())
                        .unwrap_or_default();
                    if matches!(st, "cleared" | "called_off" | "stand_down") {
                        self.clear();
                    } else if self.visual_state == PoliceVisualState::None {
                        self.visual_state = PoliceVisualState::Searching;
                        self.visual_headline = "接警通报".to_string();
                        self.visual_age_sec = 0.0;
                    }
                }
                "location" => {
                    if op == "clear" {
                        self.location_text = None;
                    } else if let Some(place) = vals.and_then(|v| v.get("place")).and_then(|x| x.as_str()) {
                        if !place.is_empty() {
                            self.location_text = Some(place.to_string());
                            self.location_age_sec = 0.0;
                        }
                    }
                }
                "mobility" => {
                    if op == "clear" {
                        self.mobility_text = None;
                    } else if let Some(v) = vals {
                        let mode_zh = match v.get("mode").and_then(|x| x.as_str()).unwrap_or_default() {
                            "vehicle" => "驾车",
                            "foot" | "on_foot" => "徒步",
                            "boat" | "water" => "水路",
                            "air" | "aircraft" => "空中",
                            other => other,
                        };
                        let color = v.get("colorLabel").and_then(|x| x.as_str()).unwrap_or_default();
                        let vclass = v
                            .get("vehicleClass")
                            .and_then(|x| x.as_str())
                            .or_else(|| v.get("label").and_then(|x| x.as_str()))
                            .unwrap_or_default();
                        let parts: Vec<&str> = [mode_zh, color, vclass]
                            .into_iter()
                            .filter(|s| !s.is_empty())
                            .collect();
                        if !parts.is_empty() {
                            self.mobility_text = Some(parts.join(" · "));
                            self.mobility_age_sec = 0.0;
                        }
                    }
                }
                "threat" => {
                    if let Some(v) = vals {
                        for key in ["label", "weaponClass"] {
                            if let Some(tag) = v.get(key).and_then(|x| x.as_str()).filter(|s| !s.is_empty()) {
                                if let Some(existing) = self.threat_tags.iter_mut().find(|(n, _)| n == tag) {
                                    existing.1 = 0.0;
                                } else {
                                    self.threat_tags.push((tag.to_string(), 0.0));
                                }
                            }
                        }
                    }
                }
                "suspects" => {
                    if op == "clear" {
                        self.suspects_count_label = None;
                    } else if let Some(lbl) = vals.and_then(|v| v.get("label")).and_then(|x| x.as_str()) {
                        if !lbl.is_empty() {
                            self.suspects_count_label = Some(lbl.to_string());
                            self.suspects_age_sec = 0.0;
                        }
                    }
                }
                "clothing" => {
                    if let Some(parts) = vals.and_then(|v| v.get("parts")).and_then(|x| x.as_object()) {
                        if self.suspects.is_empty() {
                            self.suspects.push(PoliceSuspectCard {
                                label: "嫌疑人".to_string(),
                                appearance: String::new(),
                                clothing: ClothingSnapshot::default(),
                            });
                        }
                        let card = &mut self.suspects[0];
                        for (part_name, pval) in parts {
                            let desc = pval
                                .get("description")
                                .and_then(|x| x.as_str())
                                .or_else(|| pval.get("type").and_then(|x| x.as_str()))
                                .map(|s| s.to_string());
                            let hex = pval
                                .get("colorKey")
                                .and_then(|x| x.as_str())
                                .and_then(color_key_to_hex);
                            match part_name.as_str() {
                                "top" => {
                                    card.clothing.top = if op == "clear" { None } else { desc };
                                    card.clothing.top_color_hex = if op == "clear" { None } else { hex };
                                }
                                "bottom" => {
                                    card.clothing.bottom = if op == "clear" { None } else { desc };
                                    card.clothing.bottom_color_hex = if op == "clear" { None } else { hex };
                                }
                                "fullBody" | "full_body" | "outfit" => {
                                    card.clothing.full_body = if op == "clear" { None } else { desc };
                                }
                                "headwear" | "headgear" | "hat" | "mask" => {
                                    card.clothing.headgear = if op == "clear" { None } else { desc };
                                }
                                _ => {}
                            }
                        }
                        self.suspects_age_sec = 0.0;
                    }
                }
                "appearance" => {
                    if let Some(attrs) = vals.and_then(|v| v.get("attributes")).and_then(|x| x.as_object()) {
                        let mut bits: Vec<String> = Vec::new();
                        for av in attrs.values() {
                            if let Some(d) = av.get("description").and_then(|x| x.as_str()).filter(|s| !s.is_empty()) {
                                bits.push(d.to_string());
                            }
                        }
                        if !bits.is_empty() {
                            if self.suspects.is_empty() {
                                self.suspects.push(PoliceSuspectCard {
                                    label: "嫌疑人".to_string(),
                                    appearance: bits.join(" · "),
                                    clothing: ClothingSnapshot::default(),
                                });
                            } else {
                                self.suspects[0].appearance = bits.join(" · ");
                            }
                            self.suspects_age_sec = 0.0;
                        }
                    }
                }
                "deployment" => {
                    if let Some(v) = vals {
                        let unit = v
                            .get("unit")
                            .and_then(|x| x.as_str())
                            .unwrap_or_default()
                            .to_string();
                        let stage_raw = v.get("stage").and_then(|x| x.as_str()).unwrap_or_default();
                        let stage = match stage_raw {
                            "ordered" => "已派遣",
                            "en_route" | "responding" => "赶赴中",
                            "arrived" | "on_scene" => "已抵达",
                            "deployed" => "已部署",
                            other => other,
                        }
                        .to_string();
                        let direction = v.get("direction").and_then(|x| x.as_str()).map(|s| s.to_string());
                        let is_urgent = matches!(stage_raw, "arrived" | "deployed")
                            || unit.contains("SWAT")
                            || unit.contains("特警")
                            || unit.contains("直升机");
                        if !unit.is_empty() {
                            if let Some(existing) = self.deployments.iter_mut().find(|e| e.unit_label == unit) {
                                existing.stage_label = stage;
                                if direction.is_some() {
                                    existing.direction = direction;
                                }
                                existing.is_urgent = is_urgent;
                                existing.remaining_sec =
                                    (existing.remaining_sec + 5.0).min(self.cfg.deployment_duration_sec);
                            } else {
                                self.deployments.push(DeploymentEntry {
                                    unit_label: unit,
                                    stage_label: stage,
                                    direction,
                                    remaining_sec: self.cfg.deployment_duration_sec,
                                    is_urgent,
                                });
                            }
                        }
                    }
                }
                "majorEvent" => {
                    if let Some(v) = vals {
                        let title = v
                            .get("label")
                            .and_then(|x| x.as_str())
                            .or_else(|| v.get("kind").and_then(|x| x.as_str()))
                            .unwrap_or_default();
                        let detail = v.get("detail").and_then(|x| x.as_str()).unwrap_or_default();
                        if !title.is_empty() || !detail.is_empty() {
                            self.major_event_title = title.to_string();
                            self.major_event_detail = detail.to_string();
                            self.major_event_remaining_sec = self.cfg.major_event_duration_sec;
                        }
                    }
                }
                _ => {}
            }
        }
    }

    pub fn snapshot(&self) -> PoliceHudState {
        let has_card_facts = self.visual_state != PoliceVisualState::None
            || self.mobility_text.is_some()
            || self.location_text.is_some()
            || !self.threat_tags.is_empty()
            || !self.suspects.is_empty()
            || !self.deployments.is_empty();

        let card_visible = has_card_facts && self.idle_age_sec < self.cfg.status_idle_timeout_sec;
        let major_visible = self.major_event_remaining_sec > 0.0;
        let caption_visible = self.caption_remaining_sec > 0.0;
        let visible = self.wanted_level > 0 && (card_visible || major_visible || caption_visible);

        PoliceHudState {
            visible,
            wanted_level: self.wanted_level,
            visual_state: self.visual_state,
            visual_headline: self.visual_headline.clone(),
            visual_age_sec: self.visual_age_sec,
            mobility_text: self.mobility_text.clone(),
            location_text: self.location_text.clone(),
            location_age_sec: self.location_age_sec,
            threat_tags: self.threat_tags.iter().map(|(t, _)| t.clone()).collect(),
            suspects_count_label: self.suspects_count_label.clone(),
            suspects: self.suspects.clone(),
            deployments: self
                .deployments
                .iter()
                .map(|d| DeploymentItem {
                    unit_label: d.unit_label.clone(),
                    stage_label: d.stage_label.clone(),
                    direction: d.direction.clone(),
                    remaining_sec: d.remaining_sec,
                    is_urgent: d.is_urgent,
                })
                .collect(),
            major_event: MajorEventBanner {
                visible: major_visible,
                title: self.major_event_title.clone(),
                detail: self.major_event_detail.clone(),
                alpha: if major_visible { 1.0 } else { 0.0 },
            },
            caption_source: self.caption_source.clone(),
            caption_translated: self.caption_translated.clone(),
            caption_visible,
            card_alpha: if card_visible { 1.0 } else { 0.0 },
            caption_alpha: if caption_visible { 1.0 } else { 0.0 },
        }
    }
}

fn parse_clothing(v: &Value) -> ClothingSnapshot {
    ClothingSnapshot {
        top: v.get("top").and_then(|x| x.as_str()).map(|s| s.to_string()),
        top_color_hex: v.get("top_color_hex").and_then(|x| x.as_u64()).map(|n| n as u32),
        bottom: v.get("bottom").and_then(|x| x.as_str()).map(|s| s.to_string()),
        bottom_color_hex: v.get("bottom_color_hex").and_then(|x| x.as_u64()).map(|n| n as u32),
        full_body: v.get("full_body").and_then(|x| x.as_str()).map(|s| s.to_string()),
        headgear: v.get("headgear").and_then(|x| x.as_str()).map(|s| s.to_string()),
    }
}

fn color_key_to_hex(key: &str) -> Option<u32> {
    match key.trim().to_ascii_lowercase().as_str() {
        "black" | "dark" => Some(0x23262B),
        "white" | "cream" | "ivory" => Some(0xEAECEF),
        "gray" | "grey" | "silver" | "charcoal" => Some(0x7C8490),
        "brown" | "maroon" | "burgundy" => Some(0x7A4B2A),
        "tan" | "beige" | "khaki" | "sand" => Some(0xC2AA82),
        "red" | "crimson" => Some(0xC83A3A),
        "orange" | "coral" => Some(0xD9762C),
        "yellow" | "gold" | "mustard" => Some(0xD4B238),
        "green" | "olive" | "teal" | "lime" => Some(0x3E7D4A),
        "blue" | "navy" | "denim" | "cyan" | "turquoise" => Some(0x3B6EA5),
        "purple" | "violet" | "lavender" => Some(0x7A4FA3),
        "pink" | "magenta" => Some(0xD46A92),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fsm_transitions_timeouts_and_wanted_zero_clear() {
        let mut fsm = PoliceDispatchFsm::default();
        fsm.set_wanted_level(3);

        let ann = r#"{
            "visual": {"state": "confirmed", "headline": "目击确认"},
            "mobility": "驾驶黑色跑车",
            "location": "Vice Beach",
            "threat_tags": ["持械"],
            "suspects_count_label": "2 名嫌疑人",
            "suspects": [{"label": "主犯", "appearance": "高个", "clothing": {"top": "夹克", "top_color_hex": 16711680}}],
            "deployments": [{"unit_label": "K9", "stage_label": "合围中", "direction": "东北", "is_urgent": true}],
            "major_event": {"title": "重型增援", "detail": "特警直升机已起飞"}
        }"#;

        fsm.apply_annotation(ann, Some("Suspect spotted!"), Some("发现嫌疑人！"), 4.0);
        let s = fsm.snapshot();
        assert!(s.visible);
        assert_eq!(s.visual_state, PoliceVisualState::VisualConfirmed);
        assert_eq!(s.suspects[0].clothing.top_color_hex, Some(0xFF0000));
        assert!(s.major_event.visible);
        assert!(s.caption_visible);

        // Same unit deployment extends by 5s (capped at 20s)
        fsm.tick(10.0);
        assert!(!fsm.snapshot().major_event.visible); // > 6.5s
        assert!(!fsm.snapshot().caption_visible); // > 4.0s
        fsm.apply_annotation(
            r#"{"deployments":[{"unit_label":"K9","stage_label":"已抵达","is_urgent":true}]}"#,
            None,
            None,
            0.0,
        );
        assert!((fsm.snapshot().deployments[0].remaining_sec - 15.0).abs() < 0.01);

        // Idle timeout at 30s hides card
        fsm.tick(31.0);
        assert_eq!(fsm.snapshot().card_alpha, 0.0);

        // Wanted level 0 clears immediately
        fsm.apply_annotation(r#"{"location":"Downtown"}"#, None, None, 0.0);
        assert!(fsm.snapshot().visible);
        fsm.set_wanted_level(0);
        assert!(!fsm.snapshot().visible);
        assert_eq!(fsm.snapshot().location_text, None);
    }
}
