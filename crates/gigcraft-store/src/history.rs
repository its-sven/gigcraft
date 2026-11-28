//! What was played when. Each device session appends to its own small log
//! file (`history/2026-11-a1b2c3d4.jsonl`), so devices that share a library
//! folder never write to the same file; reading merges them all.

use crate::{Library, Result, io};
use gigcraft_model::{SetlistId, SongId};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;

/// Folder of the play log inside the library.
pub const HISTORY_DIR: &str = "history";
/// Entries kept in memory (the newest).
const MAX_ENTRIES: usize = 50_000;
/// Largest log file read.
const MAX_LOG_BYTES: u64 = 8 << 20;

/// A song played on stage (or in rehearsal).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Played {
    /// Unix time, seconds.
    pub at: u64,
    pub song: SongId,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setlist: Option<SetlistId>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub setlist_name: String,
}

/// How often a song was played and when last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PlayCount {
    pub count: usize,
    pub last: Option<u64>,
}

/// "2026-11-28" for a Unix time (UTC).
#[must_use]
pub fn format_date(unix: u64) -> String {
    let (y, m, d, ..) = crate::backup::civil(unix);
    format!("{y:04}-{m:02}-{d:02}")
}

impl Library {
    /// Everything played, newest first.
    #[must_use]
    pub fn history(&self) -> &[Played] {
        &self.history
    }

    /// How often `song` was played and when last.
    #[must_use]
    pub fn play_count(&self, song: SongId) -> PlayCount {
        let mut out = PlayCount::default();
        for p in self.history.iter().filter(|p| p.song == song) {
            out.count += 1;
            out.last = Some(out.last.map_or(p.at, |l| l.max(p.at)));
        }
        out
    }

    /// Add a play to this session's log file.
    pub fn record_play(&mut self, played: Played) -> Result<()> {
        let dir = self.root.join(HISTORY_DIR);
        fs::create_dir_all(&dir).map_err(io(&dir))?;
        let (y, m, ..) = crate::backup::civil(played.at);
        let path = dir.join(format!("{y:04}-{m:02}-{}.jsonl", self.session));
        let line = serde_json::to_string(&played).unwrap_or_default();
        let mut f = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .map_err(io(&path))?;
        writeln!(f, "{line}").map_err(io(&path))?;
        let at = self.history.partition_point(|p| p.at > played.at);
        self.history.insert(at, played);
        self.history.truncate(MAX_ENTRIES);
        Ok(())
    }

    /// Read every log file (bad lines are skipped).
    pub(crate) fn load_history(&mut self) {
        let mut all = Vec::new();
        let dir = self.root.join(HISTORY_DIR);
        for e in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = e.path();
            if path.extension().and_then(|x| x.to_str()) != Some("jsonl")
                || e.metadata().map_or(true, |m| m.len() > MAX_LOG_BYTES)
            {
                continue;
            }
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            all.extend(
                text.lines()
                    .filter_map(|l| serde_json::from_str::<Played>(l).ok()),
            );
        }
        all.sort_by_key(|p| std::cmp::Reverse(p.at));
        all.truncate(MAX_ENTRIES);
        self.history = all;
    }
}
