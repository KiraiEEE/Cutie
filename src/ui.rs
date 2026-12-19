//! The two ordinary windows: "video or audio?" and Settings.

use std::path::PathBuf;
use std::process::Command;

use eframe::egui::{self, Key, RichText, Vec2};

use crate::settings::{AfterDone, AudioFormat, Pick, Quality, Settings};
use crate::theme::{self, SKINS};

pub const SETTINGS_SIZE: Vec2 = Vec2::new(420.0, 560.0);

/// Asks "video or audio?", optionally with a box to paste the link into, then
/// hands the answer to a fresh cutie process which shows the progress popup.
pub struct AskApp {
    /// `Some` when the link box is shown.
    link: Option<String>,
    urls: Vec<String>,
    dir: PathBuf,
    playlist: bool,
    settings: Settings,
    remember: bool,
    error: String,
    focused: bool,
}

impl AskApp {
    pub fn choose(urls: Vec<String>, dir: PathBuf, playlist: bool, settings: Settings) -> Self {
        Self {
            link: None,
            urls,
            dir,
            playlist,
            settings,
            remember: false,
            error: String::new(),
            focused: false,
        }
    }

    pub fn paste(urls: Vec<String>, dir: PathBuf, playlist: bool, settings: Settings) -> Self {
        let link = urls.first().cloned().unwrap_or_default();
        Self {
            link: Some(link),
            ..Self::choose(Vec::new(), dir, playlist, settings)
        }
    }

    pub fn size(&self) -> Vec2 {
        Vec2::new(360.0, if self.link.is_some() { 160.0 } else { 120.0 })
    }

    fn start(&mut self, ctx: &egui::Context, pick: Pick) {
        let urls: Vec<String> = match &self.link {
            Some(l) => l.split_whitespace().map(str::to_string).collect(),
            None => self.urls.clone(),
        };
        if urls.is_empty() || !urls.iter().all(|u| crate::is_url(u)) {
            self.error = "That is not a link (it should start with http)".into();
            return;
        }
        if self.remember {
            self.settings.pick = pick;
            if let Err(e) = self.settings.save() {
                crate::dl::log_line("settings", &e.to_string());
            }
        }
        let spawned = std::env::current_exe().and_then(|exe| {
            let mut cmd = Command::new(exe);
            cmd.arg(if pick == Pick::Audio {
                "--audio"
            } else {
                "--video"
            });
            if self.playlist {
                cmd.arg("--yes-playlist");
            }
            cmd.args(&urls).arg("--into").arg(&self.dir).spawn()
        });
        match spawned {
            Ok(_) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Err(e) => self.error = format!("could not start the download: {e}"),
        }
    }
}

impl eframe::App for AskApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let mut pick = None;
        let typing = self.link.is_some();
        ctx.input(|i| {
            if !typing && i.key_pressed(Key::V) {
                pick = Some(Pick::Video);
            }
            if !typing && i.key_pressed(Key::A) {
                pick = Some(Pick::Audio);
            }
        });
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }

        egui::CentralPanel::default().show(ctx, |ui| {
            if let Some(link) = &mut self.link {
                let edit = ui.add(
                    egui::TextEdit::singleline(link)
                        .hint_text("Paste a video link")
                        .desired_width(f32::INFINITY),
                );
                if !self.focused {
                    self.focused = true;
                    edit.request_focus();
                }
                if edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    pick = Some(if self.settings.pick == Pick::Audio {
                        Pick::Audio
                    } else {
                        Pick::Video
                    });
                }
                ui.add_space(6.0);
            } else {
                ui.label("What should cutie download?");
                ui.add_space(6.0);
            }
            ui.columns(2, |c| {
                for (col, (label, p)) in c
                    .iter_mut()
                    .zip([("Video", Pick::Video), ("Audio only", Pick::Audio)])
                {
                    let button = egui::Button::new(RichText::new(label).size(15.0))
                        .min_size(Vec2::new(col.available_width(), 34.0));
                    if col.add(button).clicked() {
                        pick = Some(p);
                    }
                }
            });
            ui.add_space(4.0);
            ui.checkbox(&mut self.remember, "Don't ask again (change in Settings)");
            if !self.error.is_empty() {
                ui.colored_label(theme::err_c(), &self.error);
            }
        });

        if let Some(p) = pick {
            self.start(ctx, p);
        }
    }
}

