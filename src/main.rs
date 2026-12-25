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
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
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

/// Kebalikan days_from_civil (algoritma Howard Hinnant).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn today_ymd() -> (i64, u32, u32) {
    civil_from_days(today_days())
}

fn fmt_ymd(y: i64, m: u32, d: u32) -> String {
    format!("{y:04}-{m:02}-{d:02}")
}

/// Hari dalam seminggu, Senin=0 .. Minggu=6 (epoch 1970-01-01 = Kamis).
fn weekday_mon0(days: i64) -> usize {
    (days + 3).rem_euclid(7) as usize
}

fn days_in_month(y: i64, m: u32) -> u32 {
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][(m - 1) as usize]
}

const MONTH_NAMES: [&str; 12] = [
    "Januari", "Februari", "Maret", "April", "Mei", "Juni", "Juli", "Agustus", "September",
    "Oktober", "November", "Desember",
];

fn fmt_date_id(s: &str) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
    ];
    match parse_date(s) {
        Some((y, m, d)) => format!("{} {} {}", d, MONTHS[(m - 1) as usize], y),
        None => s.to_string(),
    }
}

/// Tanggal pendek untuk kartu/baris: "26 Des".
fn fmt_date_short(s: &str) -> String {
    match parse_date(s) {
        Some((_, m, d)) => format!("{d} {}", &MONTH_NAMES[(m - 1) as usize][..3]),
        None => s.to_string(),
    }
}

/// Salam Home dari jam WITA (0-23).
fn greeting(hour_wita: i64) -> &'static str {
    match hour_wita {
        4..=10 => "Selamat pagi, Chen",
        11..=14 => "Selamat siang, Chen",
        15..=18 => "Selamat sore, Chen",
        _ => "Selamat malam, Chen",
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

/// Nama file backup dari timestamp epoch (ditampilkan dalam WITA).
fn backup_filename(epoch_secs: i64) -> String {
    let wita = epoch_secs + 8 * 3600;
    let (y, m, d) = civil_from_days(wita.div_euclid(86_400));
    let tod = wita.rem_euclid(86_400);
    format!(
        "reyy-tools-backup-{y:04}{m:02}{d:02}-{:02}{:02}{:02}.json",
        tod / 3600,
        (tod % 3600) / 60,
        tod % 60
    )
}

fn now_epoch_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Salin data saat ini ke file backup bertimestamp di samping data.
fn write_backup(data: &Data) -> Result<PathBuf, String> {
    let dir = data_path()
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    let path = dir.join(backup_filename(now_epoch_secs()));
    let text = serde_json::to_string_pretty(data).map_err(|e| e.to_string())?;
    fs::write(&path, text).map_err(|e| e.to_string())?;
    Ok(path)
}

fn csv_escape(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// Ringkasan order sebagai CSV (bisa dibuka di Excel/Sheets).
fn orders_csv(data: &Data) -> String {
    let mut out = String::from(
        "Judul,Klien,Layanan,Status,Deadline,Nilai (Rp),Terbayar (Rp),Sisa (Rp),Status bayar\n",
    );
    for o in &data.orders {
        let row = [
            csv_escape(&o.title),
            csv_escape(&data.client_name(o.client_id)),
            csv_escape(&o.service),
            csv_escape(&o.status),
            csv_escape(&o.deadline),
            o.value.to_string(),
            o.paid.to_string(),
            o.outstanding().to_string(),
            payment_status(o.value, o.paid).to_string(),
        ];
        out.push_str(&row.join(","));
        out.push('\n');
    }
    out
}

fn write_orders_csv(data: &Data) -> Result<PathBuf, String> {
    let dir = data_path()
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    let (y, m, d) = today_ymd();
    let path = dir.join(format!("reyy-tools-order-{y:04}{m:02}{d:02}.csv"));
    // BOM agar Excel membaca UTF-8 dengan benar.
    fs::write(&path, format!("\u{feff}{}", orders_csv(data))).map_err(|e| e.to_string())?;
    Ok(path)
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
    out.sort_by_key(|a| std::cmp::Reverse(a.modified));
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
    out.sort_by_key(|a| std::cmp::Reverse(a.modified));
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

// ---------- Tema: Notion-solo longgar (v0.4.3) ----------
// Chen solo studio Bali; dulu Notion project tim di studio. v0.4.2
// dinilai masih kaku karena meniru template jualan (cover warna blok
// besar tiap kartu). v0.4.3 meniru Notion asli saat dipakai kerja:
// putih, teks #37352F, blok bernapas, ikon emoji-like kecil, properti
// abu, warna hanya tag pastel kecil + satu callout. Home = halaman
// dokumen linked database (bukan KPI), Board kartu teks tanpa cover,
// Detail = halaman project + blok catatan dari notes:String yang sama
// (parser baris, tanpa migrasi JSON). Referensi: Notion resmi
// (sidebar Favorites/Private, projects/tasks, database views),
// Atelier OS (grup waktu Home), Photography/Motion OS (alur status +
// checklist), Thomas Frank (linked view, cover opsional), token
// visual Notion pihak ketiga. Tanpa kolaborasi/mention/sharing.
// (antislop-ui + apple-design + knowledge-organization)

const BG: egui::Color32 = egui::Color32::from_rgb(255, 255, 255); // kanvas putih
const SIDEBAR: egui::Color32 = egui::Color32::from_rgb(247, 247, 245); // #F7F7F5 tonal Notion
const SURFACE: egui::Color32 = egui::Color32::from_rgb(255, 255, 255);
const GROUPED: egui::Color32 = egui::Color32::from_rgb(241, 241, 239); // #F1F1EF
const HOVER: egui::Color32 = egui::Color32::from_rgb(241, 241, 239);
const SELECTED: egui::Color32 = egui::Color32::from_rgb(235, 235, 233);
// Teks Notion cokelat-hitam lembut #37352F, bukan hitam-biru.
const TEXT: egui::Color32 = egui::Color32::from_rgb(55, 53, 47);
const MUTED: egui::Color32 = egui::Color32::from_rgb(120, 119, 116); // #787774 label properti
const FAINT: egui::Color32 = egui::Color32::from_rgb(155, 154, 151); // #9B9A97
const HAIRLINE: egui::Color32 = egui::Color32::from_rgb(233, 233, 232);
const INK: egui::Color32 = egui::Color32::from_rgb(35, 35, 35); // hanya tombol New utama + toast
const ACCENT: egui::Color32 = egui::Color32::from_rgb(35, 131, 226); // biru Notion: link/fokus saja
const DANGER: egui::Color32 = egui::Color32::from_rgb(212, 76, 71);
const CALLOUT_BG: egui::Color32 = egui::Color32::from_rgb(249, 248, 247);

/// Tag pastel status (isian, teks) — warna kecil saja, bukan blok.
fn status_colors(status: &str) -> (egui::Color32, egui::Color32) {
    match status {
        "Produksi" => (egui::Color32::from_rgb(231, 243, 248), egui::Color32::from_rgb(51, 126, 169)),
        "Revisi" => (egui::Color32::from_rgb(251, 236, 221), egui::Color32::from_rgb(217, 115, 13)),
        "Selesai" => (egui::Color32::from_rgb(237, 243, 236), egui::Color32::from_rgb(68, 131, 97)),
        "Batal" => (egui::Color32::from_rgb(255, 226, 221), egui::Color32::from_rgb(212, 76, 71)),
        _ => (egui::Color32::from_rgb(241, 241, 239), egui::Color32::from_rgb(120, 119, 116)), // Brief
    }
}

/// Nada tag pastel + ikon halaman per layanan. Warna pindah dari blok
/// cover besar ke tag kecil 12px (v0.4.3, referensi Notion asli).
fn service_tone(service: &str) -> (egui::Color32, egui::Color32) {
    match service {
        "Video Editing" => (egui::Color32::from_rgb(237, 243, 236), egui::Color32::from_rgb(68, 131, 97)),
        "Motion & LED" => (egui::Color32::from_rgb(255, 226, 221), egui::Color32::from_rgb(212, 76, 71)),
        "Model & Talent" => (egui::Color32::from_rgb(249, 238, 243), egui::Color32::from_rgb(193, 76, 138)),
        "AI Prompting" => (egui::Color32::from_rgb(231, 243, 248), egui::Color32::from_rgb(51, 126, 169)),
        "Android Root & ROM" => (egui::Color32::from_rgb(241, 241, 239), egui::Color32::from_rgb(95, 94, 90)),
        _ => (egui::Color32::from_rgb(238, 224, 218), egui::Color32::from_rgb(100, 71, 58)),
    }
}

/// Ikon emoji-like per layanan (family Proportional = fallback emoji egui).
fn service_icon(service: &str) -> &'static str {
    match service {
        "Video Editing" => "🎬",
        "Motion & LED" => "💡",
        "Model & Talent" => "📸",
        "AI Prompting" => "✨",
        "Android Root & ROM" => "🤖",
        _ => "🧩",
    }
}

/// Label layanan pendek untuk tag kartu (nama penuh tetap di properti).
fn service_short(service: &str) -> &str {
    match service {
        "Video Editing" => "Video",
        "Model & Talent" => "Model",
        "AI Prompting" => "AI",
        "Android Root & ROM" => "Android",
        other => other,
    }
}

/// Tag status pembayaran turunan nilai/terbayar (bukan field data baru).
fn payment_tone(label: &str) -> (egui::Color32, egui::Color32) {
    match label {
        "Lunas" => (egui::Color32::from_rgb(237, 243, 236), egui::Color32::from_rgb(68, 131, 97)),
        "DP" => (egui::Color32::from_rgb(251, 243, 219), egui::Color32::from_rgb(203, 145, 47)),
        _ => (egui::Color32::from_rgb(251, 236, 221), egui::Color32::from_rgb(217, 115, 13)),
    }
}

/// Palet monogram pastel per nama (hash stabil) — kotak kecil, bukan cover.
const MONOGRAM_PALETTE: [(egui::Color32, egui::Color32); 6] = [
    (egui::Color32::from_rgb(237, 243, 236), egui::Color32::from_rgb(68, 131, 97)),
    (egui::Color32::from_rgb(244, 240, 247), egui::Color32::from_rgb(144, 101, 176)),
    (egui::Color32::from_rgb(231, 243, 248), egui::Color32::from_rgb(51, 126, 169)),
    (egui::Color32::from_rgb(238, 224, 218), egui::Color32::from_rgb(100, 71, 58)),
    (egui::Color32::from_rgb(241, 241, 239), egui::Color32::from_rgb(95, 94, 90)),
    (egui::Color32::from_rgb(249, 238, 243), egui::Color32::from_rgb(193, 76, 138)),
];

fn monogram_colors(name: &str) -> (egui::Color32, egui::Color32) {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in name.trim().to_lowercase().bytes() {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    MONOGRAM_PALETTE[(hash % MONOGRAM_PALETTE.len() as u64) as usize]
}

fn blend(a: egui::Color32, b: egui::Color32, t: f32) -> egui::Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    egui::Color32::from_rgba_unmultiplied(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()), mix(a.a(), b.a()))
}

/// Rupiah ringkas untuk kartu/callout: Rp1,5 jt · Rp850 rb · Rp250.000.
fn fmt_compact(v: i64) -> String {
    if v >= 1_000_000 {
        let jt = v as f64 / 1_000_000.0;
        let s = format!("{jt:.2}");
        let s = s.trim_end_matches('0').trim_end_matches('.').replace('.', ",");
        format!("Rp{s} jt")
    } else if v >= 100_000 && v % 1_000 == 0 {
        format!("Rp{} rb", v / 1_000)
    } else {
        fmt_rupiah(v)
    }
}

fn font(size: f32, family: &str) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name(family.into()))
}
/// Plus Jakarta Sans Bold — judul kartu.
fn jkb(text: impl Into<String>, size: f32, color: egui::Color32) -> egui::RichText {
    egui::RichText::new(text).font(font(size, "jakarta-b")).color(color)
}
/// Inter SemiBold — label/aksi.
fn sb(text: impl Into<String>, size: f32, color: egui::Color32) -> egui::RichText {
    egui::RichText::new(text).font(font(size, "semibold")).color(color)
}
fn tx(text: impl Into<String>, size: f32, color: egui::Color32) -> egui::RichText {
    egui::RichText::new(text).size(size).color(color)
}

fn style(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::light();
    visuals.panel_fill = BG;
    visuals.window_fill = SURFACE;
    visuals.extreme_bg_color = GROUPED;
    visuals.faint_bg_color = SIDEBAR;
    visuals.override_text_color = Some(TEXT);
    visuals.selection.bg_fill = egui::Color32::from_rgb(231, 243, 248);
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, ACCENT);
    visuals.hyperlink_color = ACCENT;
    visuals.window_rounding = egui::Rounding::same(10.0);
    visuals.window_stroke = egui::Stroke::new(1.0_f32, HAIRLINE);
    visuals.window_shadow = egui::Shadow {
        offset: egui::vec2(0.0, 6.0),
        blur: 24.0,
        spread: 0.0,
        color: egui::Color32::from_rgba_unmultiplied(0, 0, 0, 52),
    };
    visuals.popup_shadow = visuals.window_shadow;
    visuals.menu_rounding = egui::Rounding::same(8.0);
    for w in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        w.rounding = egui::Rounding::same(6.0);
        w.expansion = 0.0;
        w.fg_stroke = egui::Stroke::new(1.0_f32, TEXT);
    }
    visuals.widgets.noninteractive.bg_fill = SURFACE;
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, HAIRLINE);
    visuals.widgets.inactive.bg_fill = GROUPED;
    visuals.widgets.inactive.weak_bg_fill = GROUPED;
    visuals.widgets.inactive.bg_stroke = egui::Stroke::NONE;
    visuals.widgets.hovered.bg_fill = HOVER;
    visuals.widgets.hovered.weak_bg_fill = HOVER;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, HAIRLINE);
    visuals.widgets.active.bg_fill = HOVER;
    visuals.widgets.active.weak_bg_fill = HOVER;
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0_f32, HAIRLINE);
    visuals.widgets.open.bg_fill = SURFACE;
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 4.0);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    style.spacing.scroll.bar_width = 8.0;
    style.spacing.scroll.handle_min_length = 40.0;
    style.text_styles = [
        (egui::TextStyle::Heading, font(28.0, "jakarta-b")),
        (egui::TextStyle::Body, egui::FontId::new(14.0, egui::FontFamily::Proportional)),
        (egui::TextStyle::Button, egui::FontId::new(13.5, egui::FontFamily::Proportional)),
        (egui::TextStyle::Small, egui::FontId::new(12.0, egui::FontFamily::Proportional)),
        (egui::TextStyle::Monospace, egui::FontId::new(13.0, egui::FontFamily::Monospace)),
    ]
    .into();
    ctx.set_style(style);
}

/// Font embed OFL: Plus Jakarta Sans statis (Light/Regular/SemiBold/
/// Bold/ExtraBold) untuk display/angka + Inter (body). Lisensi di
/// assets/fonts/. Serif italic dihapus dari bahasa visual.
fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    for (name, bytes) in [
        ("inter", &include_bytes!("../assets/fonts/Inter-Regular.ttf")[..]),
        ("inter-semibold", &include_bytes!("../assets/fonts/Inter-SemiBold.ttf")[..]),
        ("jakarta-l", &include_bytes!("../assets/fonts/PlusJakartaSans-Light.ttf")[..]),
        ("jakarta", &include_bytes!("../assets/fonts/PlusJakartaSans-Regular.ttf")[..]),
        ("jakarta-sb", &include_bytes!("../assets/fonts/PlusJakartaSans-SemiBold.ttf")[..]),
        ("jakarta-b", &include_bytes!("../assets/fonts/PlusJakartaSans-Bold.ttf")[..]),
        ("jakarta-xb", &include_bytes!("../assets/fonts/PlusJakartaSans-ExtraBold.ttf")[..]),
    ] {
        fonts.font_data.insert(name.to_owned(), egui::FontData::from_static(bytes));
    }
    if let Some(family) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
        family.insert(0, "inter".to_owned());
    }
    for (family, list) in [
        ("semibold", vec!["inter-semibold", "inter"]),
        ("jakarta-l", vec!["jakarta-l", "inter"]),
        ("jakarta", vec!["jakarta", "inter"]),
        ("jakarta-sb", vec!["jakarta-sb", "inter"]),
        ("jakarta-b", vec!["jakarta-b", "inter"]),
        ("jakarta-xb", vec!["jakarta-xb", "inter"]),
    ] {
        fonts.families.insert(
            egui::FontFamily::Name(family.into()),
            list.into_iter().map(|s| s.to_owned()).collect(),
        );
    }
    ctx.set_fonts(fonts);
}

