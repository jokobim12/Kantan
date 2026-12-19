<p align="center">
  <img src="assets/kantan-badge.png" alt="Logo Kantan" width="160" />
  <img src="assets/waja-mascot.png" alt="Logo Kantan Viu" width="160" />
</p>

# Kantan

**Kantan** adalah bahasa pemrograman dan framework web full-stack super ringan berbahasa Banjar yang dibangun murni menggunakan **Rust** . Dilengkapi sintaks berbahasa banjar, template HTML **Viu (`.viu.tn`)**, **Tailwind CSS**, routing  (`routes/web.tn`), driver & migrasi **MySQL**, serta starter template siap pakai.

---

## 1. Instalasi Cepat (Windows)

Cukup jalankan **1 perintah** di terminal (CMD, PowerShell, atau Git Bash) -> pakai node.js:

```powershell
npx kantan-cli
```

*(Alternatif tanpa Node.js — langsung lewat CMD/PowerShell):*
```powershell
powershell -c "irm https://raw.githubusercontent.com/jokobim12/Kantan/main/install.ps1 | iex"
```

Installer ini otomatis memasang:
* `kantan.exe` ke `%USERPROFILE%\.kantan\bin` dan mendaftarkannya ke `PATH` Windows
* `tailwindcss.exe` untuk kompilasi Tailwind CSS **100% offline** (tanpa Node.js / `node_modules`)
* Ekstensi editor VS Code (syntax highlighting, ikon `.tn` & `.viu.tn`, dan pemeriksa error merah real-time)

---

## 2. Daftar Lengkap Perintah CLI

### Membuat & Menjalankan Proyek

| Perintah | Penjelasan |
| :--- | :--- |
| `kantan baru <nama>` | Membuat folder proyek Kantan baru lengkap dengan struktur standar (`routes/`, `app/`, `database/`, `views/`, `public/`, `.env`). |
| `kantan jalan` | Menyalakan web server lokal di `http://localhost:1010` sekaligus mengaktifkan **Tailwind CSS offline auto-watch** di background. |
| `kantan jalan <folder> <port>` | Menyalakan web server pada folder dan port kustom (contoh: `kantan jalan . 3000`). |
| `kantan <file.tn>` | Menjalankan file script Kantan murni langsung di terminal (misal `kantan contoh/kasir.tn`). |
| `kantan` | Membuka mode interaktif (**REPL**) untuk mencoba ekspresi Kantan baris demi baris. |
| `kantan --versi` | Menampilkan versi Kantan yang terpasang. |
| `kantan --bantuan` | Menampilkan ringkasan bantuan perintah di terminal. |

### Starter Template Siap Pakai (`kantan pasang`)

| Perintah | Penjelasan |
| :--- | :--- |
| `kantan pasang auth` | Memasang sistem **Login, Register, Logout, Cookie Session, dan Middleware Auth** (`app/middleware/auth.tn`) lengkap dengan hash password aman (`sandi_acak` / `sandi_cek`) serta mendaftarkan rutenya otomatis di `routes/web.tn`. |
| `kantan pasang admin` | Memasang **Dashboard Admin & Manajemen Pengguna** (`/admin`, `/admin/users`) lengkap dengan sidebar, 4 kartu KPI data asli, dan proteksi middleware login. Jika `auth` belum terpasang, otomatis ikut dipasang sekaligus. |
| `kantan pasang crud <nama>` | Memasang modul **CRUD lengkap** (Migrasi tabel + Halaman daftar/tambah + Halaman edit + Aksi simpan/ubah/hapus + 5 rute di `routes/web.tn` + otomatis menambah menu di Sidebar Admin). Contoh: `kantan pasang crud products`. |

### Generator File (`kantan bikin`) & Migrasi Database

| Perintah | Penjelasan |
| :--- | :--- |
| `kantan bikin page <nama>` | Membuat halaman Viu baru di `views/pages/<nama>.viu.tn` (sudah terhubung dengan `header` & `footer`) dan otomatis mendaftarkan rutenya di `routes/web.tn`. |
| `kantan bikin component <nama>` | Membuat komponen UI reusable di `views/components/<nama>.viu.tn` untuk dipanggil lewat `@ambil(...)`. |
| `kantan bikin model <nama>` | Membuat file model/query database di `app/models/<nama>.tn`. |
| `kantan bikin api <nama>` | Membuat endpoint REST JSON API di `app/api/<nama>.tn` dan otomatis mendaftarkannya di `/api/<nama>`. |
| `kantan bikin migration <nama>` | Membuat file skema tabel MySQL bernomor urut di `database/migrations/` (contoh: `002_products.tn`) memakai Schema Builder (`skema_bikin`). |
| `kantan migrasi` | Membaca konfigurasi `.env`, otomatis membuat database di MySQL jika belum ada (`CREATE DATABASE IF NOT EXISTS`), lalu menjalankan semua file migrasi baru secara berurutan. |

---

## 3. Alur Mulai Cepat (5 Menit Jadi Web + Login + Admin)

```powershell
# 1. Buat proyek baru & masuk ke foldernya
kantan baru tokoku
cd tokoku

# 2. (Opsional) Pasang template Login + Admin Dashboard siap pakai
kantan pasang admin

# 3. Atur DB_DATABASE / DB_PASSWORD di file .env, lalu jalankan migrasi
kantan migrasi

# 4. Jalankan server (buka http://localhost:1010 dan http://localhost:1010/admin)
kantan jalan
```