pub struct SettingsApp {
    settings: Settings,
    saved: Settings,
    error: String,
}

impl SettingsApp {
    pub fn new(settings: Settings) -> Self {
        Self {
            saved: settings.clone(),
            settings,
            error: String::new(),
        }
    }

    fn form(&mut self, ui: &mut egui::Ui) {
        let s = &mut self.settings;

        ui.heading("Download");
        ui.horizontal(|ui| {
            for p in Pick::ALL {
                ui.radio_value(&mut s.pick, p, p.label());
            }
        });
        ui.add_space(6.0);
        egui::ComboBox::from_label("Video quality")
            .selected_text(s.quality.label())
            .show_ui(ui, |ui| {
                for q in Quality::ALL {
                    ui.selectable_value(&mut s.quality, q, q.label());
                }
            });
        ui.checkbox(&mut s.compatible, "Prefer MP4 that plays everywhere");
        egui::ComboBox::from_label("Audio format")
            .selected_text(s.audio_format.label())
            .show_ui(ui, |ui| {
                for f in AudioFormat::ALL {
                    ui.selectable_value(&mut s.audio_format, f, f.label());
                }
            });
        ui.checkbox(&mut s.embed_thumbnail, "Put the thumbnail inside the file");

        ui.add_space(10.0);
        ui.heading("Folder and finish");
        ui.label("Used when no folder was right-clicked:");
        ui.horizontal(|ui| {
            if ui.button("Choose…").clicked() {
                if let Some(d) = rfd::FileDialog::new().pick_folder() {
                    s.default_dir = d.display().to_string();
                }
            }
            if ui.button("Use Downloads").clicked() {
                s.default_dir.clear();
            }
        });
        ui.label(if s.default_dir.is_empty() {
            "Downloads"
        } else {
            &s.default_dir
        });
        egui::ComboBox::from_label("When done")
            .selected_text(s.after_done.label())
            .show_ui(ui, |ui| {
                for a in AfterDone::ALL {
                    ui.selectable_value(&mut s.after_done, a, a.label());
                }
            });
        ui.add(egui::Slider::new(&mut s.close_after, 0..=30).text("seconds until close (0 = stay)"));

        ui.add_space(10.0);
        ui.heading("Look and sound");
        let name = SKINS
            .iter()
            .find(|k| k.id == s.skin)
            .map_or(SKINS[0].name, |k| k.name);
        egui::ComboBox::from_label("Skin")
            .selected_text(name)
            .show_ui(ui, |ui| {
                for k in &SKINS {
                    ui.selectable_value(&mut s.skin, k.id.to_string(), k.name);
                }
            });
        ui.checkbox(&mut s.animations, "Animations");
        ui.checkbox(&mut s.blossoms, "Celebrate when a download finishes");
        ui.checkbox(&mut s.ambient, "Drifting petals while downloading");
        ui.checkbox(&mut s.sounds, "Sounds");
        ui.add_enabled(
            s.sounds,
            egui::Slider::new(&mut s.volume, 0..=100).text("volume"),
        );
    }
}

impl eframe::App for SettingsApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                self.form(ui);
                ui.add_space(8.0);
                if self.error.is_empty() {
                    ui.weak("Changes are saved automatically.");
                } else {
                    ui.colored_label(theme::err_c(), &self.error);
                }
            });
        });

        // save once the pointer is up, not on every step of a slider drag
        if self.settings != self.saved && !ctx.input(|i| i.pointer.any_down()) {
            if self.settings.skin != self.saved.skin {
                theme::set_skin(&self.settings.skin);
                theme::apply_visuals(ctx);
            }
            self.error = match self.settings.save() {
                Ok(()) => String::new(),
                Err(e) => format!("could not save: {e}"),
            };
            self.saved = self.settings.clone();
        }
    }
}
