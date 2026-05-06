use crate::parser::JobPosting;
use crate::resume::ResumeProfile;

pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    let mut dot = 0.0_f32;
    let mut na = 0.0_f32;
    let mut nb = 0.0_f32;
    for i in 0..a.len() {
        dot += a[i] * b[i];
        na += a[i] * a[i];
        nb += b[i] * b[i];
    }
    if na <= 0.0 || nb <= 0.0 {
        return 0.0;
    }
    dot / (na.sqrt() * nb.sqrt())
}

pub fn score_job(
    resume: &ResumeProfile,
    resume_emb: &[f32],
    job_emb: &[f32],
    job: &JobPosting,
) -> f32 {
    let mut score = cosine_similarity(resume_emb, job_emb);
    let resume_skills: Vec<String> = resume
        .skills
        .iter()
        .chain(resume.tech_stack.iter())
        .map(|s| s.to_lowercase())
        .collect();
    for sk in &job.required_skills {
        let sl = sk.to_lowercase();
        if resume_skills.iter().any(|r| r.contains(&sl) || sl.contains(r)) {
            score += 0.03;
        }
    }
    if !job.posted_date.is_empty() {
        score += 0.02;
    }
    score.min(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cosine_orthogonal() {
        let a = vec![1.0_f32, 0.0];
        let b = vec![0.0_f32, 1.0];
        assert!((cosine_similarity(&a, &b) - 0.0).abs() < 1e-6);
    }

    #[test]
    fn cosine_same() {
        let a = vec![1.0_f32, 2.0, 3.0];
        let b = vec![1.0_f32, 2.0, 3.0];
        assert!((cosine_similarity(&a, &b) - 1.0).abs() < 1e-5);
    }
}
