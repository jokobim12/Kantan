<p align="center">
  <img src="assets/kantan-badge.png" alt="Logo Kantan" width="160" />
  <img src="assets/kantan-tn.png" alt="Logo Kantan Viu" width="120" />
</p>

# Kantan

**Kantan** adalah bahasa pemrograman dan framework web full-stack super ringan berbahasa Banjar yang dibangun menggunakan **Rust**, dengan sintaks modern `{ ... }`, template HTML **Viu (`.viu.tn`)**, Tailwind CSS offline, routing `arah/web.tn`, dan migrasi MySQL bawaan.

## Instalasi Cepat (Windows — CMD atau PowerShell)

```powershell
powershell -c "irm https://raw.githubusercontent.com/jokobim12/Kantan/main/install.ps1 | iex"
```

## Menjalankan Kantan (v1.0.0)

```powershell
# 1. Buat proyek full-stack baru
kantan baru nama-proyek
cd nama-proyek
kantan jalan

# 2. Generator & Migrasi Database
kantan bikin halaman produk
kantan bikin komponen kartu
kantan bikin model produk
kantan bikin api produk
kantan bikin migrasi produk
kantan migrasi
```

## Ekstensi File Resmi Kantan

| Ekstensi | Peran |
| :--- | :--- |
| `.tn` | Kode logika / backend murni (`arah/web.tn`, `mesin/model/*.tn`, `mesin/api/*.tn`, `basisdata/migrasi/*.tn`) |
| `.viu.tn` | Template tampilan HTML + Tailwind (`tampilan/halaman/*.viu.tn`, `tampilan/komponen/*.viu.tn`) |

## Tag Template Viu (`.viu.tn`)

| Tag / Directive | Fungsi |
| :--- | :--- |
| `@kantan ... @tuntung` | Blok kode logika Kantan di dalam HTML |
| `@mun(...)`, `@munlain(...)`, `@lain`, `@tuntung` | Percabangan (`if`, `elif`, `else`, `endif`) |
| `@ulang(item di daftar) ... @tuntung` | Perulangan (`foreach`) |
| `@salaman(kondisi) ... @tuntung` | Perulangan (`while`) |
| `@ambil("tampilan/komponen/navbar.viu.tn")` | Include komponen HTML atau impor file model |
| `{{ ekspresi }}` | Menampilkan nilai ke HTML (aman dari XSS) |
| `{!! ekspresi !!}` | Menampilkan HTML mentah (*unescaped*) |
| `{{-- komentar --}}` | Komentar template (tidak muncul di HTML) |

## Kamus Kata Kunci & Fungsi Dasar

| Kantan | Arti / Padanan |
| :--- | :--- |
| `mun`, `munlain`, `lain` | `if`, `elif`, `else` |
| `ulang ... di ...` | `for ... in ...` |
| `salaman` | `while` |
| `ampih`, `tarus` | `break`, `continue` |
| `gawi`, `bulik` | `function`, `return` (blok memakai `{ ... }`) |
| `p.nama` / `p["nama"]` | Akses properti objek atau kolom database |
| `bujur`, `salah`, `puang` | `true`, `false`, `null` |
| `wan`, `atawa`, `kada` | `and`, `or`, `not` |
| `tatap` | konstanta (`const`) |
| `padah(...)` | cetak ke terminal |
| `req_get`, `req_post`, `req_param` | Baca parameter URL (`GET`), form (`POST`), & route (`{slug}`) |
| `db_sambung()` | Sambungkan otomatis ke MySQL dari `.env` |
| `db_cari(sql, [param])` | Query `SELECT` (mengembalikan daftar objek/map) |
| `db_gawi(sql, [param])` | Eksekusi `INSERT`, `UPDATE`, `DELETE` |
| `skema_bikin`, `kolom_id`, `kolom_teks`, `kolom_waktu` | Schema Builder migrasi tabel MySQL |
| `ambil "file.tn"` | Impor file logika atau komponen |
| `alihkan("/tujuan")` | Redirect HTTP `302 Found` |
| `kirim_json(data)` | Kirim respon JSON (`application/json`) untuk REST API |
| `kuki_simpan`, `kuki_baca`, `kuki_hapus` | Kelola Cookie / Session browser |
| `env("KUNCI", "default")` | Baca konfigurasi dari file `.env` |
| `arah_get`, `arah_post`, `arah_semua` | Daftarkan rute & parameter `{id}` di `arah/web.tn` |
