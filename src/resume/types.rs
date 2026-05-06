use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ResumeProfile {
    pub skills: Vec<String>,
    pub years_of_experience: f32,
    pub seniority: String,
    pub job_titles_fit: Vec<String>,
    pub industries: Vec<String>,
    pub tech_stack: Vec<String>,
    pub education: String,
    pub languages: Vec<String>,
    pub preferred_roles: Vec<String>,
    pub summary: String,
}

impl ResumeProfile {
    pub fn embedding_text(&self) -> String {
        format!(
            "{} {} {} {}",
            self.summary,
            self.skills.join(" "),
            self.tech_stack.join(" "),
            self.job_titles_fit.join(" ")
        )
    }
}
