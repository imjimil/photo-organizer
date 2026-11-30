use rusqlite::params_from_iter;

use super::Store;
use crate::error::Result;
use crate::types::ContentHash;

/// All `phrases` must match; of `words`, all must match unless `any_word` is set.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FtsQuery {
    pub phrases: Vec<String>,
    pub words: Vec<String>,
    pub any_word: bool,
}

/// OCR breaks quotes into lines; index and match on single-spaced text so phrases span line breaks.
pub(crate) fn squash(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn quote(term: &str) -> String {
    format!("\"{}\"", term.replace('"', "\"\""))
}

impl Store {
    /// Full-text matches, best first, scored `-bm25` (higher is better).
    /// Terms under 3 characters cannot use the trigram index and fall back to `LIKE` (unranked).
    pub fn fts(&self, q: &FtsQuery, k: usize) -> Result<Vec<(ContentHash, f64)>> {
        let q = &FtsQuery { phrases: q.phrases.iter().map(|p| squash(p)).collect(), ..q.clone() };
        let terms: Vec<&String> = q.phrases.iter().chain(&q.words).filter(|t| !t.trim().is_empty()).collect();
        if terms.is_empty() {
            return Ok(vec![]);
        }
        let conn = self.conn();
        if terms.iter().all(|t| t.chars().count() >= 3) {
            let phrases = q.phrases.iter().map(|p| quote(p));
            let words: Vec<String> = q.words.iter().map(|w| quote(w)).collect();
            let mut parts: Vec<String> = phrases.collect();
            if !words.is_empty() {
                parts.push(format!("({})", words.join(if q.any_word { " OR " } else { " AND " })));
            }
            let mut stmt = conn.prepare(
                "SELECT content_hash, -bm25(fts_text) FROM fts_text WHERE fts_text MATCH ? ORDER BY bm25(fts_text) LIMIT ?",
            )?;
            let rows = stmt.query_map(rusqlite::params![parts.join(" AND "), k as i64], |r| {
                Ok((ContentHash(r.get(0)?), r.get(1)?))
            })?;
            return Ok(rows.collect::<rusqlite::Result<_>>()?);
        }
        let like = |t: &String| format!("%{}%", t.to_lowercase().replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"));
        let cond = "LOWER(text) LIKE ? ESCAPE '\\'";
        let mut clauses = vec![cond.to_string(); q.phrases.len()];
        if !q.words.is_empty() {
            clauses.push(format!("({})", vec![cond; q.words.len()].join(if q.any_word { " OR " } else { " AND " })));
        }
        let sql = format!("SELECT content_hash, 0.0 FROM fts_text WHERE {} LIMIT {}", clauses.join(" AND "), k);
        let args: Vec<String> = q.phrases.iter().chain(&q.words).map(like).collect();
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(params_from_iter(args), |r| Ok((ContentHash(r.get(0)?), r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}
