//! The subset of `server.getConfig` the client needs: providers and their models.
//!
//! The full config also carries keybindings, settings, observability, and feature flags; those
//! are ignored until their surfaces are ported.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProviderCatalog {
    pub providers: Vec<Provider>,
    pub settings: CatalogSettings,
    pub model_capability_profiles:
        std::collections::BTreeMap<String, Vec<ProviderOptionDescriptor>>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CatalogSettings {
    pub favorites: Option<Vec<ModelFavorite>>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModelFavorite {
    pub provider: String,
    pub model: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ModelCapabilities {
    pub option_descriptors: Vec<ProviderOptionDescriptor>,
    pub option_profile_id: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProviderOptionDescriptor {
    pub id: String,
    pub label: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub role: Option<String>,
    pub options: Vec<ProviderOptionChoice>,
    pub current_value: Option<serde_json::Value>,
    pub prompt_injected_values: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProviderOptionChoice {
    pub id: String,
    pub label: String,
    pub is_default: bool,
    pub description: Option<String>,
}

impl ProviderCatalog {
    pub fn expand_profiles(&mut self) {
        for provider in &mut self.providers {
            for model in &mut provider.models {
                if let Some(capabilities) = &mut model.capabilities {
                    if let Some(descriptors) = capabilities
                        .option_profile_id
                        .as_ref()
                        .and_then(|id| self.model_capability_profiles.get(id))
                    {
                        capabilities.option_descriptors = descriptors.clone();
                    }
                }
            }
        }
    }
}

impl ProviderOptionDescriptor {
    pub fn is_reasoning(&self) -> bool {
        self.role.as_deref() == Some("reasoning")
            || matches!(self.id.as_str(), "reasoningEffort" | "thinking" | "effort")
    }
    pub fn value(&self, selection: Option<&ModelSelection>) -> Option<serde_json::Value> {
        selection
            .and_then(|selection| selection.option_value(&self.id))
            .cloned()
            .or_else(|| self.current_value.clone())
            .or_else(|| {
                self.options
                    .iter()
                    .find(|option| option.is_default)
                    .map(|option| serde_json::Value::String(option.id.clone()))
            })
    }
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
    pub capabilities: Option<ModelCapabilities>,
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

    pub fn session_models(&self) -> impl Iterator<Item = &ProviderModel> {
        self.models.iter()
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub options: Option<serde_json::Value>,
}

impl ModelSelection {
    pub fn option_value(&self, id: &str) -> Option<&serde_json::Value> {
        let options = self.options.as_ref()?;
        if let Some(array) = options.as_array() {
            array
                .iter()
                .find(|entry| entry.get("id").and_then(serde_json::Value::as_str) == Some(id))?
                .get("value")
        } else {
            options.get(id)
        }
    }
    pub fn set_option(&mut self, id: &str, value: serde_json::Value) {
        let mut options = serde_json::Map::new();
        if let Some(old) = &self.options {
            if let Some(map) = old.as_object() {
                options = map.clone();
            } else if let Some(array) = old.as_array() {
                for entry in array {
                    if let (Some(id), Some(value)) = (
                        entry.get("id").and_then(serde_json::Value::as_str),
                        entry.get("value"),
                    ) {
                        options.insert(id.to_owned(), value.clone());
                    }
                }
            }
        }
        options.insert(id.to_owned(), value);
        self.options = Some(serde_json::Value::Object(options));
    }

    pub fn new(instance_id: impl Into<String>, model: impl Into<String>) -> Self {
        ModelSelection {
            instance_id: instance_id.into(),
            model: model.into(),
            options: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changing_a_trait_preserves_other_options_in_both_wire_forms() {
        for options in [
            serde_json::json!({"reasoningEffort":"medium","serviceTier":"fast"}),
            serde_json::json!([{"id":"reasoningEffort","value":"medium"},{"id":"serviceTier","value":"fast"}]),
        ] {
            let mut selection: ModelSelection = serde_json::from_value(
                serde_json::json!({"instanceId":"codex","model":"sol","options":options}),
            )
            .unwrap();
            selection.set_option("reasoningEffort", serde_json::json!("high"));
            let restored: ModelSelection =
                serde_json::from_value(serde_json::to_value(selection).unwrap()).unwrap();
            assert_eq!(
                restored.option_value("reasoningEffort"),
                Some(&serde_json::json!("high"))
            );
            assert_eq!(
                restored.option_value("serviceTier"),
                Some(&serde_json::json!("fast"))
            );
        }
    }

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
