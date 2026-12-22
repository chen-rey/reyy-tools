//! Reyy Tools — panel studio profesional untuk workflow Reyy Works.
//! Satu binary Rust + egui. Data klien/order 100% lokal (JSON di samping exe).
//! Tanpa cloud, tanpa telemetri.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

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

fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|p| p.to_path_buf()))
}

fn config_path() -> PathBuf {
    if let Some(dir) = exe_dir() {
        let p = dir.join("reyy-tools.toml");
        if p.exists() {
            return p;
        }
    }
    PathBuf::from("reyy-tools.toml")
}

fn load_config() -> Config {
    if let Ok(text) = fs::read_to_string(config_path()) {
        if let Ok(cfg) = toml::from_str::<Config>(&text) {
            return cfg;
        }
    }
    Config::default()
}

// ---------- Data klien & order (lokal) ----------

const SERVICES: [&str; 6] = [
    "Video Editing",
    "Motion & LED",
    "Model & Talent",
    "AI Prompting",
    "Android Root & ROM",
    "Lainnya",
];
const STATUSES: [&str; 5] = ["Brief", "Produksi", "Revisi", "Selesai", "Batal"];

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
struct Client {
    id: u64,
    name: String,
    wa: String,
    email: String,
    notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
struct Order {
    id: u64,
    title: String,
    client_id: Option<u64>,
    service: String,
    status: String,
    deadline: String, // YYYY-MM-DD, boleh kosong
    value: i64,       // nilai order (Rp)
    paid: i64,        // sudah terbayar (Rp)
    notes: String,
    folder: String,
}

impl Order {
    fn is_active(&self) -> bool {
        !matches!(self.status.as_str(), "Selesai" | "Batal")
    }
    fn outstanding(&self) -> i64 {
        (self.value - self.paid).max(0)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
struct Data {
    clients: Vec<Client>,
    orders: Vec<Order>,
    next_id: u64,
}

impl Data {
    fn new_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }
    fn client_name(&self, id: Option<u64>) -> String {
        id.and_then(|i| self.clients.iter().find(|c| c.id == i))
            .map(|c| c.name.clone())
            .unwrap_or_else(|| "—".into())
    }
}

fn data_path() -> PathBuf {
    if let Some(dir) = exe_dir() {
        return dir.join("reyy-tools-data.json");
    }
    PathBuf::from("reyy-tools-data.json")
}

/// Muat data. File belum ada -> kosong. File rusak -> salin ke .bak dulu,
/// mulai kosong, dan beri tahu lewat status (jangan crash, jangan timpa diam-diam).
fn load_data() -> (Data, Option<String>) {
    let path = data_path();
    let Ok(text) = fs::read_to_string(&path) else {
        return (Data::default(), None);
    };
    match serde_json::from_str::<Data>(&text) {
        Ok(mut d) => {
            let max_id = d
                .clients
                .iter()
                .map(|c| c.id)
                .chain(d.orders.iter().map(|o| o.id))
                .max()
                .unwrap_or(0);
            if d.next_id < max_id {
                d.next_id = max_id;
            }
            (d, None)
        }
        Err(_) => {
            let bak = path.with_extension("json.bak");
            let _ = fs::copy(&path, &bak);
            (
                Data::default(),
                Some(format!(
                    "File data rusak, dicadangkan ke {} dan dimulai kosong.",
                    bak.display()
                )),
            )
        }
    }
}

fn save_data(data: &Data) -> Result<(), String> {
    let path = data_path();
    let text = serde_json::to_string_pretty(data).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, text).map_err(|e| e.to_string())?;
    fs::rename(&tmp, &path).map_err(|e| e.to_string())
}

// ---------- Format & tanggal ----------

fn fmt_rupiah(v: i64) -> String {
    let neg = v < 0;
    let digits = v.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    format!("{}Rp{}", if neg { "-" } else { "" }, out)
}

fn parse_rupiah(s: &str) -> i64 {
    s.chars()
        .filter(|c| c.is_ascii_digit())
        .collect::<String>()
        .parse()
        .unwrap_or(0)
}

fn payment_status(value: i64, paid: i64) -> &'static str {
    if value > 0 && paid >= value {
        "Lunas"
    } else if paid > 0 {
        "DP"
    } else {
        "Belum bayar"
    }
}

/// Hari sejak epoch untuk tanggal sipil (algoritma Howard Hinnant).
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = ((m + 9) % 12) as i64;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn parse_date(s: &str) -> Option<(i64, u32, u32)> {
    let mut it = s.trim().split('-');
    let y: i64 = it.next()?.parse().ok()?;
    let m: u32 = it.next()?.parse().ok()?;
    let d: u32 = it.next()?.parse().ok()?;
    if it.next().is_some() || !(1..=12).contains(&m) || d == 0 || d > 31 {
        return None;
    }
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let dim = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    if d > dim[(m - 1) as usize] {
        return None;
    }
    Some((y, m, d))
}

fn valid_date(s: &str) -> bool {
    s.trim().is_empty() || parse_date(s).is_some()
}

fn today_days() -> i64 {
    // WITA = UTC+8, cukup untuk penanda deadline.
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    (secs + 8 * 3600).div_euclid(86_400)
}

/// Selisih hari deadline dari hari ini (negatif = lewat).
fn deadline_in_days(s: &str) -> Option<i64> {
    let (y, m, d) = parse_date(s)?;
    Some(days_from_civil(y, m, d) - today_days())
}

fn fmt_date_id(s: &str) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
    ];
    match parse_date(s) {
        Some((y, m, d)) => format!("{} {} {}", d, MONTHS[(m - 1) as usize], y),
        None => s.to_string(),
    }
}

fn deadline_label(s: &str) -> Option<(String, DeadlineTone)> {
    let diff = deadline_in_days(s)?;
    let base = fmt_date_id(s);
    Some(match diff {
        d if d < 0 => (format!("{base} · lewat {} hari", -d), DeadlineTone::Overdue),
        0 => (format!("{base} · hari ini"), DeadlineTone::Soon),
        1 => (format!("{base} · besok"), DeadlineTone::Soon),
        d if d <= 7 => (format!("{base} · {d} hari lagi"), DeadlineTone::Soon),
        _ => (base, DeadlineTone::Normal),
    })
}

