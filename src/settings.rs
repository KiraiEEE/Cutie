//! User settings: `%APPDATA%\cutie\settings.ini`, plain `key = value` lines.
//!
//! The popup reads this one small file at startup and nothing else, so the
//! context-menu path stays instant. Unknown keys and bad values are ignored —
//! a hand-edited or older file never breaks a download.

use std::path::{Path, PathBuf};

/// Height cap for video downloads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Quality {
    #[default]
    Best,
    P2160,
    P1440,
    P1080,
    P720,
    P480,
}

impl Quality {
    pub const ALL: [Quality; 6] = [
        Quality::Best,
        Quality::P2160,
        Quality::P1440,
        Quality::P1080,
        Quality::P720,
        Quality::P480,
    ];

    /// Max height in pixels, `None` for "best available".
    pub fn height(self) -> Option<u32> {
        match self {
            Quality::Best => None,
            Quality::P2160 => Some(2160),
            Quality::P1440 => Some(1440),
            Quality::P1080 => Some(1080),
            Quality::P720 => Some(720),
            Quality::P480 => Some(480),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Quality::Best => "Best available",
            Quality::P2160 => "4K (2160p)",
            Quality::P1440 => "1440p",
            Quality::P1080 => "1080p",
            Quality::P720 => "720p",
            Quality::P480 => "480p",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Quality::Best => "best",
            Quality::P2160 => "2160",
            Quality::P1440 => "1440",
            Quality::P1080 => "1080",
            Quality::P720 => "720",
            Quality::P480 => "480",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum AudioFormat {
    #[default]
    Mp3,
    M4a,
    Opus,
}

impl AudioFormat {
    pub const ALL: [AudioFormat; 3] = [AudioFormat::Mp3, AudioFormat::M4a, AudioFormat::Opus];

    /// The name yt-dlp's `--audio-format` takes (also the file extension).
    pub fn ext(self) -> &'static str {
        match self {
            AudioFormat::Mp3 => "mp3",
            AudioFormat::M4a => "m4a",
            AudioFormat::Opus => "opus",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            AudioFormat::Mp3 => "MP3 (plays everywhere)",
            AudioFormat::M4a => "M4A / AAC",
            AudioFormat::Opus => "Opus (smallest)",
        }
    }
}

/// What a plain "Download" fetches.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Pick {
    #[default]
    Ask,
    Video,
    Audio,
}

impl Pick {
    pub const ALL: [Pick; 3] = [Pick::Ask, Pick::Video, Pick::Audio];

    pub fn label(self) -> &'static str {
        match self {
            Pick::Ask => "Always ask",
            Pick::Video => "Video",
            Pick::Audio => "Audio only",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Pick::Ask => "ask",
            Pick::Video => "video",
            Pick::Audio => "audio",
        }
    }
}

/// What the popup does once the file is saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum AfterDone {
    #[default]
    Nothing,
    ShowInFolder,
    Play,
}

impl AfterDone {
    pub const ALL: [AfterDone; 3] = [AfterDone::Nothing, AfterDone::ShowInFolder, AfterDone::Play];

    pub fn label(self) -> &'static str {
        match self {
            AfterDone::Nothing => "Just show it in the popup",
            AfterDone::ShowInFolder => "Show the file in Explorer",
            AfterDone::Play => "Play it",
        }
    }

    fn key(self) -> &'static str {
        match self {
            AfterDone::Nothing => "nothing",
            AfterDone::ShowInFolder => "folder",
            AfterDone::Play => "play",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// Video, audio, or ask every time.
    pub pick: Pick,
    pub skin: String,
    /// Pop-in, morphing text, the done check.
    pub animations: bool,
    /// The petal/sparkle burst when a download finishes.
    pub blossoms: bool,
    /// A few petals drifting by while a download runs.
    pub ambient: bool,
    pub sounds: bool,
    /// 0..=100
    pub volume: u8,
    pub quality: Quality,
    /// Prefer H.264 + AAC in MP4, which every player opens.
    pub compatible: bool,
    pub audio_format: AudioFormat,
    pub embed_thumbnail: bool,
    /// Used when cutie is started without a folder (Start Menu, Settings).
    /// Empty means the Downloads folder.
    pub default_dir: String,
    /// Seconds the finished popup stays up; 0 keeps it until closed.
    pub close_after: u32,
    pub after_done: AfterDone,
    /// Remember finished downloads for the Downloads list.
    pub history: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            pick: Pick::Ask,
            skin: crate::theme::SKINS[0].id.to_string(),
            animations: true,
            blossoms: true,
            ambient: true,
            sounds: true,
            volume: 55,
            quality: Quality::Best,
            compatible: true,
            audio_format: AudioFormat::Mp3,
            embed_thumbnail: true,
            default_dir: String::new(),
            close_after: 6,
            after_done: AfterDone::Nothing,
            history: true,
        }
    }
}

