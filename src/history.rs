//! The Downloads list: one line per finished download in
//! `%APPDATA%\cutie\history.tsv`, newest last on disk, newest first in the UI.

use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// Keep the file small — the list is a convenience, not an archive.
const MAX_ENTRIES: usize = 500;

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// Seconds since the Unix epoch.
    pub when: u64,
    pub title: String,
    pub path: String,
    pub url: String,
    pub bytes: u64,
}

fn file() -> PathBuf {
    crate::settings::data_dir().join("history.tsv")
}

/// Tabs and newlines would break the line format; titles never need them.
fn clean(s: &str) -> String {
    s.chars()
        .map(|c| if matches!(c, '\t' | '\n' | '\r') { ' ' } else { c })
        .collect()
}

impl Entry {
    pub fn now(title: &str, path: &str, url: &str, bytes: u64) -> Self {
        Self {
            when: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0),
            title: title.to_string(),
            path: path.to_string(),
            url: url.to_string(),
            bytes,
        }
    }

    fn to_line(&self) -> String {
        format!(
            "{}\t{}\t{}\t{}\t{}",
            self.when,
            clean(&self.title),
            clean(&self.path),
            clean(&self.url),
            self.bytes
        )
    }

    fn parse(line: &str) -> Option<Self> {
        let mut f = line.split('\t');
        Some(Self {
            when: f.next()?.parse().ok()?,
            title: f.next()?.to_string(),
            path: f.next()?.to_string(),
            url: f.next()?.to_string(),
            bytes: f.next()?.parse().unwrap_or(0),
        })
    }

    /// The file name, for entries whose title went missing.
    pub fn display_title(&self) -> &str {
        if !self.title.is_empty() {
            return &self.title;
        }
        self.path
            .rsplit(['\\', '/'])
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or(&self.url)
    }

    pub fn is_audio(&self) -> bool {
        let lower = self.path.to_ascii_lowercase();
        [".mp3", ".m4a", ".opus", ".ogg", ".wav", ".flac"]
            .iter()
            .any(|e| lower.ends_with(e))
    }
}

/// Append one finished download.
pub fn add(entry: &Entry) {
    let _ = std::fs::create_dir_all(crate::settings::data_dir());
    let ok = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(file())
        .and_then(|mut f| writeln!(f, "{}", entry.to_line()));
    if let Err(e) = ok {
        crate::dl::log_line("history", &format!("append failed: {e}"));
        return;
    }
    // trim now and then, not on every append
    if entry.when % 16 == 0 {
        let all = load();
        if all.len() > MAX_ENTRIES {
            save(&all[..MAX_ENTRIES]);
        }
    }
}

/// Newest first.
pub fn load() -> Vec<Entry> {
    let text = std::fs::read_to_string(file()).unwrap_or_default();
    let mut v: Vec<Entry> = text.lines().filter_map(Entry::parse).collect();
    v.reverse();
    v
}

/// Replace the list (`entries` newest first).
pub fn save(entries: &[Entry]) {
    let _ = std::fs::create_dir_all(crate::settings::data_dir());
    let text: String = entries
        .iter()
        .rev()
        .map(|e| e.to_line() + "\n")
        .collect();
    let tmp = file().with_extension("tsv.tmp");
    if std::fs::write(&tmp, text).is_ok() {
        let _ = std::fs::rename(tmp, file());
    }
}

/// "just now", "5 min ago", "yesterday", "12 Mar".
pub fn ago(when: u64) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(when);
    let d = now.saturating_sub(when);
    match d {
        0..=59 => "just now".into(),
        60..=3599 => format!("{} min ago", d / 60),
        3600..=86_399 => format!("{} h ago", d / 3600),
        86_400..=172_799 => "yesterday".into(),
        _ => format!("{} days ago", d / 86_400),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_round_trip_and_cleaning() {
        let e = Entry {
            when: 1_700_000_000,
            title: "tab\there\nnew".into(),
            path: r"C:\v\clip.mp4".into(),
            url: "https://x.tld/v".into(),
            bytes: 1234,
        };
        let back = Entry::parse(&e.to_line()).unwrap();
        assert_eq!(back.title, "tab here new");
        assert_eq!(back.path, e.path);
        assert_eq!(back.bytes, 1234);
        assert!(Entry::parse("garbage").is_none());
    }

    #[test]
    fn titles_fall_back_to_file_names() {
        let mut e = Entry::now("", r"C:\v\clip [id].mp3", "https://x.tld", 0);
        assert_eq!(e.display_title(), "clip [id].mp3");
        assert!(e.is_audio());
        e.path.clear();
        assert_eq!(e.display_title(), "https://x.tld");
    }

    #[test]
    fn ago_reads_naturally() {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        assert_eq!(ago(now), "just now");
        assert_eq!(ago(now - 300), "5 min ago");
        assert_eq!(ago(now - 90_000), "yesterday");
    }
}