#[derive(Clone, Copy, PartialEq)]
enum DeadlineTone {
    Normal,
    Soon,
    Overdue,
}

// ---------- Aset (fungsi lama) ----------

#[derive(Clone)]
struct Entry {
    name: String,
    path: PathBuf,
    size: u64,
    modified: Option<SystemTime>,
    duration_secs: Option<f64>,
}

fn dir_size(path: &Path, budget: &mut u64) -> u64 {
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

// ---------- Tema ----------
// Warm charcoal + ivory, satu aksen emas halus di momen kunci saja
// (nav aktif, angka penting, hover). Radius per peran: kartu 14,
// tombol 10, pill nav penuh. Tanpa gradasi/glow/grid.

const BG: egui::Color32 = egui::Color32::from_rgb(23, 21, 19);
const SIDEBAR: egui::Color32 = egui::Color32::from_rgb(28, 25, 22);
const PANEL: egui::Color32 = egui::Color32::from_rgb(35, 32, 29);
const PANEL_HOVER: egui::Color32 = egui::Color32::from_rgb(43, 39, 35);
const TRACK: egui::Color32 = egui::Color32::from_rgb(30, 27, 24);
const HAIRLINE: egui::Color32 = egui::Color32::from_rgb(58, 52, 45);
const TEXT: egui::Color32 = egui::Color32::from_rgb(238, 233, 222);
const MUTED: egui::Color32 = egui::Color32::from_rgb(170, 160, 146);
const ACCENT: egui::Color32 = egui::Color32::from_rgb(205, 170, 105);
const ACCENT_FILL: egui::Color32 = egui::Color32::from_rgb(66, 54, 36);
const WARN: egui::Color32 = egui::Color32::from_rgb(216, 164, 94); // amber tenang
const DANGER: egui::Color32 = egui::Color32::from_rgb(205, 120, 100); // terracotta redup
const OK: egui::Color32 = egui::Color32::from_rgb(150, 178, 138); // sage redup

fn style(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = BG;
    visuals.extreme_bg_color = TRACK;
    visuals.faint_bg_color = PANEL;
    visuals.override_text_color = Some(TEXT);
    visuals.selection.bg_fill = ACCENT_FILL;
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, ACCENT);
    visuals.hyperlink_color = ACCENT;
    for w in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        w.rounding = egui::Rounding::same(10.0);
        w.expansion = 0.0;
    }
    visuals.widgets.noninteractive.bg_fill = PANEL;
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, HAIRLINE);
    visuals.widgets.inactive.bg_fill = PANEL;
    visuals.widgets.inactive.weak_bg_fill = PANEL;
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, HAIRLINE);
    visuals.widgets.hovered.bg_fill = PANEL_HOVER;
    visuals.widgets.hovered.weak_bg_fill = PANEL_HOVER;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, ACCENT);
    visuals.widgets.active.bg_fill = ACCENT_FILL;
    visuals.widgets.active.weak_bg_fill = ACCENT_FILL;
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0_f32, ACCENT);
    visuals.widgets.open.bg_fill = PANEL_HOVER;
    visuals.window_rounding = egui::Rounding::same(16.0);
    visuals.window_stroke = egui::Stroke::new(1.0_f32, HAIRLINE);
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(10.0, 8.0);
    style.spacing.button_padding = egui::vec2(16.0, 8.0);
    style.spacing.scroll.bar_width = 8.0;
    style.spacing.scroll.handle_min_length = 40.0;
    style.text_styles = [
        (egui::TextStyle::Heading, egui::FontId::new(26.0, egui::FontFamily::Proportional)),
        (egui::TextStyle::Body, egui::FontId::new(15.0, egui::FontFamily::Proportional)),
        (egui::TextStyle::Button, egui::FontId::new(14.5, egui::FontFamily::Proportional)),
        (egui::TextStyle::Small, egui::FontId::new(12.5, egui::FontFamily::Proportional)),
        (egui::TextStyle::Monospace, egui::FontId::new(13.5, egui::FontFamily::Monospace)),
    ]
    .into();
    ctx.set_style(style);
}

fn action_button(ui: &mut egui::Ui, label: &str) -> bool {
    ui.add(
        egui::Button::new(egui::RichText::new(label).color(TEXT).size(14.0))
            .min_size(egui::vec2(76.0, 36.0)),
    )
    .clicked()
}

fn primary_button(ui: &mut egui::Ui, label: &str) -> bool {
    ui.add(
        egui::Button::new(egui::RichText::new(label).color(ACCENT).strong().size(14.5))
            .fill(ACCENT_FILL)
            .stroke(egui::Stroke::new(1.0_f32, ACCENT))
            .min_size(egui::vec2(0.0, 40.0)),
    )
    .clicked()
}

/// Kartu dengan hover halus (state frame sebelumnya di App::hovered).
fn card<R>(
    ui: &mut egui::Ui,
    hovered: &mut Option<String>,
    id: &str,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let is_hover = hovered.as_deref() == Some(id);
    let inner = egui::Frame::none()
        .fill(if is_hover { PANEL_HOVER } else { PANEL })
        .stroke(egui::Stroke::new(
            1.0_f32,
            if is_hover { HAIRLINE.gamma_multiply(1.6) } else { HAIRLINE },
        ))
        .rounding(14.0)
        .inner_margin(egui::Margin::symmetric(16.0, 13.0))
        .show(ui, add);
    if ui.rect_contains_pointer(inner.response.rect) {
        if !is_hover {
            *hovered = Some(id.to_string());
            ui.ctx().request_repaint();
        }
    } else if is_hover {
        *hovered = None;
        ui.ctx().request_repaint();
    }
    inner.inner
}

