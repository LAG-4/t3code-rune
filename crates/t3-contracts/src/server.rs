//! The subset of `server.getConfig` the client needs: providers and their models.
//!
//! The full config also carries keybindings, settings, observability, and feature flags; those
//! are ignored until their surfaces are ported.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProviderCatalog {
    pub providers: Vec<Provider>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Provider {
    pub instance_id: String,
    pub driver: String,
    pub display_name: Option<String>,
    pub enabled: bool,
    pub installed: bool,
    pub status: String,
    pub availability: Option<String>,
    pub auth: ProviderAuth,
    pub models: Vec<ProviderModel>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProviderAuth {
    pub status: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProviderModel {
    pub slug: String,
    pub name: String,
    pub short_name: Option<String>,
    pub is_default: bool,
    pub is_legacy: bool,
    /// Absent means supported, matching the server's legacy behavior.
    pub supports_text_generation: Option<bool>,
}

impl Provider {
    pub fn display_name(&self) -> &str {
        self.display_name
            .as_deref()
            .filter(|name| !name.is_empty())
            .unwrap_or(&self.instance_id)
    }

    /// A provider the picker may offer: enabled, installed, not unavailable, and signed in
    /// (or with no auth requirement).
    pub fn usable(&self) -> bool {
        self.enabled
            && self.installed
            && self.availability.as_deref() != Some("unavailable")
            && self.auth.status != "unauthenticated"
            && self.status != "error"
            && self.status != "disabled"
    }

    pub fn runnable_models(&self) -> impl Iterator<Item = &ProviderModel> {
        self.models
            .iter()
            .filter(|model| model.supports_text_generation != Some(false))
    }
}

impl ProviderModel {
    pub fn display_name(&self) -> &str {
        self.short_name
            .as_deref()
            .filter(|name| !name.is_empty())
            .unwrap_or(&self.name)
    }
}

/// A model selection sent to the server.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelSelection {
    pub instance_id: String,
    pub model: String,
}

impl ModelSelection {
    pub fn new(instance_id: impl Into<String>, model: impl Into<String>) -> Self {
        ModelSelection {
            instance_id: instance_id.into(),
            model: model.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_provider_catalog_decodes_the_fields_the_picker_needs() {
        let catalog: ProviderCatalog = serde_json::from_value(serde_json::json!({
            "environment": {"environmentId": "env"},
            "providers": [{
                "instanceId": "codex",
                "driver": "codex",
                "displayName": "Codex",
                "enabled": true,
                "installed": true,
                "status": "ready",
                "auth": {"status": "authenticated"},
                "models": [
                    {"slug": "gpt-6-luna", "name": "GPT-6 Luna", "isCustom": false, "isDefault": true},
                    {"slug": "legacy", "name": "Legacy", "isCustom": false, "supportsTextGeneration": false}
                ]
            }]
        }))
        .unwrap();
        let provider = &catalog.providers[0];
        assert!(provider.usable());
        assert_eq!(provider.display_name(), "Codex");
        assert_eq!(provider.runnable_models().count(), 1);
        assert_eq!(
            provider.runnable_models().next().unwrap().slug,
            "gpt-6-luna"
        );
    }

    #[test]
    fn an_unauthenticated_provider_is_not_offered() {
        let provider: Provider = serde_json::from_value(serde_json::json!({
            "instanceId": "claude",
            "enabled": true,
            "installed": true,
            "status": "ready",
            "auth": {"status": "unauthenticated"}
        }))
        .unwrap();
        assert!(!provider.usable());
    }
}
