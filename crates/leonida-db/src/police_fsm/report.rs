use super::localize::localized_value;
use leonida_core::i18n::{Locale, Message};
use leonida_core::ClothingSnapshot;
use serde_json::Value;

pub(super) fn operation(effect: &Value) -> &str {
    effect
        .get("operation")
        .or_else(|| effect.get("op"))
        .and_then(Value::as_str)
        .unwrap_or("set")
}

pub(super) fn identified_subject(values: &Value) -> Option<&str> {
    match subject_id(values) {
        "unattributed" | "inherit_composed_subject" => None,
        id => Some(id),
    }
}

pub(super) fn different_subject(before: Option<&str>, after: Option<&str>) -> bool {
    matches!((before, after), (Some(a), Some(b)) if a != b)
}

pub(super) fn text_field<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or_default().trim()
}

pub(super) fn first_non_empty<'a>(value: &'a Value, keys: &[&str]) -> &'a str {
    keys.iter()
        .map(|k| text_field(value, k))
        .find(|s| !s.is_empty())
        .unwrap_or_default()
}

pub(super) fn canonical_unit_key(values: &Value) -> String {
    first_non_empty(values, &["unit", "unitKey", "unitEn"]).to_owned()
}

#[derive(Clone, Copy)]
pub(super) struct VerifiedReport<'a> {
    ui: &'a Value,
    confirmed: &'a Value,
}

impl<'a> VerifiedReport<'a> {
    pub(super) fn new(document: &'a Value) -> Option<Self> {
        let ui = &document["ui_annotation"];
        if document["metadata_status"] != "verified_event"
            || ui["schema_version"] != 1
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
        if reviewed_rule != rule.as_str()? {
            return None;
        }
        Some(Self {
            ui,
            confirmed: &document["confirmed"],
        })
    }

    pub(super) fn contextual_effects(self) -> Option<&'a [Value]> {
        let effects = self.ui["contextual_effects"].as_array()?;
        (self.ui["application_scope"] == "composed_only"
            && effects.iter().all(|e| bound_value(&e["values"])))
        .then_some(effects.as_slice())
    }

    pub(super) fn rule(self) -> Option<&'a str> {
        let [event] = self.confirmed["events"].as_array()?.as_slice() else {
            return None;
        };
        event["native_rule_name"].as_str()
    }

    pub(super) fn suspected_incident(self, locale: Locale) -> Option<String> {
        if self.rule()? != "dispatch: receiving new reports - could be our suspect" {
            return None;
        }
        let mut crimes = self.confirmed["parameters"]
            .as_array()?
            .iter()
            .filter(|p| p["slot_name"] == "a crime");
        let crime = crimes.next()?;
        let name = if locale.is_chinese() {
            text_field(crime, "value_zh").to_owned()
        } else {
            localized_value(locale, crime, "value_en", &["value", "value_key"])
        };
        if crimes.next().is_some()
            || crime["value_basis"] != "verified_original_grammar_expansion"
            || name.is_empty()
        {
            return None;
        }
        Some(format!(
            "{} · {name}",
            locale.text(Message::PoliceSuspectedLink)
        ))
    }
}

pub(super) fn bound_value(value: &Value) -> bool {
    match value {
        Value::Object(map) => !map.contains_key("slot") && map.values().all(bound_value),
        Value::Array(items) => items.iter().all(bound_value),
        Value::String(s) => s != "inherit_composed_subject",
        _ => true,
    }
}

pub(super) fn suspect_fact(effect: &Value) -> bool {
    let scope = effect["qualifiers"]["subject_scope"]
        .as_str()
        .or_else(|| effect["subject"].as_str())
        .unwrap_or_default();
    !matches!(
        scope,
        "police"
            | "officer"
            | "victim"
            | "bystander"
            | "civilian"
            | "canine"
            | "speaker_officer"
            | "speaker_unit"
            | "addressed_units"
            | "addressed_police_units"
            | "unidentified_driver"
            | "all_police_units"
            | "responding_police_units"
            | "pursuit_units"
            | "ems"
            | "fire_department"
            | "emergency_response"
    ) && !scope.starts_with("police_")
        && !scope.starts_with("officer_")
        && !scope.starts_with("support_")
}

pub(super) fn subject_id(values: &Value) -> &str {
    match values["subjectId"].as_str().unwrap_or_default() {
        "suspect_a" | "suspect_1" | "first" => "A",
        "suspect_b" | "suspect_2" | "second" => "B",
        "suspect_c" | "suspect_3" | "third" | "reported_third_suspect" => "C",
        "additional_unassigned"
        | "additional_unattributed"
        | "unattributed_additional"
        | "additional_suspect" => "additional",
        "" | "unassigned" | "unknown" | "one_unattributed" => "unattributed",
        "suspect" => "suspect_single",
        s if s.starts_with("unassigned_") || s.starts_with("unattributed_") => "unattributed",
        s => s,
    }
}

pub(super) fn parse_clothing(v: &Value) -> ClothingSnapshot {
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
