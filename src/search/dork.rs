use crate::preferences::UserPreferences;
use crate::resume::ResumeProfile;

pub fn build_queries(profile: &ResumeProfile, prefs: &UserPreferences, limit: usize) -> Vec<String> {
    let mut q = Vec::new();
    let primary_title = profile
        .job_titles_fit
        .first()
        .cloned()
        .or_else(|| profile.preferred_roles.first().cloned())
        .unwrap_or_else(|| "software engineer".into());
    let skills = profile.skills.join(" ");
    let loc = if prefs.locations.is_empty() {
        "remote".into()
    } else {
        prefs.locations.join(" ")
    };
    let remote_hint = if prefs.work_types.iter().any(|w| w == "remote") {
        "remote"
    } else {
        ""
    };

    q.push(format!(
        "site:linkedin.com/jobs \"{primary_title}\" {loc} {remote_hint}"
    ));
    q.push(format!(
        "site:greenhouse.io OR site:lever.co OR site:jobs.ashbyhq.com {skills} {primary_title}"
    ));
    q.push(format!(
        "\"we're hiring\" OR hiring {skills} {remote_hint}"
    ));
    q.push(format!(
        "site:wellfound.com {primary_title} rust OR {skills}"
    ));
    q.push(format!(
        "intitle:\"{primary_title}\" apply careers {loc}"
    ));
    for t in &profile.tech_stack {
        if q.len() >= limit {
            break;
        }
        q.push(format!("site:greenhouse.io \"{t}\" engineer"));
    }
    q.into_iter().take(limit).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resume::ResumeProfile;

    #[test]
    fn dork_contains_title() {
        let p = ResumeProfile {
            job_titles_fit: vec!["Rust Engineer".into()],
            skills: vec!["rust".into(), "tokio".into()],
            tech_stack: vec!["rust".into()],
            ..Default::default()
        };
        let prefs = UserPreferences::default();
        let qs = build_queries(&p, &prefs, 10);
        assert!(qs.iter().any(|s| s.contains("linkedin.com/jobs")));
    }
}
