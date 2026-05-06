use std::io::Cursor;

use docx_rs::{
    read_docx, DocumentChild, ParagraphChild, RunChild, SectionChild, TableCellContent, TableChild,
    TableRowChild,
};
use lopdf::Document;

use crate::error::{AppError, AppResult};

pub fn extract_text_pdf(data: &[u8]) -> AppResult<String> {
    let doc = Document::load_from(Cursor::new(data)).map_err(|e| AppError::Other(e.to_string()))?;
    let mut out = String::new();
    for page_num in doc.get_pages().keys() {
        if let Ok(texts) = doc.extract_text(&[*page_num]) {
            out.push_str(&texts);
            out.push('\n');
        }
    }
    Ok(out)
}

fn paragraph_text(p: &docx_rs::Paragraph) -> String {
    let mut s = String::new();
    for c in &p.children {
        match c {
            ParagraphChild::Run(r) => {
                for rc in &r.children {
                    if let RunChild::Text(t) = rc {
                        s.push_str(&t.text);
                    }
                }
            }
            ParagraphChild::Hyperlink(h) => {
                for c2 in &h.children {
                    if let ParagraphChild::Run(r) = c2 {
                        for rc in &r.children {
                            if let RunChild::Text(t) = rc {
                                s.push_str(&t.text);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
    s
}

fn walk_table(t: &docx_rs::Table, out: &mut String) {
    for tr in &t.rows {
        let TableChild::TableRow(row) = tr;
        for tc in &row.cells {
            let TableRowChild::TableCell(cell) = tc;
            for c in &cell.children {
                match c {
                    TableCellContent::Paragraph(p) => {
                        let txt = paragraph_text(p);
                        if !txt.is_empty() {
                            out.push_str(&txt);
                            out.push(' ');
                        }
                    }
                    TableCellContent::Table(t2) => walk_table(t2, out),
                    _ => {}
                }
            }
        }
        out.push('\n');
    }
}

fn walk_section(sec: &docx_rs::Section, out: &mut String) {
    for ch in sec.children() {
        match ch {
            SectionChild::Paragraph(p) => {
                let t = paragraph_text(&*p);
                if !t.is_empty() {
                    out.push_str(&t);
                    out.push('\n');
                }
            }
            SectionChild::Table(t) => walk_table(t, out),
            _ => {}
        }
    }
}

fn walk_document_children(children: &[DocumentChild], out: &mut String) {
    for ch in children {
        match ch {
            DocumentChild::Paragraph(p) => {
                let t = paragraph_text(p);
                if !t.is_empty() {
                    out.push_str(&t);
                    out.push('\n');
                }
            }
            DocumentChild::Table(t) => walk_table(t, out),
            DocumentChild::Section(sec) => walk_section(sec, out),
            _ => {}
        }
    }
}

pub fn extract_text_docx(data: &[u8]) -> AppResult<String> {
    let doc = read_docx(data).map_err(|e| AppError::Other(e.to_string()))?;
    let mut out = String::new();
    walk_document_children(&doc.document.children, &mut out);
    Ok(out)
}

pub fn extract_bytes(filename_hint: &str, data: &[u8]) -> AppResult<String> {
    let lower = filename_hint.to_lowercase();
    if lower.ends_with(".pdf") {
        extract_text_pdf(data)
    } else if lower.ends_with(".docx") {
        extract_text_docx(data)
    } else {
        Err(AppError::Other("only PDF or DOCX supported".into()))
    }
}
