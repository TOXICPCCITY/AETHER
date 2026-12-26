//! Instant fuzzy search over the library (Skim matcher via fuzzy-matcher).
//! Scoring a 50k-track library takes a few milliseconds.

use super::model::Track;
use fuzzy_matcher::skim::SkimMatcherV2;
use fuzzy_matcher::FuzzyMatcher;

pub struct LibrarySearch {
    matcher: SkimMatcherV2,
}

impl Default for LibrarySearch {
    fn default() -> Self {
        LibrarySearch {
            matcher: SkimMatcherV2::default(),
        }
    }
}

impl LibrarySearch {
    /// Score one track against the query (best field wins). `None` = no match.
    pub fn score(&self, track: &Track, query: &str) -> Option<i64> {
        let q = query.trim();
        if q.is_empty() {
            return Some(0);
        }
        let mut best: Option<i64> = None;
        for (field, weight) in [
            (track.title.as_str(), 3i64),
            (track.artist.as_str(), 2),
            (track.album.as_str(), 1),
            (track.album_artist.as_str(), 1),
            (track.genre.as_str(), 1),
        ] {
            if field.is_empty() {
                continue;
            }
            if let Some((score, _)) = self.matcher.fuzzy_indices(field, q) {
                let weighted = score * weight;
                best = Some(match best {
                    Some(b) => b.max(weighted),
                    None => weighted,
                });
            }
        }
        best
    }

    /// Indices into `tracks`, best match first.
    pub fn search(&self, tracks: &[Track], query: &str, limit: usize) -> Vec<usize> {
        if query.trim().is_empty() {
            return (0..tracks.len().min(limit)).collect();
        }
        let mut scored: Vec<(i64, usize)> = Vec::new();
        for (i, t) in tracks.iter().enumerate() {
            if let Some(s) = self.score(t, query) {
                scored.push((s, i));
            }
        }
        scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        scored.truncate(limit);
        scored.into_iter().map(|(_, i)| i).collect()
    }

    /// Score an arbitrary label (command palette entries, artists, albums).
    pub fn label_score(&self, label: &str, query: &str) -> Option<i64> {
        let q = query.trim();
        if q.is_empty() {
            return Some(0);
        }
        self.matcher.fuzzy_indices(label, q).map(|(s, _)| s)
    }
}
