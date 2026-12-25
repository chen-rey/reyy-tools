# Reyy Tools

Panel studio profesional untuk **Reyy Works** — satu binary Rust + egui, tanpa Electron, tanpa cloud, tanpa telemetri. Data klien & order **100% lokal** di komputermu.

Dibuat oleh **Chen (Reyy Works)**, kreator video/motion di Bali, untuk kebutuhan hariannya sendiri. Kalau berguna buatmu, silakan pakai.

## Fitur (v0.4.3)

Redesign **Notion-solo longgar**: meniru Notion asli saat dipakai kerja,
bukan template jualan. Putih, teks cokelat-hitam `#37352F`, blok bernapas,
ikon emoji-like kecil, properti abu, warna hanya tag pastel kecil dan satu
callout — tanpa cover warna blok besar, tanpa kartu KPI, tanpa shadow
berlapis. Sidebar **Favorites** (Home, Order aktif, Kalender) + **Private**
(Klien, Aset, Template, Pengaturan) + order aktif terpin. Font embed Plus
Jakarta Sans + Inter (SIL OFL 1.1, lisensi di `assets/fonts/`). Command
palette **Ctrl+K** untuk cari order/klien/aksi:

- **Home** — halaman dokumen: salam + ringkasan satu baris, satu callout
  fokus, linked database **Deadline dekat** (Terlambat/Hari ini/Minggu
  ini/Nanti), **Menunggu pembayaran**, **Order aktif**, kolom blok Aset +
  Template cepat, toggle Selesai & arsip. Bukan dashboard KPI.
- **Order (database)** — properti status, deadline, klien, layanan, nilai,
  terbayar/sisa. Empat view dari data yang sama: **Board** (kartu teks
  putih tanpa cover, seret untuk pindah status, "+ Baru" per kolom),
  **Table** (baris properti hairline, aksi saat hover), **Calendar**
  (grid hairline, chip tag kecil), **Gallery** (kartu teks lega). Satu
  toolbar: tab view + menu Filter + pencarian.
- **Halaman order** — ikon layanan polos tanpa cover, judul besar bisa
  diedit, properti abu frameless (status/layanan tag pastel bisa diklik),
  callout hanya untuk sisa pembayaran/deadline lewat, **blok catatan**:
  `##` heading, `- [ ]` checklist yang bisa dicentang, `>` quote, `---`
  garis, `+ Judul` toggle — semua di atas field `notes` yang sama, tanpa
  migrasi data JSON.
- **Klien** — daftar baris properti: monogram pastel kecil, kontak, jumlah
  order, tag sisa; aksi saat hover; CRUD + pencarian + buat order langsung.
- **Aset** — daftar baris folder project + ukuran, MP4 faceless terbaru +
  durasi, callout batch microstock siap upload.
- **Template** — klik kartu untuk menyalin caption/template chat dari config
  (label Salin muncul saat hover).
- **Pengaturan** — halaman properti path config & data, buka folder data,
  **backup JSON bertimestamp**, **ekspor ringkasan order ke CSV**, info versi.
- Form order baru/edit tetap ada: kalender mini deadline + tombol cepat
  (Hari ini/Besok/+7 hari), status DP/Lunas otomatis.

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

Font Inter & Plus Jakarta Sans: SIL Open Font License 1.1 — lihat `assets/fonts/Inter-LICENSE.txt` dan `assets/fonts/PlusJakartaSans-LICENSE.txt`.
