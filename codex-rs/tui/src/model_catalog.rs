//! TUI model and collaboration inventories; refreshing models preserves the server mode catalog.

use codex_protocol::config_types::CollaborationModeMask;
use codex_protocol::openai_models::ModelPreset;
use std::collections::HashMap;
use std::convert::Infallible;

pub(crate) const LUNA_RESERVE_MODEL: &str = "gpt-reserve";
pub(crate) const LUNA_MODEL: &str = "gpt-5.6-luna";

pub(crate) fn model_display_name(model: &str) -> &str {
    if model.eq_ignore_ascii_case(LUNA_RESERVE_MODEL) {
        "Luna Reserve"
    } else {
        model
    }
}

#[derive(Debug, Clone)]
pub(crate) struct ModelCatalog {
    pub(crate) models: Vec<ModelPreset>,
    bundled_context_windows: HashMap<String, i64>,
    pub(crate) collaboration_modes: Vec<CollaborationModeMask>,
}

impl ModelCatalog {
    pub(crate) fn new(models: Vec<ModelPreset>) -> Self {
        let bundled_context_windows = codex_models_manager::bundled_models_response()
            .map(|response| {
                response
                    .models
                    .into_iter()
                    .filter_map(|model| {
                        let window = model.resolved_context_window()?;
                        Some((
                            model.slug,
                            window * model.effective_context_window_percent / 100,
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default();
        Self {
            models,
            bundled_context_windows,
            collaboration_modes: Vec::new(),
        }
    }

    pub(crate) fn with_collaboration_modes(mut self, modes: Vec<CollaborationModeMask>) -> Self {
        self.collaboration_modes = modes;
        self
    }

    pub(crate) fn try_list_models(&self) -> Result<Vec<ModelPreset>, Infallible> {
        Ok(self.models.clone())
    }

    pub(crate) fn bundled_context_window(&self, model: &str) -> Option<i64> {
        self.bundled_context_windows.get(model).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::ModelCatalog;

    #[test]
    fn bundled_context_window_uses_effective_model_capacity() {
        let catalog = ModelCatalog::new(Vec::new());

        assert_eq!(catalog.bundled_context_window("gpt-5.6-sol"), Some(258_400));
    }
}
