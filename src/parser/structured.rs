use std::io::Cursor;

use scraper::{Html, Selector};
use url::Url;

use super::schema::JobPosting;
use crate::error::AppResult;

/// Best-effort structured extraction without LLM.
pub fn try_structured(html: &str, page_url: &str) -> Option<JobPosting> {
    if let Some(j) = try_json_ld_job(html) {
        return Some(j);
    }
    try_readability(html, page_url)
}

fn try_readability(html: &str, page_url: &str) -> Option<JobPosting> {
    let url = Url::parse(page_url).ok()?;
    let product = readability::extractor::extract(&mut Cursor::new(html.as_bytes()), &url).ok()?;
    let title = product.title;
    if title.is_empty() && product.text.is_empty() {
        return None;
    }
    Some(JobPosting {
        title,
        company: String::new(),
        location: String::new(),
        work_type: String::new(),
        salary_text: String::new(),
        description: product.text,
        required_skills: vec![],
        apply_url: page_url.into(),
        posted_date: String::new(),
    })
}

fn try_json_ld_job(html: &str) -> Option<JobPosting> {
    let document = Html::parse_document(html);
    let sel = Selector::parse(r#"script[type="application/ld+json"]"#).ok()?;
    for el in document.select(&sel) {
        let txt = el.inner_html();
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&txt) {
            let job = extract_ld_job(&v).or_else(|| {
                v.as_array()
                    .and_then(|arr| arr.iter().find_map(|x| extract_ld_job(x)))
            });
            if job.is_some() {
                return job;
            }
        }
    }
    None
}

fn extract_ld_job(v: &serde_json::Value) -> Option<JobPosting> {
    let t = v.get("@type").and_then(|x| x.as_str()).unwrap_or("");
    if t != "JobPosting" && !t.contains("JobPosting") {
        if let Some(gp) = v.get("@graph").and_then(|g| g.as_array()) {
            for item in gp {
                if let Some(j) = extract_ld_job(item) {
                    return Some(j);
                }
            }
        }
        return None;
    }
    Some(JobPosting {
        title: v
            .get("title")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .into(),
        company: v
            .get("hiringOrganization")
            .and_then(|h| h.get("name"))
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .into(),
        location: v
            .get("jobLocation")
            .and_then(|l| l.get("address"))
            .and_then(|a| a.get("addressLocality"))
            .and_then(|x| x.as_str())
            .or_else(|| v.get("jobLocation").and_then(|l| l.as_str()))
            .unwrap_or("")
            .into(),
        work_type: v
            .get("employmentType")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .into(),
        salary_text: v
            .get("baseSalary")
            .map(|s| s.to_string())
            .unwrap_or_default(),
        description: v
            .get("description")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .into(),
        required_skills: vec![],
        apply_url: v
            .get("url")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .into(),
        posted_date: v
            .get("datePosted")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .into(),
    })
}

use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct GreenhouseApi {
    title: Option<String>,
    content: Option<String>,
    location: Option<GhLoc>,
    url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GhLoc {
    name: Option<String>,
}

pub fn parse_greenhouse_json(data: &str) -> AppResult<JobPosting> {
    let v: GreenhouseApi = serde_json::from_str(data)?;
    Ok(JobPosting {
        title: v.title.unwrap_or_default(),
        company: String::new(),
        location: v.location.and_then(|l| l.name).unwrap_or_default(),
        work_type: String::new(),
        salary_text: String::new(),
        description: v.content.unwrap_or_default(),
        required_skills: vec![],
        apply_url: v.url.unwrap_or_default(),
        posted_date: String::new(),
    })
}
