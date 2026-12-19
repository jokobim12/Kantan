<p align="center">
  <img src="assets/waja-mascot.png" alt="Maskot Bekantan Waja" width="140" />
</p>

# Waja

**Waja** adalah bahasa pemrograman full-stack super ringan berbahasa Banjar yang dibangun menggunakan **Rust**, dengan sintaks ringkas ala Python dan template HTML + Tailwind bawaan.

## Instalasi Cepat (Windows — CMD atau PowerShell)

```powershell
powershell -c "irm https://raw.githubusercontent.com/jokobim12/Waja/main/install.ps1 | iex"
```

## Menjalankan Waja (v1.0.0 — Framework Edition)

```powershell
# 1. Buat proyek full-stack baru
waja baru nama-project
cd nama-project
waja jalan

# 2. Generator & Migrasi Database
waja bikin halaman produk
waja bikin komponen kartu
waja bikin model produk
waja bikin api produk
waja bikin migrasi produk
waja migrasi
```

## Ekstensi File Resmi Waja

| Ekstensi | Peran |
| :--- | :--- |
| `.wj` | Kode logika / backend murni (`arah/web.wj`, `mesin/model/*.wj`, `mesin/api/*.wj`, `basisdata/migrasi/*.wj`) |
| `.vista.wj` | Template tampilan HTML + Tailwind (`tampilan/halaman/*.vista.wj`, `tampilan/komponen/*.vista.wj`) |

## Tag Template Vista (`.vista.wj`)

| Tag / Directive | Fungsi |
| :--- | :--- |
| `@waja ... @tuntung` | Blok kode logika Waja di dalam HTML |
| `@mun(...)`, `@munlain(...)`, `@lain`, `@tuntung` | Percabangan (`if`, `elif`, `else`, `endif`) |
| `@ulang(item di daftar) ... @tuntung` | Perulangan (`foreach`) |
| `@salaman(kondisi) ... @tuntung` | Perulangan (`while`) |
| `@ambil("komponen/navbar.wj")` | Include komponen HTML atau impor file model |
| `{{ ekspresi }}` | Menampilkan nilai ke HTML (aman dari XSS) |
| `{!! ekspresi !!}` | Menampilkan HTML mentah (*unescaped*) |
| `{{-- komentar --}}` | Komentar template (tidak muncul di HTML) |

## Kamus Kata Kunci Dasar

| Waja | Arti / Padanan |
| :--- | :--- |
| `mun`, `munlain`, `lain` | `if`, `elif`, `else` |
| `ulang ... di ...` | `for ... in ...` |
| `salaman` | `while` |
| `ampih`, `tarus` | `break`, `continue` |
| `gawi`, `bulik` | `function`, `return` (blok memakai `{ ... }`) |
| `p.nama` / `p["nama"]` | Akses properti objek atau kolom database |
| `bujur`, `salah`, `puang` | `True`, `False`, `None` |
| `wan`, `atawa`, `kada` | `and`, `or`, `not` |
| `tatap` | konstanta (`const`) |
| `padah(...)` | `print(...)` |
| `req_get`, `req_post`, `req_param` | Baca parameter URL (`GET`), form (`POST`), & dynamic route (`[id].wj`) |
| `db_sambung()` | Sambungkan otomatis ke MySQL dari `.env` (`DB_HOST`, `DB_DATABASE`, dll.) |
| `db_cari(sql, [param])` | Query `SELECT` (mengembalikan daftar objek/map) |
| `db_gawi(sql, [param])` | Eksekusi `INSERT`, `UPDATE`, `DELETE`, `CREATE TABLE` |
| `ambil "file.wj"` | Include komponen HTML atau impor fungsi Waja |
| `alihkan("/tujuan")` | Redirect HTTP `302 Found` |
| `kirim_json(data)` | Kirim respon JSON (`application/json`) untuk REST API |
| `kuki_simpan`, `kuki_baca`, `kuki_hapus` | Kelola Cookie / Session browser |
| `env("KUNCI", "default")` | Baca konfigurasi dari file `.env` |
| `arah_get`, `arah_post`, `arah_semua` | Daftarkan rute & parameter `{id}` di `arah/web.wj` |