/// Tag pastel kecil radius 4 — satu-satunya pembawa warna di kartu/baris.
fn tag_pastel(ui: &mut egui::Ui, label: &str, tone: (egui::Color32, egui::Color32)) {
    egui::Frame::none()
        .fill(tone.0)
        .rounding(4.0)
        .inner_margin(egui::Margin::symmetric(6.0, 2.0))
        .show(ui, |ui| {
            ui.label(tx(label, 12.0, tone.1));
        });
}

/// Ikon halaman emoji-like tanpa kotak (Proportional = fallback emoji).
fn page_icon(ui: &mut egui::Ui, glyph: &str, size: f32) {
    ui.label(egui::RichText::new(glyph).size(size));
}

/// Divider hairline blok dokumen.
fn block_divider(ui: &mut egui::Ui) {
    ui.add_space(10.0);
    row_separator(ui, 0.0);
    ui.add_space(10.0);
}

/// Callout blok: latar abu/pastel sangat muda, ikon kiri, teks mengalir.
fn block_callout(ui: &mut egui::Ui, icon: &str, fill: egui::Color32, add: impl FnOnce(&mut egui::Ui)) -> egui::Response {
    egui::Frame::none()
        .fill(fill)
        .stroke(egui::Stroke::new(1.0_f32, HAIRLINE))
        .rounding(8.0)
        .inner_margin(egui::Margin::symmetric(16.0, 12.0))
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                page_icon(ui, icon, 17.0);
                ui.add_space(4.0);
                ui.vertical(add);
            })
        })
        .response
}

/// Baris properti abu: label 150px, nilai teks; hover memberi latar tipis.
fn property_row(ui: &mut egui::Ui, icon: &str, label: &str, add: &mut dyn FnMut(&mut egui::Ui)) {
    ui.horizontal_centered(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(150.0, 32.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.label(tx(icon, 13.0, FAINT));
                ui.add_space(6.0);
                ui.label(tx(label, 14.0, MUTED));
            },
        );
        add(ui);
    });
    ui.add_space(2.0);
}

fn primary_button(ui: &mut egui::Ui, label: &str) -> bool {
    ui.add(
        egui::Button::new(sb(label, 13.5, SURFACE))
            .fill(INK)
            .stroke(egui::Stroke::NONE)
            .rounding(6.0)
            .min_size(egui::vec2(0.0, 32.0)),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
    .clicked()
}

fn tonal_button(ui: &mut egui::Ui, label: &str) -> bool {
    ui.add(
        egui::Button::new(sb(label, 13.5, TEXT))
            .fill(GROUPED)
            .stroke(egui::Stroke::NONE)
            .rounding(6.0)
            .min_size(egui::vec2(0.0, 30.0)),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
    .clicked()
}

fn ghost_button(ui: &mut egui::Ui, label: &str) -> bool {
    ui.add(egui::Button::new(sb(label, 13.0, MUTED)).frame(false).min_size(egui::vec2(0.0, 30.0)))
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

fn danger_text_button(ui: &mut egui::Ui, label: &str) -> bool {
    ui.add(egui::Button::new(sb(label, 13.0, DANGER)).frame(false).min_size(egui::vec2(0.0, 30.0)))
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("Hapus (akan diminta konfirmasi)")
        .clicked()
}

fn search_box(ui: &mut egui::Ui, value: &mut String, hint: &str, width: f32) -> bool {
    let mut changed = false;
    egui::Frame::none()
        .fill(GROUPED)
        .rounding(6.0)
        .inner_margin(egui::Margin::symmetric(10.0, 2.0))
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(15.0, 15.0), egui::Sense::hover());
                let c = rect.center() + egui::vec2(-1.5, -1.5);
                ui.painter().circle_stroke(c, 4.6, egui::Stroke::new(1.8_f32, FAINT));
                ui.painter().line_segment(
                    [c + egui::vec2(3.4, 3.4), c + egui::vec2(6.4, 6.4)],
                    egui::Stroke::new(1.8_f32, FAINT),
                );
                let resp = ui.add(
                    egui::TextEdit::singleline(value).hint_text(hint).frame(false).desired_width(width),
                );
                changed = resp.changed();
            });
        });
    changed
}

/// Tag properti status ala Notion.
fn status_tag(ui: &mut egui::Ui, status: &str) {
    tag_pastel(ui, status, status_colors(status));
}

fn row_separator(ui: &mut egui::Ui, inset: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().line_segment(
        [egui::pos2(rect.left() + inset, rect.center().y), egui::pos2(rect.right() - 6.0, rect.center().y)],
        egui::Stroke::new(1.0_f32, HAIRLINE),
    );
}

fn monogram(ui: &mut egui::Ui, name: &str, size: f32) {
    let initial = name.chars().next().unwrap_or('?').to_uppercase().to_string();
    let (fill, ink) = monogram_colors(name);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    ui.painter().rect_filled(rect, 6.0, fill);
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, initial, font(size * 0.46, "jakarta-b"), ink);
}

fn empty_state(ui: &mut egui::Ui, title: &str, hint: &str, action: Option<&str>) -> bool {
    let mut clicked = false;
    ui.add_space(14.0);
    ui.label(jkb(title, 17.0, TEXT));
    ui.add_space(7.0);
    ui.label(tx(hint, 13.5, MUTED));
    if let Some(label) = action {
        ui.add_space(12.0);
        clicked = primary_button(ui, label);
    }
    ui.add_space(12.0);
    clicked
}

fn shorten_path(s: &str, max_chars: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max_chars || max_chars < 9 {
        return s.to_string();
    }
    let keep = max_chars - 1;
    let head = keep / 3;
    let tail = keep - head;
    let head_s: String = chars[..head].iter().collect();
    let tail_s: String = chars[chars.len() - tail..].iter().collect();
    format!("{head_s}…{tail_s}")
}

fn truncate_end(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    let head: String = s.chars().take(max_chars.saturating_sub(1)).collect();
    format!("{head}…")
}

fn field(ui: &mut egui::Ui, label: &str, value: &mut String, hint: &str) {
    ui.label(sb(label, 12.5, MUTED));
    ui.add_space(3.0);
    ui.add(
        egui::TextEdit::singleline(value)
            .hint_text(hint)
            .desired_width(f32::INFINITY)
            .margin(egui::vec2(12.0, 9.0)),
    );
    ui.add_space(14.0);
}

// ---------- Logika database (murni, teruji) ----------

fn classify_order(o: &Order, diff_days: Option<i64>) -> Option<usize> {
    if o.status == "Batal" {
        return None;
    }
    if o.is_active() {
        match diff_days {
            Some(d) if d <= 0 => return Some(0),
            Some(d) if d <= 7 => return Some(1),
            _ => {}
        }
    }
    if o.outstanding() > 0 {
        return Some(2);
    }
    if o.is_active() {
        return Some(3);
    }
    None
}

fn order_filter_match(filter: &str, o: &Order) -> bool {
    match filter {
        "Semua" => true,
        "Aktif" => o.is_active(),
        "Selesai" => o.status == "Selesai",
        other => o.status == other,
    }
}

fn urgency_key(o: &Order, diff_days: Option<i64>) -> Option<(usize, i64, i64)> {
    let group = classify_order(o, diff_days)?;
    Some((group, diff_days.unwrap_or(i64::MAX / 2), -o.outstanding()))
}

fn summary_line(active: usize, due_today: usize, outstanding: i64, unpaid: usize) -> String {
    let mut parts = vec![format!("{active} order aktif")];
    if due_today > 0 {
        parts.push(format!("{due_today} deadline hari ini/lewat"));
    }
    if outstanding > 0 {
        parts.push(format!("{} belum lunas dari {unpaid} order", fmt_rupiah(outstanding)));
    } else {
        parts.push("semua order lunas".to_string());
    }
    parts.join(" · ")
}

/// Kolom board: status pipeline; Batal hanya tampil bila ada isinya.
fn board_columns(has_batal: bool) -> Vec<&'static str> {
    let mut cols = vec!["Brief", "Produksi", "Revisi", "Selesai"];
    if has_batal {
        cols.push("Batal");
    }
    cols
}

/// Status tujuan drop dari posisi pointer di atas rect kolom board.
fn drop_status(cols: &[(String, egui::Rect)], pos: egui::Pos2) -> Option<String> {
    cols.iter().find(|(_, r)| r.contains(pos)).map(|(s, _)| s.clone())
}

/// Hari pertama grid kalender bulan (Senin pada/ sebelum tanggal 1).
fn calendar_grid_start(year: i64, month: u32) -> i64 {
    let first = days_from_civil(year, month, 1);
    first - weekday_mon0(first) as i64
}

/// Blok catatan hasil parse baris `notes` — lapisan render saja,
/// skema JSON tidak berubah. Sintaks: `## `/`### ` heading, `- [ ]`/
/// `- [x]` todo, `> ` quote, `---` divider, `+ Judul` toggle.
#[derive(Debug, Clone, PartialEq)]
enum NoteBlock {
    H2(String),
    H3(String),
    Todo { line: usize, done: bool, text: String },
    Quote(String),
    Divider,
    Toggle { title: String, body: Vec<String> },
    Para(String),
}

fn parse_note_blocks(notes: &str) -> Vec<NoteBlock> {
    let lines: Vec<&str> = notes.lines().collect();
    let mut blocks = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i].trim_end();
        let t = line.trim();
        if t.is_empty() {
            i += 1;
        } else if let Some(rest) = t.strip_prefix("## ") {
            blocks.push(NoteBlock::H2(rest.trim().to_string()));
            i += 1;
        } else if let Some(rest) = t.strip_prefix("### ") {
            blocks.push(NoteBlock::H3(rest.trim().to_string()));
            i += 1;
        } else if t == "---" {
            blocks.push(NoteBlock::Divider);
            i += 1;
        } else if let Some(rest) = t.strip_prefix("> ") {
            blocks.push(NoteBlock::Quote(rest.trim().to_string()));
            i += 1;
        } else if let Some(rest) = t.strip_prefix("- [ ]").or_else(|| t.strip_prefix("- [x]")).or_else(|| t.strip_prefix("- [X]")) {
            blocks.push(NoteBlock::Todo {
                line: i,
                done: !t.starts_with("- [ ]"),
                text: rest.trim().to_string(),
            });
            i += 1;
        } else if let Some(rest) = t.strip_prefix("+ ") {
            let title = rest.trim().to_string();
            i += 1;
            let mut body = Vec::new();
            while i < lines.len() && !lines[i].trim().is_empty() {
                body.push(lines[i].trim().to_string());
                i += 1;
            }
            blocks.push(NoteBlock::Toggle { title, body });
        } else {
            blocks.push(NoteBlock::Para(t.to_string()));
            i += 1;
        }
    }
    blocks
}

/// Balik status todo pada baris tertentu di `notes` (klik checkbox).
fn toggle_todo_line(notes: &str, line_idx: usize) -> String {
    notes
        .lines()
        .enumerate()
        .map(|(i, line)| {
            if i != line_idx {
                return line.to_string();
            }
            let t = line.trim_start();
            if let Some(rest) = t.strip_prefix("- [ ]") {
                format!("- [x]{rest}")
            } else if let Some(rest) = t.strip_prefix("- [x]").or_else(|| t.strip_prefix("- [X]")) {
                format!("- [ ]{rest}")
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Progres checklist dari blok todo: (selesai, total).
fn checklist_progress(notes: &str) -> (usize, usize) {
    let mut done = 0;
    let mut total = 0;
    for b in parse_note_blocks(notes) {
        if let NoteBlock::Todo { done: d, .. } = b {
            total += 1;
            if d {
                done += 1;
            }
        }
    }
    (done, total)
}

// ---------- App ----------

#[derive(PartialEq, Clone, Copy)]
enum Page {
    Dashboard,
    Orders,
    Clients,
    Assets,
    Templates,
    Settings,
}

#[derive(PartialEq, Clone, Copy)]
enum OrderView {
    Board,
    Table,
    Calendar,
    Gallery,
}

impl OrderView {
    fn label(self) -> &'static str {
        match self {
            OrderView::Board => "Board",
            OrderView::Table => "Table",
            OrderView::Calendar => "Calendar",
            OrderView::Gallery => "Gallery",
        }
    }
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
    cal_year: i64,
    cal_month: u32,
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
            cal_year: today_ymd().0,
            cal_month: today_ymd().1,
        }
    }
}

impl OrderForm {
    fn for_order(o: &Order) -> Self {
        let (cal_year, cal_month) = parse_date(&o.deadline)
            .map(|(y, m, _)| (y, m))
            .unwrap_or_else(|| {
                let (y, m, _) = today_ymd();
                (y, m)
            });
        Self {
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
            cal_year,
            cal_month,
        }
    }
    fn to_order(&self, id: u64) -> Order {
        Order {
            id,
            title: self.title.trim().into(),
            client_id: self.client_id,
            service: self.service.clone(),
            status: self.status.clone(),
            deadline: self.deadline.trim().into(),
            value: parse_rupiah(&self.value),
            paid: parse_rupiah(&self.paid),
            notes: self.notes.trim().into(),
            folder: self.folder.trim().into(),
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
    order_view: OrderView,
    cal_year: i64,
    cal_month: u32,
    projects: Vec<Entry>,
    videos: Vec<Entry>,
    microstock: (usize, u64),
    status: String,
    hovered: Option<String>,
    client_search: String,
    order_search: String,
    order_filter: String,
    client_form: Option<ClientForm>,
    order_form: Option<OrderForm>,
    detail: Option<OrderForm>,
    confirm: Option<Confirm>,
    palette_open: bool,
    palette_query: String,
    drag_order: Option<u64>,
    board_cols: Vec<(String, egui::Rect)>,
    open_toggles: std::collections::HashSet<String>,
    edit_notes: bool,
}

impl App {
    fn new() -> Self {
        let cfg = load_config();
        let (data, note) = load_data();
        let (cal_year, cal_month, _) = today_ymd();
        let mut app = Self {
            cfg,
            data,
            page: Page::Dashboard,
            order_view: OrderView::Board,
            cal_year,
            cal_month,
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
            detail: None,
            confirm: None,
            palette_open: false,
            palette_query: String::new(),
            drag_order: None,
            board_cols: Vec::new(),
            open_toggles: std::collections::HashSet::new(),
            edit_notes: false,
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

    fn hover_alpha(&self, ui: &egui::Ui, id: &str) -> f32 {
        let target = if self.hovered.as_deref() == Some(id) { 1.0 } else { 0.0 };
        ui.ctx().animate_value_with_time(egui::Id::new(("hover", id)), target, 0.12)
    }

    fn track_hover(&mut self, id: &str, resp: &egui::Response) {
        if resp.hovered() {
            if self.hovered.as_deref() != Some(id) {
                self.hovered = Some(id.to_string());
            }
        } else if self.hovered.as_deref() == Some(id) {
            self.hovered = None;
        }
    }

    fn open_detail(&mut self, o: &Order) {
        self.edit_notes = false;
        self.detail = Some(OrderForm::for_order(o));
        self.page = Page::Orders;
    }

    fn filtered_orders(&self) -> Vec<Order> {
        let q = self.order_search.to_lowercase();
        let mut orders: Vec<Order> = self
            .data
            .orders
            .iter()
            .filter(|o| order_filter_match(&self.order_filter, o))
            .filter(|o| {
                q.is_empty()
                    || o.title.to_lowercase().contains(&q)
                    || o.service.to_lowercase().contains(&q)
                    || self.data.client_name(o.client_id).to_lowercase().contains(&q)
            })
            .cloned()
            .collect();
        orders.sort_by_key(|o| (!o.is_active(), deadline_in_days(&o.deadline).unwrap_or(i64::MAX)));
        orders
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        style(ctx);
        // Ctrl/Cmd+K: command palette (satu pintu pencarian).
        if ctx.input(|i| i.key_pressed(egui::Key::K) && (i.modifiers.ctrl || i.modifiers.mac_cmd)) {
            self.palette_open = true;
            self.palette_query.clear();
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.palette_open {
                self.palette_open = false;
            } else if self.detail.is_some() && self.order_form.is_none() && self.confirm.is_none() {
                self.detail = None;
            }
        }
        self.ui_sidebar(ctx);
        let in_detail = self.detail.is_some();
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG).inner_margin(if in_detail {
                egui::Margin { left: 0.0, right: 0.0, top: 0.0, bottom: 0.0 }
            } else {
                egui::Margin { left: 48.0, right: 48.0, top: 14.0, bottom: 24.0 }
            }))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    if in_detail {
                        self.ui_detail(ui);
                    } else {
                        match self.page {
                            Page::Dashboard => self.ui_dashboard(ui),
                            Page::Orders => self.ui_orders(ui),
                            Page::Clients => self.ui_clients(ui),
                            Page::Assets => self.ui_assets(ui),
                            Page::Templates => self.ui_templates(ui, ctx),
                            Page::Settings => self.ui_settings(ui),
                        }
                    }
                });
            });
        // Toast status kecil di bawah (bukan status bar admin).
        if !self.status.is_empty() {
            egui::Area::new(egui::Id::new("toast"))
                .anchor(egui::Align2::LEFT_BOTTOM, egui::vec2(262.0, -16.0))
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    egui::Frame::none()
                        .fill(INK)
                        .rounding(8.0)
                        .inner_margin(egui::Margin::symmetric(15.0, 8.0))
                        .show(ui, |ui| {
                            ui.label(tx(truncate_end(&self.status, 90), 12.5, SURFACE));
                        });
                });
        }
        self.ui_palette(ctx);
        self.ui_forms(ctx);
        self.ui_confirm(ctx);
    }
}

