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
# 1. Buat proyek full-stack baru (ala Laravel)
waja baru nama-project
cd nama-project
waja jalan

# 2. Generator ala Artisan
waja bikin halaman produk
waja bikin komponen kartu
waja bikin model produk
waja bikin api produk
```

## Tag Template HTML Modern

| Tag | Fungsi |
| :--- | :--- |
| `{% ... %}` | Menjalankan kode/logika Waja (`mun`, `ulang`, variabel, dll.) |
| `{{ ... }}` | Menampilkan nilai ke HTML (aman dari XSS) |
| `{{{ ... }}}` | Menampilkan HTML mentah (*unescaped*) |
| `{# ... #}` | Komentar template (tidak muncul di HTML) |

## Kamus Kata Kunci Dasar

| Waja | Arti / Padanan |
| :--- | :--- |
| `mun`, `munlain`, `lain` | `if`, `elif`, `else` |
| `ulang ... di ...` | `for ... in ...` |
| `salaman` | `while` |
| `ampih`, `tarus` | `break`, `continue` |
| `gawi`, `bulik` | `def`, `return` |
| `tuntung` | penutup blok (`end`) |
| `bujur`, `salah`, `puang` | `True`, `False`, `None` |
| `wan`, `atawa`, `kada` | `and`, `or`, `not` |
| `tatap` | konstanta (`const`) |
| `padah(...)` | `print(...)` |
| `req_get`, `req_post`, `req_param` | Baca parameter URL (`GET`), form (`POST`), & dynamic route (`[id].wj`) |
| `db_sambung(url)` | Sambungkan ke database MySQL (Laragon/XAMPP) |
| `db_cari(sql, [param])` | Query `SELECT` (mengembalikan daftar objek/map) |
| `db_gawi(sql, [param])` | Eksekusi `INSERT`, `UPDATE`, `DELETE`, `CREATE TABLE` |
| `ambil "file.wj"` | Include komponen HTML atau impor fungsi Waja |
| `alihkan("/tujuan")` | Redirect HTTP `302 Found` |
| `kirim_json(data)` | Kirim respon JSON (`application/json`) untuk REST API |
| `kuki_simpan`, `kuki_baca`, `kuki_hapus` | Kelola Cookie / Session browser |
| `env("KUNCI", "default")` | Baca konfigurasi dari file `.env` |
