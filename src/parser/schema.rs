use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct JobPosting {
    pub title: String,
    pub company: String,
    pub location: String,
    pub work_type: String,
    pub salary_text: String,
    pub description: String,
    pub required_skills: Vec<String>,
    pub apply_url: String,
    pub posted_date: String,
}

impl JobPosting {
    pub fn embedding_text(&self) -> String {
        format!(
            "{} {} {} {}",
            self.title,
            self.description,
            self.required_skills.join(" "),
            self.company
        )
    }
}
