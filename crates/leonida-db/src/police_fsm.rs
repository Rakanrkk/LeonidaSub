use leonida_core::{
    ChannelDisplayMode, ClothingSnapshot, DeploymentItem, MajorEventBanner, PoliceHudState,
    PoliceLayoutConfig, PoliceSuspectCard, PoliceVisualState,
};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
struct DeploymentEntry {
    unit_label: String,
    stage: String,
    direction: Option<String>,
    remaining_sec: f32,
    is_urgent: bool,
}

#[derive(Debug, Clone, Default)]
struct Suspect {
    subject: String,
    card: PoliceSuspectCard,
    appearance: BTreeMap<String, String>,
    clothing_types: BTreeMap<&'static str, String>,
    age_sec: f32,
}

#[derive(Debug, Clone)]
pub struct PoliceDispatchFsm {
    cfg: PoliceLayoutConfig,
    wanted_level: u8,
    visual_state: PoliceVisualState,
    visual_headline: String,
    candidate: bool,
    visual_age_sec: f32,
    mobility_text: Option<String>,
    candidate_vehicle: bool,
    mobility_age_sec: f32,
    location_text: Option<String>,
    location_age_sec: f32,
    tracker: Option<(String, f32)>,
    threat_tags: Vec<(String, f32)>,
    suspects_count_label: Option<String>,
    suspects: Vec<Suspect>,
    count_age_sec: f32,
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
            candidate: false,
            visual_age_sec: 0.0,
            mobility_text: None,
            candidate_vehicle: false,
            mobility_age_sec: 0.0,
            location_text: None,
            location_age_sec: 0.0,
            tracker: None,
            threat_tags: Vec::new(),
            suspects_count_label: None,
            suspects: Vec::new(),
            count_age_sec: 0.0,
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

    /// End a pursuit immediately without interrupting subsequent ambient radio calls.
    pub fn set_wanted_level(&mut self, wanted_level: u8) {
        if self.wanted_level > 0 && wanted_level == 0 {
            self.clear();
        }
        self.wanted_level = wanted_level;
    }

    fn clear_visual(&mut self) {
        self.visual_state = PoliceVisualState::None;
        self.visual_headline.clear();
        self.visual_age_sec = 0.0;
        self.candidate = false;
    }

    fn clear_status(&mut self) {
        self.clear_visual();
        self.mobility_text = None;
        self.candidate_vehicle = false;
        self.mobility_age_sec = 0.0;
        self.location_text = None;
        self.location_age_sec = 0.0;
        self.tracker = None;
        self.threat_tags.clear();
        self.suspects_count_label = None;
        self.suspects.clear();
        self.count_age_sec = 0.0;
        self.deployments.clear();
    }

    fn clear_tactical(&mut self) {
        self.clear_status();
        self.major_event_title.clear();
        self.major_event_detail.clear();
        self.major_event_remaining_sec = 0.0;
    }

