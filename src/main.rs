//! Reyy Tools — panel desktop kecil untuk workflow Reyy Works.
//! Satu binary Rust + egui. Tanpa cloud, tanpa telemetri.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

// ---------- Config ----------

#[derive(Debug, Deserialize, Clone)]
#[serde(default)]
struct Config {
    project_dir: String,
    video_dir: String,
    microstock_dir: String,
    #[serde(default)]
    templates: Vec<Template>,
}

#[derive(Debug, Deserialize, Clone)]
struct Template {
    name: String,
    text: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            project_dir: r"D:\PROJECT".into(),
            video_dir: r"D:\PROJECT\reyy-motion-faceless\video".into(),
            microstock_dir: r"D:\PROJECT\microstock".into(),
            templates: vec![
                Template {
                    name: "Caption faceless".into(),
                    text: "Simpan dulu, praktik nanti. Follow untuk tips berikutnya.".into(),
                },
                Template {
                    name: "Balas klien".into(),
                    text: "Halo kak, terima kasih sudah menghubungi Reyy Works. Boleh info detail kebutuhannya?".into(),
                },
            ],
        }
    }
}

fn config_path() -> PathBuf {
    // Di samping exe bila ada, kalau tidak di folder kerja.
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let p = dir.join("reyy-tools.toml");
            if p.exists() {
                return p;
            }
        }
    }
    PathBuf::from("reyy-tools.toml")
}

fn load_config() -> Config {
    let path = config_path();
    if let Ok(text) = fs::read_to_string(&path) {
        if let Ok(cfg) = toml::from_str::<Config>(&text) {
            return cfg;
        }
    }
    Config::default()
}

// ---------- Data ----------

#[derive(Clone)]
struct Entry {
    name: String,
    path: PathBuf,
    size: u64,
    modified: Option<SystemTime>,
    duration_secs: Option<f64>,
}

fn dir_size(path: &Path, budget: &mut u64) -> u64 {
    // Rekursif dengan budget entri agar folder raksasa tidak menggantung UI.
    let mut total = 0u64;
    let Ok(rd) = fs::read_dir(path) else { return 0 };
    for e in rd.flatten() {
        if *budget == 0 {
            break;
        }
        *budget -= 1;
        let p = e.path();
        if p.is_dir() {
            total += dir_size(&p, budget);
        } else if let Ok(m) = e.metadata() {
            total += m.len();
        }
    }
    total
}

fn list_projects(dir: &Path) -> Vec<Entry> {
    let mut out = Vec::new();
    let Ok(rd) = fs::read_dir(dir) else { return out };
    for e in rd.flatten() {
        let p = e.path();
        if !p.is_dir() {
            continue;
        }
        let mut budget = 20_000u64;
        out.push(Entry {
            name: e.file_name().to_string_lossy().into_owned(),
            size: dir_size(&p, &mut budget),
            modified: e.metadata().and_then(|m| m.modified()).ok(),
            path: p,
            duration_secs: None,
        });
    }
    out.sort_by(|a, b| b.modified.cmp(&a.modified));
    out
}

fn list_videos(dir: &Path) -> Vec<Entry> {
    let mut out = Vec::new();
    let Ok(rd) = fs::read_dir(dir) else { return out };
    for e in rd.flatten() {
        let p = e.path();
        let is_mp4 = p
            .extension()
            .map(|x| x.eq_ignore_ascii_case("mp4"))
            .unwrap_or(false);
        if !is_mp4 {
            continue;
        }
        let meta = e.metadata().ok();
        out.push(Entry {
            name: e.file_name().to_string_lossy().into_owned(),
            size: meta.as_ref().map(|m| m.len()).unwrap_or(0),
            modified: meta.and_then(|m| m.modified().ok()),
            duration_secs: mp4_duration(&p),
            path: p,
        });
    }
    out.sort_by(|a, b| b.modified.cmp(&a.modified));
    out.truncate(30);
    out
}

/// Durasi MP4 dari box mvhd (timescale + duration). None bila gagal parse.
fn mp4_duration(path: &Path) -> Option<f64> {
    let data = fs::read(path).ok()?;
    let pos = data.windows(4).position(|w| w == b"mvhd")?;
    let start = pos + 4;
    let version = *data.get(start)?;
    let (timescale, duration) = if version == 1 {
        let ts = u32::from_be_bytes(data.get(start + 20..start + 24)?.try_into().ok()?);
        let dur = u64::from_be_bytes(data.get(start + 24..start + 32)?.try_into().ok()?);
        (ts as f64, dur as f64)
    } else {
        let ts = u32::from_be_bytes(data.get(start + 12..start + 16)?.try_into().ok()?);
        let dur = u32::from_be_bytes(data.get(start + 16..start + 20)?.try_into().ok()?);
        (ts as f64, dur as f64)
    };
    if timescale > 0.0 {
        Some(duration / timescale)
    } else {
        None
    }
}

