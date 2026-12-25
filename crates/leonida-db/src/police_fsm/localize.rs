use super::report::text_field;
use leonida_core::i18n::{Locale, Message};
use leonida_core::ClothingSnapshot;
use serde_json::Value;

pub(super) fn place_text(locale: Locale, values: &Value) -> String {
    let raw_dir = values["direction"].as_str().unwrap_or_default().trim();
    let direction = match raw_dir {
        "east" | "向东" => locale.text(Message::DirEast).to_owned(),
        "south" | "向南" => locale.text(Message::DirSouth).to_owned(),
        "west" | "向西" => locale.text(Message::DirWest).to_owned(),
        "north" | "向北" => locale.text(Message::DirNorth).to_owned(),
        "near" | "附近" => locale.text(Message::DirNear).to_owned(),
        "past" | "途经" => locale.text(Message::DirPast).to_owned(),
        other => localize_free_text(locale, other),
    };
    let place = localized_value(
        locale,
        values,
        "place",
        &["placeEn", "place_en", "placeKey", "areaKey"],
    );
    [place, direction]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

pub(super) fn location_report(
    locale: Locale,
    values: &Value,
    place: &str,
    possible: bool,
    historical: bool,
) -> String {
    let role = match values["role"].as_str().unwrap_or_default() {
        "possible_incident_site" => locale.text(Message::LocPossibleIncident),
        "possible_sighting" => locale.text(Message::PoliceSightSuspected),
        "last_seen" | "last_reported_vicinity" | "recorded_sighting" => {
            locale.text(Message::LocLastSeen)
        }
        "passed_landmark" => locale.text(Message::DirPast),
        "departed_from" => locale.text(Message::LocDeparted),
        "suspect_destination" => locale.text(Message::LocDestination),
        "camera_sighting" => locale.text(Message::LocCamera),
        "last_seen_vehicle_site" => locale.text(Message::LocVehicleSeen),
        "abandoned_vehicle_site" => locale.text(Message::LocAbandonedVehicle),
        "incident" | "incident_site" => locale.text(Message::LocIncident),
        "officer_casualty_site" => locale.text(Message::LocCasualty),
        "police_origin" => locale.text(Message::LocPoliceOrigin),
        "police_destination" | "unit_destination" => locale.text(Message::LocPoliceDest),
        "roadblock_site" => locale.text(Message::UnitRoadblock),
        _ if possible => locale.text(Message::LocPossible),
        _ if historical => locale.text(Message::LocHistorical),
        _ => "",
    };
    if role.is_empty() {
        place.to_owned()
    } else {
        let stripped = if locale.is_chinese() {
            place.strip_prefix('在').unwrap_or(place)
        } else {
            place
        };
        format!("{} {}", qualified(locale, role, possible), stripped)
    }
}

pub(super) fn contains_cjk(s: &str) -> bool {
    s.chars().any(|c| {
        matches!(
            c as u32,
            0x3000..=0x303F
                | 0x3400..=0x4DBF
                | 0x4E00..=0x9FFF
                | 0xF900..=0xFAFF
                | 0xFF00..=0xFFEF
        )
    })
}

pub(super) fn humanize_key(key: &str) -> String {
    let trimmed = key.trim();
    if trimmed.is_empty() || contains_cjk(trimmed) {
        return String::new();
    }
    trimmed
        .split(['_', '-'])
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => {
                    let mut out = String::new();
                    out.extend(first.to_uppercase());
                    out.push_str(chars.as_str());
                    out
                }
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub(super) fn map_known_zh_term(locale: Locale, text: &str) -> Option<&'static str> {
    Some(match text.trim() {
        "巡逻车" | "警车" => locale.text(Message::UnitPatrol),
        "直升机" | "空中单位" => locale.text(Message::UnitHeli),
        "特警" | "特警队" => locale.text(Message::UnitSwat),
        "路障" => locale.text(Message::UnitRoadblock),
        "刺钉带" | "破胎器" => locale.text(Message::UnitSpikes),
        "警犬" => locale.text(Message::UnitK9),
        "武装嫌犯" | "确认持械" | "持械人员" | "可能携带武器" => {
            locale.text(Message::TagArmed)
        }
        "危险" => locale.text(Message::TagDangerous),
        "持枪" => locale.text(Message::TagGun),
        "劫车" => locale.text(Message::TagCarjack),
        "多名嫌犯" | "多人" => locale.text(Message::TagMultiple),
        "嫌疑人" => locale.text(Message::TagSuspect),
        "增援" => locale.text(Message::UnitPatrol),
        _ => return None,
    })
}

pub(super) fn localize_free_text(locale: Locale, raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if locale.is_chinese() {
        return trimmed.to_owned();
    }
    if let Some(mapped) = map_known_zh_term(locale, trimmed) {
        return mapped.to_owned();
    }
    if contains_cjk(trimmed) {
        return String::new();
    }
    trimmed.to_owned()
}

pub(super) fn localized_value(
    locale: Locale,
    values: &Value,
    primary: &str,
    fallbacks: &[&str],
) -> String {
    let raw = text_field(values, primary);
    if locale.is_chinese() {
        return raw.to_owned();
    }
    for key in fallbacks {
        let candidate = text_field(values, key);
        if !candidate.is_empty() && !contains_cjk(candidate) {
            if candidate.contains('_') || candidate.contains('-') {
                return humanize_key(candidate);
            }
            return candidate.to_owned();
        }
    }
    localize_free_text(locale, raw)
}

pub(super) fn qualified(locale: Locale, text: &str, possible: bool) -> String {
    let text = text.trim();
    if !possible || text.is_empty() {
        return text.to_owned();
    }
    if locale.is_chinese() {
        if ["疑似", "可能", "预计", "或为"]
            .iter()
            .any(|word| text.contains(word))
        {
            text.to_owned()
        } else {
            format!("疑似{text}")
        }
    } else {
        let prefix = locale.text(Message::QualifierPossible);
        if text
            .to_ascii_lowercase()
            .contains(&prefix.to_ascii_lowercase())
        {
            text.to_owned()
        } else {
            format!("{prefix} {text}")
        }
    }
}

pub(super) fn clothing_desc(locale: Locale, item: &Value) -> String {
    if locale.is_chinese() {
        match text_field(item, "description") {
            "" => text_field(item, "type").to_owned(),
            s => s.to_owned(),
        }
    } else {
        let base = localized_value(
            locale,
            item,
            "description",
            &["descriptionEn", "typeEn", "typeKey", "type"],
        );
        let color = vehicle_color(locale, text_field(item, "colorKey")).unwrap_or_default();
        if !color.is_empty()
            && !base.is_empty()
            && !base
                .to_ascii_lowercase()
                .contains(&color.to_ascii_lowercase())
        {
            format!("{color} {base}")
        } else if !base.is_empty() {
            base
        } else {
            color
        }
    }
}

pub(super) fn deployment_label(locale: Locale, stage_raw: &str) -> &str {
    match stage_raw {
        "ordered" => locale.text(Message::StageOrdered),
        "dispatched" => locale.text(Message::StageDispatched),
        "requested" => locale.text(Message::StageRequested),
        "expected" => locale.text(Message::StageExpected),
        "deploying" => locale.text(Message::StageDeploying),
        "withdrawing" => locale.text(Message::UnitWithdrawing),
        "refueling" => locale.text(Message::StageRefueling),
        "reported" => locale.text(Message::StageReported),
        "en_route" | "responding" => locale.text(Message::StageEnRoute),
        "arrived" | "on_scene" => locale.text(Message::StageArrived),
        "arriving" => locale.text(Message::StageArriving),
        "returning" => locale.text(Message::StageReturning),
        "authorized" => locale.text(Message::StageAuthorized),
        "deployed" => locale.text(Message::StageDeployed),
        other => other,
    }
}

pub(super) fn update_clothing(
    clothing: &mut ClothingSnapshot,
    name: &str,
    value: Option<&Value>,
    possible: bool,
    locale: Locale,
) {
    let desc = value.map(|v| qualified(locale, &clothing_desc(locale, v), possible));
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

pub(super) fn vehicle_color(locale: Locale, key: &str) -> Option<String> {
    if locale.is_chinese() {
        let s = match key {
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
        };
        return Some(s.to_owned());
    }
    let msg = match key {
        "black" | "dark colored" => Message::ColorBlack,
        "white" | "light colored" => Message::ColorWhite,
        "grey" | "gray" | "light grey" | "dark grey" => Message::ColorGray,
        "silver" | "dark silver" => Message::ColorSilver,
        "gold" => Message::ColorGold,
        "pink" => Message::ColorPink,
        "red" | "dark red" | "bright red" => Message::ColorRed,
        "blue" | "dark blue" | "light blue" => Message::ColorBlue,
        "green" | "bright green" => Message::ColorGreen,
        "brown" => Message::ColorBrown,
        "beige" => Message::ColorBeige,
        "orange" | "dark orange" | "bright orange" => Message::ColorOrange,
        "yellow" | "bright yellow" => Message::ColorYellow,
        "purple" => Message::ColorPurple,
        "brightly colored" | "multi-colored" | "branded" | "wrapped" => {
            return Some(humanize_key(key));
        }
        _ => return None,
    };
    Some(locale.text(msg).to_owned())
}

pub(super) fn color_key_to_hex(key: &str) -> Option<u32> {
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