impl App {
    // ---------- Sidebar halaman favorit ala Notion (solo) ----------

    fn nav_row(&mut self, ui: &mut egui::Ui, icon: &str, label: &str, count: Option<usize>, active: bool) -> bool {
        let id = format!("nav-{label}");
        let alpha = self.hover_alpha(ui, &id);
        let fill = if active { SELECTED } else { blend(SIDEBAR, HOVER, alpha) };
        let resp = egui::Frame::none()
            .fill(fill)
            .rounding(6.0)
            .inner_margin(egui::Margin::symmetric(8.0, 4.0))
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.allocate_ui_with_layout(
                        egui::vec2(20.0, 18.0),
                        egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
                        |ui| {
                            ui.label(egui::RichText::new(icon).size(15.0));
                        },
                    );
                    ui.add_space(2.0);
                    if active {
                        ui.label(sb(label, 14.0, TEXT));
                    } else {
                        ui.label(tx(label, 14.0, TEXT));
                    }
                    if let Some(n) = count {
                        if n > 0 {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(tx(n.to_string(), 12.0, FAINT));
                            });
                        }
                    }
                });
            })
            .response
            .interact(egui::Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        self.track_hover(&id, &resp);
        resp.clicked()
    }

    fn ui_sidebar(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("sidebar")
            .exact_width(232.0)
            .resizable(false)
            .frame(
                egui::Frame::none()
                    .fill(SIDEBAR)
                    .inner_margin(egui::Margin { left: 8.0, right: 8.0, top: 12.0, bottom: 12.0 }),
            )
            .show(ctx, |ui| {
                // Workspace pribadi solo: ikon kecil + nama, tanpa blok hitam.
                ui.horizontal_centered(|ui| {
                    ui.add_space(8.0);
                    page_icon(ui, "🌤️", 17.0);
                    ui.add_space(2.0);
                    ui.label(sb("Reyy Works", 14.0, TEXT));
                });
                ui.add_space(10.0);
                // Search = baris teks, membuka command palette.
                let resp = egui::Frame::none()
                    .rounding(6.0)
                    .inner_margin(egui::Margin::symmetric(8.0, 5.0))
                    .show(ui, |ui| {
                        ui.horizontal_centered(|ui| {
                            ui.label(tx("⌕  Search", 14.0, MUTED));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(tx("Ctrl K", 11.5, FAINT));
                            });
                        });
                    })
                    .response
                    .interact(egui::Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                if resp.hovered() {
                    ui.painter().rect_filled(resp.rect, 6.0, HOVER);
                }
                if resp.clicked() {
                    self.palette_open = true;
                    self.palette_query.clear();
                }

                let active_orders = self.data.orders.iter().filter(|o| o.is_active()).count();
                let section = |ui: &mut egui::Ui, label: &str| {
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        ui.add_space(8.0);
                        ui.label(tx(label, 11.5, FAINT));
                    });
                    ui.add_space(4.0);
                };
                // Favorites mengikuti pekerjaan aktif (bukan menu modul).
                section(ui, "Favorites");
                if self.nav_row(ui, "🏠", "Home", None, self.page == Page::Dashboard && self.detail.is_none()) {
                    self.page = Page::Dashboard;
                    self.detail = None;
                }
                if self.nav_row(ui, "🗂️", "Order aktif", Some(active_orders), self.page == Page::Orders && self.order_view != OrderView::Calendar) {
                    self.page = Page::Orders;
                    self.detail = None;
                    if self.order_view == OrderView::Calendar {
                        self.order_view = OrderView::Board;
                    }
                }
                if self.nav_row(ui, "📅", "Kalender", None, self.page == Page::Orders && self.order_view == OrderView::Calendar && self.detail.is_none()) {
                    self.page = Page::Orders;
                    self.order_view = OrderView::Calendar;
                    self.detail = None;
                }
                section(ui, "Private");
                if self.nav_row(ui, "👥", "Klien", Some(self.data.clients.len()), self.page == Page::Clients) {
                    self.page = Page::Clients;
                    self.detail = None;
                }
                if self.nav_row(ui, "📁", "Aset", None, self.page == Page::Assets) {
                    self.page = Page::Assets;
                    self.detail = None;
                }
                if self.nav_row(ui, "📄", "Template", None, self.page == Page::Templates) {
                    self.page = Page::Templates;
                    self.detail = None;
                }
                if self.nav_row(ui, "⚙️", "Pengaturan", None, self.page == Page::Settings) {
                    self.page = Page::Settings;
                    self.detail = None;
                }
                // Halaman order aktif terpin (maks 5, urut deadline).
                let mut pinned: Vec<Order> = self.data.orders.iter().filter(|o| o.is_active()).cloned().collect();
                pinned.sort_by_key(|o| deadline_in_days(&o.deadline).unwrap_or(i64::MAX));
                pinned.truncate(5);
                if !pinned.is_empty() {
                    section(ui, "Order aktif");
                    let mut open: Option<Order> = None;
                    for o in &pinned {
                        let label = truncate_end(&o.title, 26);
                        let active = self.detail.as_ref().map(|f| f.id) == Some(Some(o.id));
                        if self.nav_row(ui, service_icon(&o.service), &label, None, active) {
                            open = Some(o.clone());
                        }
                    }
                    if let Some(o) = open {
                        self.open_detail(&o);
                    }
                }

                // Bawah: profil solo tenang.
                let remaining = ui.available_height();
                if remaining > 56.0 {
                    ui.add_space(remaining - 44.0);
                }
                ui.horizontal_centered(|ui| {
                    ui.add_space(8.0);
                    monogram(ui, "Chen", 24.0);
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.label(tx("Chen · Bali", 13.0, TEXT));
                        ui.label(tx(concat!("v", env!("CARGO_PKG_VERSION")), 11.0, FAINT));
                    });
                });
            });
    }

    /// Kepala halaman dokumen: breadcrumb kecil, ikon polos, judul 30,
    /// satu baris subjudul abu. Tanpa kotak hitam, tanpa crumb berulang.
    fn page_header(&self, ui: &mut egui::Ui, crumb: &str, icon: &str, title: &str, sub: &str, primary: Option<&str>) -> bool {
        let mut clicked = false;
        ui.horizontal_centered(|ui| {
            ui.label(tx(crumb, 13.0, MUTED));
            if let Some(label) = primary {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    clicked = primary_button(ui, label);
                });
            }
        });
        ui.add_space(22.0);
        page_icon(ui, icon, 30.0);
        ui.add_space(8.0);
        ui.label(jkb(title, 30.0, TEXT));
        if !sub.is_empty() {
            ui.add_space(5.0);
            ui.label(tx(sub, 14.0, MUTED));
        }
        ui.add_space(20.0);
        clicked
    }

    // ---------- Home: halaman dokumen + linked database ----------

    fn ui_dashboard(&mut self, ui: &mut egui::Ui) {
        const WEEKDAYS: [&str; 7] = ["Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu", "Minggu"];
        let (y, m, d) = today_ymd();
        let weekday = WEEKDAYS[weekday_mon0(today_days())];
        let active = self.data.orders.iter().filter(|o| o.is_active()).count();
        let due_today = self
            .data
            .orders
            .iter()
            .filter(|o| o.is_active() && deadline_in_days(&o.deadline).map(|x| x <= 0).unwrap_or(false))
            .count();
        let outstanding: i64 = self.data.orders.iter().filter(|o| o.status != "Batal").map(|o| o.outstanding()).sum();
        let unpaid = self.data.orders.iter().filter(|o| o.status != "Batal" && o.outstanding() > 0).count();
        let hour_wita = ((now_epoch_secs() + 8 * 3600) / 3600).rem_euclid(24);

        // Kolom dokumen maks 920, rata kiri seperti halaman Notion.
        let doc_w = ui.available_width().min(920.0);
        ui.set_max_width(doc_w);
        ui.horizontal_centered(|ui| {
            ui.label(tx("🌤️ Reyy Works / Home", 13.0, MUTED));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if primary_button(ui, "+ Order") {
                    self.order_form = Some(OrderForm::default());
                }
            });
        });
        ui.add_space(22.0);
        page_icon(ui, "🏠", 30.0);
        ui.add_space(8.0);
        ui.label(jkb(greeting(hour_wita), 30.0, TEXT));
        ui.add_space(5.0);
        ui.label(tx(
            format!(
                "{weekday}, {d} {} {y} · {}",
                MONTH_NAMES[(m - 1) as usize],
                summary_line(active, due_today, outstanding, unpaid)
            ),
            14.0,
            MUTED,
        ));
        ui.add_space(18.0);

        if self.data.orders.is_empty() {
            if empty_state(
                ui,
                "Belum ada order",
                "Database order masih kosong. Buat order pertama — status, deadline, klien, dan pembayaran jadi propertinya.",
                Some("+ Order baru"),
            ) {
                self.order_form = Some(OrderForm::default());
            }
            return;
        }

        // Satu callout fokus: order paling mendesak dari data nyata.
        let mut queue: Vec<Order> = self
            .data
            .orders
            .iter()
            .filter(|o| urgency_key(o, deadline_in_days(&o.deadline)).is_some())
            .cloned()
            .collect();
        queue.sort_by_key(|o| urgency_key(o, deadline_in_days(&o.deadline)));
        let mut open: Option<Order> = None;
        if let Some(hero) = queue.first().cloned() {
            let client = self.data.client_name(hero.client_id);
            let diff = deadline_in_days(&hero.deadline);
            let when = match diff {
                Some(x) if x < 0 => format!("deadline lewat {} hari", -x),
                Some(0) => "deadline hari ini".to_string(),
                Some(1) => "deadline besok".to_string(),
                Some(x) => format!("deadline {x} hari lagi"),
                None => "belum ada deadline".to_string(),
            };
            let resp = block_callout(ui, "💡", CALLOUT_BG, |ui| {
                ui.horizontal(|ui| {
                    ui.label(sb("Fokus hari ini:", 15.0, TEXT));
                    ui.label(tx(truncate_end(&hero.title, 52), 15.0, TEXT));
                });
                ui.add_space(3.0);
                ui.horizontal(|ui| {
                    ui.label(tx(format!("{client} · {when}"), 13.0, MUTED));
                    status_tag(ui, &hero.status);
                    if hero.outstanding() > 0 {
                        tag_pastel(ui, &format!("sisa {}", fmt_compact(hero.outstanding())), payment_tone(payment_status(hero.value, hero.paid)));
                    }
                });
            });
            let resp = ui.interact(resp.rect, egui::Id::new("home-focus"), egui::Sense::click());
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                open = Some(hero);
            }
            ui.add_space(12.0);
        }

        // Quick links teks (padanan synced block), bukan tombol kartu.
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if ghost_button(ui, "Order aktif") {
                self.page = Page::Orders;
                self.order_view = OrderView::Board;
                self.order_filter = "Aktif".into();
            }
            ui.label(tx("·", 13.0, FAINT));
            if ghost_button(ui, "Menunggu pembayaran") {
                self.page = Page::Orders;
                self.order_view = OrderView::Table;
                self.order_filter = "Semua".into();
            }
            ui.label(tx("·", 13.0, FAINT));
            if ghost_button(ui, "Kalender") {
                self.page = Page::Orders;
                self.order_view = OrderView::Calendar;
            }
            ui.label(tx("·", 13.0, FAINT));
            if ghost_button(ui, "Arsip") {
                self.page = Page::Orders;
                self.order_view = OrderView::Table;
                self.order_filter = "Selesai".into();
            }
        });

        block_divider(ui);

        // Kolom blok: kiri deadline tergrup waktu, kanan pembayaran + aktif.
        let gap = 48.0;
        let left_w = (doc_w - gap) * 0.55;
        let right_w = (doc_w - gap) * 0.45;
        let mut act_open: Option<Order> = None;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.vertical(|ui| {
                ui.set_width(left_w);
                ui.label(jkb("Deadline dekat", 19.0, TEXT));
                ui.add_space(8.0);
                let groups: [(&str, Vec<Order>); 3] = [
                    ("Terlambat", self.data.orders.iter().filter(|o| o.is_active() && deadline_in_days(&o.deadline).map(|x| x < 0).unwrap_or(false)).cloned().collect()),
                    ("Hari ini", self.data.orders.iter().filter(|o| o.is_active() && deadline_in_days(&o.deadline) == Some(0)).cloned().collect()),
                    ("Minggu ini", self.data.orders.iter().filter(|o| o.is_active() && deadline_in_days(&o.deadline).map(|x| (1..=7).contains(&x)).unwrap_or(false)).cloned().collect()),
                ];
                let mut any = false;
                for (label, mut orders) in groups {
                    if orders.is_empty() {
                        continue;
                    }
                    any = true;
                    orders.sort_by_key(|o| deadline_in_days(&o.deadline).unwrap_or(i64::MAX));
                    ui.horizontal(|ui| {
                        ui.label(sb(format!("▾ {label}"), 14.0, TEXT));
                        ui.label(tx(orders.len().to_string(), 12.5, FAINT));
                    });
                    ui.add_space(3.0);
                    for o in orders.iter().take(5) {
                        if self.home_order_row(ui, o, true) {
                            act_open = Some(o.clone());
                        }
                    }
                    ui.add_space(10.0);
                }
                if !any {
                    ui.label(tx("Tidak ada deadline minggu ini.", 14.0, MUTED));
                    ui.add_space(8.0);
                }
                // Nanti: toggle tertutup default.
                let later: Vec<Order> = self
                    .data
                    .orders
                    .iter()
                    .filter(|o| o.is_active() && deadline_in_days(&o.deadline).map(|x| x > 7).unwrap_or(true))
                    .cloned()
                    .collect();
                if !later.is_empty() {
                    let key = "home-nanti".to_string();
                    let is_open = self.open_toggles.contains(&key);
                    if ghost_button(ui, &format!("{} Nanti ({})", if is_open { "▾" } else { "▸" }, later.len())) {
                        if is_open {
                            self.open_toggles.remove(&key);
                        } else {
                            self.open_toggles.insert(key);
                        }
                    }
                    if is_open {
                        for o in later.iter().take(8) {
                            if self.home_order_row(ui, o, true) {
                                act_open = Some(o.clone());
                            }
                        }
                    }
                }
            });
            ui.vertical(|ui| {
                ui.set_width(right_w);
                ui.label(jkb("Menunggu pembayaran", 19.0, TEXT));
                ui.add_space(8.0);
                let mut waiting: Vec<Order> = self
                    .data
                    .orders
                    .iter()
                    .filter(|o| o.status != "Batal" && o.outstanding() > 0)
                    .cloned()
                    .collect();
                waiting.sort_by_key(|o| -o.outstanding());
                if waiting.is_empty() {
                    ui.label(tx("Semua order lunas.", 14.0, MUTED));
                }
                for o in waiting.iter().take(5) {
                    if self.home_order_row(ui, o, false) {
                        act_open = Some(o.clone());
                    }
                }
                block_divider(ui);
                ui.label(jkb("Order aktif", 19.0, TEXT));
                ui.add_space(8.0);
                let running: Vec<Order> = queue.iter().filter(|o| o.is_active()).take(5).cloned().collect();
                if running.is_empty() {
                    ui.label(tx("Tidak ada order aktif.", 14.0, MUTED));
                }
                for o in &running {
                    if self.home_order_row(ui, o, true) {
                        act_open = Some(o.clone());
                    }
                }
            });
        });
        if open.is_none() {
            open = act_open;
        }

        block_divider(ui);
        // Kolom blok bawah: Aset + Template cepat (fitur nyata yang ada).
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.vertical(|ui| {
                ui.set_width(left_w);
                ui.label(jkb("Aset", 19.0, TEXT));
                ui.add_space(8.0);
                for (icon, label, meta) in [
                    ("📁", "Folder project".to_string(), format!("{} folder", self.projects.len())),
                    ("🎬", "Video faceless".to_string(), format!("{} MP4", self.videos.len())),
                    ("🖼️", "Microstock".to_string(), format!("{} file siap upload", self.microstock.0)),
                ] {
                    let resp = egui::Frame::none()
                        .rounding(6.0)
                        .inner_margin(egui::Margin::symmetric(6.0, 5.0))
                        .show(ui, |ui| {
                            ui.horizontal_centered(|ui| {
                                page_icon(ui, icon, 15.0);
                                ui.label(tx(label, 14.0, TEXT));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.label(tx(meta, 13.0, MUTED));
                                });
                            });
                        })
                        .response
                        .interact(egui::Sense::click())
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    if resp.hovered() {
                        ui.painter().rect_filled(resp.rect, 6.0, HOVER);
                    }
                    if resp.clicked() {
                        self.page = Page::Assets;
                    }
                }
            });
            ui.vertical(|ui| {
                ui.set_width(right_w);
                ui.label(jkb("Template cepat", 19.0, TEXT));
                ui.add_space(8.0);
                let templates = self.cfg.templates.clone();
                if templates.is_empty() {
                    ui.label(tx("Belum ada template di config.", 14.0, MUTED));
                }
                for t in templates.iter().take(4) {
                    let resp = egui::Frame::none()
                        .rounding(6.0)
                        .inner_margin(egui::Margin::symmetric(6.0, 5.0))
                        .show(ui, |ui| {
                            ui.horizontal_centered(|ui| {
                                page_icon(ui, "📄", 15.0);
                                ui.label(tx(truncate_end(&t.name, 30), 14.0, TEXT));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.label(tx("klik untuk salin", 12.5, FAINT));
                                });
                            });
                        })
                        .response
                        .interact(egui::Sense::click())
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    if resp.hovered() {
                        ui.painter().rect_filled(resp.rect, 6.0, HOVER);
                    }
                    if resp.clicked() {
                        ui.ctx().copy_text(t.text.clone());
                        self.status = format!("Template \"{}\" tersalin.", t.name);
                    }
                }
            });
        });

        block_divider(ui);
        // Selesai & arsip: toggle tertutup default.
        let done: Vec<Order> = self.data.orders.iter().filter(|o| o.status == "Selesai").cloned().collect();
        let key = "home-arsip".to_string();
        let is_open = self.open_toggles.contains(&key);
        if ghost_button(ui, &format!("{} Selesai & arsip ({})", if is_open { "▾" } else { "▸" }, done.len())) {
            if is_open {
                self.open_toggles.remove(&key);
            } else {
                self.open_toggles.insert(key);
            }
        }
        if is_open {
            if done.is_empty() {
                ui.label(tx("Belum ada order selesai.", 14.0, MUTED));
            }
            for o in done.iter().take(8) {
                if self.home_order_row(ui, o, true) {
                    open = Some(o.clone());
                }
            }
        }
        ui.add_space(24.0);
        if let Some(o) = open {
            self.open_detail(&o);
        }
    }

    /// Baris linked-database Home: judul + meta abu + tag kecil, klik buka.
    /// `by_deadline` true = meta klien·deadline+status; false = sisa+bayar.
    fn home_order_row(&mut self, ui: &mut egui::Ui, o: &Order, by_deadline: bool) -> bool {
        let client = self.data.client_name(o.client_id);
        let id = format!("home-row-{}-{}", o.id, by_deadline);
        let alpha = self.hover_alpha(ui, &id);
        let resp = egui::Frame::none()
            .fill(blend(SURFACE, HOVER, alpha))
            .rounding(6.0)
            .inner_margin(egui::Margin::symmetric(6.0, 5.0))
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    page_icon(ui, service_icon(&o.service), 14.0);
                    ui.add(egui::Label::new(tx(truncate_end(&o.title, 34), 14.0, TEXT)).truncate());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if by_deadline {
                            status_tag(ui, &o.status);
                            let diff = deadline_in_days(&o.deadline);
                            let (label, color) = match diff {
                                Some(x) if x < 0 => (fmt_date_short(&o.deadline), DANGER),
                                Some(0) => ("hari ini".to_string(), DANGER),
                                Some(1) => ("besok".to_string(), MUTED),
                                _ if !o.deadline.is_empty() => (fmt_date_short(&o.deadline), MUTED),
                                _ => ("—".to_string(), FAINT),
                            };
                            ui.label(tx(format!("{client} · {label}"), 13.0, color));
                        } else {
                            tag_pastel(ui, payment_status(o.value, o.paid), payment_tone(payment_status(o.value, o.paid)));
                            ui.label(tx(format!("sisa {}", fmt_compact(o.outstanding())), 13.0, MUTED));
                        }
                    });
                });
            })
            .response
            .interact(egui::Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        self.track_hover(&id, &resp);
        resp.clicked()
    }

    /// Kartu order Board/Gallery: putih, border hairline, tanpa cover,
    /// tanpa shadow diam. Judul + klien abu + deadline + tag pastel kecil.
    fn order_card(&mut self, ui: &mut egui::Ui, o: &Order, sense: egui::Sense) -> egui::Response {
        let client = self.data.client_name(o.client_id);
        let width = ui.available_width();
        let (done, total) = checklist_progress(&o.notes);
        let has_meta = total > 0 || o.outstanding() > 0;
        let title_lines = if o.title.chars().count() > 34 { 2 } else { 1 };
        let height = 78.0 + (title_lines - 1) as f32 * 19.0 + if has_meta { 19.0 } else { 0.0 };
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, height), sense);
        let painter = ui.painter();
        painter.rect_filled(rect, 8.0, if resp.hovered() { egui::Color32::from_rgb(251, 251, 250) } else { SURFACE });
        painter.rect_stroke(rect, 8.0, egui::Stroke::new(1.0_f32, HAIRLINE));
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(egui::Rect::from_min_max(
                    egui::pos2(rect.left() + 12.0, rect.top() + 10.0),
                    egui::pos2(rect.right() - 12.0, rect.bottom() - 8.0),
                ))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        child.spacing_mut().item_spacing.y = 3.0;
        child.add(egui::Label::new(sb(truncate_end(&o.title, 64), 14.5, TEXT)).wrap());
        child.add(egui::Label::new(tx(truncate_end(&client, 30), 13.0, MUTED)).truncate());
        child.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            match deadline_in_days(&o.deadline) {
                Some(x) if x < 0 => {
                    ui.label(sb(format!("{} · terlambat", fmt_date_short(&o.deadline)), 13.0, DANGER));
                }
                Some(0) => {
                    ui.label(sb("hari ini", 13.0, DANGER));
                }
                Some(1) => {
                    ui.label(tx("besok", 13.0, MUTED));
                }
                _ if !o.deadline.is_empty() => {
                    ui.label(tx(fmt_date_short(&o.deadline), 13.0, MUTED));
                }
                _ => {
                    ui.label(tx("tanpa deadline", 13.0, FAINT));
                }
            }
            tag_pastel(ui, service_short(&o.service), service_tone(&o.service));
            if o.value > 0 {
                tag_pastel(ui, payment_status(o.value, o.paid), payment_tone(payment_status(o.value, o.paid)));
            }
        });
        if has_meta {
            let mut parts = Vec::new();
            if total > 0 {
                parts.push(format!("{done}/{total} langkah"));
            }
            if o.outstanding() > 0 {
                parts.push(format!("sisa {}", fmt_compact(o.outstanding())));
            }
            child.label(tx(parts.join(" · "), 12.5, FAINT));
        }
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    }

    fn gallery_grid(&mut self, ui: &mut egui::Ui, orders: &[Order], cols: usize) {
        let gap = 12.0;
        let total = ui.available_width();
        let col_w = (total - gap * (cols - 1) as f32) / cols as f32;
        let mut open: Option<Order> = None;
        for chunk in orders.chunks(cols) {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for o in chunk {
                    ui.vertical(|ui| {
                        ui.set_width(col_w);
                        let resp = self.order_card(ui, o, egui::Sense::click());
                        if resp.clicked() {
                            open = Some(o.clone());
                        }
                    });
                }
            });
            ui.add_space(gap);
        }
        if let Some(o) = open {
            self.open_detail(&o);
        }
    }
}

