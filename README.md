# Reyy Tools

Panel studio profesional untuk **Reyy Works** — satu binary Rust + egui, tanpa Electron, tanpa cloud, tanpa telemetri. Data klien & order **100% lokal** di komputermu.

Dibuat oleh **Chen (Reyy Works)**, kreator video/motion di Bali, untuk kebutuhan hariannya sendiri. Kalau berguna buatmu, silakan pakai.

## Fitur (v0.2.0)

Sidebar modern, UI Bahasa Indonesia, warm charcoal + aksen emas:

- **Dashboard** — order aktif, deadline ≤7 hari, total belum lunas (Rp), total klien, daftar deadline terdekat.
- **Klien** — CRUD lengkap: nama, kontak WA, email, catatan; pencarian; jumlah order per klien; tombol buat order langsung.
- **Order** — CRUD lengkap: judul, klien, layanan (Video Editing / Motion & LED / Model & Talent / AI Prompting / Android Root & ROM), status pipeline Brief → Produksi → Revisi → Selesai/Batal, deadline dengan penanda lewat/≤7 hari, nilai & terbayar (status DP/Lunas otomatis), folder project, catatan. Filter status + pencarian.
- **Aset** — folder project (default `D:\PROJECT`) + ukuran, MP4 faceless terbaru + durasi, hitungan batch microstock siap upload.
- **Template** — salin caption/template chat dari config lokal.
- **Pengaturan** — path config & data, buka folder data, info versi.

## Data lokal & privasi

- Klien/order disimpan otomatis ke `reyy-tools-data.json` **di samping exe**, tiap perubahan.
- File itu tidak pernah diunggah dan sudah masuk `.gitignore` — data klien tidak masuk repo.
- Backup = salin file JSON itu. File rusak dicadangkan ke `.json.bak` dan aplikasi mulai kosong (tidak crash).

## Cara pakai

1. Unduh artifact `reyy-tools-windows` dari tab **Actions** (atau build sendiri).
2. Ekstrak; taruh `reyy-tools.toml` di folder yang sama dengan `reyy-tools.exe`.
3. Edit path di `reyy-tools.toml` sesuai komputermu.
4. Jalankan `reyy-tools.exe`. SmartScreen mungkin muncul karena exe belum ditandatangani — *More info → Run anyway* hanya bila diunduh dari repo ini.

## Build sendiri

```sh
cargo build --release
```

Butuh Rust stable. Di Linux perlu `libxkbcommon-dev libwayland-dev libgl1-mesa-dev`.

## Config

```toml
project_dir = "D:\\PROJECT"
video_dir = "D:\\PROJECT\\reyy-motion-faceless\\video"
microstock_dir = "D:\\PROJECT\\microstock"

[[templates]]
name = "Caption faceless"
text = "Simpan dulu, praktik nanti."
```

Tanpa file config, aplikasi memakai default di atas.

## Lisensi

MIT — lihat [LICENSE](LICENSE). © Chen / Reyy Works.
