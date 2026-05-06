pub fn resume_parse_system(schema: &str) -> String {
    format!(
        "You are a resume parser. Reply ONLY with minified JSON matching this schema exactly (no markdown): {schema}"
    )
}

pub fn resume_schema_json() -> &'static str {
    r#"{"skills":["string"],"years_of_experience":number,"seniority":"string","job_titles_fit":["string"],"industries":["string"],"tech_stack":["string"],"education":"string","languages":["string"],"preferred_roles":["string"],"summary":"string"}"#
}

pub fn compress_resume_text(text: &str) -> String {
    let t = text.chars().take(2000).collect::<String>();
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn job_extract_system() -> String {
    "You extract job postings. Reply ONLY with minified JSON: {\"title\":\"\",\"company\":\"\",\"location\":\"\",\"work_type\":\"\",\"salary_text\":\"\",\"description\":\"\",\"required_skills\":[\"\"],\"apply_url\":\"\",\"posted_date\":\"\"}".into()
}

pub fn contact_rank_system() -> String {
    "Rank outreach targets. Reply ONLY JSON array of objects: {\"name\":\"\",\"title\":\"\",\"linkedin_url\":\"\",\"email\":\"\",\"twitter\":\"\",\"relevance\":0.0,\"tip\":\"\"}".into()
}

pub fn weekly_report_system() -> String {
    "You are a career strategist. Given resume profile + recent jobs JSON, produce a concise markdown report with: (1) top 3 directions (2) gaps to close (3) companies to prioritize. No preamble.".into()
}