fn plain_card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::none()
        .fill(PANEL)
        .stroke(egui::Stroke::new(1.0_f32, HAIRLINE))
        .rounding(14.0)
        .inner_margin(egui::Margin::symmetric(16.0, 13.0))
        .show(ui, add)
        .inner
}

fn chip(ui: &mut egui::Ui, text: &str, color: egui::Color32) {
    egui::Frame::none()
        .fill(TRACK)
        .stroke(egui::Stroke::new(1.0_f32, HAIRLINE))
        .rounding(999.0)
        .inner_margin(egui::Margin::symmetric(10.0, 3.0))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).color(color).size(12.5));
        });
}

fn status_color(status: &str) -> egui::Color32 {
    match status {
        "Produksi" => ACCENT,
        "Revisi" => WARN,
        "Selesai" => OK,
        "Batal" => DANGER,
        _ => MUTED,
    }
}

fn pay_color(value: i64, paid: i64) -> egui::Color32 {
    match payment_status(value, paid) {
        "Lunas" => OK,
        "DP" => WARN,
        _ => MUTED,
    }
}

fn empty_state(ui: &mut egui::Ui, title: &str, hint: &str) {
    egui::Frame::none()
        .fill(TRACK)
        .stroke(egui::Stroke::new(1.0_f32, HAIRLINE))
        .rounding(14.0)
        .inner_margin(egui::Margin::symmetric(20.0, 18.0))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(title).color(TEXT).strong().size(15.5));
            ui.add_space(4.0);
            ui.label(egui::RichText::new(hint).color(MUTED).size(13.5));
        });
}

fn field(ui: &mut egui::Ui, label: &str, value: &mut String, hint: &str) {
    ui.label(egui::RichText::new(label).color(MUTED).size(13.0));
    ui.add(
        egui::TextEdit::singleline(value)
            .hint_text(hint)
            .desired_width(f32::INFINITY)
            .margin(egui::vec2(12.0, 8.0)),
    );
    ui.add_space(8.0);
}

// ---------- App ----------

#[derive(PartialEq, Clone, Copy)]
enum Page {
    Dashboard,
    Clients,
    Orders,
    Assets,
    Templates,
    Settings,
}

#[derive(Clone, Default)]
struct ClientForm {
    id: Option<u64>,
    name: String,
    wa: String,
    email: String,
    notes: String,
}

#[derive(Clone)]
struct OrderForm {
    id: Option<u64>,
    title: String,
    client_id: Option<u64>,
    service: String,
    status: String,
    deadline: String,
    value: String,
    paid: String,
    notes: String,
    folder: String,
}

impl Default for OrderForm {
    fn default() -> Self {
        Self {
            id: None,
            title: String::new(),
            client_id: None,
            service: SERVICES[0].into(),
            status: STATUSES[0].into(),
            deadline: String::new(),
            value: String::new(),
            paid: String::new(),
            notes: String::new(),
            folder: String::new(),
        }
    }
}

enum Confirm {
    DeleteClient(u64),
    DeleteOrder(u64),
}

struct App {
    cfg: Config,
    data: Data,
    page: Page,
    projects: Vec<Entry>,
    videos: Vec<Entry>,
    microstock: (usize, u64),
    status: String,
    hovered: Option<String>,
    client_search: String,
    order_search: String,
    order_filter: String, // "Semua" atau status
    client_form: Option<ClientForm>,
    order_form: Option<OrderForm>,
    confirm: Option<Confirm>,
}

impl App {
    fn new() -> Self {
        let cfg = load_config();
        let (data, note) = load_data();
        let mut app = Self {
            cfg,
            data,
            page: Page::Dashboard,
            projects: Vec::new(),
            videos: Vec::new(),
            microstock: (0, 0),
            status: note.unwrap_or_default(),
            hovered: None,
            client_search: String::new(),
            order_search: String::new(),
            order_filter: "Semua".into(),
            client_form: None,
            order_form: None,
            confirm: None,
        };
        app.refresh_assets();
        app
    }

    fn refresh_assets(&mut self) {
        self.projects = list_projects(Path::new(&self.cfg.project_dir));
        self.videos = list_videos(Path::new(&self.cfg.video_dir));
        self.microstock = count_microstock(Path::new(&self.cfg.microstock_dir));
    }

    fn persist(&mut self, ok_msg: &str) {
        match save_data(&self.data) {
            Ok(()) => self.status = ok_msg.into(),
            Err(e) => self.status = format!("Gagal menyimpan data: {e}"),
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        style(ctx);
        self.ui_sidebar(ctx);
        self.ui_statusbar(ctx);
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(BG)
                    .inner_margin(egui::Margin { left: 26.0, right: 26.0, top: 22.0, bottom: 10.0 }),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| match self.page {
                        Page::Dashboard => self.ui_dashboard(ui),
                        Page::Clients => self.ui_clients(ui),
                        Page::Orders => self.ui_orders(ui),
                        Page::Assets => self.ui_assets(ui),
                        Page::Templates => self.ui_templates(ui, ctx),
                        Page::Settings => self.ui_settings(ui),
                    });
            });
        self.ui_forms(ctx);
        self.ui_confirm(ctx);
    }
}

