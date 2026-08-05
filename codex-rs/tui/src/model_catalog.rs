use codex_protocol::openai_models::ModelPreset;
use std::collections::HashMap;
use std::convert::Infallible;

#[derive(Debug, Clone)]
pub(crate) struct ModelCatalog {
    models: Vec<ModelPreset>,
    bundled_context_windows: HashMap<String, i64>,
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
        }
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