/// `%APPDATA%\cutie` — settings and the downloads list (the app itself lives
/// in %LOCALAPPDATA%, these follow the user around).
pub fn data_dir() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("cutie")
}

fn file() -> PathBuf {
    data_dir().join("settings.ini")
}

impl Settings {
    pub fn load() -> Self {
        std::fs::read_to_string(file())
            .map(|s| Self::parse(&s))
            .unwrap_or_default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        std::fs::create_dir_all(data_dir())?;
        // write-then-rename so a crash never leaves half a file
        let tmp = file().with_extension("ini.tmp");
        std::fs::write(&tmp, self.to_ini())?;
        std::fs::rename(tmp, file())
    }

    /// The folder to use when none was given on the command line.
    pub fn download_dir(&self) -> Option<PathBuf> {
        let d = self.default_dir.trim();
        (!d.is_empty() && Path::new(d).is_dir()).then(|| PathBuf::from(d))
    }

    fn parse(text: &str) -> Self {
        let mut s = Self::default();
        let flag = |v: &str| matches!(v, "1" | "true" | "yes" | "on");
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with('#') || line.starts_with(';') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let (k, v) = (k.trim(), v.trim());
            match k {
                "download" => {
                    if let Some(p) = Pick::ALL.into_iter().find(|p| p.key() == v) {
                        s.pick = p;
                    }
                }
                "skin" if !v.is_empty() => s.skin = v.to_string(),
                "animations" => s.animations = flag(v),
                "blossoms" => s.blossoms = flag(v),
                "ambient" => s.ambient = flag(v),
                "sounds" => s.sounds = flag(v),
                "volume" => {
                    if let Ok(n) = v.parse::<u8>() {
                        s.volume = n.min(100);
                    }
                }
                "quality" => {
                    if let Some(q) = Quality::ALL.into_iter().find(|q| q.key() == v) {
                        s.quality = q;
                    }
                }
                "compatible" => s.compatible = flag(v),
                "audio_format" => {
                    if let Some(f) = AudioFormat::ALL.into_iter().find(|f| f.ext() == v) {
                        s.audio_format = f;
                    }
                }
                "embed_thumbnail" => s.embed_thumbnail = flag(v),
                "default_dir" => s.default_dir = v.to_string(),
                "close_after" => {
                    if let Ok(n) = v.parse::<u32>() {
                        s.close_after = n.min(600);
                    }
                }
                "after_done" => {
                    if let Some(a) = AfterDone::ALL.into_iter().find(|a| a.key() == v) {
                        s.after_done = a;
                    }
                }
                "history" => s.history = flag(v),
                _ => {}
            }
        }
        s
    }

    fn to_ini(&self) -> String {
        let b = |v: bool| if v { "true" } else { "false" };
        format!(
            "# cutie settings — edited by the Settings window\n\
             download = {}\n\
             skin = {}\n\
             animations = {}\n\
             blossoms = {}\n\
             ambient = {}\n\
             sounds = {}\n\
             volume = {}\n\
             quality = {}\n\
             compatible = {}\n\
             audio_format = {}\n\
             embed_thumbnail = {}\n\
             default_dir = {}\n\
             close_after = {}\n\
             after_done = {}\n\
             history = {}\n",
            self.pick.key(),
            self.skin,
            b(self.animations),
            b(self.blossoms),
            b(self.ambient),
            b(self.sounds),
            self.volume,
            self.quality.key(),
            b(self.compatible),
            self.audio_format.ext(),
            b(self.embed_thumbnail),
            self.default_dir,
            self.close_after,
            self.after_done.key(),
            b(self.history),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_every_field() {
        let s = Settings {
            pick: Pick::Audio,
            skin: "midnight".into(),
            animations: false,
            blossoms: false,
            ambient: false,
            sounds: false,
            volume: 12,
            quality: Quality::P720,
            compatible: false,
            audio_format: AudioFormat::Opus,
            embed_thumbnail: false,
            default_dir: r"D:\videos = mine".into(),
            close_after: 0,
            after_done: AfterDone::Play,
            history: false,
        };
        assert_eq!(Settings::parse(&s.to_ini()), s);
    }

    #[test]
    fn junk_falls_back_to_defaults() {
        let s = Settings::parse("volume = loud\nquality = 9000p\nnonsense\n[section]\nskin =\n");
        assert_eq!(s, Settings::default());
    }

    #[test]
    fn values_are_clamped() {
        let s = Settings::parse("volume = 250\nclose_after = 99999");
        assert_eq!(s.volume, 100);
        assert_eq!(s.close_after, 600);
    }
}