impl App {
    fn ui_sidebar(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("sidebar")
            .exact_width(228.0)
            .resizable(false)
            .frame(
                egui::Frame::none()
                    .fill(SIDEBAR)
                    .stroke(egui::Stroke::new(1.0_f32, HAIRLINE))
                    .inner_margin(egui::Margin { left: 16.0, right: 16.0, top: 22.0, bottom: 16.0 }),
            )
            .show(ctx, |ui| {
                // Logo / identitas studio
                ui.horizontal(|ui| {
                    egui::Frame::none()
                        .fill(ACCENT_FILL)
                        .stroke(egui::Stroke::new(1.0_f32, ACCENT))
                        .rounding(12.0)
                        .inner_margin(egui::Margin::symmetric(11.0, 7.0))
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new("R").color(ACCENT).strong().size(19.0));
                        });
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new("Reyy Works").color(TEXT).strong().size(16.5));
                        ui.label(egui::RichText::new("Panel studio").color(MUTED).size(12.5));
                    });
                });
                ui.add_space(24.0);

                let active_orders = self.data.orders.iter().filter(|o| o.is_active()).count();
                let items: [(Page, &str, &str, Option<usize>); 6] = [
                    (Page::Dashboard, "◧", "Dashboard", None),
                    (Page::Clients, "◎", "Klien", Some(self.data.clients.len())),
                    (Page::Orders, "▤", "Order", Some(active_orders)),
                    (Page::Assets, "▦", "Aset", None),
                    (Page::Templates, "✎", "Template", None),
                    (Page::Settings, "⚙", "Pengaturan", None),
                ];
                for (page, icon, label, badge) in items {
                    let selected = self.page == page;
                    let fill = if selected { ACCENT_FILL } else { egui::Color32::TRANSPARENT };
                    let color = if selected { ACCENT } else { MUTED };
                    let resp = egui::Frame::none()
                        .fill(fill)
                        .rounding(12.0)
                        .inner_margin(egui::Margin::symmetric(13.0, 10.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(icon).color(color).size(15.0));
                                ui.add_space(6.0);
                                let mut t = egui::RichText::new(label).color(if selected { TEXT } else { MUTED }).size(15.0);
                                if selected {
                                    t = t.strong();
                                }
                                ui.label(t);
                                if let Some(n) = badge {
                                    if n > 0 {
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            chip(ui, &n.to_string(), color);
                                        });
                                    }
                                }
                            });
                        })
                        .response;
                    if resp.interact(egui::Sense::click()).clicked() {
                        self.page = page;
                    }
                    ui.add_space(4.0);
                }

                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    ui.label(
                        egui::RichText::new("Data 100% lokal\ntanpa cloud · tanpa telemetri")
                            .color(MUTED)
                            .size(12.0),
                    );
                    ui.add_space(10.0);
                    if ui
                        .add(
                            egui::Button::new(egui::RichText::new("↻  Segarkan aset").color(TEXT).size(13.5))
                                .min_size(egui::vec2(ui.available_width(), 38.0)),
                        )
                        .clicked()
                    {
                        self.refresh_assets();
                        self.status = "Aset disegarkan.".into();
                    }
                });
            });
    }

    fn ui_statusbar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status")
            .frame(
                egui::Frame::none()
                    .fill(BG)
                    .inner_margin(egui::Margin::symmetric(26.0, 9.0)),
            )
            .show(ctx, |ui| {
                let msg = if self.status.is_empty() {
                    "Reyy Tools v0.2.0 · data tersimpan otomatis di reyy-tools-data.json (lokal)"
                } else {
                    &self.status
                };
                ui.label(egui::RichText::new(msg).color(MUTED).small());
            });
    }

    fn page_header(&self, ui: &mut egui::Ui, title: &str, sub: &str) {
        ui.heading(egui::RichText::new(title).color(TEXT).strong());
        ui.add_space(3.0);
        ui.label(egui::RichText::new(sub).color(MUTED).size(13.5));
        ui.add_space(20.0);
    }

    // ---------- Dashboard ----------

    fn ui_dashboard(&mut self, ui: &mut egui::Ui) {
        self.page_header(ui, "Dashboard", "Ringkasan studio Reyy Works hari ini");
        let active: Vec<&Order> = self.data.orders.iter().filter(|o| o.is_active()).collect();
        let due_soon = active
            .iter()
            .filter(|o| deadline_in_days(&o.deadline).map(|d| d <= 7).unwrap_or(false))
            .count();
        let outstanding: i64 = self
            .data
            .orders
            .iter()
            .filter(|o| o.status != "Batal")
            .map(|o| o.outstanding())
            .sum();
        let stats: [(&str, String, egui::Color32); 4] = [
            ("Order aktif", active.len().to_string(), ACCENT),
            ("Deadline ≤ 7 hari", due_soon.to_string(), if due_soon > 0 { WARN } else { TEXT }),
            ("Belum lunas", fmt_rupiah(outstanding), TEXT),
            ("Total klien", self.data.clients.len().to_string(), TEXT),
        ];
        ui.columns(4, |cols| {
            for (i, (label, value, color)) in stats.iter().enumerate() {
                plain_card(&mut cols[i], |ui| {
                    ui.label(egui::RichText::new(*label).color(MUTED).size(13.0));
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new(value).color(*color).strong().size(24.0));
                });
            }
        });
        ui.add_space(22.0);

        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Order aktif & deadline terdekat").color(TEXT).strong().size(16.5));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if primary_button(ui, "+  Order baru") {
                    self.order_form = Some(OrderForm::default());
                }
            });
        });
        ui.add_space(12.0);

        if active.is_empty() {
            empty_state(
                ui,
                "Belum ada order aktif",
                "Tambahkan klien di halaman Klien, lalu buat order pertamamu. Semua data tersimpan lokal di laptop ini.",
            );
            return;
        }
        let mut sorted: Vec<Order> = active.iter().map(|o| (*o).clone()).collect();
        sorted.sort_by_key(|o| deadline_in_days(&o.deadline).unwrap_or(i64::MAX));
        for o in sorted.iter().take(8) {
            self.order_card(ui, o);
            ui.add_space(8.0);
        }
    }

    fn order_card(&mut self, ui: &mut egui::Ui, o: &Order) {
        let id = format!("order-{}", o.id);
        let mut edit = false;
        let mut delete = false;
        let mut open_folder = false;
        card(ui, &mut self.hovered, &id, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(&o.title).color(TEXT).strong().size(15.5));
                        chip(ui, &o.status, status_color(&o.status));
                        chip(ui, payment_status(o.value, o.paid), pay_color(o.value, o.paid));
                    });
                    ui.add_space(4.0);
                    let mut meta = format!(
                        "{} · {} · {}",
                        self.data.client_name(o.client_id),
                        o.service,
                        fmt_rupiah(o.value)
                    );
                    if o.outstanding() > 0 && o.value > 0 {
                        meta += &format!(" · sisa {}", fmt_rupiah(o.outstanding()));
                    }
                    ui.label(egui::RichText::new(meta).color(MUTED).size(13.0));
                    if let Some((label, tone)) = deadline_label(&o.deadline) {
                        let color = match tone {
                            DeadlineTone::Overdue => DANGER,
                            DeadlineTone::Soon => WARN,
                            DeadlineTone::Normal => MUTED,
                        };
                        ui.add_space(2.0);
                        ui.label(egui::RichText::new(format!("Deadline {label}")).color(color).size(13.0));
                    }
                    if !o.notes.is_empty() {
                        ui.add_space(2.0);
                        ui.label(egui::RichText::new(&o.notes).color(MUTED).size(13.0));
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    delete = action_button(ui, "Hapus");
                    edit = action_button(ui, "Edit");
                    if !o.folder.is_empty() {
                        open_folder = action_button(ui, "Folder");
                    }
                });
            });
        });
        if open_folder {
            open_path(Path::new(&o.folder));
        }
        if edit {
            self.order_form = Some(OrderForm {
                id: Some(o.id),
                title: o.title.clone(),
                client_id: o.client_id,
                service: o.service.clone(),
                status: o.status.clone(),
                deadline: o.deadline.clone(),
                value: if o.value > 0 { o.value.to_string() } else { String::new() },
                paid: if o.paid > 0 { o.paid.to_string() } else { String::new() },
                notes: o.notes.clone(),
                folder: o.folder.clone(),
            });
        }
        if delete {
            self.confirm = Some(Confirm::DeleteOrder(o.id));
        }
    }
}

