use anyhow::Result;
use leonida_core::i18n::Locale;
#[cfg(test)]
pub use leonida_pack::discovery::RuntimeKind;
pub use leonida_pack::discovery::{
    discover as discover_raw, orphan as orphan_raw, resolve_plugin_dest, running,
    validate as validate_raw, Installation,
};
use std::path::Path;

pub fn validate(mods: &Path) -> Result<()> {
    validate_raw(mods).map_err(|e| anyhow::anyhow!("{}", e.localize(Locale::ZhHans)))
}

pub fn discover(explicit: Option<&Path>) -> Result<Vec<Installation>> {
    discover_raw(explicit).map_err(|e| anyhow::anyhow!("{}", e.localize(Locale::ZhHans)))
}

pub fn orphan(path: &Path) -> Result<Option<Installation>> {
    orphan_raw(path).map_err(|e| anyhow::anyhow!("{}", e.localize(Locale::ZhHans)))
}
