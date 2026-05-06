use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UserPreferences {
    pub work_types: Vec<String>,
    pub emp_types: Vec<String>,
    pub seniority: Vec<String>,
    pub locations: Vec<String>,
    pub salary_min: Option<i64>,
    pub blacklist: Vec<String>,
    #[serde(default)]
    pub skipped_url_hashes: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TuningState {
    #[serde(default)]
    pub skipped_url_hashes: Vec<String>,
}

impl UserPreferences {
    pub fn merge_tuning(&mut self, tuning: &TuningState) {
        self.skipped_url_hashes = tuning.skipped_url_hashes.clone();
    }
}

pub fn tuning_from_json(s: Option<String>) -> TuningState {
    s.and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default()
}

pub fn default_prefs_json() -> String {
    serde_json::to_string(&UserPreferences::default()).unwrap_or_else(|_| "{}".into())
}