impl App {
    // ---------- Klien ----------

    fn ui_clients(&mut self, ui: &mut egui::Ui) {
        self.page_header(ui, "Klien", "Data klien Reyy Works — tersimpan lokal, tidak ke mana-mana");
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.client_search)
                    .hint_text("Cari nama / WA / email…")
                    .desired_width(320.0)
                    .margin(egui::vec2(12.0, 9.0)),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if primary_button(ui, "+  Klien baru") {
                    self.client_form = Some(ClientForm::default());
                }
            });
        });
        ui.add_space(16.0);

        let q = self.client_search.to_lowercase();
        let clients: Vec<Client> = self
            .data
            .clients
            .iter()
            .filter(|c| {
                q.is_empty()
                    || c.name.to_lowercase().contains(&q)
                    || c.wa.to_lowercase().contains(&q)
                    || c.email.to_lowercase().contains(&q)
            })
            .cloned()
            .collect();
        if clients.is_empty() {
            empty_state(
                ui,
                if self.data.clients.is_empty() { "Belum ada klien" } else { "Tidak ada hasil" },
                "Klik “+ Klien baru” untuk menambahkan klien pertama: nama, kontak WA, email, dan catatan.",
            );
            return;
        }
        for c in &clients {
            let order_count = self.data.orders.iter().filter(|o| o.client_id == Some(c.id)).count();
            let active_count = self
                .data
                .orders
                .iter()
                .filter(|o| o.client_id == Some(c.id) && o.is_active())
                .count();
            let mut edit = false;
            let mut delete = false;
            let mut new_order = false;
            card(ui, &mut self.hovered, &format!("client-{}", c.id), |ui| {
                ui.horizontal(|ui| {
                    // Avatar inisial
                    let initial = c.name.chars().next().unwrap_or('?').to_uppercase().to_string();
                    egui::Frame::none()
                        .fill(ACCENT_FILL)
                        .rounding(999.0)
                        .inner_margin(egui::Margin::symmetric(13.0, 9.0))
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new(initial).color(ACCENT).strong().size(16.0));
                        });
                    ui.add_space(6.0);
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(&c.name).color(TEXT).strong().size(15.5));
                            chip(ui, &format!("{order_count} order"), MUTED);
                            if active_count > 0 {
                                chip(ui, &format!("{active_count} aktif"), ACCENT);
                            }
                        });
                        ui.add_space(3.0);
                        let mut meta = Vec::new();
                        if !c.wa.is_empty() {
                            meta.push(format!("WA {}", c.wa));
                        }
                        if !c.email.is_empty() {
                            meta.push(c.email.clone());
                        }
                        if !meta.is_empty() {
                            ui.label(egui::RichText::new(meta.join(" · ")).color(MUTED).size(13.0));
                        }
                        if !c.notes.is_empty() {
                            ui.add_space(2.0);
                            ui.label(egui::RichText::new(&c.notes).color(MUTED).size(13.0));
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        delete = action_button(ui, "Hapus");
                        edit = action_button(ui, "Edit");
                        new_order = action_button(ui, "+ Order");
                    });
                });
            });
            if new_order {
                self.order_form = Some(OrderForm { client_id: Some(c.id), ..Default::default() });
            }
            if edit {
                self.client_form = Some(ClientForm {
                    id: Some(c.id),
                    name: c.name.clone(),
                    wa: c.wa.clone(),
                    email: c.email.clone(),
                    notes: c.notes.clone(),
                });
            }
            if delete {
                self.confirm = Some(Confirm::DeleteClient(c.id));
            }
            ui.add_space(8.0);
        }
    }

    // ---------- Order ----------

    fn ui_orders(&mut self, ui: &mut egui::Ui) {
        self.page_header(ui, "Order", "Pipeline pekerjaan: Brief → Produksi → Revisi → Selesai");
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.order_search)
                    .hint_text("Cari judul / klien / layanan…")
                    .desired_width(300.0)
                    .margin(egui::vec2(12.0, 9.0)),
            );
            egui::ComboBox::from_id_salt("order-filter")
                .selected_text(&self.order_filter)
                .width(150.0)
                .show_ui(ui, |ui| {
                    for s in ["Semua", "Brief", "Produksi", "Revisi", "Selesai", "Batal"] {
                        ui.selectable_value(&mut self.order_filter, s.to_string(), s);
                    }
                });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if primary_button(ui, "+  Order baru") {
                    self.order_form = Some(OrderForm::default());
                }
            });
        });
        ui.add_space(16.0);

        let q = self.order_search.to_lowercase();
        let mut orders: Vec<Order> = self
            .data
            .orders
            .iter()
            .filter(|o| self.order_filter == "Semua" || o.status == self.order_filter)
            .filter(|o| {
                q.is_empty()
                    || o.title.to_lowercase().contains(&q)
                    || o.service.to_lowercase().contains(&q)
                    || self.data.client_name(o.client_id).to_lowercase().contains(&q)
            })
            .cloned()
            .collect();
        orders.sort_by_key(|o| (!o.is_active(), deadline_in_days(&o.deadline).unwrap_or(i64::MAX)));
        if orders.is_empty() {
            empty_state(
                ui,
                if self.data.orders.is_empty() { "Belum ada order" } else { "Tidak ada hasil" },
                "Klik “+ Order baru”: pilih klien, layanan, deadline, dan nilai order. Status pembayaran (DP/Lunas) dihitung otomatis.",
            );
            return;
        }
        for o in &orders {
            self.order_card(ui, o);
            ui.add_space(8.0);
        }
    }

    // ---------- Aset ----------

    fn ui_assets(&mut self, ui: &mut egui::Ui) {
        self.page_header(ui, "Aset", "Folder project, video faceless, dan batch microstock");

        ui.label(egui::RichText::new(format!("Project · {} folder · {}", self.projects.len(), self.cfg.project_dir)).color(TEXT).strong().size(16.0));
        ui.add_space(10.0);
        if self.projects.is_empty() {
            empty_state(ui, "Folder project kosong / tidak ditemukan", &format!("{}\nAtur path di reyy-tools.toml, lalu Segarkan aset.", self.cfg.project_dir));
        } else {
            let projects = self.projects.clone();
            for p in &projects {
                let mut open = false;
                card(ui, &mut self.hovered, &format!("proj-{}", p.name), |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(&p.name).color(TEXT).strong().size(15.0));
                            ui.label(egui::RichText::new(fmt_size(p.size)).color(MUTED).size(13.0));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            open = action_button(ui, "Buka");
                        });
                    });
                });
                if open {
                    open_path(&p.path);
                }
                ui.add_space(8.0);
            }
        }
        ui.add_space(18.0);

        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(format!("Video Faceless · {} MP4 terbaru", self.videos.len())).color(TEXT).strong().size(16.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if action_button(ui, "Buka folder") {
                    open_path(Path::new(&self.cfg.video_dir));
                }
            });
        });
        ui.add_space(10.0);
        if self.videos.is_empty() {
            empty_state(ui, "Belum ada MP4", &format!("{}\nRender faceless terbaru akan muncul di sini.", self.cfg.video_dir));
        } else {
            let videos = self.videos.clone();
            for v in &videos {
                let mut play = false;
                card(ui, &mut self.hovered, &format!("vid-{}", v.name), |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(&v.name).color(TEXT).size(15.0));
                            let mut meta = fmt_size(v.size);
                            if let Some(d) = v.duration_secs {
                                meta = format!("{} · {}", fmt_duration(d), meta);
                            }
                            ui.label(egui::RichText::new(meta).color(MUTED).size(13.0));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            play = action_button(ui, "Putar");
                        });
                    });
                });
                if play {
                    open_path(&v.path);
                }
                ui.add_space(8.0);
            }
        }
        ui.add_space(18.0);

        ui.label(egui::RichText::new("Microstock").color(TEXT).strong().size(16.0));
        ui.add_space(10.0);
        let (count, size) = self.microstock;
        plain_card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(count.to_string()).color(ACCENT).strong().size(40.0));
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new("file siap upload").color(TEXT).strong().size(15.5));
                    ui.label(
                        egui::RichText::new(format!("Total {} · {}", fmt_size(size), self.cfg.microstock_dir))
                            .color(MUTED)
                            .size(13.0),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if action_button(ui, "Buka folder") {
                        open_path(Path::new(&self.cfg.microstock_dir));
                    }
                });
            });
        });
    }

    // ---------- Template ----------

    fn ui_templates(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        self.page_header(ui, "Template", "Klik Salin, lalu tempel di mana saja · diatur di reyy-tools.toml");
        let templates = self.cfg.templates.clone();
        if templates.is_empty() {
            empty_state(ui, "Belum ada template", "Tambahkan [[templates]] di reyy-tools.toml di samping exe.");
            return;
        }
        for t in &templates {
            let mut copy = false;
            card(ui, &mut self.hovered, &format!("tpl-{}", t.name), |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(&t.name).color(TEXT).strong().size(15.5));
                        ui.add_space(3.0);
                        ui.label(egui::RichText::new(&t.text).color(MUTED).size(13.5));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        copy = action_button(ui, "Salin");
                    });
                });
            });
            if copy {
                ctx.copy_text(t.text.clone());
                self.status = format!("Template \"{}\" tersalin.", t.name);
            }
            ui.add_space(8.0);
        }
    }

    // ---------- Pengaturan ----------

    fn ui_settings(&mut self, ui: &mut egui::Ui) {
        self.page_header(ui, "Pengaturan", "Path config & data, versi aplikasi");
        plain_card(ui, |ui| {
            let rows: [(&str, String); 5] = [
                ("Versi", "Reyy Tools v0.2.0".into()),
                ("File data klien/order", data_path().display().to_string()),
                ("File config", config_path().display().to_string()),
                ("Folder project", self.cfg.project_dir.clone()),
                ("Folder video / microstock", format!("{} · {}", self.cfg.video_dir, self.cfg.microstock_dir)),
            ];
            for (label, value) in rows {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(label).color(MUTED).size(13.5));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new(&value).color(TEXT).size(13.5));
                    });
                });
                ui.add_space(10.0);
            }
            ui.label(
                egui::RichText::new("Data klien & order hanya ada di file JSON lokal di atas — tidak diunggah, tidak masuk GitHub. Cadangkan file itu untuk backup.")
                    .color(MUTED)
                    .size(13.0),
            );
        });
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            if action_button(ui, "Buka folder data") {
                if let Some(dir) = data_path().parent() {
                    open_path(dir);
                }
            }
            if action_button(ui, "Segarkan aset") {
                self.refresh_assets();
                self.status = "Aset disegarkan.".into();
            }
        });
    }
}

