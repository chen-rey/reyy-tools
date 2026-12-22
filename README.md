# Reyy Tools

Panel desktop kecil untuk workflow **Reyy Works** — satu binary Rust + egui, tanpa Electron, tanpa cloud, tanpa telemetri.

Dibuat oleh **Chen (Reyy Works)**, kreator video/motion di Bali, untuk kebutuhan hariannya sendiri. Kalau berguna buatmu, silakan pakai.

## Fitur

- **Project** — daftar folder project (default `D:\PROJECT`) + ukuran folder, klik **Buka** untuk membuka di Explorer. Urut dari yang terakhir diubah.
- **Video Faceless** — MP4 terbaru di folder video (default `D:\PROJECT\reyy-motion-faceless\video`) lengkap dengan durasi dan ukuran, klik **Putar**.
- **Microstock** — hitung file batch siap upload (jpg/png/eps/svg/mp4/mov) di folder microstock.
- **Template** — tombol salin caption/template chat dari config lokal.

UI Bahasa Indonesia, gelap tenang, satu aksen warna.

## Cara pakai

1. Unduh artifact `reyy-tools-windows` dari tab **Actions** (atau build sendiri, lihat bawah).
2. Ekstrak, taruh `reyy-tools.toml` di folder yang sama dengan `reyy-tools.exe`.
3. Edit path di `reyy-tools.toml` sesuai komputermu, tambah template sesukamu.
4. Jalankan `reyy-tools.exe`. Windows mungkin menampilkan SmartScreen karena exe belum ditandatangani — klik *More info → Run anyway* hanya bila kamu mengunduhnya dari repo ini.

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