impl App {
    // ---------- Database Order: Board / Table / Calendar / Gallery ----------

    fn ui_orders(&mut self, ui: &mut egui::Ui) {
        let total_orders = self.data.orders.len();
        if self.page_header(
            ui,
            "🌤️ Reyy Works / Order aktif",
            "🗂️",
            "Order aktif",
            &format!("{total_orders} order · diurutkan deadline terdekat"),
            Some("+ Order"),
        ) {
            self.order_form = Some(OrderForm::default());
        }
        // Satu toolbar database: tab view kiri, filter/search kanan.
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for view in [OrderView::Board, OrderView::Table, OrderView::Calendar, OrderView::Gallery] {
                let active = self.order_view == view;
                let icon = match view {
                    OrderView::Board => "▦",
                    OrderView::Table => "☰",
                    OrderView::Calendar => "📅",
                    OrderView::Gallery => "🖼️",
                };
                let btn = egui::Button::new(if active {
                    sb(format!("{icon} {}", view.label()), 14.0, TEXT)
                } else {
                    tx(format!("{icon} {}", view.label()), 14.0, MUTED)
                })
                .fill(if active { GROUPED } else { egui::Color32::TRANSPARENT })
                .stroke(egui::Stroke::NONE)
                .rounding(6.0)
                .min_size(egui::vec2(0.0, 30.0));
                if ui.add(btn).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    self.order_view = view;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let mut q = self.order_search.clone();
                if search_box(ui, &mut q, "Cari judul / klien…", 150.0) {
                    self.order_search = q;
                }
                // Filter sebagai menu teks, bukan deretan pill status.
                let filter_label = format!("Filter: {} ⌄", self.order_filter);
                ui.menu_button(tx(filter_label, 13.5, MUTED), |ui| {
                    for f in ["Semua", "Aktif", "Selesai"] {
                        if ui.selectable_label(self.order_filter == f, f).clicked() {
                            self.order_filter = f.to_string();
                            ui.close_menu();
                        }
                    }
                    ui.separator();
                    for status in STATUSES {
                        let n = self.data.orders.iter().filter(|o| o.status == status).count();
                        if status == "Batal" && n == 0 {
                            continue;
                        }
                        if ui.selectable_label(self.order_filter == status, format!("{status} ({n})")).clicked() {
                            self.order_filter = status.to_string();
                            ui.close_menu();
                        }
                    }
                });
            });
        });
        ui.add_space(6.0);
        row_separator(ui, 0.0);
        ui.add_space(16.0);

        if self.data.orders.is_empty() {
            if empty_state(
                ui,
                "Belum ada order",
                "Buat order pertama: judul, klien, layanan, status, deadline, nilai. Ia muncul di Board, Table, Calendar, dan Gallery sekaligus.",
                Some("+ Order baru"),
            ) {
                self.order_form = Some(OrderForm::default());
            }
            return;
        }
        let orders = self.filtered_orders();
        if orders.is_empty() && self.order_view != OrderView::Board {
            if empty_state(ui, "Tidak ada hasil", "Tidak ada order yang cocok dengan pencarian/filter ini.", Some("Reset pencarian & filter")) {
                self.order_search.clear();
                self.order_filter = "Semua".into();
            }
            return;
        }
        match self.order_view {
            OrderView::Board => self.ui_board(ui, &orders),
            OrderView::Table => self.ui_table(ui, &orders),
            OrderView::Calendar => self.ui_calendar(ui, &orders),
            OrderView::Gallery => self.gallery_grid(ui, &orders, 3),
        }
        ui.add_space(24.0);
    }

    fn ui_board(&mut self, ui: &mut egui::Ui, orders: &[Order]) {
        let has_batal = orders.iter().any(|o| o.status == "Batal");
        let cols = board_columns(has_batal);
        let gap = 16.0;
        let total = ui.available_width();
        let col_w = (total - gap * (cols.len() - 1) as f32) / cols.len() as f32;
        let pointer = ui.ctx().input(|i| i.pointer.interact_pos());
        let mut new_cols: Vec<(String, egui::Rect)> = Vec::new();
        let mut open: Option<Order> = None;
        let mut new_in_status: Option<String> = None;
        let mut drop: Option<(u64, String)> = None;

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for status in &cols {
                let in_col: Vec<&Order> = orders.iter().filter(|o| o.status == *status).collect();
                let is_drop_target = self.drag_order.is_some()
                    && pointer
                        .map(|p| {
                            self.board_cols
                                .iter()
                                .find(|(s, _)| s == status)
                                .map(|(_, r)| r.contains(p))
                                .unwrap_or(false)
                        })
                        .unwrap_or(false);
                let frame = egui::Frame::none()
                    .fill(if is_drop_target { egui::Color32::from_rgb(251, 251, 250) } else { egui::Color32::TRANSPARENT })
                    .rounding(8.0)
                    .inner_margin(egui::Margin::symmetric(6.0, 6.0))
                    .show(ui, |ui| {
                        ui.set_width(col_w - 12.0);
                        ui.set_min_height(280.0);
                        ui.horizontal_centered(|ui| {
                            status_tag(ui, status);
                            ui.label(tx(in_col.len().to_string(), 12.5, FAINT));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ghost_button(ui, "+") {
                                    new_in_status = Some(status.to_string());
                                }
                            });
                        });
                        ui.add_space(12.0);
                        for o in &in_col {
                            if self.drag_order == Some(o.id) {
                                // Tempat kosong dashed saat kartu diseret.
                                let (rect, _) = ui.allocate_exact_size(
                                    egui::vec2(ui.available_width(), 92.0),
                                    egui::Sense::hover(),
                                );
                                ui.painter().rect_filled(rect, 8.0, HOVER);
                            } else {
                                let resp = self.order_card(ui, o, egui::Sense::click_and_drag());
                                if resp.drag_started() {
                                    self.drag_order = Some(o.id);
                                }
                                if resp.clicked() {
                                    open = Some((*o).clone());
                                }
                            }
                            ui.add_space(8.0);
                        }
                        if ghost_button(ui, "+ Baru") {
                            new_in_status = Some(status.to_string());
                        }
                        if in_col.is_empty() {
                            ui.label(tx("Seret kartu ke sini, atau + Baru.", 12.0, FAINT));
                        }
                    });
                new_cols.push((status.to_string(), frame.response.rect));
            }
        });
        self.board_cols = new_cols;

        // Kartu melayang mengikuti pointer saat drag; lepas = pindah status.
        if let Some(drag_id) = self.drag_order {
            if let Some(o) = self.data.orders.iter().find(|o| o.id == drag_id).cloned() {
                if let Some(pos) = pointer {
                    egui::Area::new(egui::Id::new("drag-card"))
                        .fixed_pos(pos - egui::vec2(col_w / 2.0, 30.0))
                        .order(egui::Order::Foreground)
                        .interactable(false)
                        .show(ui.ctx(), |ui| {
                            ui.set_width(col_w - 12.0);
                            self.order_card(ui, &o, egui::Sense::hover());
                        });
                }
            }
            let released = ui.ctx().input(|i| i.pointer.any_released());
            if released {
                if let Some(pos) = pointer {
                    if let Some(target) = drop_status(&self.board_cols, pos) {
                        drop = Some((drag_id, target));
                    }
                }
                self.drag_order = None;
            } else {
                ui.ctx().request_repaint();
            }
        }
        if let Some((id, target)) = drop {
            if let Some(o) = self.data.orders.iter_mut().find(|o| o.id == id) {
                if o.status != target {
                    o.status = target.clone();
                    self.persist(&format!("Order dipindah ke {target}."));
                }
            }
        }
        if let Some(status) = new_in_status {
            self.order_form = Some(OrderForm { status, ..Default::default() });
        }
        if let Some(o) = open {
            if self.drag_order.is_none() {
                self.open_detail(&o);
            }
        }
    }

    fn ui_table(&mut self, ui: &mut egui::Ui, orders: &[Order]) {
        // Tabel menempel di halaman: hairline horizontal saja, tanpa kotak.
        let total = ui.available_width();
        let w_status = 104.0;
        let w_deadline = 110.0;
        let w_client = 130.0;
        let w_value = 104.0;
        let w_sisa = 104.0;
        let w_act = 96.0;
        let w_title = (total - w_status - w_deadline - w_client - w_value - w_sisa - w_act - 12.0).max(150.0);
        let mut open: Option<Order> = None;
        let mut delete: Option<u64> = None;
        let mut edit: Option<Order> = None;
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (label, w) in [
                ("Judul", w_title),
                ("Status", w_status),
                ("Deadline", w_deadline),
                ("Klien", w_client),
                ("Nilai", w_value),
                ("Sisa", w_sisa),
                ("", w_act),
            ] {
                ui.allocate_ui_with_layout(
                    egui::vec2(w, 24.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.label(tx(label, 12.5, MUTED));
                    },
                );
            }
        });
        row_separator(ui, 0.0);
        for o in orders {
            let client = self.data.client_name(o.client_id);
            let id = format!("row-{}", o.id);
            let alpha = self.hover_alpha(ui, &id);
            let mut row_edit = false;
            let mut row_delete = false;
            let resp = egui::Frame::none()
                .fill(blend(SURFACE, HOVER, alpha))
                .rounding(6.0)
                .inner_margin(egui::Margin::symmetric(6.0, 4.0))
                .show(ui, |ui| {
                    ui.horizontal_centered(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.allocate_ui_with_layout(
                            egui::vec2(w_title, 34.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                page_icon(ui, service_icon(&o.service), 15.0);
                                ui.add_space(6.0);
                                ui.add(egui::Label::new(tx(truncate_end(&o.title, 40), 14.0, TEXT)).truncate());
                            },
                        );
                        ui.allocate_ui_with_layout(
                            egui::vec2(w_status, 34.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| status_tag(ui, &o.status),
                        );
                        ui.allocate_ui_with_layout(
                            egui::vec2(w_deadline, 34.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| match deadline_in_days(&o.deadline) {
                                Some(x) if x <= 0 => {
                                    ui.label(sb(
                                        if x == 0 { "hari ini".to_string() } else { format!("lewat {} hari", -x) },
                                        13.5,
                                        DANGER,
                                    ));
                                }
                                _ if !o.deadline.is_empty() => {
                                    ui.label(tx(fmt_date_id(&o.deadline), 13.5, TEXT));
                                }
                                _ => {
                                    ui.label(tx("Kosong", 13.5, FAINT));
                                }
                            },
                        );
                        ui.allocate_ui_with_layout(
                            egui::vec2(w_client, 34.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.add(egui::Label::new(tx(truncate_end(&client, 18), 13.5, TEXT)).truncate());
                            },
                        );
                        ui.allocate_ui_with_layout(
                            egui::vec2(w_value, 34.0),
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                if o.value > 0 {
                                    ui.label(tx(fmt_rupiah(o.value), 13.5, TEXT));
                                } else {
                                    ui.label(tx("Kosong", 13.5, FAINT));
                                }
                            },
                        );
                        ui.allocate_ui_with_layout(
                            egui::vec2(w_sisa, 34.0),
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                if o.outstanding() > 0 {
                                    ui.label(tx(fmt_rupiah(o.outstanding()), 13.5, TEXT));
                                } else if o.value > 0 {
                                    tag_pastel(ui, "Lunas", payment_tone("Lunas"));
                                } else {
                                    ui.label(tx("—", 13.5, FAINT));
                                }
                            },
                        );
                        // Aksi hanya saat hover baris (ala OPEN/••• Notion).
                        ui.allocate_ui_with_layout(
                            egui::vec2(w_act, 34.0),
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                if alpha > 0.05 {
                                    row_delete = danger_text_button(ui, "Hapus");
                                    row_edit = ghost_button(ui, "Edit");
                                }
                            },
                        );
                    });
                })
                .response
                .interact(egui::Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            self.track_hover(&id, &resp);
            row_separator(ui, 0.0);
            if row_delete {
                delete = Some(o.id);
            } else if row_edit {
                edit = Some(o.clone());
            } else if resp.clicked() {
                open = Some(o.clone());
            }
        }
        let total_value: i64 = orders.iter().filter(|o| o.status != "Batal").map(|o| o.value).sum();
        let total_sisa: i64 = orders.iter().filter(|o| o.status != "Batal").map(|o| o.outstanding()).sum();
        ui.add_space(12.0);
        ui.label(tx(
            format!(
                "{} order · total {} · sisa {}",
                orders.len(),
                fmt_rupiah(total_value),
                fmt_rupiah(total_sisa)
            ),
            13.0,
            MUTED,
        ));
        if let Some(id) = delete {
            self.confirm = Some(Confirm::DeleteOrder(id));
        } else if let Some(o) = edit {
            self.order_form = Some(OrderForm::for_order(&o));
        } else if let Some(o) = open {
            self.open_detail(&o);
        }
    }

    fn ui_calendar(&mut self, ui: &mut egui::Ui, orders: &[Order]) {
        ui.horizontal_centered(|ui| {
            ui.label(jkb(
                format!("{} {}", MONTH_NAMES[(self.cal_month - 1) as usize], self.cal_year),
                19.0,
                TEXT,
            ));
            ui.add_space(10.0);
            if ghost_button(ui, "‹") {
                if self.cal_month == 1 {
                    self.cal_month = 12;
                    self.cal_year -= 1;
                } else {
                    self.cal_month -= 1;
                }
            }
            if ghost_button(ui, "Hari ini") {
                let (y, m, _) = today_ymd();
                self.cal_year = y;
                self.cal_month = m;
            }
            if ghost_button(ui, "›") {
                if self.cal_month == 12 {
                    self.cal_month = 1;
                    self.cal_year += 1;
                } else {
                    self.cal_month += 1;
                }
            }
        });
        ui.add_space(12.0);
        let start = calendar_grid_start(self.cal_year, self.cal_month);
        let today = today_days();
        let cell_w = ui.available_width() / 7.0;
        let mut open: Option<Order> = None;
        // Grid hairline menyatu: garis tipis, sel putih polos.
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for wd in ["Sen", "Sel", "Rab", "Kam", "Jum", "Sab", "Min"] {
                ui.allocate_ui_with_layout(
                    egui::vec2(cell_w, 22.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.add_space(8.0);
                        ui.label(tx(wd, 12.5, MUTED));
                    },
                );
            }
        });
        row_separator(ui, 0.0);
        for week in 0..6 {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                for dow in 0..7 {
                    let day = start + (week * 7 + dow) as i64;
                    let (_, month, dom) = civil_from_days(day);
                    let in_month = month == self.cal_month;
                    let day_orders: Vec<&Order> = orders
                        .iter()
                        .filter(|o| {
                            parse_date(&o.deadline)
                                .map(|(y, m, d)| days_from_civil(y, m, d) == day)
                                .unwrap_or(false)
                        })
                        .collect();
                    ui.allocate_ui_with_layout(
                        egui::vec2(cell_w, 96.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            let cell_rect = ui.max_rect();
                            // Garis kanan + bawah saja: grid menyatu.
                            ui.painter().line_segment(
                                [cell_rect.right_top(), cell_rect.right_bottom()],
                                egui::Stroke::new(1.0_f32, HAIRLINE),
                            );
                            ui.painter().line_segment(
                                [cell_rect.left_bottom(), cell_rect.right_bottom()],
                                egui::Stroke::new(1.0_f32, HAIRLINE),
                            );
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.add_space(8.0);
                                if day == today {
                                    let (r, _) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::hover());
                                    ui.painter().circle_filled(r.center(), 11.0, DANGER);
                                    ui.painter().text(
                                        r.center(),
                                        egui::Align2::CENTER_CENTER,
                                        dom.to_string(),
                                        font(12.0, "semibold"),
                                        SURFACE,
                                    );
                                } else {
                                    ui.label(tx(
                                        dom.to_string(),
                                        12.5,
                                        if in_month { MUTED } else { FAINT },
                                    ));
                                }
                            });
                            ui.add_space(4.0);
                            for o in day_orders.iter().take(3) {
                                ui.horizontal(|ui| {
                                    ui.add_space(6.0);
                                    let (fill, ink) = status_colors(&o.status);
                                    let resp = egui::Frame::none()
                                        .fill(fill)
                                        .rounding(4.0)
                                        .inner_margin(egui::Margin::symmetric(6.0, 2.0))
                                        .show(ui, |ui| {
                                            ui.set_max_width(cell_w - 18.0);
                                            ui.add(
                                                egui::Label::new(tx(truncate_end(&o.title, 20), 12.0, ink)).truncate(),
                                            );
                                        })
                                        .response
                                        .interact(egui::Sense::click())
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .on_hover_text(&o.title);
                                    if resp.clicked() {
                                        open = Some((*o).clone());
                                    }
                                });
                                ui.add_space(3.0);
                            }
                            if day_orders.len() > 3 {
                                ui.horizontal(|ui| {
                                    ui.add_space(8.0);
                                    ui.label(tx(format!("+{} lagi", day_orders.len() - 3), 11.5, FAINT));
                                });
                            }
                        },
                    );
                }
            });
        }
        // Tanpa deadline: linked list kecil yang bisa diklik.
        let no_deadline: Vec<Order> = orders.iter().filter(|o| o.deadline.is_empty()).cloned().collect();
        if !no_deadline.is_empty() {
            ui.add_space(18.0);
            ui.label(jkb("Tanpa deadline", 16.0, TEXT));
            ui.add_space(6.0);
            for o in &no_deadline {
                if self.home_order_row(ui, o, true) {
                    open = Some(o.clone());
                }
            }
        }
        if let Some(o) = open {
            self.open_detail(&o);
        }
    }

    // ---------- Halaman detail order ala Notion page ----------

    fn ui_detail(&mut self, ui: &mut egui::Ui) {
        let Some(mut form) = self.detail.clone() else { return };
        let Some(order_id) = form.id else {
            self.detail = None;
            return;
        };
        if !self.data.orders.iter().any(|o| o.id == order_id) {
            self.detail = None;
            return;
        }
        let clients = self.data.clients.clone();
        let client_name = self.data.client_name(form.client_id);
        let others: Vec<Order> = self
            .data
            .orders
            .iter()
            .filter(|o| o.id != order_id && form.client_id.is_some() && o.client_id == form.client_id)
            .cloned()
            .collect();
        let mut back = false;
        let mut save = false;
        let mut delete = false;
        let mut open_folder = false;
        let mut open_other: Option<Order> = None;

        let width = ui.available_width();
        let content_w = width.min(860.0 + 128.0);
        let left_pad = if width > 1100.0 { 64.0 } else { 40.0 };
        ui.horizontal_top(|ui| {
            ui.add_space(left_pad);
            ui.vertical(|ui| {
                ui.set_width((content_w - left_pad).min(860.0));
                // Breadcrumb + aksi kecil kanan (bukan hero/cover).
                ui.add_space(12.0);
                ui.horizontal_centered(|ui| {
                    if ghost_button(ui, "← Order aktif") {
                        back = true;
                    }
                    ui.label(tx(format!("/ {}", truncate_end(&form.title, 40)), 13.0, MUTED));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.menu_button(tx("•••", 15.0, MUTED), |ui| {
                            if ui.button("Hapus order").clicked() {
                                delete = true;
                                ui.close_menu();
                            }
                        });
                        if primary_button(ui, "Simpan") {
                            save = true;
                        }
                    });
                });
                ui.add_space(26.0);
                page_icon(ui, service_icon(&form.service), 42.0);
                ui.add_space(10.0);
                ui.add(
                    egui::TextEdit::singleline(&mut form.title)
                        .font(font(34.0, "jakarta-b"))
                        .frame(false)
                        .desired_width(f32::INFINITY)
                        .hint_text("Judul order"),
                );
                ui.add_space(14.0);

                // Properti abu label kiri / nilai kanan, kontrol frameless.
                property_row(ui, "◉", "Status", &mut |ui| {
                    let (fill, ink) = status_colors(&form.status);
                    egui::menu::menu_custom_button(
                        ui,
                        egui::Button::new(tx(format!("{}  ⌄", form.status), 13.0, ink))
                            .fill(fill)
                            .stroke(egui::Stroke::NONE)
                            .rounding(4.0)
                            .min_size(egui::vec2(0.0, 26.0)),
                        |ui| {
                        for st in STATUSES {
                            if ui.selectable_label(form.status == st, st).clicked() {
                                form.status = st.to_string();
                                ui.close_menu();
                            }
                        }
                    });
                });
                property_row(ui, "○", "Klien", &mut |ui| {
                    let current = clients
                        .iter()
                        .find(|c| Some(c.id) == form.client_id)
                        .map(|c| c.name.clone())
                        .unwrap_or_else(|| "Kosong".into());
                    egui::menu::menu_custom_button(
                        ui,
                        egui::Button::new(tx(format!("{current}  ⌄"), 14.0, TEXT)).frame(false),
                        |ui| {
                        if ui.selectable_label(form.client_id.is_none(), "— tanpa klien —").clicked() {
                            form.client_id = None;
                            ui.close_menu();
                        }
                        for c in &clients {
                            if ui.selectable_label(form.client_id == Some(c.id), &c.name).clicked() {
                                form.client_id = Some(c.id);
                                ui.close_menu();
                            }
                        }
                    });
                    let _ = &client_name;
                });
                property_row(ui, "▦", "Deadline", &mut |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut form.deadline)
                            .hint_text("Kosong · YYYY-MM-DD")
                            .frame(false)
                            .desired_width(150.0),
                    );
                    for (label, offset) in [("hari ini", 0), ("besok", 1), ("+7 hari", 7)] {
                        if ghost_button(ui, label) {
                            let (yy, mm, dd) = civil_from_days(today_days() + offset);
                            form.deadline = fmt_ymd(yy, mm, dd);
                        }
                    }
                    if let Some((label, tone)) = deadline_label(&form.deadline) {
                        ui.label(tx(
                            label,
                            13.0,
                            match tone {
                                DeadlineTone::Overdue | DeadlineTone::Soon => DANGER,
                                DeadlineTone::Normal => MUTED,
                            },
                        ));
                    }
                });
                if !valid_date(&form.deadline) {
                    ui.horizontal(|ui| {
                        ui.add_space(150.0);
                        ui.label(tx("Format tanggal belum benar, contoh: 2026-12-31", 12.5, DANGER));
                    });
                    ui.add_space(4.0);
                }
                property_row(ui, "◇", "Layanan", &mut |ui| {
                    let (fill, ink) = service_tone(&form.service);
                    egui::menu::menu_custom_button(
                        ui,
                        egui::Button::new(tx(format!("{}  ⌄", form.service), 13.0, ink))
                            .fill(fill)
                            .stroke(egui::Stroke::NONE)
                            .rounding(4.0)
                            .min_size(egui::vec2(0.0, 26.0)),
                        |ui| {
                        for sv in SERVICES {
                            if ui.selectable_label(form.service == sv, sv).clicked() {
                                form.service = sv.to_string();
                                ui.close_menu();
                            }
                        }
                    });
                });
                property_row(ui, "#", "Nilai", &mut |ui| {
                    ui.label(tx("Rp", 14.0, MUTED));
                    ui.add(
                        egui::TextEdit::singleline(&mut form.value)
                            .hint_text("0")
                            .frame(false)
                            .desired_width(110.0),
                    );
                    ui.label(tx("· terbayar Rp", 14.0, MUTED));
                    ui.add(
                        egui::TextEdit::singleline(&mut form.paid)
                            .hint_text("0")
                            .frame(false)
                            .desired_width(110.0),
                    );
                    let (v, p) = (parse_rupiah(&form.value), parse_rupiah(&form.paid));
                    if v > 0 {
                        ui.label(tx(format!("· sisa {}", fmt_rupiah((v - p).max(0))), 13.5, MUTED));
                        tag_pastel(ui, payment_status(v, p), payment_tone(payment_status(v, p)));
                    }
                });
                property_row(ui, "▤", "Folder", &mut |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut form.folder)
                            .hint_text("Kosong")
                            .frame(false)
                            .desired_width(320.0),
                    );
                    if !form.folder.trim().is_empty() && ghost_button(ui, "Buka ↗") {
                        open_folder = true;
                    }
                });

                // Satu callout hanya untuk peringatan nyata.
                let (v, p) = (parse_rupiah(&form.value), parse_rupiah(&form.paid));
                let sisa = (v - p).max(0);
                let diff = deadline_in_days(&form.deadline);
                let overdue = form.status != "Selesai" && form.status != "Batal" && diff.map(|x| x < 0).unwrap_or(false);
                if sisa > 0 || overdue {
                    ui.add_space(14.0);
                    let fill = egui::Color32::from_rgb(251, 243, 219);
                    block_callout(ui, if overdue { "⚠️" } else { "💰" }, fill, |ui| {
                        let mut text = String::new();
                        if overdue {
                            text.push_str(&format!("Deadline lewat {} hari. ", -diff.unwrap_or(0)));
                        }
                        if sisa > 0 {
                            text.push_str(&format!(
                                "Sisa pembayaran {} dari {} ({}).",
                                fmt_rupiah(sisa),
                                fmt_rupiah(v),
                                payment_status(v, p)
                            ));
                        } else {
                            text.push_str("Order ini lunas, tinggal kirim final.");
                        }
                        ui.label(tx(text, 14.5, TEXT));
                    });
                }

                block_divider(ui);

                // Blok catatan dari notes:String (parser, tanpa migrasi).
                ui.horizontal_centered(|ui| {
                    ui.label(jkb("Catatan kerja", 19.0, TEXT));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ghost_button(ui, if self.edit_notes { "Selesai edit" } else { "Edit catatan" }) {
                            self.edit_notes = !self.edit_notes;
                        }
                    });
                });
                ui.add_space(8.0);
                if self.edit_notes {
                    ui.label(tx(
                        "Sintaks blok: ## judul · - [ ] checklist · > quote · --- garis · + Judul toggle",
                        12.5,
                        FAINT,
                    ));
                    ui.add_space(6.0);
                    ui.add(
                        egui::TextEdit::multiline(&mut form.notes)
                            .hint_text("Tulis catatan…")
                            .frame(false)
                            .desired_rows(10)
                            .desired_width(f32::INFINITY),
                    );
                } else if form.notes.trim().is_empty() {
                    if ghost_button(ui, "+ Tulis catatan…") {
                        self.edit_notes = true;
                    }
                } else {
                    let blocks = parse_note_blocks(&form.notes);
                    let mut toggled_line: Option<usize> = None;
                    for block in blocks {
                        match block {
                            NoteBlock::H2(t) => {
                                ui.add_space(14.0);
                                ui.label(jkb(t, 19.0, TEXT));
                                ui.add_space(4.0);
                            }
                            NoteBlock::H3(t) => {
                                ui.add_space(10.0);
                                ui.label(jkb(t, 16.0, TEXT));
                                ui.add_space(3.0);
                            }
                            NoteBlock::Todo { line, done, text } => {
                                ui.horizontal_centered(|ui| {
                                    let mut checked = done;
                                    if ui.checkbox(&mut checked, "").changed() {
                                        toggled_line = Some(line);
                                    }
                                    if done {
                                        ui.label(egui::RichText::new(text).size(15.0).color(FAINT).strikethrough());
                                    } else {
                                        ui.label(tx(text, 15.0, TEXT));
                                    }
                                });
                                ui.add_space(2.0);
                            }
                            NoteBlock::Quote(t) => {
                                ui.horizontal_top(|ui| {
                                    let (r, _) = ui.allocate_exact_size(egui::vec2(3.0, 22.0), egui::Sense::hover());
                                    ui.painter().rect_filled(r, 0.0, TEXT);
                                    ui.add_space(8.0);
                                    ui.label(tx(t, 15.0, TEXT));
                                });
                                ui.add_space(4.0);
                            }
                            NoteBlock::Divider => block_divider(ui),
                            NoteBlock::Toggle { title, body } => {
                                let key = format!("note-toggle-{order_id}-{title}");
                                let is_open = self.open_toggles.contains(&key);
                                if ghost_button(ui, &format!("{} {title}", if is_open { "▾" } else { "▸" })) {
                                    if is_open {
                                        self.open_toggles.remove(&key);
                                    } else {
                                        self.open_toggles.insert(key);
                                    }
                                }
                                if is_open {
                                    ui.horizontal_top(|ui| {
                                        ui.add_space(22.0);
                                        ui.vertical(|ui| {
                                            for line in body {
                                                ui.label(tx(line, 14.5, TEXT));
                                                ui.add_space(2.0);
                                            }
                                        });
                                    });
                                }
                            }
                            NoteBlock::Para(t) => {
                                ui.label(tx(t, 15.0, TEXT));
                                ui.add_space(4.0);
                            }
                        }
                    }
                    if let Some(line) = toggled_line {
                        form.notes = toggle_todo_line(&form.notes, line);
                    }
                    if ghost_button(ui, "+ Tambah langkah") {
                        if !form.notes.ends_with('\n') && !form.notes.is_empty() {
                            form.notes.push('\n');
                        }
                        form.notes.push_str("- [ ] ");
                        self.edit_notes = true;
                    }
                }

                if !others.is_empty() {
                    block_divider(ui);
                    ui.label(jkb(format!("Order lain {client_name}"), 19.0, TEXT));
                    ui.add_space(8.0);
                    for o in &others {
                        if self.home_order_row(ui, o, true) {
                            open_other = Some(o.clone());
                        }
                    }
                }
                ui.add_space(40.0);
            });
        });

        self.detail = Some(form.clone());
        if open_folder {
            open_path(Path::new(form.folder.trim()));
        }
        if let Some(o) = open_other {
            self.open_detail(&o);
        } else if delete {
            self.confirm = Some(Confirm::DeleteOrder(order_id));
        } else if save {
            if form.title.trim().is_empty() {
                self.status = "Judul order wajib diisi.".into();
            } else if !valid_date(&form.deadline) {
                self.status = "Deadline belum benar, pakai format YYYY-MM-DD.".into();
            } else {
                if let Some(o) = self.data.orders.iter_mut().find(|o| o.id == order_id) {
                    *o = form.to_order(order_id);
                }
                self.persist("Order tersimpan.");
                self.detail = None;
            }
        } else if back {
            self.detail = None;
        }
    }
}