impl App {
    // ---------- Form & konfirmasi ----------

    fn ui_forms(&mut self, ctx: &egui::Context) {
        if let Some(mut form) = self.client_form.clone() {
            let mut open = true;
            let mut save = false;
            let mut cancel = false;
            egui::Window::new(if form.id.is_some() { "Edit klien" } else { "Klien baru" })
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .default_width(440.0)
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .show(ctx, |ui| {
                    field(ui, "Nama *", &mut form.name, "Nama klien / brand");
                    field(ui, "Kontak WA", &mut form.wa, "08xxxxxxxxxx");
                    field(ui, "Email", &mut form.email, "nama@email.com");
                    ui.label(egui::RichText::new("Catatan").color(MUTED).size(13.0));
                    ui.add(
                        egui::TextEdit::multiline(&mut form.notes)
                            .hint_text("Preferensi, gaya, hal penting…")
                            .desired_rows(3)
                            .desired_width(f32::INFINITY)
                            .margin(egui::vec2(12.0, 8.0)),
                    );
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if primary_button(ui, "Simpan") {
                            save = true;
                        }
                        if action_button(ui, "Batal") {
                            cancel = true;
                        }
                    });
                });
            self.client_form = Some(form.clone());
            if cancel || !open {
                self.client_form = None;
            } else if save {
                if form.name.trim().is_empty() {
                    self.status = "Nama klien wajib diisi.".into();
                } else {
                    match form.id {
                        Some(id) => {
                            if let Some(c) = self.data.clients.iter_mut().find(|c| c.id == id) {
                                c.name = form.name.trim().into();
                                c.wa = form.wa.trim().into();
                                c.email = form.email.trim().into();
                                c.notes = form.notes.trim().into();
                            }
                        }
                        None => {
                            let id = self.data.new_id();
                            self.data.clients.push(Client {
                                id,
                                name: form.name.trim().into(),
                                wa: form.wa.trim().into(),
                                email: form.email.trim().into(),
                                notes: form.notes.trim().into(),
                            });
                        }
                    }
                    self.client_form = None;
                    self.persist("Klien tersimpan.");
                }
            }
        }

        if let Some(mut form) = self.order_form.clone() {
            let mut open = true;
            let mut save = false;
            let mut cancel = false;
            let clients = self.data.clients.clone();
            egui::Window::new(if form.id.is_some() { "Edit order" } else { "Order baru" })
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .default_width(480.0)
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical().max_height(560.0).show(ui, |ui| {
                        field(ui, "Judul order *", &mut form.title, "Mis. Bumper LED konser");
                        ui.label(egui::RichText::new("Klien").color(MUTED).size(13.0));
                        let current = clients
                            .iter()
                            .find(|c| Some(c.id) == form.client_id)
                            .map(|c| c.name.clone())
                            .unwrap_or_else(|| "— tanpa klien —".into());
                        egui::ComboBox::from_id_salt("order-client")
                            .selected_text(current)
                            .width(ui.available_width())
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut form.client_id, None, "— tanpa klien —");
                                for c in &clients {
                                    ui.selectable_value(&mut form.client_id, Some(c.id), &c.name);
                                }
                            });
                        ui.add_space(8.0);
                        ui.columns(2, |cols| {
                            cols[0].label(egui::RichText::new("Layanan").color(MUTED).size(13.0));
                            egui::ComboBox::from_id_salt("order-service")
                                .selected_text(&form.service)
                                .width(cols[0].available_width())
                                .show_ui(&mut cols[0], |ui| {
                                    for s in SERVICES {
                                        ui.selectable_value(&mut form.service, s.to_string(), s);
                                    }
                                });
                            cols[1].label(egui::RichText::new("Status").color(MUTED).size(13.0));
                            egui::ComboBox::from_id_salt("order-status")
                                .selected_text(&form.status)
                                .width(cols[1].available_width())
                                .show_ui(&mut cols[1], |ui| {
                                    for s in STATUSES {
                                        ui.selectable_value(&mut form.status, s.to_string(), s);
                                    }
                                });
                        });
                        ui.add_space(8.0);
                        field(ui, "Deadline (YYYY-MM-DD)", &mut form.deadline, "2026-12-31");
                        if !valid_date(&form.deadline) {
                            ui.label(egui::RichText::new("Format tanggal belum benar, contoh: 2026-12-31").color(WARN).size(12.5));
                            ui.add_space(6.0);
                        }
                        ui.columns(2, |cols| {
                            field(&mut cols[0], "Nilai order (Rp)", &mut form.value, "1500000");
                            field(&mut cols[1], "Sudah terbayar (Rp)", &mut form.paid, "750000");
                        });
                        let (v, p) = (parse_rupiah(&form.value), parse_rupiah(&form.paid));
                        ui.label(
                            egui::RichText::new(format!(
                                "{} · terbayar {} · {}",
                                fmt_rupiah(v),
                                fmt_rupiah(p),
                                payment_status(v, p)
                            ))
                            .color(pay_color(v, p))
                            .size(13.0),
                        );
                        ui.add_space(8.0);
                        field(ui, "Folder project", &mut form.folder, r"D:\PROJECT\nama-project");
                        ui.label(egui::RichText::new("Catatan").color(MUTED).size(13.0));
                        ui.add(
                            egui::TextEdit::multiline(&mut form.notes)
                                .hint_text("Brief singkat, revisi, deliverable…")
                                .desired_rows(3)
                                .desired_width(f32::INFINITY)
                                .margin(egui::vec2(12.0, 8.0)),
                        );
                        ui.add_space(14.0);
                        ui.horizontal(|ui| {
                            if primary_button(ui, "Simpan") {
                                save = true;
                            }
                            if action_button(ui, "Batal") {
                                cancel = true;
                            }
                        });
                    });
                });
            self.order_form = Some(form.clone());
            if cancel || !open {
                self.order_form = None;
            } else if save {
                if form.title.trim().is_empty() {
                    self.status = "Judul order wajib diisi.".into();
                } else if !valid_date(&form.deadline) {
                    self.status = "Deadline belum benar, pakai format YYYY-MM-DD.".into();
                } else {
                    let order = Order {
                        id: form.id.unwrap_or(0),
                        title: form.title.trim().into(),
                        client_id: form.client_id,
                        service: form.service.clone(),
                        status: form.status.clone(),
                        deadline: form.deadline.trim().into(),
                        value: parse_rupiah(&form.value),
                        paid: parse_rupiah(&form.paid),
                        notes: form.notes.trim().into(),
                        folder: form.folder.trim().into(),
                    };
                    match form.id {
                        Some(id) => {
                            if let Some(o) = self.data.orders.iter_mut().find(|o| o.id == id) {
                                *o = order;
                            }
                        }
                        None => {
                            let mut order = order;
                            order.id = self.data.new_id();
                            self.data.orders.push(order);
                        }
                    }
                    self.order_form = None;
                    self.persist("Order tersimpan.");
                }
            }
        }
    }

    fn ui_confirm(&mut self, ctx: &egui::Context) {
        let Some(confirm) = &self.confirm else { return };
        let (title, body) = match confirm {
            Confirm::DeleteClient(id) => (
                "Hapus klien?",
                format!(
                    "Klien \"{}\" akan dihapus. Ordernya tetap ada, hanya lepas dari klien ini.",
                    self.data.client_name(Some(*id))
                ),
            ),
            Confirm::DeleteOrder(id) => (
                "Hapus order?",
                format!(
                    "Order \"{}\" akan dihapus permanen dari data lokal.",
                    self.data
                        .orders
                        .iter()
                        .find(|o| o.id == *id)
                        .map(|o| o.title.clone())
                        .unwrap_or_default()
                ),
            ),
        };
        let mut yes = false;
        let mut no = false;
        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .default_width(400.0)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label(egui::RichText::new(body).color(MUTED).size(14.0));
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(egui::RichText::new("Ya, hapus").color(DANGER).strong().size(14.5))
                                .min_size(egui::vec2(110.0, 40.0)),
                        )
                        .clicked()
                    {
                        yes = true;
                    }
                    if action_button(ui, "Batal") {
                        no = true;
                    }
                });
            });
        if no {
            self.confirm = None;
        } else if yes {
            match self.confirm.take() {
                Some(Confirm::DeleteClient(id)) => {
                    self.data.clients.retain(|c| c.id != id);
                    for o in &mut self.data.orders {
                        if o.client_id == Some(id) {
                            o.client_id = None;
                        }
                    }
                    self.persist("Klien dihapus.");
                }
                Some(Confirm::DeleteOrder(id)) => {
                    self.data.orders.retain(|o| o.id != id);
                    self.persist("Order dihapus.");
                }
                None => {}
            }
        }
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Reyy Tools — Reyy Works")
            .with_inner_size([1100.0, 720.0])
            .with_min_inner_size([900.0, 600.0]),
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
        let text = "project_dir = \"D:\\\\PROJECT\"\n[[templates]]\nname = \"Halo\"\ntext = \"Halo kak\"\n";
        let c: Config = toml::from_str(text).unwrap();
        assert_eq!(c.templates.len(), 1);
    }

    #[test]
    fn rupiah_format_and_parse() {
        assert_eq!(fmt_rupiah(0), "Rp0");
        assert_eq!(fmt_rupiah(750_000), "Rp750.000");
        assert_eq!(fmt_rupiah(1_500_000), "Rp1.500.000");
        assert_eq!(fmt_rupiah(12_345_678), "Rp12.345.678");
        assert_eq!(parse_rupiah("1.500.000"), 1_500_000);
        assert_eq!(parse_rupiah("Rp750.000"), 750_000);
        assert_eq!(parse_rupiah(""), 0);
    }

    #[test]
    fn payment_status_works() {
        assert_eq!(payment_status(1_000_000, 0), "Belum bayar");
        assert_eq!(payment_status(1_000_000, 500_000), "DP");
        assert_eq!(payment_status(1_000_000, 1_000_000), "Lunas");
        assert_eq!(payment_status(0, 0), "Belum bayar");
    }

    #[test]
    fn date_validation_and_format() {
        assert!(valid_date(""));
        assert!(valid_date("2026-12-31"));
        assert!(valid_date("2028-02-29")); // kabisat
        assert!(!valid_date("2026-02-29"));
        assert!(!valid_date("2026-13-01"));
        assert!(!valid_date("31-12-2026"));
        assert_eq!(fmt_date_id("2026-12-31"), "31 Des 2026");
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2026, 12, 31) - days_from_civil(2026, 12, 24), 7);
    }

    #[test]
    fn data_json_roundtrip() {
        let mut d = Data::default();
        let cid = d.new_id();
        d.clients.push(Client {
            id: cid,
            name: "Klien A".into(),
            wa: "0812".into(),
            email: String::new(),
            notes: String::new(),
        });
        let oid = d.new_id();
        d.orders.push(Order {
            id: oid,
            title: "Bumper LED".into(),
            client_id: Some(cid),
            service: "Motion & LED".into(),
            status: "Produksi".into(),
            deadline: "2026-12-31".into(),
            value: 1_500_000,
            paid: 750_000,
            notes: String::new(),
            folder: String::new(),
        });
        let text = serde_json::to_string(&d).unwrap();
        let back: Data = serde_json::from_str(&text).unwrap();
        assert_eq!(back.clients.len(), 1);
        assert_eq!(back.orders[0].outstanding(), 750_000);
        assert!(back.orders[0].is_active());
        assert_eq!(back.client_name(Some(cid)), "Klien A");
        // JSON lama/kurang field tetap terbaca (serde default).
        let partial: Data = serde_json::from_str("{}").unwrap();
        assert!(partial.clients.is_empty());
    }
}