fn count_microstock(dir: &Path) -> (usize, u64) {
    let exts = ["jpg", "jpeg", "png", "eps", "svg", "mp4", "mov"];
    let mut count = 0usize;
    let mut size = 0u64;
    fn walk(dir: &Path, exts: &[&str], count: &mut usize, size: &mut u64, budget: &mut u64) {
        let Ok(rd) = fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            if *budget == 0 {
                return;
            }
            *budget -= 1;
            let p = e.path();
            if p.is_dir() {
                walk(&p, exts, count, size, budget);
            } else if p
                .extension()
                .map(|x| exts.iter().any(|e| x.eq_ignore_ascii_case(e)))
                .unwrap_or(false)
            {
                *count += 1;
                if let Ok(m) = e.metadata() {
                    *size += m.len();
                }
            }
        }
    }
    let mut budget = 50_000u64;
    walk(dir, &exts, &mut count, &mut size, &mut budget);
    (count, size)
}

fn fmt_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = bytes as f64;
    let mut i = 0;
    while v >= 1024.0 && i < UNITS.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{bytes} B")
    } else {
        format!("{v:.1} {}", UNITS[i])
    }
}

fn fmt_duration(secs: f64) -> String {
    let s = secs.round() as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

fn open_path(path: &Path) {
    #[cfg(target_os = "windows")]
    {
        let _ = Command::new("explorer").arg(path).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg(path).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = Command::new("xdg-open").arg(path).spawn();
    }
}

// ---------- App ----------

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Project,
    Video,
    Microstock,
    Template,
}

struct App {
    cfg: Config,
    tab: Tab,
    projects: Vec<Entry>,
    videos: Vec<Entry>,
    microstock: (usize, u64),
    status: String,
}

impl App {
    fn new() -> Self {
        let cfg = load_config();
        let mut app = Self {
            cfg,
            tab: Tab::Project,
            projects: Vec::new(),
            videos: Vec::new(),
            microstock: (0, 0),
            status: String::new(),
        };
        app.refresh();
        app
    }

    fn refresh(&mut self) {
        self.projects = list_projects(Path::new(&self.cfg.project_dir));
        self.videos = list_videos(Path::new(&self.cfg.video_dir));
        self.microstock = count_microstock(Path::new(&self.cfg.microstock_dir));
    }
}

const ACCENT: egui::Color32 = egui::Color32::from_rgb(201, 162, 39); // emas tenang
const BG: egui::Color32 = egui::Color32::from_rgb(24, 24, 27);
const PANEL: egui::Color32 = egui::Color32::from_rgb(32, 32, 36);
const TEXT: egui::Color32 = egui::Color32::from_rgb(232, 230, 225);
const MUTED: egui::Color32 = egui::Color32::from_rgb(150, 148, 142);

fn style(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = BG;
    visuals.extreme_bg_color = PANEL;
    visuals.override_text_color = Some(TEXT);
    visuals.selection.bg_fill = ACCENT;
    visuals.hyperlink_color = ACCENT;
    ctx.set_visuals(visuals);
    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(10.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    ctx.set_style(style);
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        style(ctx);

        egui::TopBottomPanel::top("header").show(ctx, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.heading(egui::RichText::new("Reyy Tools").color(TEXT).strong());
                ui.label(egui::RichText::new("panel workflow Reyy Works").color(MUTED));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("↻ Segarkan").clicked() {
                        self.refresh();
                        self.status = "Data disegarkan.".into();
                    }
                });
            });
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                for (tab, label) in [
                    (Tab::Project, "Project"),
                    (Tab::Video, "Video Faceless"),
                    (Tab::Microstock, "Microstock"),
                    (Tab::Template, "Template"),
                ] {
                    let selected = self.tab == tab;
                    let text = if selected {
                        egui::RichText::new(label).color(ACCENT).strong()
                    } else {
                        egui::RichText::new(label).color(MUTED)
                    };
                    if ui.selectable_label(selected, text).clicked() {
                        self.tab = tab;
                    }
                }
            });
            ui.add_space(4.0);
        });

        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.add_space(4.0);
            let msg = if self.status.is_empty() {
                "Config: reyy-tools.toml di samping exe · tanpa cloud, tanpa telemetri"
            } else {
                &self.status
            };
            ui.label(egui::RichText::new(msg).color(MUTED).small());
            ui.add_space(4.0);
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| match self.tab {
                Tab::Project => self.ui_projects(ui),
                Tab::Video => self.ui_videos(ui),
                Tab::Microstock => self.ui_microstock(ui),
                Tab::Template => self.ui_templates(ui, ctx),
            });
        });
    }
}

impl App {
    fn empty_hint(&self, ui: &mut egui::Ui, dir: &str) {
        ui.add_space(12.0);
        ui.label(
            egui::RichText::new(format!(
                "Folder tidak ditemukan atau kosong: {dir}\nAtur path-nya di reyy-tools.toml, lalu klik Segarkan."
            ))
            .color(MUTED),
        );
    }