---

## 4. Struktur Folder Proyek

```text
tokoku/
├── routes/                  # Daftar rute URL aplikasi (web.tn)
├── app/
│   ├── actions/             # Handler aksi form POST (login, register, simpan data)
│   ├── api/                 # Endpoint REST JSON API (/api/...)
│   ├── middleware/          # Proteksi halaman (misal auth.tn)
│   └── models/              # Fungsi query & logika bisnis
├── database/
│   └── migrations/          # File skema tabel MySQL (001_users.tn, dst.)
├── views/
│   ├── pages/               # Halaman web (.viu.tn)
│   ├── components/          # Komponen bersama (header, navbar, footer)
│   └── app.css              # Input Tailwind CSS offline
├── public/                  # Aset statis publik (kantan.css, gambar)
├── .env                     # Konfigurasi port & koneksi MySQL
└── kantan.toml              # Metadata proyek
```

---

## 5. Ekstensi File Resmi Kantan

| Ekstensi | Peran |
| :--- | :--- |
| `.tn` | Kode logika / backend murni (`routes/web.tn`, `app/**/*.tn`, `database/migrations/*.tn`) |
| `.viu.tn` | Template tampilan HTML + Tailwind (`views/pages/*.viu.tn`, `views/components/*.viu.tn`) |

---

## 6. Tag Template Viu (`.viu.tn`)

| Tag / Directive | Fungsi |
| :--- | :--- |
| `@kantan ... @tuntung` | Blok kode logika Kantan di dalam file HTML |
| `@mun(...)`, `@munlain(...)`, `@lain`, `@tuntung` | Percabangan (`if`, `elif`, `else`, `endif`) |
| `@ulang(item di daftar) ... @tuntung` | Perulangan (`foreach`) |
| `@bila(kondisi) ... @tuntung` | Perulangan (`while`) |
| `@ambil("views/components/navbar.viu.tn")` | Include komponen HTML atau impor file model `.tn` |
| `{{ ekspresi }}` | Menampilkan nilai ke HTML (otomatis *escape*, aman dari XSS) |
| `{!! ekspresi !!}` | Menampilkan HTML mentah (*unescaped*) |
| `{{-- komentar --}}` | Komentar template (tidak muncul di HTML hasil render) |

---

## 7. Kamus Sintaks & Fungsi Bawaan

### Kata Kunci Bahasa Banjar
| Kantan | Padanan / Fungsi |
| :--- | :--- |
| `mun`, `munlain`, `lain` | `if`, `elif`, `else` |
| `ulang (x di daftar) { ... }` | `for ... in ...` |
| `bila (kondisi) { ... }` | `while` |
| `ampih`, `tarus` | `break`, `continue` |
| `gawi nama(a, b) { bulik ... }` | `function` & `return` |
| `bujur`, `salah`, `puang` | `true`, `false`, `null` |
| `wan`, `atawa`, `kada` | `and`, `or`, `not` |
| `tatap NAMA = ...` | Konstanta (`const`) |
| `p.nama` / `p["nama"]` | Akses properti objek atau kolom database |

### Fungsi Bawaan (Web, Database, & Keamanan)
| Fungsi | Kegunaan |
| :--- | :--- |
| `padah(...)`, `panjang(x)`, `teks(x)`, `angka(x)`, `jenis(x)` | Utilitas dasar & konversi tipe |
| `env("KUNCI", "default")` | Membaca variabel dari file `.env` |
| `arah_get`, `arah_post`, `arah_put`, `arah_delete`, `arah_semua` | Mendaftarkan rute & parameter `{id}` (plus middleware opsional) di `routes/web.tn` |
| `req_get`, `req_post`, `req_param`, `req_metode`, `req_jalur` | Membaca parameter URL, form `POST`, dynamic route, metode, & path |
| `alihkan("/tujuan")` | Redirect HTTP `302 Found` |
| `kirim_json(data, status)` | Mengirim respon JSON (`application/json`) untuk REST API |
| `kuki_simpan`, `kuki_baca`, `kuki_hapus` | Mengelola Cookie / Session browser (otomatis bertanda tangan **HMAC-SHA256** dengan `APP_KEY`) |
| `csrf_token()`, `csrf_field()`, `csrf_cek()` | Proteksi **CSRF** otomatis untuk form `POST` |
| `sandi_acak(pass)`, `sandi_cek(pass, hash)` | Hash & verifikasi password aman (**PBKDF2-HMAC-SHA256** 60.000 iterasi + salt acak) |
| `db_sambung()`, `db_cari(sql, [param])`, `db_gawi(sql, [param])` | Koneksi & query MySQL (otomatis membaca `.env`, aman dengan `?`) |
| `skema_bikin`, `skema_hapus`, `kolom_id`, `kolom_teks`, `kolom_unik`, `kolom_teks_panjang`, `kolom_angka`, `kolom_desimal`, `kolom_logika`, `kolom_tanggal`, `kolom_relasi`, `kolom_waktu` | Schema Builder untuk membuat tabel di `database/migrations/` |

---

## Pencipta

Dibuat oleh **Joko Bimantaro (Jokobim)** — Full-Stack Web & Game Developer, mahasiswa D3 Teknologi Informasi Politeknik Negeri Tanah Laut (Politala), Kalimantan Selatan.

*Tahap Awal Pengembangan*