impl App {
    // ---------- Klien (gallery halaman) ----------

    fn ui_clients(&mut self, ui: &mut egui::Ui) {
        if self.page_header(
            ui,
            "🌤️ Reyy Works / Klien",
            "👥",
            "Klien",
            "Data klien Reyy Works — tersimpan lokal, tidak ke mana-mana.",
            Some("+ Klien"),
        ) {
            self.client_form = Some(ClientForm::default());
        }
        let mut q = self.client_search.clone();
        if search_box(ui, &mut q, "Cari nama / WA / email", 280.0) {
            self.client_search = q;
        }
        ui.add_space(24.0);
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
            if self.data.clients.is_empty() {
                if empty_state(ui, "Belum ada klien", "Tambahkan klien pertama: nama, kontak WA, email, dan catatan.", Some("+ Klien baru")) {
                    self.client_form = Some(ClientForm::default());
                }
            } else if empty_state(ui, "Tidak ada hasil", "Tidak ada klien yang cocok dengan pencarian ini.", Some("Hapus pencarian")) {
                self.client_search.clear();
            }
            return;
        }
        enum Act {
            Edit(Client),
            Delete(u64),
            NewOrder(u64),
        }
        let mut act: Option<Act> = None;
        for c in &clients {
            let order_count = self.data.orders.iter().filter(|o| o.client_id == Some(c.id)).count();
            let active_count = self
                .data
                .orders
                .iter()
                .filter(|o| o.client_id == Some(c.id) && o.is_active())
                .count();
            let sisa: i64 = self
                .data
                .orders
                .iter()
                .filter(|o| o.client_id == Some(c.id) && o.status != "Batal")
                .map(|o| o.outstanding())
                .sum();
            let id = format!("client-{}", c.id);
            let alpha = self.hover_alpha(ui, &id);
            let mut edit = false;
            let mut delete = false;
            let mut new_order = false;
            let resp = egui::Frame::none()
                .fill(blend(SURFACE, HOVER, alpha))
                .rounding(6.0)
                .inner_margin(egui::Margin::symmetric(8.0, 8.0))
                .show(ui, |ui| {
                    ui.horizontal_centered(|ui| {
                        monogram(ui, &c.name, 36.0);
                        ui.add_space(6.0);
                        ui.vertical(|ui| {
                            ui.label(sb(truncate_end(&c.name, 40), 15.0, TEXT));
                            let mut meta = Vec::new();
                            if !c.wa.is_empty() {
                                meta.push(format!("WA {}", c.wa));
                            }
                            if !c.email.is_empty() {
                                meta.push(c.email.clone());
                            }
                            if meta.is_empty() && !c.notes.is_empty() {
                                meta.push(truncate_end(&c.notes, 60));
                            }
                            if !meta.is_empty() {
                                ui.label(tx(meta.join(" · "), 13.0, MUTED));
                            }
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            if alpha > 0.05 {
                                delete = danger_text_button(ui, "Hapus");
                                edit = ghost_button(ui, "Edit");
                                new_order = ghost_button(ui, "+ Order");
                            }
                            if sisa > 0 {
                                tag_pastel(ui, &format!("sisa {}", fmt_compact(sisa)), payment_tone("DP"));
                            }
                            ui.label(tx(
                                if active_count > 0 {
                                    format!("{order_count} order · {active_count} aktif")
                                } else {
                                    format!("{order_count} order")
                                },
                                13.0,
                                MUTED,
                            ));
                        });
                    });
                })
                .response
                .interact(egui::Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            self.track_hover(&id, &resp);
            row_separator(ui, 0.0);
            if delete {
                act = Some(Act::Delete(c.id));
            } else if new_order {
                act = Some(Act::NewOrder(c.id));
            } else if edit || resp.clicked() {
                act = Some(Act::Edit(c.clone()));
            }
        }
        match act {
            Some(Act::Delete(id)) => self.confirm = Some(Confirm::DeleteClient(id)),
            Some(Act::NewOrder(id)) => {
                self.order_form = Some(OrderForm { client_id: Some(id), ..Default::default() });
            }
            Some(Act::Edit(c)) => {
                self.client_form = Some(ClientForm {
                    id: Some(c.id),
                    name: c.name,
                    wa: c.wa,
                    email: c.email,
                    notes: c.notes,
                });
            }
            None => {}
        }
        ui.add_space(20.0);
    }