    fn ui_projects(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new(format!("Folder di {}", self.cfg.project_dir)).color(MUTED),
        );
        ui.add_space(4.0);
        if self.projects.is_empty() {
            self.empty_hint(ui, &self.cfg.project_dir.clone());
            return;
        }
        let projects = self.projects.clone();
        for p in &projects {
            egui::Frame::none()
                .fill(PANEL)
                .rounding(8.0)
                .inner_margin(egui::Margin::symmetric(12.0, 8.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(&p.name).color(TEXT).strong());
                        ui.label(egui::RichText::new(fmt_size(p.size)).color(MUTED));
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                if ui.button("Buka").clicked() {
                                    open_path(&p.path);
                                }
                            },
                        );
                    });
                });
            ui.add_space(6.0);
        }
    }

    fn ui_videos(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(format!("MP4 terbaru di {}", self.cfg.video_dir))
                    .color(MUTED),
            );
            if ui.button("Buka folder").clicked() {
                open_path(Path::new(&self.cfg.video_dir));
            }
        });
        ui.add_space(4.0);
        if self.videos.is_empty() {
            self.empty_hint(ui, &self.cfg.video_dir.clone());
            return;
        }
        let videos = self.videos.clone();
        for v in &videos {
            egui::Frame::none()
                .fill(PANEL)
                .rounding(8.0)
                .inner_margin(egui::Margin::symmetric(12.0, 8.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(&v.name).color(TEXT));
                        let mut meta = fmt_size(v.size);
                        if let Some(d) = v.duration_secs {
                            meta = format!("{} · {}", fmt_duration(d), meta);
                        }
                        ui.label(egui::RichText::new(meta).color(MUTED));
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                if ui.button("Putar").clicked() {
                                    open_path(&v.path);
                                }
                            },
                        );
                    });
                });
            ui.add_space(6.0);
        }
    }

    fn ui_microstock(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new(format!("Batch siap upload di {}", self.cfg.microstock_dir))
                .color(MUTED),
        );
        ui.add_space(8.0);
        let (count, size) = self.microstock;
        egui::Frame::none()
            .fill(PANEL)
            .rounding(10.0)
            .inner_margin(egui::Margin::symmetric(16.0, 14.0))
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new(format!("{count} file"))
                        .color(ACCENT)
                        .size(28.0)
                        .strong(),
                );
                ui.label(
                    egui::RichText::new(format!(
                        "Total {} · jpg/png/eps/svg/mp4/mov",
                        fmt_size(size)
                    ))
                    .color(MUTED),
                );
            });
        ui.add_space(8.0);
        if ui.button("Buka folder microstock").clicked() {
            open_path(Path::new(&self.cfg.microstock_dir));
        }
        if count == 0 {
            self.empty_hint(ui, &self.cfg.microstock_dir.clone());
        }
    }

    fn ui_templates(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.label(
            egui::RichText::new("Klik Salin, lalu tempel di mana saja. Template diatur di reyy-tools.toml.")
                .color(MUTED),
        );
        ui.add_space(4.0);
        let templates = self.cfg.templates.clone();
        if templates.is_empty() {
            ui.label(egui::RichText::new("Belum ada template di config.").color(MUTED));
            return;
        }
        for t in &templates {
            egui::Frame::none()
                .fill(PANEL)
                .rounding(8.0)
                .inner_margin(egui::Margin::symmetric(12.0, 10.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(&t.name).color(TEXT).strong());
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                if ui.button("Salin").clicked() {
                                    ctx.copy_text(t.text.clone());
                                    self.status = format!("Template \"{}\" tersalin.", t.name);
                                }
                            },
                        );
                    });
                    ui.label(egui::RichText::new(&t.text).color(MUTED));
                });
            ui.add_space(6.0);
        }
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Reyy Tools")
            .with_inner_size([760.0, 560.0])
            .with_min_inner_size([520.0, 400.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Reyy Tools",
        options,
        Box::new(|_cc| Ok(Box::new(App::new()))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fmt_size_works() {
        assert_eq!(fmt_size(512), "512 B");
        assert_eq!(fmt_size(1536), "1.5 KB");
        assert_eq!(fmt_size(12_151_360), "11.6 MB");
    }

    #[test]
    fn fmt_duration_works() {
        assert_eq!(fmt_duration(21.5), "0:22");
        assert_eq!(fmt_duration(65.0), "1:05");
    }

    #[test]
    fn default_config_paths() {
        let c = Config::default();
        assert!(c.project_dir.contains("PROJECT"));
        assert!(!c.templates.is_empty());
    }

    #[test]
    fn config_toml_parses() {
        let text = r#"
project_dir = "D:\\PROJECT"
video_dir = "D:\\PROJECT\\reyy-motion-faceless\\video"
microstock_dir = "D:\\PROJECT\\microstock"
[[templates]]
name = "Halo"
text = "Halo kak"
"#;
        let c: Config = toml::from_str(text).unwrap();
        assert_eq!(c.templates.len(), 1);
        assert_eq!(c.templates[0].name, "Halo");
    }
}
