//! Thread search results from `orchestration.searchThreads`.

use serde::{Deserialize, Serialize};

pub const SEARCH_THREADS: &str = "orchestration.searchThreads";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ThreadSearchResults {
    pub matches: Vec<ThreadSearchMatch>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ThreadSearchMatch {
    pub thread_id: String,
    pub project_id: String,
    pub source: String,
    pub snippet: String,
    pub quality: Option<f64>,
    pub hits: Option<u32>,
    pub message_id: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_results_decode_matches() {
        let results: ThreadSearchResults = serde_json::from_value(serde_json::json!({
            "matches": [{
                "threadId": "t1",
                "projectId": "p1",
                "source": "assistant",
                "snippet": "…the approval round-trip…",
                "quality": 1.0,
                "hits": 2
            }]
        }))
        .unwrap();
        assert_eq!(results.matches.len(), 1);
        assert_eq!(results.matches[0].thread_id, "t1");
        assert_eq!(results.matches[0].source, "assistant");
    }
}