    // ---------- Aset (gallery) ----------

    /// Baris aset: ikon pastel kecil, nama, properti abu, hover "Buka ↗".
    fn asset_row(&mut self, ui: &mut egui::Ui, name: &str, meta: &str, service: &str) -> bool {
        let id = format!("asset-{name}");
        let alpha = self.hover_alpha(ui, &id);
        let (fill, ink) = service_tone(service);
        let resp = egui::Frame::none()
            .fill(blend(SURFACE, HOVER, alpha))
            .rounding(6.0)
            .inner_margin(egui::Margin::symmetric(8.0, 7.0))
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(36.0, 36.0), egui::Sense::hover());
                    ui.painter().rect_filled(rect, 8.0, fill);
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        service_icon(service),
                        egui::FontId::new(17.0, egui::FontFamily::Proportional),
                        ink,
                    );
                    ui.add_space(6.0);
                    ui.vertical(|ui| {
                        ui.add(egui::Label::new(tx(truncate_end(name, 52), 14.5, TEXT)).truncate());
                        ui.add(egui::Label::new(tx(truncate_end(meta, 84), 12.5, MUTED)).truncate());
                    });
                    if alpha > 0.05 {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(tx("Buka ↗", 13.0, MUTED));
                        });
                    }
                });
            })
            .response
            .interact(egui::Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        self.track_hover(&id, &resp);
        resp.clicked()
    }

    fn asset_list(&mut self, ui: &mut egui::Ui, tiles: &[(String, String, String, PathBuf)]) {
        let mut open: Option<PathBuf> = None;
        for (name, meta, service, path) in tiles {
            if self.asset_row(ui, name, meta, service) {
                open = Some(path.clone());
            }
            row_separator(ui, 0.0);
        }
        if let Some(path) = open {
            open_path(&path);
        }
    }

    fn section_header(&mut self, ui: &mut egui::Ui, title: &str, meta: &str, action: Option<&str>) -> bool {
        let mut clicked = false;
        ui.horizontal_centered(|ui| {
            ui.label(jkb(title, 19.0, TEXT));
            ui.add_space(4.0);
            ui.label(tx(meta, 13.0, MUTED));
            if let Some(label) = action {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    clicked = ghost_button(ui, label);
                });
            }
        });
        ui.add_space(14.0);
        clicked
    }

    fn ui_assets(&mut self, ui: &mut egui::Ui) {
        self.page_header(ui, "🌤️ Reyy Works / Aset", "📁", "Aset", "Folder project, video faceless, dan batch microstock.", None);

        if self.section_header(ui, "Project", &format!("{} folder · {}", self.projects.len(), shorten_path(&self.cfg.project_dir, 52)), Some("Segarkan")) {
            self.refresh_assets();
            self.status = "Aset disegarkan.".into();
        }
        if self.projects.is_empty() {
            if empty_state(ui, "Folder project kosong / tidak ditemukan", "Periksa path folder project di reyy-tools.toml, lalu segarkan aset.", Some("Segarkan aset")) {
                self.refresh_assets();
                self.status = "Aset disegarkan.".into();
            }
        } else {
            let tiles: Vec<(String, String, String, PathBuf)> = self
                .projects
                .iter()
                .map(|p| {
                    (
                        p.name.clone(),
                        format!("{} · {}", fmt_size(p.size), shorten_path(&p.path.display().to_string(), 40)),
                        "Lainnya".to_string(),
                        p.path.clone(),
                    )
                })
                .collect();
            self.asset_list(ui, &tiles);
        }
        ui.add_space(26.0);

        if self.section_header(ui, "Video faceless", &format!("{} MP4 terbaru", self.videos.len()), Some("Buka folder")) {
            open_path(Path::new(&self.cfg.video_dir));
        }
        if self.videos.is_empty() {
            if empty_state(ui, "Belum ada MP4", "Render faceless terbaru akan muncul di sini setelah disimpan ke folder video.", Some("Buka folder video")) {
                open_path(Path::new(&self.cfg.video_dir));
            }
        } else {
            let tiles: Vec<(String, String, String, PathBuf)> = self
                .videos
                .iter()
                .map(|v| {
                    let meta = match v.duration_secs {
                        Some(d) => format!("{} · {}", fmt_duration(d), fmt_size(v.size)),
                        None => fmt_size(v.size),
                    };
                    (v.name.clone(), meta, "Video Editing".to_string(), v.path.clone())
                })
                .collect();
            self.asset_list(ui, &tiles);
        }
        ui.add_space(26.0);

        if self.section_header(ui, "Microstock", "batch siap upload", Some("Buka folder")) {
            open_path(Path::new(&self.cfg.microstock_dir));
        }
        let (count, size) = self.microstock;
        block_callout(ui, "📦", CALLOUT_BG, |ui| {
            ui.label(tx(
                format!("{count} file siap upload · total {}", fmt_size(size)),
                15.0,
                TEXT,
            ));
            ui.add_space(3.0);
            ui.label(tx(shorten_path(&self.cfg.microstock_dir, 72), 13.0, MUTED));
        });
        ui.add_space(24.0);
    }

    // ---------- Template ----------

    fn ui_templates(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        self.page_header(
            ui,
            "🌤️ Reyy Works / Template",
            "📄",
            "Template",
            "Klik kartu untuk menyalin, lalu tempel di mana saja · diatur di reyy-tools.toml.",
            None,
        );
        let templates = self.cfg.templates.clone();
        if templates.is_empty() {
            if empty_state(ui, "Belum ada template", "Tambahkan [[templates]] di reyy-tools.toml di samping exe, lalu buka ulang aplikasi.", Some("Buka folder config")) {
                if let Some(dir) = config_path().parent() {
                    open_path(dir);
                }
            }
            return;
        }
        let cols = 2usize;
        let gap = 12.0;
        let col_w = (ui.available_width() - gap) / cols as f32;
        let mut copied: Option<String> = None;
        for chunk in templates.chunks(cols) {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for t in chunk {
                    ui.vertical(|ui| {
                        ui.set_width(col_w);
                        let id = format!("tpl-{}", t.name);
                        let alpha = self.hover_alpha(ui, &id);
                        let resp = egui::Frame::none()
                            .fill(blend(SURFACE, SIDEBAR, alpha))
                            .stroke(egui::Stroke::new(1.0_f32, HAIRLINE))
                            .rounding(8.0)
                            .inner_margin(egui::Margin::symmetric(16.0, 14.0))
                            .show(ui, |ui| {
                                ui.set_min_height(92.0);
                                ui.horizontal_top(|ui| {
                                    ui.vertical(|ui| {
                                        ui.label(sb(&t.name, 15.0, TEXT));
                                        ui.add_space(7.0);
                                        ui.label(tx(truncate_end(&t.text, 180), 13.5, MUTED));
                                    });
                                    if alpha > 0.05 {
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                                            ui.label(tx("Salin", 13.0, MUTED));
                                        });
                                    }
                                });
                            })
                            .response
                            .interact(egui::Sense::click())
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        self.track_hover(&id, &resp);
                        if resp.clicked() {
                            copied = Some(t.name.clone());
                            ctx.copy_text(t.text.clone());
                        }
                    });
                }
            });
            ui.add_space(gap);
        }
        if let Some(name) = copied {
            self.status = format!("Template \"{name}\" tersalin.");
        }
        ui.add_space(20.0);
    }

    // ---------- Pengaturan (grouped list tenang) ----------

    fn ui_settings(&mut self, ui: &mut egui::Ui) {
        self.page_header(ui, "🌤️ Reyy Works / Pengaturan", "⚙️", "Pengaturan", "Path config & data, backup, ekspor, versi aplikasi.", None);

        ui.label(jkb("Lokasi data", 19.0, TEXT));
        ui.add_space(10.0);
        let rows: [(&str, String); 6] = [
            ("Versi", format!("Reyy Tools v{}", env!("CARGO_PKG_VERSION"))),
            ("File data klien/order", data_path().display().to_string()),
            ("File config", config_path().display().to_string()),
            ("Folder project", self.cfg.project_dir.clone()),
            ("Folder video", self.cfg.video_dir.clone()),
            ("Folder microstock", self.cfg.microstock_dir.clone()),
        ];
        for (label, value) in &rows {
            property_row(ui, "▤", label, &mut |ui| {
                ui.add(egui::Label::new(tx(shorten_path(value, 72), 13.5, TEXT)).truncate())
                    .on_hover_text(value);
            });
        }
        ui.add_space(12.0);
        ui.label(tx("Data klien & order hanya ada di file JSON lokal di atas — tidak diunggah, tidak masuk GitHub.", 13.0, MUTED));
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            if tonal_button(ui, "Buka folder data") {
                if let Some(dir) = data_path().parent() {
                    open_path(dir);
                }
            }
            if ghost_button(ui, "Segarkan aset") {
                self.refresh_assets();
                self.status = "Aset disegarkan.".into();
            }
        });
        ui.add_space(36.0);

        block_divider(ui);
        ui.label(jkb("Backup & ekspor", 19.0, TEXT));
        ui.add_space(10.0);
        ui.label(tx(
            "Backup menyalin data klien/order ke file JSON bertimestamp di folder data. Ekspor CSV berisi ringkasan order untuk Excel/Sheets.",
            13.0,
            MUTED,
        ));
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            if primary_button(ui, "Backup data sekarang") {
                match write_backup(&self.data) {
                    Ok(path) => {
                        self.status = format!(
                            "Backup tersimpan: {}",
                            path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
                        );
                    }
                    Err(e) => self.status = format!("Gagal backup: {e}"),
                }
            }
            if tonal_button(ui, "Ekspor order (CSV)") {
                match write_orders_csv(&self.data) {
                    Ok(path) => {
                        self.status = format!(
                            "CSV tersimpan: {}",
                            path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
                        );
                    }
                    Err(e) => self.status = format!("Gagal ekspor CSV: {e}"),
                }
            }
        });
        ui.add_space(34.0);
        ui.label(tx(
            "Font: Plus Jakarta Sans & Inter (SIL Open Font License 1.1) — lisensi di assets/fonts/.",
            12.5,
            FAINT,
        ));
        ui.add_space(24.0);
    }
}