    pub fn clear(&mut self) {
        self.clear_tactical();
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
        if self.idle_age_sec >= self.cfg.status_idle_timeout_sec {
            self.clear_status();
        }

        if self.visual_state != PoliceVisualState::None {
            self.visual_age_sec += dt_sec;
            if self.visual_age_sec >= self.cfg.fact_expire_sec {
                self.clear_visual();
            }
        }

        if self.mobility_text.is_some() {
            self.mobility_age_sec += dt_sec;
            if self.mobility_age_sec >= self.cfg.fact_expire_sec {
                self.mobility_text = None;
                self.candidate_vehicle = false;
            }
        }

        if self.location_text.is_some() {
            self.location_age_sec += dt_sec;
            if self.location_age_sec >= self.cfg.fact_expire_sec {
                self.location_text = None;
                self.location_age_sec = 0.0;
            }
        }

        if let Some((_, age)) = &mut self.tracker {
            *age += dt_sec;
            if *age >= self.cfg.fact_expire_sec {
                self.tracker = None;
            }
        }

        self.threat_tags.retain_mut(|(_, age)| {
            *age += dt_sec;
            *age < self.cfg.fact_expire_sec
        });

        self.suspects.retain_mut(|person| {
            person.age_sec += dt_sec;
            person.age_sec < self.cfg.fact_expire_sec
        });
        if self.suspects_count_label.is_some() {
            self.count_age_sec += dt_sec;
            if self.count_age_sec >= self.cfg.fact_expire_sec {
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

    pub fn set_caption(&mut self, source: &str, translated: &str, remaining_sec: f32) {
        let src = source.trim();
        let zh = translated.trim();
        if remaining_sec > 0.0 && (!src.is_empty() || !zh.is_empty()) {
            self.caption_source = src.to_owned();
            self.caption_translated = zh.to_owned();
            self.caption_remaining_sec = remaining_sec;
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
        self.set_caption(
            caption_source.unwrap_or_default(),
            caption_translated.unwrap_or_default(),
            caption_duration_sec.max(1.5),
        );
        if self.wanted_level == 0 {
            return;
        }
        self.idle_age_sec = 0.0;

        let Ok(v) = serde_json::from_str::<Value>(ui_annotation_json) else {
            return;
        };

        // Support both full `audio_metadata.metadata_json` wrapper (`{ "ui_annotation": { "effects": [...] } }`)
        // and direct `ui_annotation` / legacy flat JSON payloads.
        let document = &v;
        let v = document.get("ui_annotation").unwrap_or(document);
        if let Some(effects) = v.get("effects").and_then(|x| x.as_array()) {
            if !effects.is_empty() {
                self.apply_structured_effects(effects);
            } else if let Some(context) = verified_context(document) {
                self.apply_structured_effects(context);
            }
            return;
        }

        if v.get("clear").and_then(|x| x.as_bool()) == Some(true) {
            self.clear();
            return;
        }

        if let Some(vis) = v.get("visual") {
            if let Some(st) = vis.get("state").and_then(|x| x.as_str()) {
                self.candidate = false;
                self.visual_state = match st {
                    "confirmed" | "visual_confirmed" => PoliceVisualState::VisualConfirmed,
                    "lost" | "visual_lost" => PoliceVisualState::VisualLost,
                    "searching" => PoliceVisualState::Searching,
                    _ => PoliceVisualState::None,
                };
                self.visual_age_sec = 0.0;
                self.visual_headline.clear();
            }
            if let Some(hl) = vis.get("headline").and_then(|x| x.as_str()) {
                self.visual_headline = hl.to_string();
            }
        }

        if let Some(mob) = v.get("mobility").and_then(|x| x.as_str()) {
            self.mobility_text = Some(mob.to_string());
            self.candidate_vehicle = false;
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
            self.count_age_sec = 0.0;
        }

        if let Some(arr) = v.get("suspects").and_then(|x| x.as_array()) {
            self.suspects = arr
                .iter()
                .enumerate()
                .map(|(i, s)| {
                    let clothing = s.get("clothing").map(parse_clothing).unwrap_or_default();
                    let card = PoliceSuspectCard {
                        label: s
                            .get("label")
                            .and_then(|x| x.as_str())
                            .unwrap_or_default()
                            .to_string(),
                        appearance: s
                            .get("appearance")
                            .and_then(|x| x.as_str())
                            .unwrap_or_default()
                            .to_string(),
                        clothing,
                    };
                    Suspect {
                        subject: format!("legacy_{i}"),
                        card,
                        ..Default::default()
                    }
                })
                .collect();
        }

        if let Some(deps) = v.get("deployments").and_then(|x| x.as_array()) {
            for d in deps {
                let unit = d
                    .get("unit_label")
                    .and_then(|x| x.as_str())
                    .unwrap_or_default()
                    .to_string();
                let stage = d
                    .get("stage_label")
                    .and_then(|x| x.as_str())
                    .unwrap_or_default()
                    .to_string();
                let direction = d
                    .get("direction")
                    .and_then(|x| x.as_str())
                    .map(|s| s.to_string());
                let is_urgent = d
                    .get("is_urgent")
                    .and_then(|x| x.as_bool())
                    .unwrap_or(false);

                if let Some(existing) = self.deployments.iter_mut().find(|e| e.unit_label == unit) {
                    existing.stage = stage;
                    if direction.is_some() {
                        existing.direction = direction;
                    }
                    existing.is_urgent = is_urgent;
                    // Extend same unit by 5s, capped at configured deployment_duration_sec
                    existing.remaining_sec =
                        (existing.remaining_sec + 5.0).min(self.cfg.deployment_duration_sec);
                } else if !unit.is_empty() {
                    self.deployments.push(DeploymentEntry {
                        unit_label: unit,
                        stage,
                        direction,
                        remaining_sec: self.cfg.deployment_duration_sec,
                        is_urgent,
                    });
                }
            }
        }

        if let Some(me) = v.get("major_event") {
            let title = me.get("title").and_then(|x| x.as_str()).unwrap_or_default();
            let detail = me
                .get("detail")
                .and_then(|x| x.as_str())
                .unwrap_or_default();
            if !title.is_empty() || !detail.is_empty() {
                self.major_event_title = title.to_string();
                self.major_event_detail = detail.to_string();
                self.major_event_remaining_sec = self.cfg.major_event_duration_sec;
            }
        }
    }

    fn apply_structured_effects(&mut self, effects: &[Value]) {
        let mut movement = [""; 4];
        for eff in effects {
            let target = eff
                .get("target")
                .and_then(|x| x.as_str())
                .unwrap_or_default();
            let op = eff
                .get("operation")
                .or_else(|| eff.get("op"))
                .and_then(Value::as_str)
                .unwrap_or("set");
            let vals = eff.get("values");
            let qualifiers = &eff["qualifiers"];
            let possible = qualifiers["certainty"] == "possible";
            let historical = qualifiers["time_scope"] == "historical";
            if (op == "clear" && (historical || possible))
                || (target == "visual" && historical)
                || (target == "wantedPhase" && possible)
            {
                continue;
            }

            match target {
                "clear" if op == "clear" => self.retract(&eff["values"]),
                "tracker" => {
                    self.tracker = eff["values"]["label"]
                        .as_str()
                        .filter(|label| op != "clear" && !label.is_empty())
                        .map(|label| (label.to_owned(), 0.0));
                }
                "visual" => {
                    if op == "clear" {
                        self.clear_visual();
                    } else if let Some(st) =
                        vals.and_then(|v| v.get("state")).and_then(|x| x.as_str())
                    {
                        let st = if possible && matches!(st, "visual" | "regained") {
                            "suspected"
                        } else {
                            st
                        };
                        let candidate = matches!(st, "reported" | "suspected");
                        if candidate
                            && matches!(
                                self.visual_state,
                                PoliceVisualState::VisualConfirmed | PoliceVisualState::VisualLost
                            )
                        {
                            continue;
                        }
                        self.candidate = candidate;
                        let (next_state, headline) = match st {
                            "visual" | "regained" | "confirmed" | "sighted"
                            | "visual_confirmed" | "locked" => {
                                (PoliceVisualState::VisualConfirmed, "警方目击锁定")
                            }
                            "lost" | "visual_lost" => (PoliceVisualState::VisualLost, "目击丢失"),
                            "searching" => (PoliceVisualState::Searching, "正在搜捕"),
                            "reported" => (PoliceVisualState::Searching, "目击通报"),
                            "suspected" => (PoliceVisualState::Searching, "疑似目击"),
                            _ => (PoliceVisualState::Searching, "警情动态"),
                        };
                        self.visual_state = next_state;
                        self.visual_headline = headline.to_string();
                        self.visual_age_sec = 0.0;
                    }
                }
                "search" => {
                    let standdown = op == "clear"
                        || vals.and_then(|v| v.get("state")).and_then(Value::as_str)
                            == Some("standdown");
                    if standdown && self.visual_state == PoliceVisualState::Searching {
                        self.clear_visual();
                    } else if !standdown && self.visual_state != PoliceVisualState::VisualConfirmed
                    {
                        self.candidate = false;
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
                    if op == "clear" || matches!(st, "cleared" | "called_off" | "stand_down") {
                        self.clear_status();
                    } else if matches!(st, "visual_lost" | "heat") {
                        self.candidate = false;
                        self.visual_state = PoliceVisualState::VisualLost;
                        self.visual_headline = "目击丢失".to_string();
                        self.visual_age_sec = 0.0;
                    } else if st == "pursuit"
                        && self.visual_state != PoliceVisualState::VisualConfirmed
                    {
                        self.candidate = false;
                        self.visual_state = PoliceVisualState::Searching;
                        self.visual_headline = "正在追捕".to_owned();
                        self.visual_age_sec = 0.0;
                    } else if self.visual_state == PoliceVisualState::None {
                        self.visual_state = PoliceVisualState::Searching;
                        self.visual_headline = "接警通报".to_string();
                        self.visual_age_sec = 0.0;
                    }
                }
                "location" => {
                    if op == "clear" {
                        self.location_text = None;
                        self.location_age_sec = 0.0;
                    } else if let Some(v) = vals {
                        let place = ["place", "direction"]
                            .into_iter()
                            .filter_map(|key| v.get(key).and_then(Value::as_str))
                            .filter(|s| !s.is_empty())
                            .collect::<Vec<_>>()
                            .join(" · ");
                        if !place.is_empty() {
                            self.location_text = Some(place);
                            self.location_age_sec = 0.0;
                        }
                    }
                }
                "mobility" => {
                    if op == "clear" {
                        movement = [""; 4];
                        self.mobility_text = None;
                        self.candidate_vehicle = false;
                    } else if let Some(v) = vals {
                        if self.mobility_text.is_some()
                            && (historical || (possible && !self.candidate_vehicle))
                        {
                            continue;
                        }
                        let mode_zh =
                            match v.get("mode").and_then(|x| x.as_str()).unwrap_or_default() {
                                "vehicle" | "car" => "驾车",
                                "motorcycle" | "bicycle" => "骑行",
                                "foot" | "on_foot" => "徒步",
                                "boat" | "water" => "水路",
                                "swimming" => "游泳",
                                "train" => "乘火车",
                                "air" | "aircraft" | "airborne" => "空中",
                                "parachute" => "跳伞",
                                "unknown" => "",
                                other => other,
                            };
                        let color = v
                            .get("colorLabel")
                            .and_then(Value::as_str)
                            .filter(|s| !s.is_empty())
                            .or_else(|| {
                                v.get("colorKey")
                                    .and_then(Value::as_str)
                                    .and_then(vehicle_color)
                            })
                            .unwrap_or_default();
                        let vehicle = ["model", "vehicleClass", "label", "description", "era"]
                            .into_iter()
                            .find_map(|key| {
                                v.get(key).and_then(Value::as_str).filter(|s| !s.is_empty())
                            })
                            .unwrap_or_default();
                        let modifier = v
                            .get("modifier")
                            .and_then(Value::as_str)
                            .unwrap_or_default();
                        // One report can replace a vehicle and supply its class in a later effect.
                        if op == "replace" {
                            movement = [""; 4];
                        }
                        for (part, value) in
                            movement.iter_mut().zip([mode_zh, color, modifier, vehicle])
                        {
                            if !value.is_empty() {
                                *part = value;
                            }
                        }
                        let parts: Vec<&str> =
                            movement.into_iter().filter(|s| !s.is_empty()).collect();
                        if !parts.is_empty() {
                            self.mobility_text = Some(parts.join(" · "));
                            self.candidate_vehicle = possible;
                            self.mobility_age_sec = 0.0;
                        } else if op == "replace" {
                            self.mobility_text = None;
                        }
                    }
                }
                "threat" => {
                    if let Some(v) = vals {
                        for key in ["label", "weaponClass", "description"] {
                            if let Some(tag) = v
                                .get(key)
                                .and_then(|x| x.as_str())
                                .filter(|s| !s.is_empty())
                            {
                                if let Some(existing) =
                                    self.threat_tags.iter_mut().find(|(n, _)| n == tag)
                                {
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
                    } else if let Some(lbl) =
                        vals.and_then(|v| v.get("label")).and_then(|x| x.as_str())
                    {
                        if !lbl.is_empty() {
                            self.suspects_count_label = Some(lbl.to_string());
                            self.count_age_sec = 0.0;
                        }
                    }
                }
                "clothing" | "appearance" => {
                    self.update_person(target, &eff["values"], op == "clear", possible);
                }
                "deployment" => {
                    if let Some(v) = vals {
                        let unit = v
                            .get("unit")
                            .and_then(|x| x.as_str())
                            .unwrap_or_default()
                            .to_string();
                        let stage_raw = v.get("stage").and_then(|x| x.as_str()).unwrap_or_default();
                        if op == "clear" || matches!(stage_raw, "withdrawn" | "unavailable") {
                            self.deployments.retain(|d| d.unit_label != unit);
                            continue;
                        }
                        let stage = stage_raw.to_owned();
                        let direction = v
                            .get("direction")
                            .and_then(|x| x.as_str())
                            .map(|s| s.to_string());
                        let is_urgent = matches!(stage_raw, "arrived" | "on_scene" | "deployed")
                            || unit.contains("SWAT")
                            || unit.contains("特警")
                            || unit.contains("直升机");
                        if !unit.is_empty() {
                            if let Some(existing) =
                                self.deployments.iter_mut().find(|e| e.unit_label == unit)
                            {
                                existing.stage = stage;
                                if direction.is_some() {
                                    existing.direction = direction;
                                }
                                existing.is_urgent = is_urgent;
                                existing.remaining_sec = (existing.remaining_sec + 5.0)
                                    .min(self.cfg.deployment_duration_sec);
                            } else {
                                self.deployments.push(DeploymentEntry {
                                    unit_label: unit,
                                    stage,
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

    fn retract(&mut self, values: &Value) {
        let scope = &values["scope"];
        if scope == "all_police_hud" {
            self.clear_tactical();
            return;
        }
        let Some(scopes) = scope.as_array() else {
            return;
        };
        for name in scopes.iter().filter_map(Value::as_str) {
            match name {
                "threat" => self.threat_tags.clear(),
                "visual"
                    if self.visual_state != PoliceVisualState::VisualConfirmed
                        || values["reference"].is_string() =>
                {
                    self.clear_visual()
                }
                "visual.candidate_match" | "suspected_visual" if self.candidate => {
                    self.clear_visual()
                }
                "vehicle" | "suspect_vehicle" => {
                    self.mobility_text = None;
                }
                "mobility.candidate_vehicle_match" if self.candidate_vehicle => {
                    self.mobility_text = None;
                }
                "appearance.name" | "appearance.identityConfirmed" => {
                    let subject = subject_id(values);
                    if let Some(person) = self.suspects.iter_mut().find(|s| s.subject == subject) {
                        if person.appearance.remove("name").is_some() {
                            person.sync_appearance();
                            self.suspects.retain(|s| !empty_suspect(&s.card));
                        }
                    }
                }
                _ => {
                    if let Some(stage) = name.strip_prefix("deployment.") {
                        let unit = values["unit"].as_str();
                        self.deployments.retain(|d| {
                            d.stage != stage || unit.is_some_and(|unit| unit != d.unit_label)
                        });
                    }
                }
            }
        }
    }

    fn update_person(&mut self, target: &str, values: &Value, clear: bool, possible: bool) {
        let subject = subject_id(values);
        let index = match self.suspects.iter().position(|s| s.subject == subject) {
            Some(i) => i,
            None if clear => return,
            None => {
                let i = self
                    .suspects
                    .partition_point(|s| s.subject.as_str() < subject);
                self.suspects.insert(
                    i,
                    Suspect {
                        subject: subject.to_owned(),
                        ..Default::default()
                    },
                );
                i
            }
        };
        let person = &mut self.suspects[index];
        if target == "clothing" {
            person.update_clothing(values, clear);
        } else {
            person.update_appearance(values, clear, possible);
        }
        if empty_suspect(&person.card) {
            self.suspects.remove(index);
        }
    }

    pub fn snapshot(&self) -> PoliceHudState {
        let enabled = self.cfg.display != ChannelDisplayMode::Off;
        let wanted = enabled && self.wanted_level > 0;
        let card_visible = wanted && self.cfg.show_status_card;
        let major_visible =
            wanted && self.cfg.show_major_event_banner && self.major_event_remaining_sec > 0.0;
        let caption_visible = enabled && self.cfg.show_caption && self.caption_remaining_sec > 0.0;
        let visible = card_visible || major_visible || caption_visible;

        PoliceHudState {
            visible,
            wanted_level: self.wanted_level,
            visual_state: self.visual_state,
            visual_headline: self.visual_headline.clone(),
            visual_age_sec: self.visual_age_sec,
            mobility_text: self.mobility_text.clone(),
            location_text: self.location_text.clone(),
            location_age_sec: self.location_age_sec,
            tracker_text: self.tracker.as_ref().map(|(label, _)| label.clone()),
            threat_tags: self.threat_tags.iter().map(|(t, _)| t.clone()).collect(),
            suspects_count_label: self.suspects_count_label.clone(),
            suspects: self
                .suspects
                .iter()
                .map(|s| s.snapshot(self.suspects.len() > 1))
                .collect(),
            deployments: self
                .deployments
                .iter()
                .map(|d| DeploymentItem {
                    unit_label: d.unit_label.clone(),
                    stage_label: deployment_label(&d.stage).to_owned(),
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

fn verified_context(document: &Value) -> Option<&[Value]> {
    let ui = &document["ui_annotation"];
    let effects = ui["contextual_effects"].as_array()?;
    if document["metadata_status"] != "verified_event"
        || ui["schema_version"] != 1
        || ui["application_scope"] != "composed_only"
        || ui["ui_relevance"] != "update"
        || ui["review_status"] != "accepted"
        || ui["native_association_verified"] != true
        || !ui["issues"].as_array()?.is_empty()
        || document["confirmed"]["events"].as_array()?.is_empty()
    {
        return None;
    }
    let [review] = ui["review_refs"].as_array()?.as_slice() else {
        return None;
    };
    let [rule] = document["confirmed"]["native_rule_hashes"]
        .as_array()?
        .as_slice()
    else {
        return None;
    };
    let (source, branch) = review.as_str()?.strip_prefix("native:")?.rsplit_once(':')?;
    branch.parse::<u32>().ok()?;
    let (_, reviewed_rule) = source.rsplit_once(':')?;
    if reviewed_rule != rule.as_str()? || !effects.iter().all(|e| bound_value(&e["values"])) {
        return None;
    }
    Some(effects)
}

fn bound_value(value: &Value) -> bool {
    match value {
        Value::Object(map) => !map.contains_key("slot") && map.values().all(bound_value),
        Value::Array(items) => items.iter().all(bound_value),
        Value::String(s) => s != "inherit_composed_subject",
        _ => true,
    }
}

fn subject_id(values: &Value) -> &str {
    match values["subjectId"].as_str().unwrap_or_default() {
        "suspect_a" | "suspect_1" | "first" => "A",
        "suspect_b" | "suspect_2" | "second" => "B",
        "suspect_c" | "suspect_3" | "third" | "reported_third_suspect" => "C",
        "additional_unassigned"
        | "additional_unattributed"
        | "unattributed_additional"
        | "additional_suspect" => "additional",
        "" | "unassigned" | "unknown" | "one_unattributed" => "unattributed",
        s if s.starts_with("unassigned_") => "unattributed",
        s => s,
    }
}

impl Suspect {
    fn snapshot(&self, multiple: bool) -> PoliceSuspectCard {
        let mut card = self.card.clone();
        if card.label.is_empty() {
            card.label = match self.subject.as_str() {
                id @ ("A" | "B" | "C") => format!("嫌疑人 {id}"),
                "additional" => "另一名嫌疑人".into(),
                "unattributed" if multiple => "身份未明".into(),
                _ => "嫌疑人".into(),
            };
        }
        card
    }

    fn sync_appearance(&mut self) {
        self.card.appearance = self
            .appearance
            .values()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(" · ");
    }

    fn update_appearance(&mut self, values: &Value, clear: bool, possible: bool) {
        let mut update = |key: &str, value: &Value| {
            if clear {
                self.appearance.remove(key);
            } else if let Some(text) = value.as_str().filter(|s| !s.is_empty()) {
                self.appearance.insert(key.to_owned(), text.to_owned());
                self.age_sec = 0.0;
            }
        };
        if let Some(attrs) = values["attributes"].as_object() {
            for (key, value) in attrs {
                update(key, &value["description"]);
            }
        }
        if let Some(key) = values["attribute"].as_str() {
            update(key, &values["description"]);
        } else if values["description"].is_string() {
            update("description", &values["description"]);
        } else if values["marking"].is_string() {
            update("marking", &values["marking"]);
        }
        if !possible && values["identityConfirmed"] == true {
            update("name", &values["name"]);
        }
        self.sync_appearance();
    }

    fn update_clothing(&mut self, values: &Value, clear: bool) {
        let removed = values["removedItemKey"]
            .as_str()
            .or_else(|| values["removedItem"].as_str());
        if !clear && values["parts"]["fullBody"]["replacement"] == true {
            for old in ["top", "bottom"] {
                update_clothing(&mut self.card.clothing, old, None);
                self.clothing_types.remove(old);
            }
        }
        let mut apply = |part: &str, item: &Value| {
            let name = match part {
                "top" => "top",
                "bottom" => "bottom",
                "fullBody" | "full_body" | "outfit" => "fullBody",
                "headwear" | "headgear" | "hat" | "mask" => "headgear",
                _ => return,
            };
            if clear {
                if let (Some(old), Some(key)) = (self.clothing_types.get(name), removed) {
                    if !old.eq_ignore_ascii_case(key) {
                        return;
                    }
                }
                self.clothing_types.remove(name);
                update_clothing(&mut self.card.clothing, name, None);
            } else {
                self.clothing_types.remove(name);
                if let Some(key) = item["typeKey"].as_str().or_else(|| item["type"].as_str()) {
                    self.clothing_types.insert(name, key.to_owned());
                }
                update_clothing(&mut self.card.clothing, name, Some(item));
                self.age_sec = 0.0;
            }
        };
        if let Some(items) = values["parts"].as_object() {
            for (part, item) in items {
                apply(part, item);
            }
        } else if clear {
            if let Some(names) = values["parts"].as_array() {
                for part in names.iter().filter_map(Value::as_str) {
                    apply(part, &Value::Null);
                }
            }
        }
    }
}

fn empty_suspect(card: &PoliceSuspectCard) -> bool {
    let clothing = &card.clothing;
    card.appearance.is_empty()
        && clothing.top.is_none()
        && clothing.bottom.is_none()
        && clothing.full_body.is_none()
        && clothing.headgear.is_none()
}

fn deployment_label(stage_raw: &str) -> &str {
    match stage_raw {
        "ordered" | "dispatched" => "已派遣",
        "requested" => "已请求",
        "expected" => "预计增援",
        "deploying" => "部署中",
        "withdrawing" => "撤离中",
        "refueling" => "加油中",
        "reported" => "已通报",
        "en_route" | "responding" => "赶赴中",
        "arrived" | "on_scene" => "已抵达",
        "arriving" => "即将抵达",
        "returning" => "返回中",
        "authorized" => "已批准",
        "deployed" => "已部署",
        other => other,
    }
}

fn update_clothing(clothing: &mut ClothingSnapshot, name: &str, value: Option<&Value>) {
    let desc = value
        .and_then(|v| v.get("description").or_else(|| v.get("type")))
        .and_then(Value::as_str)
        .map(str::to_owned);
    let hex = value
        .and_then(|v| v.get("colorKey"))
        .and_then(Value::as_str)
        .and_then(color_key_to_hex);
    match name {
        "top" => {
            clothing.top = desc;
            clothing.top_color_hex = hex;
        }
        "bottom" => {
            clothing.bottom = desc;
            clothing.bottom_color_hex = hex;
        }
        "fullBody" | "full_body" | "outfit" => clothing.full_body = desc,
        "headwear" | "headgear" | "hat" | "mask" => clothing.headgear = desc,
        _ => {}
    }
}

fn vehicle_color(key: &str) -> Option<&'static str> {
    Some(match key {
        "black" => "黑色",
        "white" => "白色",
        "grey" | "gray" => "灰色",
        "light grey" => "浅灰色",
        "dark grey" => "深灰色",
        "silver" => "银色",
        "dark silver" => "深银色",
        "gold" => "金色",
        "pink" => "粉色",
        "red" => "红色",
        "dark red" => "暗红色",
        "bright red" => "亮红色",
        "blue" => "蓝色",
        "dark blue" => "深蓝色",
        "light blue" => "浅蓝色",
        "green" => "绿色",
        "bright green" => "亮绿色",
        "brown" => "棕色",
        "beige" => "米色",
        "orange" => "橙色",
        "dark orange" => "深橙色",
        "bright orange" => "亮橙色",
        "yellow" => "黄色",
        "bright yellow" => "亮黄色",
        "purple" => "紫色",
        "dark colored" => "深色",
        "light colored" => "浅色",
        "brightly colored" => "亮色",
        "multi-colored" => "多色",
        "branded" => "带标识",
        "wrapped" => "贴膜",
        _ => return None,
    })
}

fn parse_clothing(v: &Value) -> ClothingSnapshot {
    ClothingSnapshot {
        top: v.get("top").and_then(|x| x.as_str()).map(|s| s.to_string()),
        top_color_hex: v
            .get("top_color_hex")
            .and_then(|x| x.as_u64())
            .map(|n| n as u32),
        bottom: v
            .get("bottom")
            .and_then(|x| x.as_str())
            .map(|s| s.to_string()),
        bottom_color_hex: v
            .get("bottom_color_hex")
            .and_then(|x| x.as_u64())
            .map(|n| n as u32),
        full_body: v
            .get("full_body")
            .and_then(|x| x.as_str())
            .map(|s| s.to_string()),
        headgear: v
            .get("headgear")
            .and_then(|x| x.as_str())
            .map(|s| s.to_string()),
    }
}

fn color_key_to_hex(key: &str) -> Option<u32> {
    match key.trim().to_ascii_lowercase().as_str() {
        "dark grey" | "dark colored" => Some(0x434953),
        "dark silver" => Some(0x626975),
        "heather grey" => Some(0x92969C),
        "light grey" | "light colored" => Some(0xC8CDD4),
        "dark red" => Some(0x842C35),
        "bright red" => Some(0xF63D41),
        "dark orange" => Some(0xA34818),
        "bright orange" => Some(0xFF8A25),
        "bright yellow" => Some(0xF8DA43),
        "bright green" => Some(0x67C850),
        "dark blue" => Some(0x263F70),
        "light blue" => Some(0x84BFE9),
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
    fn wanted_stars_survive_missing_reports_and_expired_facts() {
        let mut fsm = PoliceDispatchFsm::new(PoliceLayoutConfig {
            fact_expire_sec: 5.0,
            status_idle_timeout_sec: 3.0,
            ..Default::default()
        });
        assert!(!fsm.snapshot().visible);
        for level in 1..=5 {
            fsm.set_wanted_level(level);
            let s = fsm.snapshot();
            assert!(s.visible && s.card_alpha > 0.0);
            assert_eq!(s.wanted_level, level);
            assert_eq!(s.visual_state, PoliceVisualState::None);
            assert!(!s.caption_visible);
        }

        fsm.apply_annotation(
            r#"{"location":"Pier","visual":{"state":"lost"}}"#,
            None,
            None,
            0.0,
        );
        fsm.tick(2.0);
        fsm.apply_annotation(r#"{"mobility":"On foot"}"#, None, None, 0.0);
        fsm.tick(2.0);
        fsm.apply_annotation(r#"{"deployments":[{"unit_label":"Air"}]}"#, None, None, 0.0);
        fsm.tick(1.0);
        let s = fsm.snapshot();
        assert!(s.location_text.is_none());
        assert_eq!(s.visual_state, PoliceVisualState::None);
        assert_eq!(s.visual_age_sec, 0.0);
        assert!(s.mobility_text.is_some());
        fsm.tick(2.0);
        let s = fsm.snapshot();
        assert!(s.visible && s.card_alpha > 0.0);
        assert!(s.mobility_text.is_none() && s.deployments.is_empty());
        fsm.apply_annotation("{}", Some("Update"), None, 2.0);
        assert!(fsm.snapshot().deployments.is_empty());
    }

    #[test]
    fn card_banner_and_single_language_captions_respect_config_and_zero_stars() {
        let mut cfg = PoliceLayoutConfig {
            show_status_card: false,
            show_major_event_banner: false,
            ..Default::default()
        };
        let mut fsm = PoliceDispatchFsm::new(cfg.clone());
        fsm.set_wanted_level(2);
        fsm.apply_annotation(r#"{"major_event":{"title":"Update"}}"#, None, None, 0.0);
        assert!(!fsm.snapshot().visible);
        fsm.apply_annotation("{}", None, Some("收到"), 2.0);
        let s = fsm.snapshot();
        assert!(s.visible && s.caption_visible && !s.major_event.visible);
        assert_eq!(s.card_alpha, 0.0);
        assert_eq!(s.caption_translated, "收到");
        fsm.apply_annotation("invalid", Some("Clear"), None, 2.0);
        let s = fsm.snapshot();
        assert_eq!(s.caption_source, "Clear");
        assert!(s.caption_translated.is_empty());
        cfg.display = ChannelDisplayMode::Off;
        fsm.set_config(cfg);
        let s = fsm.snapshot();
        assert!(!s.visible && !s.caption_visible);
        fsm.set_wanted_level(0);
        fsm.set_config(PoliceLayoutConfig::default());
        assert!(!fsm.snapshot().visible);
        fsm.set_wanted_level(1);
        let s = fsm.snapshot();
        assert!(s.location_text.is_none() && !s.caption_visible && !s.major_event.visible);
    }

    #[test]
    fn zero_stars_clear_pursuit_once_and_allow_new_captions_only() {
        let mut fsm = PoliceDispatchFsm::default();
        let report = r#"{"location":"Pier","major_event":{"title":"Report"}}"#;
        fsm.set_wanted_level(2);
        fsm.apply_annotation(report, Some("Old report"), None, 4.0);
        let s = fsm.snapshot();
        assert!(s.caption_visible && s.major_event.visible && s.location_text.is_some());
        fsm.set_wanted_level(0);
        let s = fsm.snapshot();
        assert!(!s.visible && s.caption_source.is_empty() && s.location_text.is_none());

        fsm.apply_annotation(report, Some("New report"), None, 3.0);
        fsm.set_wanted_level(0);
        fsm.tick(1.0);
        let s = fsm.snapshot();
        assert!(s.visible && s.caption_visible);
        assert_eq!(s.caption_source, "New report");
        assert_eq!(s.card_alpha, 0.0);
        assert!(s.location_text.is_none() && !s.major_event.visible);
        fsm.set_config(PoliceLayoutConfig {
            display: ChannelDisplayMode::Off,
            ..Default::default()
        });
        assert!(!fsm.snapshot().visible);
        fsm.set_config(PoliceLayoutConfig::default());
        fsm.set_wanted_level(0);
        fsm.tick(2.0);
        assert!(!fsm.snapshot().visible);
        fsm.set_wanted_level(1);
        let s = fsm.snapshot();
        assert!(s.visible && !s.caption_visible && !s.major_event.visible);
        assert!(s.location_text.is_none());
    }

    #[test]
    fn structured_dispatch_updates_visual_route_and_vehicle() {
        let mut fsm = PoliceDispatchFsm::default();
        fsm.set_wanted_level(2);
        fsm.apply_annotation(
            r#"{"ui_annotation":{"effects":[
                {"target":"visual","operation":"set","values":{"state":"visual"}},
                {"target":"location","operation":"set","values":{"direction":"向东","role":"route"}},
                {"target":"mobility","operation":"set","values":{"mode":"car","colorKey":"pink","vehicleClass":"厢型车"}},
                {"target":"deployment","operation":"set","values":{"unit":"6-3-2","stage":"dispatched"}}
            ]}}"#,
            None, None, 0.0,
        );
        let s = fsm.snapshot();
        assert_eq!(s.visual_state, PoliceVisualState::VisualConfirmed);
        assert_eq!(s.location_text.as_deref(), Some("向东"));
        assert_eq!(s.mobility_text.as_deref(), Some("驾车 · 粉色 · 厢型车"));
        assert_eq!(s.deployments[0].stage_label, "已派遣");
        fsm.apply_annotation(
            r#"{"effects":[
                {"target":"visual","values":{"state":"lost"}},
                {"target":"mobility","operation":"replace","values":{"mode":"unknown","model":"轿车"}},
                {"target":"deployment","values":{"unit":"6-3-2","stage":"withdrawn"}}
            ]}"#,
            None, None, 0.0,
        );
        let s = fsm.snapshot();
        assert_eq!(s.visual_state, PoliceVisualState::VisualLost);
        assert_eq!(s.mobility_text.as_deref(), Some("轿车"));
        assert!(s.deployments.is_empty());
        fsm.apply_annotation(
            r#"{"effects":[{"target":"visual","values":{"state":"regained"}}]}"#,
            None,
            None,
            0.0,
        );
        assert_eq!(
            fsm.snapshot().visual_state,
            PoliceVisualState::VisualConfirmed
        );
    }

    #[test]
    fn only_a_verified_single_branch_can_supply_contextual_vehicle_facts() {
        let mut fsm = PoliceDispatchFsm::default();
        fsm.set_wanted_level(2);
        let report = serde_json::json!({
            "metadata_status": "verified_event",
            "confirmed": {"native_rule_hashes":["83cb0576"],"events":[{"event_id":390}]},
            "ui_annotation": {
                "schema_version":1, "review_status":"accepted", "ui_relevance":"update",
                "review_refs":["native:data.rpf@1ad43000:83cb0576:3"], "issues":[],
                "application_scope":"composed_only", "native_association_verified":true,
                "effects":[], "contextual_effects":[
                    {"target":"mobility","operation":"replace","values":{"mode":"vehicle","colorKey":"red"}},
                    {"target":"mobility","operation":"set","values":{"vehicleClass":"肌肉车","mode":"car"}}
                ]
            }
        });
        for (path, value) in [
            ("/metadata_status", serde_json::json!("source_candidate")),
            (
                "/ui_annotation/review_refs",
                serde_json::json!(["native:data:other:3"]),
            ),
            (
                "/ui_annotation/review_refs",
                serde_json::json!(["native:data:83cb0576:3", "native:data:83cb0576:2"]),
            ),
            (
                "/ui_annotation/contextual_effects/1/values/vehicleClass",
                serde_json::json!({"slot":"class"}),
            ),
            ("/ui_annotation/issues", serde_json::json!(["unresolved"])),
        ] {
            let mut other = report.clone();
            *other.pointer_mut(path).unwrap() = value;
            fsm.apply_annotation(&other.to_string(), Some("Caption"), None, 1.0);
            assert!(fsm.snapshot().caption_visible);
            assert!(fsm.snapshot().mobility_text.is_none(), "{path}");
        }
        fsm.apply_annotation(&report.to_string(), None, None, 0.0);
        assert_eq!(
            fsm.snapshot().mobility_text.as_deref(),
            Some("驾车 · 红色 · 肌肉车")
        );
    }

    #[test]
    fn people_keep_separate_descriptions_clothing_and_expiry() {
        let mut fsm = PoliceDispatchFsm::new(PoliceLayoutConfig {
            fact_expire_sec: 5.0,
            ..Default::default()
        });
        fsm.set_wanted_level(2);
        fsm.apply_annotation(
            r#"{"effects":[
                {"target":"appearance","values":{"subjectId":"suspect_b","attributes":{"build":{"description":"瘦小"}}}},
                {"target":"appearance","values":{"subjectId":"suspect_a","attributes":{"age":{"description":"40多岁"}}}},
                {"target":"appearance","values":{"subjectId":"suspect_3","description":"50多岁"}},
                {"target":"clothing","values":{"subjectId":"A","parts":{"top":{"description":"蓝上衣"}}}},
                {"target":"clothing","values":{"subjectId":"suspect_b","parts":{"top":{"description":"黑上衣"}}}},
                {"target":"suspects","values":{"label":"多名嫌犯","state":"multiple"}}
            ]}"#,
            None, None, 0.0,
        );
        let people = fsm.snapshot().suspects;
        assert_eq!(people.len(), 3);
        assert_eq!(people[0].label, "嫌疑人 A");
        assert_eq!(people[0].appearance, "40多岁");
        assert_eq!(people[0].clothing.top.as_deref(), Some("蓝上衣"));
        assert_eq!(people[1].label, "嫌疑人 B");
        assert_eq!(people[1].appearance, "瘦小");
        assert_eq!(people[1].clothing.top.as_deref(), Some("黑上衣"));
        assert_eq!(people[2].label, "嫌疑人 C");
        assert_eq!(people[2].appearance, "50多岁");
        fsm.tick(3.0);
        fsm.apply_annotation(
            r#"{"effects":[
                {"target":"clothing","operation":"clear","values":{"subjectId":"suspect_1","parts":["top"]}},
                {"target":"appearance","values":{"subjectId":"B","attribute":"eyewear","description":"墨镜"}},
                {"target":"clothing","values":{"subjectId":"unassigned","parts":{"headgear":{"description":"帽子"}}}}
            ]}"#,
            None, None, 0.0,
        );
        let people = fsm.snapshot().suspects;
        assert_eq!(people.len(), 4);
        assert!(people[0].clothing.top.is_none());
        assert_eq!(people[1].clothing.top.as_deref(), Some("黑上衣"));
        assert!(people[1].appearance.contains("墨镜"));
        assert_eq!(people[3].label, "身份未明");
        fsm.tick(2.1);
        let s = fsm.snapshot();
        assert!(s.suspects_count_label.is_none());
        assert_eq!(s.suspects.len(), 2);
        assert_eq!(s.suspects[0].label, "嫌疑人 B");
        assert_eq!(s.suspects[1].clothing.headgear.as_deref(), Some("帽子"));
    }

    #[test]
    fn a_retracted_hat_does_not_erase_a_different_hat() {
        let mut fsm = PoliceDispatchFsm::default();
        fsm.set_wanted_level(1);
        fsm.apply_annotation(
            r#"{"effects":[
                {"target":"clothing","values":{"subjectId":"unattributed","parts":{"headgear":{"typeKey":"cap","description":"白帽"}}}},
                {"target":"clothing","operation":"clear","values":{"parts":["headgear"],"removedItemKey":"helmet"}}
            ]}"#,
            None, None, 0.0,
        );
        assert_eq!(fsm.snapshot().suspects.len(), 1);
        fsm.apply_annotation(
            r#"{"effects":[{"target":"clothing","operation":"clear","values":{"parts":["headgear"],"removedItemKey":"cap"}}]}"#,
            None, None, 0.0,
        );
        assert!(fsm.snapshot().suspects.is_empty());
    }

    #[test]
    fn candidate_retractions_do_not_undo_confirmed_reports() {
        let mut fsm = PoliceDispatchFsm::default();
        fsm.set_wanted_level(2);
        fsm.apply_annotation(
            r#"{"effects":[
                {"target":"visual","values":{"state":"visual"}},
                {"target":"mobility","values":{"mode":"foot"}},
                {"target":"visual","values":{"state":"suspected"}},
                {"target":"clear","operation":"clear","values":{"scope":["visual.candidate_match","mobility.candidate_vehicle_match"]}}
            ]}"#,
            None, None, 0.0,
        );
        let s = fsm.snapshot();
        assert_eq!(s.visual_state, PoliceVisualState::VisualConfirmed);
        assert_eq!(s.mobility_text.as_deref(), Some("徒步"));
    }

    #[test]
    fn live_dispatch_stages_have_localized_labels() {
        let mut fsm = PoliceDispatchFsm::default();
        fsm.set_wanted_level(3);
        fsm.apply_annotation(
            r#"{"effects":[
                {"target":"wantedPhase","values":{"state":"pursuit"}},
                {"target":"mobility","values":{"mode":"swimming"}},
                {"target":"deployment","values":{"unit":"增援","stage":"arriving"}},
                {"target":"deployment","values":{"unit":"空中单位","stage":"returning"}},
                {"target":"deployment","values":{"unit":"警力","stage":"authorized"}}
            ]}"#,
            None,
            None,
            0.0,
        );
        let s = fsm.snapshot();
        assert_eq!(s.visual_headline, "正在追捕");
        assert_eq!(s.mobility_text.as_deref(), Some("游泳"));
        assert_eq!(s.deployments[0].stage_label, "即将抵达");
        assert_eq!(s.deployments[1].stage_label, "返回中");
        assert_eq!(s.deployments[2].stage_label, "已批准");
    }

    #[test]
    fn dispatch_retractions_preserve_unrelated_facts_and_the_final_caption() {
        let mut fsm = PoliceDispatchFsm::default();
        fsm.set_wanted_level(2);
        fsm.apply_annotation(
            r#"{"effects":[
                {"target":"visual","values":{"state":"suspected"}},
                {"target":"location","values":{"place":"码头"}},
                {"target":"mobility","values":{"mode":"car"}},
                {"target":"threat","values":{"label":"危险"}},
                {"target":"appearance","values":{"attribute":"eyewear","description":"墨镜"}},
                {"target":"clothing","values":{"parts":{"top":{"description":"蓝上衣"}}}},
                {"target":"deployment","values":{"unit":"增援","stage":"ordered"}},
                {"target":"deployment","values":{"unit":"1","stage":"on_scene"}},
                {"target":"majorEvent","values":{"label":"通报"}},
                {"target":"tracker","values":{"label":"收到信号","active":true}}
            ]}"#,
            None,
            None,
            0.0,
        );
        let s = fsm.snapshot();
        assert_eq!(s.tracker_text.as_deref(), Some("收到信号"));
        assert_eq!(s.suspects[0].appearance, "墨镜");
        fsm.apply_annotation(
            r#"{"effects":[
                {"target":"appearance","operation":"clear","values":{"attribute":"eyewear","description":"墨镜"}},
                {"target":"clear","operation":"clear","values":{"scope":["threat","suspect_vehicle","visual.candidate_match"]}},
                {"target":"clear","operation":"clear","values":{"scope":["deployment.requested","deployment.ordered"],"unit":"增援"}},
                {"target":"tracker","values":{"label":"信号中断","active":false}}
            ]}"#,
            None, None, 0.0,
        );
        let s = fsm.snapshot();
        assert_eq!(s.visual_state, PoliceVisualState::None);
        assert_eq!(s.location_text.as_deref(), Some("码头"));
        assert_eq!(s.tracker_text.as_deref(), Some("信号中断"));
        assert!(s.threat_tags.is_empty() && s.mobility_text.is_none());
        assert!(s.suspects[0].appearance.is_empty());
        assert_eq!(s.suspects[0].clothing.top.as_deref(), Some("蓝上衣"));
        assert_eq!(s.deployments.len(), 1);
        assert_eq!(s.deployments[0].unit_label, "1");
        assert!(s.major_event.visible);
        fsm.apply_annotation(
            r#"{"effects":[{"target":"clear","operation":"clear","values":{"scope":"all_police_hud"}}]}"#,
            Some("Clear"), None, 2.0,
        );
        let s = fsm.snapshot();
        assert!(s.visible && s.card_alpha > 0.0 && s.caption_visible);
        assert!(s.location_text.is_none() && s.tracker_text.is_none() && !s.major_event.visible);
        assert!(s.suspects.is_empty() && s.deployments.is_empty());
    }

    #[test]
    fn structured_clothing_clear_removes_only_named_parts_and_their_swatches() {
        let mut fsm = PoliceDispatchFsm::default();
        fsm.set_wanted_level(1);
        fsm.apply_annotation(
            r#"{"effects":[{"target":"clothing","operation":"set","values":{"parts":{
                "top":{"description":"T-shirt","colorKey":"bright green"},
                "bottom":{"description":"Jeans","colorKey":"blue"},
                "headgear":{"description":"Hat"}
            }}}]}"#,
            None,
            None,
            0.0,
        );
        let swatch = fsm.snapshot().suspects[0].clothing.top_color_hex;
        assert!(swatch.is_some() && swatch != color_key_to_hex("green"));
        fsm.apply_annotation(
            r#"{"effects":[{"target":"clothing","operation":"clear","values":{"parts":["headgear","top"]}}]}"#,
            None, None, 0.0,
        );
        let c = &fsm.snapshot().suspects[0].clothing;
        assert!(c.top.is_none() && c.top_color_hex.is_none() && c.headgear.is_none());
        assert_eq!(c.bottom.as_deref(), Some("Jeans"));
        assert_eq!(c.bottom_color_hex, Some(0x3B6EA5));
        fsm.apply_annotation(
            r#"{"effects":[{"target":"clothing","op":"clear","values":{"parts":["bottom"]}}]}"#,
            None,
            None,
            0.0,
        );
        assert!(fsm.snapshot().suspects.is_empty());
    }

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

        fsm.tick(31.0);
        assert_eq!(fsm.snapshot().card_alpha, 1.0);
        assert!(fsm.snapshot().suspects.is_empty());

        // Wanted level 0 clears immediately
        fsm.apply_annotation(r#"{"location":"Downtown"}"#, None, None, 0.0);
        assert!(fsm.snapshot().visible);
        fsm.set_wanted_level(0);
        assert!(!fsm.snapshot().visible);
        assert_eq!(fsm.snapshot().location_text, None);
    }
}