impl App {
    // ---------- Command palette (Ctrl+K) ----------

    fn ui_palette(&mut self, ctx: &egui::Context) {
        if !self.palette_open {
            return;
        }
        // Scrim.
        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("palette-scrim"))
            .fixed_pos(screen.min)
            .order(egui::Order::Foreground)
            .interactable(false)
            .show(ctx, |ui| {
                ui.painter().rect_filled(
                    screen,
                    0.0,
                    egui::Color32::from_rgba_unmultiplied(25, 25, 25, 90),
                );
            });
        let q = self.palette_query.to_lowercase();
        enum Act {
            Order(Order),
            Client,
            NewOrder,
            NewClient,
            View(OrderView),
            Page(Page),
        }
        let mut act: Option<Act> = None;
        let mut query = self.palette_query.clone();
        let mut enter = false;
        egui::Window::new("palette")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .default_width(560.0)
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 110.0))
            .show(ctx, |ui| {
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut query)
                        .hint_text("Cari order, klien, atau aksi…")
                        .desired_width(f32::INFINITY)
                        .margin(egui::vec2(14.0, 12.0)),
                );
                resp.request_focus();
                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    enter = true;
                }
                ui.add_space(10.0);
                let mut row = |ui: &mut egui::Ui, icon: &str, label: String, meta: &str, a: Act| {
                    let resp = egui::Frame::none()
                        .rounding(6.0)
                        .inner_margin(egui::Margin::symmetric(10.0, 7.0))
                        .show(ui, |ui| {
                            ui.horizontal_centered(|ui| {
                                ui.label(tx(icon, 14.0, MUTED));
                                ui.add_space(6.0);
                                ui.label(sb(truncate_end(&label, 44), 14.0, TEXT));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.label(tx(meta, 12.0, FAINT));
                                });
                            });
                        })
                        .response
                        .interact(egui::Sense::click())
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    if resp.hovered() {
                        ui.painter().rect_filled(resp.rect, 6.0, HOVER);
                    }
                    if resp.clicked() {
                        act = Some(a);
                    }
                };
                let orders: Vec<Order> = self
                    .data
                    .orders
                    .iter()
                    .filter(|o| {
                        q.is_empty()
                            || o.title.to_lowercase().contains(&q)
                            || self.data.client_name(o.client_id).to_lowercase().contains(&q)
                    })
                    .take(6)
                    .cloned()
                    .collect();
                for o in &orders {
                    let client = self.data.client_name(o.client_id);
                    row(ui, service_icon(&o.service), o.title.clone(), &format!("{client} · {}", o.status), Act::Order(o.clone()));
                }
                if q.is_empty() || "order baru".contains(&q) {
                    row(ui, "+", "Order baru".into(), "aksi", Act::NewOrder);
                }
                if q.is_empty() || "klien baru".contains(&q) {
                    row(ui, "+", "Klien baru".into(), "aksi", Act::NewClient);
                }
                for (view, icon) in [
                    (OrderView::Board, "▦"),
                    (OrderView::Table, "☰"),
                    (OrderView::Calendar, "📅"),
                    (OrderView::Gallery, "🖼️"),
                ] {
                    if q.is_empty() || view.label().to_lowercase().contains(&q) {
                        row(ui, icon, format!("Order — {}", view.label()), "view", Act::View(view));
                    }
                }
                if q.is_empty() || "klien".contains(&q) {
                    row(ui, "👥", "Klien".into(), "halaman", Act::Client);
                }
                if q.is_empty() || "home".contains(&q) || "hari ini".contains(&q) {
                    row(ui, "🏠", "Home".into(), "halaman", Act::Page(Page::Dashboard));
                }
                ui.add_space(6.0);
                ui.label(tx("Enter membuka hasil pertama · Esc menutup", 11.5, FAINT));
            });
        self.palette_query = query;
        if enter && act.is_none() {
            // Hasil pertama = order pertama yang cocok, atau Order baru.
            let first_order = self
                .data
                .orders
                .iter()
                .find(|o| {
                    q.is_empty()
                        || o.title.to_lowercase().contains(&q)
                        || self.data.client_name(o.client_id).to_lowercase().contains(&q)
                })
                .cloned();
            act = Some(match first_order {
                Some(o) => Act::Order(o),
                None => Act::NewOrder,
            });
        }
        if let Some(a) = act {
            self.palette_open = false;
            match a {
                Act::Order(o) => self.open_detail(&o),
                Act::Client => {
                    self.page = Page::Clients;
                    self.detail = None;
                }
                Act::NewOrder => self.order_form = Some(OrderForm::default()),
                Act::NewClient => self.client_form = Some(ClientForm::default()),
                Act::View(view) => {
                    self.page = Page::Orders;
                    self.order_view = view;
                    self.detail = None;
                }
                Act::Page(page) => {
                    self.page = page;
                    self.detail = None;
                }
            }
        }
    }

    // ---------- Form & konfirmasi (sheet) ----------

    fn ui_forms(&mut self, ctx: &egui::Context) {
        if self.client_form.is_some() || self.order_form.is_some() {
            let screen = ctx.screen_rect();
            egui::Area::new(egui::Id::new("form-scrim"))
                .fixed_pos(screen.min)
                .order(egui::Order::Middle)
                .interactable(false)
                .show(ctx, |ui| {
                    ui.painter().rect_filled(
                        screen,
                        0.0,
                        egui::Color32::from_rgba_unmultiplied(25, 25, 25, 70),
                    );
                });
        }
        if let Some(mut form) = self.client_form.clone() {
            let mut open = true;
            let mut save = false;
            let mut cancel = false;
            egui::Window::new(if form.id.is_some() { "Edit klien" } else { "Klien baru" })
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .default_width(460.0)
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .show(ctx, |ui| {
                    ui.add_space(4.0);
                    field(ui, "Nama", &mut form.name, "Nama klien / brand");
                    field(ui, "Kontak WA", &mut form.wa, "08xxxxxxxxxx");
                    field(ui, "Email", &mut form.email, "nama@email.com");
                    ui.label(sb("Catatan", 12.5, MUTED));
                    ui.add_space(3.0);
                    ui.add(
                        egui::TextEdit::multiline(&mut form.notes)
                            .hint_text("Preferensi, gaya, hal penting…")
                            .desired_rows(3)
                            .desired_width(f32::INFINITY)
                            .margin(egui::vec2(12.0, 10.0)),
                    );
                    ui.add_space(16.0);
                    ui.horizontal(|ui| {
                        if primary_button(ui, "Simpan") {
                            save = true;
                        }
                        if ghost_button(ui, "Batal") {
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
                .default_width(520.0)
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical().max_height(600.0).show(ui, |ui| {
                        ui.add_space(4.0);
                        field(ui, "Judul order", &mut form.title, "Mis. Bumper LED konser");
                        ui.label(sb("Klien", 12.5, MUTED));
                        ui.add_space(3.0);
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
                        ui.add_space(14.0);
                        ui.columns(2, |cols| {
                            cols[0].label(sb("Layanan", 12.5, MUTED));
                            cols[0].add_space(3.0);
                            egui::ComboBox::from_id_salt("order-service")
                                .selected_text(&form.service)
                                .width(cols[0].available_width())
                                .show_ui(&mut cols[0], |ui| {
                                    for s in SERVICES {
                                        ui.selectable_value(&mut form.service, s.to_string(), s);
                                    }
                                });
                            cols[1].label(sb("Status", 12.5, MUTED));
                            cols[1].add_space(3.0);
                            egui::ComboBox::from_id_salt("order-status")
                                .selected_text(&form.status)
                                .width(cols[1].available_width())
                                .show_ui(&mut cols[1], |ui| {
                                    for s in STATUSES {
                                        ui.selectable_value(&mut form.status, s.to_string(), s);
                                    }
                                });
                        });
                        ui.add_space(18.0);
                        ui.label(sb("Deadline", 13.0, TEXT));
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut form.deadline)
                                    .hint_text("YYYY-MM-DD")
                                    .desired_width(130.0)
                                    .margin(egui::vec2(12.0, 9.0)),
                            );
                            for (label, offset) in [("Hari ini", 0), ("Besok", 1), ("+7 hari", 7)] {
                                if tonal_button(ui, label) {
                                    let (y, m, d) = civil_from_days(today_days() + offset);
                                    form.deadline = fmt_ymd(y, m, d);
                                    form.cal_year = y;
                                    form.cal_month = m;
                                }
                            }
                            if ghost_button(ui, "Kosongkan") {
                                form.deadline.clear();
                            }
                        });
                        if !valid_date(&form.deadline) {
                            ui.add_space(4.0);
                            ui.label(tx("Format tanggal belum benar, contoh: 2026-12-31", 12.5, DANGER));
                        }
                        ui.add_space(10.0);
                        // Kalender mini: lingkaran tenang, terpilih hitam.
                        egui::Frame::none()
                            .fill(SIDEBAR)
                            .rounding(8.0)
                            .inner_margin(egui::Margin::symmetric(16.0, 14.0))
                            .show(ui, |ui| {
                                ui.horizontal_centered(|ui| {
                                    ui.label(jkb(
                                        format!("{} {}", MONTH_NAMES[(form.cal_month - 1) as usize], form.cal_year),
                                        14.5,
                                        TEXT,
                                    ));
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if ghost_button(ui, "›") {
                                            if form.cal_month == 12 {
                                                form.cal_month = 1;
                                                form.cal_year += 1;
                                            } else {
                                                form.cal_month += 1;
                                            }
                                        }
                                        if ghost_button(ui, "‹") {
                                            if form.cal_month == 1 {
                                                form.cal_month = 12;
                                                form.cal_year -= 1;
                                            } else {
                                                form.cal_month -= 1;
                                            }
                                        }
                                    });
                                });
                                ui.add_space(8.0);
                                let first = days_from_civil(form.cal_year, form.cal_month, 1);
                                let lead = weekday_mon0(first);
                                let dim = days_in_month(form.cal_year, form.cal_month);
                                let today = today_ymd();
                                egui::Grid::new("kalender-deadline")
                                    .spacing(egui::vec2(4.0, 4.0))
                                    .min_col_width(44.0)
                                    .show(ui, |ui| {
                                        for wd in ["Sen", "Sel", "Rab", "Kam", "Jum", "Sab", "Min"] {
                                            ui.vertical_centered(|ui| {
                                                ui.label(sb(wd, 11.0, MUTED));
                                            });
                                        }
                                        ui.end_row();
                                        let mut cell = 0usize;
                                        for _ in 0..lead {
                                            ui.label("");
                                            cell += 1;
                                        }
                                        for day in 1..=dim {
                                            let selected = parse_date(&form.deadline)
                                                == Some((form.cal_year, form.cal_month, day));
                                            let is_today = today == (form.cal_year, form.cal_month, day);
                                            let weekend = cell % 7 >= 5;
                                            let text_color = if selected {
                                                SURFACE
                                            } else if weekend {
                                                MUTED
                                            } else {
                                                TEXT
                                            };
                                            let mut btn = egui::Button::new(if selected {
                                                sb(day.to_string(), 13.5, text_color)
                                            } else {
                                                tx(day.to_string(), 13.5, text_color)
                                            })
                                            .rounding(999.0)
                                            .min_size(egui::vec2(42.0, 38.0));
                                            if selected {
                                                btn = btn.fill(INK).stroke(egui::Stroke::NONE);
                                            } else if is_today {
                                                btn = btn
                                                    .fill(egui::Color32::TRANSPARENT)
                                                    .stroke(egui::Stroke::new(1.4_f32, INK));
                                            } else {
                                                btn = btn.frame(false);
                                            }
                                            if ui.add(btn).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                                form.deadline = fmt_ymd(form.cal_year, form.cal_month, day);
                                            }
                                            cell += 1;
                                            if cell.is_multiple_of(7) {
                                                ui.end_row();
                                            }
                                        }
                                    });
                            });
                        ui.add_space(18.0);
                        ui.columns(2, |cols| {
                            field(&mut cols[0], "Nilai order (Rp)", &mut form.value, "1500000");
                            field(&mut cols[1], "Sudah terbayar (Rp)", &mut form.paid, "750000");
                        });
                        let (v, p) = (parse_rupiah(&form.value), parse_rupiah(&form.paid));
                        ui.label(tx(
                            format!("{} · {} · terbayar {}", payment_status(v, p), fmt_rupiah(v), fmt_rupiah(p)),
                            13.0,
                            MUTED,
                        ));
                        ui.add_space(14.0);
                        field(ui, "Folder project", &mut form.folder, r"D:\PROJECT\nama-project");
                        ui.label(sb("Catatan", 12.5, MUTED));
                        ui.add_space(3.0);
                        ui.add(
                            egui::TextEdit::multiline(&mut form.notes)
                                .hint_text("Brief singkat, revisi, deliverable…")
                                .desired_rows(3)
                                .desired_width(f32::INFINITY)
                                .margin(egui::vec2(12.0, 10.0)),
                        );
                        ui.add_space(16.0);
                        ui.horizontal(|ui| {
                            if primary_button(ui, "Simpan") {
                                save = true;
                            }
                            if ghost_button(ui, "Batal") {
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
                    match form.id {
                        Some(id) => {
                            if let Some(o) = self.data.orders.iter_mut().find(|o| o.id == id) {
                                *o = form.to_order(id);
                            }
                        }
                        None => {
                            let id = self.data.new_id();
                            self.data.orders.push(form.to_order(id));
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
                ui.add_space(4.0);
                ui.label(tx(body, 14.0, MUTED));
                ui.add_space(18.0);
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(sb("Ya, hapus", 14.0, DANGER))
                                .fill(egui::Color32::from_rgb(255, 226, 221))
                                .stroke(egui::Stroke::NONE)
                                .rounding(6.0)
                                .min_size(egui::vec2(110.0, 38.0)),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        yes = true;
                    }
                    if ghost_button(ui, "Batal") {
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
                    if self.detail.as_ref().map(|f| f.id) == Some(Some(id)) {
                        self.detail = None;
                    }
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
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([960.0, 620.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Reyy Tools",
        options,
        Box::new(|cc| {
            install_fonts(&cc.egui_ctx);
            Ok(Box::new(App::new()))
        }),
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
    fn shorten_path_keeps_both_ends() {
        assert_eq!(shorten_path(r"D:\PROJECT", 76), r"D:\PROJECT");
        let long = r"D:\PROJECT\reyy-motion-faceless\video\render-final\reyy-tools-data.json";
        let short = shorten_path(long, 40);
        assert_eq!(short.chars().count(), 40);
        assert!(short.starts_with(r"D:\PROJECT"));
        assert!(short.ends_with("reyy-tools-data.json"));
        assert!(short.contains('…'));
    }

    #[test]
    fn civil_roundtrip_and_weekday() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        for (y, m, d) in [(2026, 12, 25), (2028, 2, 29), (2000, 1, 1), (1999, 12, 31)] {
            assert_eq!(civil_from_days(days_from_civil(y, m, d)), (y, m, d));
        }
        // 1970-01-01 Kamis (=3 bila Senin=0); 2026-12-25 Jumat (=4).
        assert_eq!(weekday_mon0(0), 3);
        assert_eq!(weekday_mon0(days_from_civil(2026, 12, 25)), 4);
        assert_eq!(days_in_month(2028, 2), 29);
        assert_eq!(days_in_month(2026, 2), 28);
        assert_eq!(fmt_ymd(2027, 1, 5), "2027-01-05");
    }

    #[test]
    fn backup_name_and_csv() {
        // Epoch 0 UTC = 1970-01-01 08:00 WITA.
        assert_eq!(backup_filename(0), "reyy-tools-backup-19700101-080000.json");
        assert_eq!(csv_escape("Bumper, LED"), "\"Bumper, LED\"");
        assert_eq!(csv_escape("Biasa"), "Biasa");
        let mut d = Data::default();
        let cid = d.new_id();
        d.clients.push(Client { id: cid, name: "Klien, A".into(), ..Default::default() });
        let oid = d.new_id();
        d.orders.push(Order {
            id: oid,
            title: "Bumper \"LED\"".into(),
            client_id: Some(cid),
            service: "Motion & LED".into(),
            status: "Produksi".into(),
            deadline: "2026-12-31".into(),
            value: 1_500_000,
            paid: 750_000,
            ..Default::default()
        });
        let csv = orders_csv(&d);
        assert!(csv.starts_with("Judul,Klien,"));
        assert!(csv.contains("\"Bumper \"\"LED\"\"\",\"Klien, A\",Motion & LED,Produksi,2026-12-31,1500000,750000,750000,DP"));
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

    #[test]
    fn dashboard_antrean_klasifikasi() {
        let mk = |status: &str, value: i64, paid: i64| Order {
            status: status.into(),
            value,
            paid,
            ..Default::default()
        };
        // Deadline hari ini/lewat menang atas belum lunas.
        assert_eq!(classify_order(&mk("Produksi", 100, 0), Some(0)), Some(0));
        assert_eq!(classify_order(&mk("Revisi", 100, 100), Some(-2)), Some(0));
        // Deadline 1-7 hari.
        assert_eq!(classify_order(&mk("Produksi", 100, 0), Some(3)), Some(1));
        // Selesai tapi belum lunas -> menunggu pembayaran.
        assert_eq!(classify_order(&mk("Selesai", 100, 40), Some(-9)), Some(2));
        // Aktif jauh & belum lunas -> menunggu pembayaran.
        assert_eq!(classify_order(&mk("Brief", 100, 0), Some(30)), Some(2));
        // Aktif tanpa deadline & lunas -> perlu tindak lanjut.
        assert_eq!(classify_order(&mk("Brief", 100, 100), None), Some(3));
        // Selesai lunas & batal tidak masuk antrean.
        assert_eq!(classify_order(&mk("Selesai", 100, 100), Some(-1)), None);
        assert_eq!(classify_order(&mk("Batal", 100, 0), Some(0)), None);
    }

    #[test]
    fn filter_order_semua_aktif_selesai_status() {
        let mk = |status: &str| Order { status: status.into(), ..Default::default() };
        assert!(order_filter_match("Semua", &mk("Batal")));
        assert!(order_filter_match("Aktif", &mk("Produksi")));
        assert!(order_filter_match("Aktif", &mk("Brief")));
        assert!(!order_filter_match("Aktif", &mk("Selesai")));
        assert!(order_filter_match("Selesai", &mk("Selesai")));
        assert!(!order_filter_match("Selesai", &mk("Revisi")));
        assert!(order_filter_match("Revisi", &mk("Revisi")));
        assert!(!order_filter_match("Revisi", &mk("Produksi")));
    }

    #[test]
    fn hero_order_paling_mendesak() {
        let mk = |status: &str, value: i64, paid: i64| Order {
            status: status.into(),
            value,
            paid,
            ..Default::default()
        };
        // Deadline lewat (grup 0) mengalahkan deadline dekat (grup 1).
        assert!(
            urgency_key(&mk("Produksi", 100, 0), Some(-1))
                < urgency_key(&mk("Produksi", 100, 0), Some(2))
        );
        // Grup sama: deadline lebih dekat menang.
        assert!(
            urgency_key(&mk("Revisi", 100, 100), Some(1))
                < urgency_key(&mk("Revisi", 100, 100), Some(5))
        );
        // Selesai lunas & batal tidak pernah jadi hero.
        assert_eq!(urgency_key(&mk("Selesai", 100, 100), Some(-3)), None);
        assert_eq!(urgency_key(&mk("Batal", 100, 0), Some(0)), None);
        // Selesai belum lunas tetap masuk antrean (grup pembayaran).
        assert!(urgency_key(&mk("Selesai", 100, 40), Some(-9)).is_some());
    }

    #[test]
    fn monogram_pastel_stabil_per_nama() {
        assert_eq!(monogram_colors("Kopi Senja"), monogram_colors("kopi senja"));
        assert_eq!(monogram_colors("  Bima "), monogram_colors("Bima"));
        // Palet benar-benar bervariasi antar nama umum.
        let names = ["Svara Stage", "Kopi Senja", "Arunika", "Dewata Tour", "Bima", "Laras"];
        let fills: std::collections::HashSet<_> =
            names.iter().map(|n| monogram_colors(n).0).collect();
        assert!(fills.len() >= 3, "monogram harus bervariasi, dapat {fills:?}");
    }

    #[test]
    fn dashboard_ringkasan_satu_baris() {
        assert_eq!(
            summary_line(3, 1, 1_250_000, 2),
            "3 order aktif · 1 deadline hari ini/lewat · Rp1.250.000 belum lunas dari 2 order"
        );
        assert_eq!(summary_line(0, 0, 0, 0), "0 order aktif · semua order lunas");
    }

    #[test]
    fn rupiah_ringkas_kartu() {
        assert_eq!(fmt_compact(1_500_000), "Rp1,5 jt");
        assert_eq!(fmt_compact(2_750_000), "Rp2,75 jt");
        assert_eq!(fmt_compact(2_000_000), "Rp2 jt");
        assert_eq!(fmt_compact(850_000), "Rp850 rb");
        assert_eq!(fmt_compact(75_000), "Rp75.000");
        assert_eq!(fmt_compact(0), "Rp0");
    }

    #[test]
    fn board_kolom_dan_drop() {
        assert_eq!(board_columns(false), vec!["Brief", "Produksi", "Revisi", "Selesai"]);
        assert_eq!(board_columns(true).len(), 5);
        let cols = vec![
            ("Brief".to_string(), egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(100.0, 300.0))),
            ("Produksi".to_string(), egui::Rect::from_min_size(egui::pos2(110.0, 0.0), egui::vec2(100.0, 300.0))),
        ];
        assert_eq!(drop_status(&cols, egui::pos2(150.0, 40.0)).as_deref(), Some("Produksi"));
        assert_eq!(drop_status(&cols, egui::pos2(500.0, 40.0)), None);
    }

    #[test]
    fn kalender_grid_mulai_senin() {
        // 2026-12-01 Selasa -> grid mulai Senin 2026-11-30.
        let start = calendar_grid_start(2026, 12);
        assert_eq!(civil_from_days(start), (2026, 11, 30));
        assert_eq!(weekday_mon0(start), 0);
        // Bulan yang mulai Senin: 2026-06-01 Senin -> mulai tepat tanggal 1.
        assert_eq!(civil_from_days(calendar_grid_start(2026, 6)), (2026, 6, 1));
    }

    #[test]
    fn tone_dan_ikon_layanan_berbeda() {
        let icons: std::collections::HashSet<_> = SERVICES.iter().map(|s| service_icon(s)).collect();
        assert_eq!(icons.len(), SERVICES.len());
        assert_ne!(service_tone("Motion & LED").1, service_tone("Video Editing").1);
        assert_eq!(service_short("Video Editing"), "Video");
        assert_eq!(service_short("Motion & LED"), "Motion & LED");
        // Tag status: tiap status warna teks berbeda dari Brief.
        assert_ne!(status_colors("Produksi").1, status_colors("Brief").1);
        assert_ne!(status_colors("Selesai").1, status_colors("Revisi").1);
        assert_ne!(payment_tone("DP").1, payment_tone("Lunas").1);
    }

    #[test]
    fn parser_blok_catatan() {
        let notes = "Brief klien pagi.\n## Checklist\n- [x] Brief\n- [ ] Rough cut\n> musik lisensi\n---\n+ Riwayat\nDraft v1 terkirim";
        let blocks = parse_note_blocks(notes);
        assert_eq!(blocks[0], NoteBlock::Para("Brief klien pagi.".into()));
        assert_eq!(blocks[1], NoteBlock::H2("Checklist".into()));
        assert_eq!(
            blocks[2],
            NoteBlock::Todo { line: 2, done: true, text: "Brief".into() }
        );
        assert_eq!(
            blocks[3],
            NoteBlock::Todo { line: 3, done: false, text: "Rough cut".into() }
        );
        assert_eq!(blocks[4], NoteBlock::Quote("musik lisensi".into()));
        assert_eq!(blocks[5], NoteBlock::Divider);
        assert_eq!(
            blocks[6],
            NoteBlock::Toggle { title: "Riwayat".into(), body: vec!["Draft v1 terkirim".into()] }
        );
        assert_eq!(checklist_progress(notes), (1, 2));
        assert_eq!(checklist_progress("tanpa todo"), (0, 0));
        // Klik checkbox menulis balik baris yang sama, notes tetap String.
        let flipped = toggle_todo_line(notes, 3);
        assert!(flipped.contains("- [x] Rough cut"));
        assert_eq!(checklist_progress(&flipped), (2, 2));
        assert!(toggle_todo_line(&flipped, 3).contains("- [ ] Rough cut"));
        // Baris bukan todo tidak berubah.
        assert_eq!(toggle_todo_line(notes, 0), notes);
    }

    #[test]
    fn salam_dan_tanggal_pendek() {
        assert_eq!(greeting(8), "Selamat pagi, Chen");
        assert_eq!(greeting(13), "Selamat siang, Chen");
        assert_eq!(greeting(17), "Selamat sore, Chen");
        assert_eq!(greeting(23), "Selamat malam, Chen");
        assert_eq!(fmt_date_short("2026-12-26"), "26 Des");
        assert_eq!(fmt_date_short(""), "");
    }
}
