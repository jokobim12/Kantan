use std::fs;
use std::path::Path;

use crate::scaffold;

/// Memasang starter template siap pakai:
/// - `kantan pasang auth`
/// - `kantan pasang admin`
/// - `kantan pasang crud <nama>`
pub fn install_kit(name: &str, arg: Option<&str>) -> Result<(), String> {
    if !Path::new("routes/web.tn").is_file() {
        return Err(
            "Jalankan perintah ini di dalam folder proyek Kantan (yang memiliki routes/web.tn)."
                .to_string(),
        );
    }

    match name {
        "auth" => install_auth(false),
        "admin" => {
            if !Path::new("app/middleware/auth.tn").is_file() {
                install_auth(true)?;
            }
            install_admin()
        }
        "crud" => {
            let resource = arg.ok_or_else(|| {
                "Sebutkan nama tabel/resource CRUD.\nContoh: kantan pasang crud products".to_string()
            })?;
            install_crud(resource)
        }
        other => Err(format!(
            "Template '{}' tidak dikenal. Pilihan yang tersedia:\n  kantan pasang auth\n  kantan pasang admin\n  kantan pasang crud <nama>",
            other
        )),
    }
}

fn install_auth(redirect_to_admin: bool) -> Result<(), String> {
    fs::create_dir_all("app/actions").map_err(|e| e.to_string())?;
    fs::create_dir_all("app/middleware").map_err(|e| e.to_string())?;
    fs::create_dir_all("views/pages").map_err(|e| e.to_string())?;

    let after_login =
        if redirect_to_admin || Path::new("views/pages/admin/dashboard.viu.tn").is_file() {
            "/admin"
        } else {
            "/"
        };

    let auth_mw = r#"// app/middleware/auth.tn - Proteksi halaman yang butuh login

user_email = kuki_baca("kantan_user_email", "")
mun (panjang(user_email) == 0) {
    alihkan("/login?err=Silakan login terlebih dahulu")
}
"#;
    write_file("app/middleware/auth.tn", auth_mw)?;

    let register_action = format!(
        r#"// app/actions/register.tn - Proses pendaftaran akun baru

mun (kada csrf_cek()) {{
    alihkan("/register?err=Sesi formulir tidak valid, silakan muat ulang halaman")
}}

db_sambung()

name = req_post("name", "")
email = req_post("email", "")
password = req_post("password", "")

mun (panjang(name) < 2 atawa panjang(email) < 5 atawa panjang(password) < 6) {{
    alihkan("/register?err=Nama, email, dan password minimal 6 karakter wajib diisi")
}}

cek = db_cari("SELECT id FROM users WHERE email = ?", [email])
mun (panjang(cek) > 0) {{
    alihkan("/register?err=Email sudah terdaftar")
}}

hash = sandi_acak(password)
db_gawi("INSERT INTO users (name, email, password) VALUES (?, ?, ?)", [name, email, hash])

kuki_simpan("kantan_user_name", name, 86400)
kuki_simpan("kantan_user_email", email, 86400)
alihkan("{}")
"#,
        after_login
    );
    write_file("app/actions/register.tn", &register_action)?;

    let login_action = format!(
        r#"// app/actions/login.tn - Proses verifikasi login

mun (kada csrf_cek()) {{
    alihkan("/login?err=Sesi formulir tidak valid, silakan muat ulang halaman")
}}

db_sambung()

email = req_post("email", "")
password = req_post("password", "")

rows = db_cari("SELECT id, name, email, password FROM users WHERE email = ?", [email])
mun (panjang(rows) == 0) {{
    alihkan("/login?err=Email atau password salah")
}}

user = rows[0]
mun (kada sandi_cek(password, user.password)) {{
    alihkan("/login?err=Email atau password salah")
}}

kuki_simpan("kantan_user_name", user.name, 86400)
kuki_simpan("kantan_user_email", user.email, 86400)
alihkan("{}")
"#,
        after_login
    );
    write_file("app/actions/login.tn", &login_action)?;

    let logout_action = r#"// app/actions/logout.tn - Hapus sesi login

mun (kada csrf_cek()) {
    alihkan("/login")
}

kuki_hapus("kantan_user_name")
kuki_hapus("kantan_user_email")
alihkan("/login")
"#;
    write_file("app/actions/logout.tn", logout_action)?;

    let login_page = r#"@kantan
  judul = "Login"
  err = req_get("err", "")
@tuntung
@ambil("views/components/header.viu.tn")

<div class="w-full max-w-md bg-white border border-neutral-200 rounded-sm p-8 space-y-6">
  <div>
    <p class="text-xs font-semibold uppercase tracking-widest text-[#DD6B3B]">Autentikasi</p>
    <h1 class="mt-1.5 text-2xl font-bold text-neutral-900">Masuk ke Akun</h1>
  </div>

  @mun(panjang(err) > 0)
    <div class="px-3.5 py-2.5 bg-red-50 border border-red-200 text-red-700 text-xs rounded-sm">
      {{ err }}
    </div>
  @tuntung

  <form method="POST" action="/login" class="space-y-4">
    {!! csrf_field() !!}
    <div>
      <label class="block text-xs font-medium text-neutral-700 mb-1">Email</label>
      <input type="email" name="email" required placeholder="nama@email.com" class="w-full px-3 py-2 text-sm border border-neutral-300 rounded-sm focus:border-[#DD6B3B] focus:outline-none" />
    </div>
    <div>
      <label class="block text-xs font-medium text-neutral-700 mb-1">Password</label>
      <input type="password" name="password" required placeholder="Minimal 6 karakter" class="w-full px-3 py-2 text-sm border border-neutral-300 rounded-sm focus:border-[#DD6B3B] focus:outline-none" />
    </div>
    <button type="submit" class="w-full py-2.5 bg-[#DD6B3B] hover:bg-[#c55a2d] text-white text-sm font-medium rounded-sm cursor-pointer">
      Masuk
    </button>
  </form>

  <p class="text-xs text-neutral-500 text-center">
    Belum punya akun? <a href="/register" class="text-[#DD6B3B] font-medium hover:underline">Daftar sekarang</a>
  </p>
</div>

@ambil("views/components/footer.viu.tn")
"#;
    write_file("views/pages/login.viu.tn", login_page)?;

    let register_page = r#"@kantan
  judul = "Register"
  err = req_get("err", "")
@tuntung
@ambil("views/components/header.viu.tn")

<div class="w-full max-w-md bg-white border border-neutral-200 rounded-sm p-8 space-y-6">
  <div>
    <p class="text-xs font-semibold uppercase tracking-widest text-[#DD6B3B]">Autentikasi</p>
    <h1 class="mt-1.5 text-2xl font-bold text-neutral-900">Buat Akun Baru</h1>
  </div>

  @mun(panjang(err) > 0)
    <div class="px-3.5 py-2.5 bg-red-50 border border-red-200 text-red-700 text-xs rounded-sm">
      {{ err }}
    </div>
  @tuntung

  <form method="POST" action="/register" class="space-y-4">
    {!! csrf_field() !!}
    <div>
      <label class="block text-xs font-medium text-neutral-700 mb-1">Nama Lengkap</label>
      <input type="text" name="name" required placeholder="Joko Bimantaro" class="w-full px-3 py-2 text-sm border border-neutral-300 rounded-sm focus:border-[#DD6B3B] focus:outline-none" />
    </div>
    <div>
      <label class="block text-xs font-medium text-neutral-700 mb-1">Email</label>
      <input type="email" name="email" required placeholder="nama@email.com" class="w-full px-3 py-2 text-sm border border-neutral-300 rounded-sm focus:border-[#DD6B3B] focus:outline-none" />
    </div>
    <div>
      <label class="block text-xs font-medium text-neutral-700 mb-1">Password</label>
      <input type="password" name="password" required placeholder="Minimal 6 karakter" class="w-full px-3 py-2 text-sm border border-neutral-300 rounded-sm focus:border-[#DD6B3B] focus:outline-none" />
    </div>
    <button type="submit" class="w-full py-2.5 bg-[#DD6B3B] hover:bg-[#c55a2d] text-white text-sm font-medium rounded-sm cursor-pointer">
      Daftar
    </button>
  </form>

  <p class="text-xs text-neutral-500 text-center">
    Sudah punya akun? <a href="/login" class="text-[#DD6B3B] font-medium hover:underline">Masuk di sini</a>
  </p>
</div>

@ambil("views/components/footer.viu.tn")
"#;
    write_file("views/pages/register.viu.tn", register_page)?;

    scaffold::append_route("arah_get(\"/login\", \"views/pages/login.viu.tn\")");
    scaffold::append_route("arah_post(\"/login\", \"app/actions/login.tn\")");
    scaffold::append_route("arah_get(\"/register\", \"views/pages/register.viu.tn\")");
    scaffold::append_route("arah_post(\"/register\", \"app/actions/register.tn\")");
    scaffold::append_route("arah_post(\"/logout\", \"app/actions/logout.tn\")");

    println!("[OK] Template Auth berhasil dipasang!");
    println!("  - views/pages/login.viu.tn & register.viu.tn");
    println!("  - app/actions/login.tn, register.tn, logout.tn");
    println!("  - app/middleware/auth.tn");

    Ok(())
}

fn install_admin() -> Result<(), String> {
    fs::create_dir_all("views/pages/admin").map_err(|e| e.to_string())?;
    fs::create_dir_all("views/components").map_err(|e| e.to_string())?;

    let _ = update_redirect_to_admin("app/actions/login.tn");
    let _ = update_redirect_to_admin("app/actions/register.tn");

    // 1. Sidebar Admin bersih (terinspirasi tata letak referensi, warna Kantan, flat rounded-sm)
    let sidebar = r#"{{-- views/components/admin_sidebar.viu.tn --}}
@kantan
  jalur = req_jalur()
  user_name = kuki_baca("kantan_user_name", "Admin")
  user_email = kuki_baca("kantan_user_email", "")
@tuntung
<aside class="w-64 shrink-0 bg-white border-r border-neutral-200 flex flex-col justify-between">
  <div class="p-4 space-y-6">
    <!-- Brand -->
    <a href="/admin" class="px-2 py-2 flex items-center gap-3 border-b border-neutral-200 pb-4">
      <img src="/kantan-logo.png" alt="Kantan" class="h-7 w-auto" />
      <span class="text-sm font-semibold text-neutral-900">{{ env("APP_NAMA", "Kantan") }}</span>
    </a>

    <!-- Menu Utama -->
    <div class="space-y-1">
      <p class="px-3 pb-1 text-[11px] font-semibold uppercase tracking-wider text-neutral-400">Menu Utama</p>
      <a href="/admin" class="flex items-center gap-3 px-3 py-2 text-sm rounded-sm @mun(jalur == "/admin") bg-[#DD6B3B] text-white font-medium @lain text-neutral-600 hover:bg-neutral-100 hover:text-neutral-900 @tuntung">
        <svg xmlns="http://www.w3.org/2000/svg" class="w-4 h-4 shrink-0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="3" y="3" width="7" height="7"/><rect x="14" y="3" width="7" height="7"/><rect x="14" y="14" width="7" height="7"/><rect x="3" y="14" width="7" height="7"/></svg>
        <span>Dashboard</span>
      </a>
      <a href="/admin/users" class="flex items-center gap-3 px-3 py-2 text-sm rounded-sm @mun(jalur == "/admin/users") bg-[#DD6B3B] text-white font-medium @lain text-neutral-600 hover:bg-neutral-100 hover:text-neutral-900 @tuntung">
        <svg xmlns="http://www.w3.org/2000/svg" class="w-4 h-4 shrink-0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"/><circle cx="9" cy="7" r="4"/><path d="M22 21v-2a4 4 0 0 0-3-3.87"/><path d="M16 3.13a4 4 0 0 1 0 7.75"/></svg>
        <span>Pengguna</span>
      </a>
      {{-- CRUD_LINKS --}}
    </div>

    <!-- Menu Akun -->
    <div class="space-y-1 pt-2 border-t border-neutral-200">
      <p class="px-3 pb-1 text-[11px] font-semibold uppercase tracking-wider text-neutral-400">Halaman Akun</p>
      <a href="/" class="flex items-center gap-3 px-3 py-2 text-sm rounded-sm text-neutral-600 hover:bg-neutral-100 hover:text-neutral-900">
        <svg xmlns="http://www.w3.org/2000/svg" class="w-4 h-4 shrink-0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M3 9l9-7 9 7v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/><polyline points="9 22 9 12 15 12 15 22"/></svg>
        <span>Beranda Web</span>
      </a>
      <form method="POST" action="/logout">
        {!! csrf_field() !!}
        <button type="submit" class="w-full flex items-center gap-3 px-3 py-2 text-sm rounded-sm text-neutral-600 hover:bg-red-50 hover:text-red-700 cursor-pointer text-left">
          <svg xmlns="http://www.w3.org/2000/svg" class="w-4 h-4 shrink-0" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4"/><polyline points="16 17 21 12 16 7"/><line x1="21" y1="12" x2="9" y2="12"/></svg>
          <span>Keluar</span>
        </button>
      </form>
    </div>
  </div>

  <div class="p-4 border-t border-neutral-200 bg-neutral-50">
    <p class="text-xs font-semibold text-neutral-900 truncate">{{ user_name }}</p>
    <p class="text-[11px] text-neutral-500 truncate">{{ user_email }}</p>
  </div>
</aside>
"#;
    write_file("views/components/admin_sidebar.viu.tn", sidebar)?;

    // 2. Halaman Dashboard Admin (100% data asli MySQL & .env, 0 dummy)
    let dashboard = r#"@kantan
  db_sambung()
  users = db_cari("SELECT id, name, email, dibuat_pada FROM users ORDER BY id DESC")
  migrasi = db_cari("SELECT id, nama, dijalankan_pada FROM kantan_migrasi ORDER BY id DESC")
  total_users = panjang(users)
  total_migrasi = panjang(migrasi)
  user_name = kuki_baca("kantan_user_name", "Admin")
@tuntung
<!DOCTYPE html>
<html lang="id">
<head>
  <meta charset="UTF-8">
  <meta name="viewport" content="width=device-width, initial-scale=1.0">
  <title>Dashboard - {{ env("APP_NAMA", "Kantan") }}</title>
  <link rel="stylesheet" href="/kantan.css">
</head>
<body class="h-screen overflow-hidden bg-neutral-100 text-neutral-900 antialiased flex">

  @ambil("views/components/admin_sidebar.viu.tn")

  <div class="flex-1 flex flex-col overflow-hidden">
    <!-- Top Breadcrumb Bar -->
    <header class="h-14 shrink-0 bg-white border-b border-neutral-200 px-8 flex items-center justify-between">
      <div class="text-xs text-neutral-500">
        Admin <span class="mx-1.5 text-neutral-300">/</span> <span class="font-semibold text-neutral-900">Dashboard</span>
      </div>
      <div class="flex items-center gap-3 text-xs text-neutral-600">
        <span class="px-2 py-0.5 bg-neutral-100 border border-neutral-200 rounded-sm font-mono">PORT {{ env("PORT", "1010") }}</span>
        <span class="font-medium text-neutral-900">{{ user_name }}</span>
      </div>
    </header>

    <!-- Konten Utama -->
    <main class="flex-1 overflow-y-auto p-8 space-y-6">
      <div>
        <h1 class="text-2xl font-bold text-neutral-900">Dashboard</h1>
        <p class="mt-1 text-sm text-neutral-500">Ringkasan data aktual aplikasi dan basis data MySQL.</p>
      </div>

      <!-- 4 Kartu KPI Data Asli -->
      <div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
        <div class="bg-white border border-neutral-200 rounded-sm">
          <div class="p-4 flex items-start justify-between">
            <div>
              <p class="text-xs text-neutral-500">Total Pengguna</p>
              <p class="mt-1 text-2xl font-bold text-neutral-900">{{ total_users }}</p>
            </div>
            <div class="w-9 h-9 bg-[#DD6B3B] text-white rounded-sm flex items-center justify-center">
              <svg xmlns="http://www.w3.org/2000/svg" class="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"/><circle cx="9" cy="7" r="4"/></svg>
            </div>
          </div>
          <div class="px-4 py-2 border-t border-neutral-100 text-xs text-neutral-500">
            Data dari tabel <span class="font-mono text-neutral-700">users</span>
          </div>
        </div>

        <div class="bg-white border border-neutral-200 rounded-sm">
          <div class="p-4 flex items-start justify-between">
            <div>
              <p class="text-xs text-neutral-500">Migrasi Aktif</p>
              <p class="mt-1 text-2xl font-bold text-neutral-900">{{ total_migrasi }}</p>
            </div>
            <div class="w-9 h-9 bg-neutral-900 text-white rounded-sm flex items-center justify-center">
              <svg xmlns="http://www.w3.org/2000/svg" class="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><ellipse cx="12" cy="5" rx="9" ry="3"/><path d="M21 12c0 1.66-4 3-9 3s-9-1.34-9-3"/><path d="M3 5v14c0 1.66 4 3 9 3s9-1.34 9-3V5"/></svg>
            </div>
          </div>
          <div class="px-4 py-2 border-t border-neutral-100 text-xs text-neutral-500">
            Tercatat di <span class="font-mono text-neutral-700">kantan_migrasi</span>
          </div>
        </div>

        <div class="bg-white border border-neutral-200 rounded-sm">
          <div class="p-4 flex items-start justify-between">
            <div class="min-w-0">
              <p class="text-xs text-neutral-500">Database MySQL</p>
              <p class="mt-1 text-lg font-bold text-neutral-900 truncate font-mono">{{ env("DB_DATABASE", "-") }}</p>
            </div>
            <div class="w-9 h-9 bg-neutral-900 text-white rounded-sm flex items-center justify-center shrink-0">
              <svg xmlns="http://www.w3.org/2000/svg" class="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="2" y="3" width="20" height="14" rx="1"/><line x1="8" y1="21" x2="16" y2="21"/><line x1="12" y1="17" x2="12" y2="21"/></svg>
            </div>
          </div>
          <div class="px-4 py-2 border-t border-neutral-100 text-xs text-neutral-500 font-mono">
            {{ env("DB_HOST", "127.0.0.1") }}:{{ env("DB_PORT", "3306") }}
          </div>
        </div>

        <div class="bg-white border border-neutral-200 rounded-sm">
          <div class="p-4 flex items-start justify-between">
            <div>
              <p class="text-xs text-neutral-500">Engine Aktif</p>
              <p class="mt-1 text-2xl font-bold text-[#DD6B3B]">v1.0.0</p>
            </div>
            <div class="w-9 h-9 bg-[#DD6B3B] text-white rounded-sm flex items-center justify-center">
              <svg xmlns="http://www.w3.org/2000/svg" class="w-4 h-4" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><polygon points="13 2 3 14 12 14 11 22 21 10 12 10 13 2"/></svg>
            </div>
          </div>
          <div class="px-4 py-2 border-t border-neutral-100 text-xs text-neutral-500">
            Kantan Native Rust Runtime
          </div>
        </div>
      </div>

      <!-- Grid 2 Kolom Bawah: Tabel Pengguna & Riwayat Migrasi -->
      <div class="grid grid-cols-1 lg:grid-cols-12 gap-5">
        <!-- Kiri: Tabel Pengguna -->
        <div class="lg:col-span-8 bg-white border border-neutral-200 rounded-sm overflow-hidden">
          <div class="px-5 py-4 border-b border-neutral-200 flex items-center justify-between">
            <div>
              <h2 class="text-sm font-semibold text-neutral-900">Pengguna Terdaftar</h2>
              <p class="text-xs text-neutral-500">{{ total_users }} akun tersimpan di database</p>
            </div>
            <a href="/admin/users" class="text-xs font-medium text-[#DD6B3B] hover:underline">Lihat semua</a>
          </div>
          <table class="w-full text-left text-sm">
            <thead class="bg-neutral-50 border-b border-neutral-200 text-[11px] uppercase tracking-wider text-neutral-500">
              <tr>
                <th class="px-5 py-2.5">Nama</th>
                <th class="px-5 py-2.5">Email</th>
                <th class="px-5 py-2.5">Terdaftar</th>
              </tr>
            </thead>
            <tbody class="divide-y divide-neutral-200 text-xs">
              @ulang(u di users)
                <tr>
                  <td class="px-5 py-3 font-medium text-neutral-900">{{ u.name }}</td>
                  <td class="px-5 py-3 text-neutral-600">{{ u.email }}</td>
                  <td class="px-5 py-3 font-mono text-neutral-500">{{ u.dibuat_pada }}</td>
                </tr>
              @tuntung
            </tbody>
          </table>
        </div>

        <!-- Kanan: Riwayat Migrasi (Data Asli) -->
        <div class="lg:col-span-4 bg-white border border-neutral-200 rounded-sm">
          <div class="px-5 py-4 border-b border-neutral-200">
            <h2 class="text-sm font-semibold text-neutral-900">Riwayat Migrasi</h2>
            <p class="text-xs text-neutral-500">Skema database yang sudah berjalan</p>
          </div>
          <div class="p-5 space-y-4">
            @ulang(m di migrasi)
              <div class="flex items-start gap-3">
                <span class="mt-1.5 w-2 h-2 rounded-sm bg-[#DD6B3B] shrink-0"></span>
                <div class="min-w-0">
                  <p class="text-xs font-mono font-semibold text-neutral-900 truncate">{{ m.nama }}</p>
                  <p class="text-[11px] text-neutral-500">{{ m.dijalankan_pada }}</p>
                </div>
              </div>
            @tuntung
          </div>
        </div>
      </div>
    </main>
  </div>

</body>
</html>
"#;
    write_file("views/pages/admin/dashboard.viu.tn", dashboard)?;

    // 3. Halaman Daftar Pengguna
    let users_page = r#"@kantan
  db_sambung()
  users = db_cari("SELECT id, name, email, dibuat_pada FROM users ORDER BY id DESC")
  user_name = kuki_baca("kantan_user_name", "Admin")
@tuntung
<!DOCTYPE html>
<html lang="id">
<head>
  <meta charset="UTF-8">
  <meta name="viewport" content="width=device-width, initial-scale=1.0">
  <title>Pengguna - {{ env("APP_NAMA", "Kantan") }}</title>
  <link rel="stylesheet" href="/kantan.css">
</head>
<body class="h-screen overflow-hidden bg-neutral-100 text-neutral-900 antialiased flex">

  @ambil("views/components/admin_sidebar.viu.tn")

  <div class="flex-1 flex flex-col overflow-hidden">
    <header class="h-14 shrink-0 bg-white border-b border-neutral-200 px-8 flex items-center justify-between">
      <div class="text-xs text-neutral-500">
        Admin <span class="mx-1.5 text-neutral-300">/</span> <span class="font-semibold text-neutral-900">Pengguna</span>
      </div>
      <span class="text-xs font-medium text-neutral-900">{{ user_name }}</span>
    </header>

    <main class="flex-1 overflow-y-auto p-8 space-y-5">
      <div class="flex items-center justify-between">
        <div>
          <h1 class="text-2xl font-bold text-neutral-900">Pengguna</h1>
          <p class="mt-1 text-sm text-neutral-500">Daftar seluruh akun terdaftar di tabel users.</p>
        </div>
        <span class="px-3 py-1 bg-white border border-neutral-200 rounded-sm text-xs font-mono text-neutral-700">{{ panjang(users) }} pengguna</span>
      </div>

      <div class="bg-white border border-neutral-200 rounded-sm overflow-hidden">
        <table class="w-full text-left text-sm">
          <thead class="bg-neutral-50 border-b border-neutral-200 text-xs uppercase text-neutral-500">
            <tr>
              <th class="px-5 py-3">ID</th>
              <th class="px-5 py-3">Nama</th>
              <th class="px-5 py-3">Email</th>
              <th class="px-5 py-3">Terdaftar</th>
            </tr>
          </thead>
          <tbody class="divide-y divide-neutral-200">
            @ulang(u di users)
              <tr>
                <td class="px-5 py-3 font-mono text-xs text-neutral-500">{{ u.id }}</td>
                <td class="px-5 py-3 font-medium text-neutral-900">{{ u.name }}</td>
                <td class="px-5 py-3 text-neutral-600">{{ u.email }}</td>
                <td class="px-5 py-3 text-xs font-mono text-neutral-500">{{ u.dibuat_pada }}</td>
              </tr>
            @tuntung
          </tbody>
        </table>
      </div>
    </main>
  </div>

</body>
</html>
"#;
    write_file("views/pages/admin/users.viu.tn", users_page)?;

    scaffold::append_route(
        "arah_get(\"/admin\", \"views/pages/admin/dashboard.viu.tn\", \"app/middleware/auth.tn\")",
    );
    scaffold::append_route(
        "arah_get(\"/admin/users\", \"views/pages/admin/users.viu.tn\", \"app/middleware/auth.tn\")",
    );

    println!("[OK] Template Dashboard Admin berhasil dipasang!");
    println!("  - views/components/admin_sidebar.viu.tn");
    println!("  - views/pages/admin/dashboard.viu.tn");
    println!("  - views/pages/admin/users.viu.tn");
    println!("  Akses di: http://localhost:1010/admin");

    Ok(())
}

/// Memasang modul CRUD lengkap (Migrasi + List + Tambah + Edit + Hapus + Rute + Sidebar Admin):
/// `kantan pasang crud products`
fn install_crud(raw_name: &str) -> Result<(), String> {
    let clean = raw_name
        .trim()
        .to_lowercase()
        .replace(' ', "_")
        .replace('-', "_");
    if clean.is_empty() || !clean.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err("Nama CRUD hanya boleh berisi huruf, angka, dan '_'.".to_string());
    }

    let title = capitalize(&clean.replace('_', " "));
    let has_admin = Path::new("views/components/admin_sidebar.viu.tn").is_file();
    let has_auth = Path::new("app/middleware/auth.tn").is_file();

    fs::create_dir_all("database/migrations").map_err(|e| e.to_string())?;
    fs::create_dir_all("app/actions").map_err(|e| e.to_string())?;
    fs::create_dir_all(format!("views/pages/{}", clean)).map_err(|e| e.to_string())?;

    // 1. Migrasi tabel
    let mut next_num: usize = 1;
    if let Ok(entries) = fs::read_dir("database/migrations") {
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().ends_with(".tn") {
                next_num += 1;
            }
        }
    }
    let mig_file = format!("database/migrations/{:03}_{}.tn", next_num, clean);
    let mig_content = format!(
        "// {} - Jalankan lewat: kantan migrasi\n\n\
         skema_bikin(\"{}\", [\n  \
           kolom_id(),\n  \
           kolom_teks(\"name\", 120),\n  \
           kolom_teks_panjang(\"description\"),\n  \
           kolom_waktu()\n\
         ])\n",
        mig_file, clean
    );
    write_file(&mig_file, &mig_content)?;

    // 2. Action Store (POST /<name>/store)
    let store_path = format!("app/actions/{}_store.tn", clean);
    let store_code = format!(
        "// {}\n\n\
         mun (kada csrf_cek()) {{\n  \
           alihkan(\"/{}\")\n\
         }}\n\n\
         db_sambung()\n\
         name = req_post(\"name\", \"\")\n\
         description = req_post(\"description\", \"\")\n\n\
         mun (panjang(name) > 0) {{\n  \
           db_gawi(\"INSERT INTO {} (name, description) VALUES (?, ?)\", [name, description])\n\
         }}\n\n\
         alihkan(\"/{}\")\n",
        store_path, clean, clean, clean
    );
    write_file(&store_path, &store_code)?;

    // 3. Action Update (POST /<name>/{id}/update)
    let update_path = format!("app/actions/{}_update.tn", clean);
    let update_code = format!(
        "// {}\n\n\
         mun (kada csrf_cek()) {{\n  \
           alihkan(\"/{}\")\n\
         }}\n\n\
         db_sambung()\n\
         id = angka(req_param(\"id\", \"0\"))\n\
         name = req_post(\"name\", \"\")\n\
         description = req_post(\"description\", \"\")\n\n\
         mun (id > 0 wan panjang(name) > 0) {{\n  \
           db_gawi(\"UPDATE {} SET name = ?, description = ? WHERE id = ?\", [name, description, id])\n\
         }}\n\n\
         alihkan(\"/{}\")\n",
        update_path, clean, clean, clean
    );
    write_file(&update_path, &update_code)?;

    // 4. Action Delete (POST /<name>/{id}/delete)
    let delete_path = format!("app/actions/{}_delete.tn", clean);
    let delete_code = format!(
        "// {}\n\n\
         mun (kada csrf_cek()) {{\n  \
           alihkan(\"/{}\")\n\
         }}\n\n\
         db_sambung()\n\
         id = angka(req_param(\"id\", \"0\"))\n\n\
         mun (id > 0) {{\n  \
           db_gawi(\"DELETE FROM {} WHERE id = ?\", [id])\n\
         }}\n\n\
         alihkan(\"/{}\")\n",
        delete_path, clean, clean, clean
    );
    write_file(&delete_path, &delete_code)?;

    // 5. Halaman Index (List + Tambah + Hapus)
    let index_path = format!("views/pages/{}/index.viu.tn", clean);
    let index_html = if has_admin {
        format!(
            r#"@kantan
  db_sambung()
  items = db_cari("SELECT id, name, description, dibuat_pada FROM {tbl} ORDER BY id DESC")
  user_name = kuki_baca("kantan_user_name", "Admin")
@tuntung
<!DOCTYPE html>
<html lang="id">
<head>
  <meta charset="UTF-8">
  <meta name="viewport" content="width=device-width, initial-scale=1.0">
  <title>{title} - {{{{ env("APP_NAMA", "Kantan") }}}}</title>
  <link rel="stylesheet" href="/kantan.css">
</head>
<body class="h-screen overflow-hidden bg-neutral-100 text-neutral-900 antialiased flex">

  @ambil("views/components/admin_sidebar.viu.tn")

  <div class="flex-1 flex flex-col overflow-hidden">
    <header class="h-14 shrink-0 bg-white border-b border-neutral-200 px-8 flex items-center justify-between">
      <div class="text-xs text-neutral-500">
        Admin <span class="mx-1.5 text-neutral-300">/</span> <span class="font-semibold text-neutral-900">{title}</span>
      </div>
      <span class="text-xs font-medium text-neutral-900">{{{{ user_name }}}}</span>
    </header>

    <main class="flex-1 overflow-y-auto p-8 space-y-6">
      <div class="flex items-center justify-between">
        <div>
          <h1 class="text-2xl font-bold text-neutral-900">{title}</h1>
          <p class="mt-1 text-sm text-neutral-500">Kelola data tabel <code class="font-mono">{tbl}</code>.</p>
        </div>
        <span class="px-3 py-1 bg-white border border-neutral-200 rounded-sm text-xs font-mono text-neutral-700">{{{{ panjang(items) }}}} data</span>
      </div>

      <!-- Form Tambah -->
      <div class="bg-white border border-neutral-200 rounded-sm p-5">
        <form method="POST" action="/{tbl}/store" class="grid grid-cols-1 md:grid-cols-12 gap-3">
          {{!! csrf_field() !!}}
          <input type="text" name="name" required placeholder="Nama {tbl}" class="md:col-span-4 px-3 py-2 text-sm border border-neutral-300 rounded-sm focus:border-[#DD6B3B] focus:outline-none" />
          <input type="text" name="description" placeholder="Keterangan (opsional)" class="md:col-span-6 px-3 py-2 text-sm border border-neutral-300 rounded-sm focus:border-[#DD6B3B] focus:outline-none" />
          <button type="submit" class="md:col-span-2 py-2 bg-[#DD6B3B] hover:bg-[#c55a2d] text-white text-sm font-medium rounded-sm cursor-pointer">
            Tambah
          </button>
        </form>
      </div>

      <!-- Tabel Data -->
      <div class="bg-white border border-neutral-200 rounded-sm overflow-hidden">
        <table class="w-full text-left text-sm">
          <thead class="bg-neutral-50 border-b border-neutral-200 text-xs uppercase text-neutral-500">
            <tr>
              <th class="px-5 py-3">ID</th>
              <th class="px-5 py-3">Nama</th>
              <th class="px-5 py-3">Keterangan</th>
              <th class="px-5 py-3 text-right">Aksi</th>
            </tr>
          </thead>
          <tbody class="divide-y divide-neutral-200">
            @mun(panjang(items) == 0)
              <tr>
                <td colspan="4" class="px-5 py-8 text-center text-xs text-neutral-500">Belum ada data.</td>
              </tr>
            @lain
              @ulang(row di items)
                <tr>
                  <td class="px-5 py-3 font-mono text-xs text-neutral-500">{{{{ row.id }}}}</td>
                  <td class="px-5 py-3 font-medium text-neutral-900">{{{{ row.name }}}}</td>
                  <td class="px-5 py-3 text-neutral-600 text-xs">{{{{ row.description }}}}</td>
                  <td class="px-5 py-3 text-right space-x-2">
                    <a href="/{tbl}/{{{{ row.id }}}}/edit" class="inline-block px-2.5 py-1 text-xs bg-neutral-100 hover:bg-neutral-200 border border-neutral-200 text-neutral-800 rounded-sm">Edit</a>
                    <form method="POST" action="/{tbl}/{{{{ row.id }}}}/delete" class="inline">
                      {{!! csrf_field() !!}}
                      <button type="submit" class="px-2.5 py-1 text-xs bg-red-50 hover:bg-red-100 border border-red-200 text-red-700 rounded-sm cursor-pointer">Hapus</button>
                    </form>
                  </td>
                </tr>
              @tuntung
            @tuntung
          </tbody>
        </table>
      </div>
    </main>
  </div>

</body>
</html>
"#,
            tbl = clean,
            title = title
        )
    } else {
        format!(
            r#"@kantan
  judul = "{title}"
  db_sambung()
  items = db_cari("SELECT id, name, description FROM {tbl} ORDER BY id DESC")
@tuntung
@ambil("views/components/header.viu.tn")

<div class="max-w-5xl w-full bg-white border border-neutral-200 rounded-sm p-8 space-y-6">
  <div class="flex items-center justify-between">
    <h1 class="text-2xl font-bold text-neutral-900">{title}</h1>
    <span class="text-xs font-mono text-neutral-500">{{{{ panjang(items) }}}} data</span>
  </div>

  <form method="POST" action="/{tbl}/store" class="grid grid-cols-1 md:grid-cols-12 gap-3">
    {{!! csrf_field() !!}}
    <input type="text" name="name" required placeholder="Nama {tbl}" class="md:col-span-4 px-3 py-2 text-sm border border-neutral-300 rounded-sm" />
    <input type="text" name="description" placeholder="Keterangan" class="md:col-span-6 px-3 py-2 text-sm border border-neutral-300 rounded-sm" />
    <button type="submit" class="md:col-span-2 py-2 bg-[#DD6B3B] text-white text-sm font-medium rounded-sm cursor-pointer">Tambah</button>
  </form>

  <div class="divide-y divide-neutral-200 border border-neutral-200 rounded-sm text-sm">
    @ulang(row di items)
      <div class="px-4 py-3 flex items-center justify-between">
        <div>
          <p class="font-medium text-neutral-900">{{{{ row.name }}}}</p>
          <p class="text-xs text-neutral-500">{{{{ row.description }}}}</p>
        </div>
        <div class="flex items-center gap-2">
          <a href="/{tbl}/{{{{ row.id }}}}/edit" class="px-2.5 py-1 text-xs bg-neutral-100 border border-neutral-200 rounded-sm">Edit</a>
          <form method="POST" action="/{tbl}/{{{{ row.id }}}}/delete">
            {{!! csrf_field() !!}}
            <button type="submit" class="px-2.5 py-1 text-xs bg-red-50 border border-red-200 text-red-700 rounded-sm cursor-pointer">Hapus</button>
          </form>
        </div>
      </div>
    @tuntung
  </div>
</div>

@ambil("views/components/footer.viu.tn")
"#,
            tbl = clean,
            title = title
        )
    };
    write_file(&index_path, &index_html)?;

    // 6. Halaman Edit
    let edit_path = format!("views/pages/{}/edit.viu.tn", clean);
    let edit_html = format!(
        r#"@kantan
  judul = "Edit {title}"
  db_sambung()
  id = angka(req_param("id", "0"))
  rows = db_cari("SELECT id, name, description FROM {tbl} WHERE id = ?", [id])
  mun (panjang(rows) == 0) {{
    alihkan("/{tbl}")
  }}
  row = rows[0]
@tuntung
@ambil("views/components/header.viu.tn")

<div class="w-full max-w-lg bg-white border border-neutral-200 rounded-sm p-8 space-y-6">
  <div>
    <p class="text-xs font-semibold uppercase tracking-widest text-[#DD6B3B]">Edit Data</p>
    <h1 class="mt-1 text-2xl font-bold text-neutral-900">Ubah {title} #{{{{ row.id }}}}</h1>
  </div>

  <form method="POST" action="/{tbl}/{{{{ row.id }}}}/update" class="space-y-4">
    {{!! csrf_field() !!}}
    <div>
      <label class="block text-xs font-medium text-neutral-700 mb-1">Nama</label>
      <input type="text" name="name" required value="{{{{ row.name }}}}" class="w-full px-3 py-2 text-sm border border-neutral-300 rounded-sm focus:border-[#DD6B3B] focus:outline-none" />
    </div>
    <div>
      <label class="block text-xs font-medium text-neutral-700 mb-1">Keterangan</label>
      <textarea name="description" rows="3" class="w-full px-3 py-2 text-sm border border-neutral-300 rounded-sm focus:border-[#DD6B3B] focus:outline-none">{{{{ row.description }}}}</textarea>
    </div>
    <div class="flex items-center gap-3">
      <button type="submit" class="px-4 py-2 bg-[#DD6B3B] hover:bg-[#c55a2d] text-white text-sm font-medium rounded-sm cursor-pointer">Simpan Perubahan</button>
      <a href="/{tbl}" class="px-4 py-2 bg-white border border-neutral-300 text-neutral-700 text-sm font-medium rounded-sm">Batal</a>
    </div>
  </form>
</div>

@ambil("views/components/footer.viu.tn")
"#,
        tbl = clean,
        title = title
    );
    write_file(&edit_path, &edit_html)?;

    // 7. Daftarkan 5 rute CRUD di routes/web.tn
    let mw_suffix = if has_auth {
        ", \"app/middleware/auth.tn\""
    } else {
        ""
    };
    scaffold::append_route(&format!(
        "arah_get(\"/{}\", \"{}\"{})",
        clean, index_path, mw_suffix
    ));
    scaffold::append_route(&format!(
        "arah_post(\"/{}/store\", \"{}\"{})",
        clean, store_path, mw_suffix
    ));
    scaffold::append_route(&format!(
        "arah_get(\"/{}/{{id}}/edit\", \"{}\"{})",
        clean, edit_path, mw_suffix
    ));
    scaffold::append_route(&format!(
        "arah_post(\"/{}/{{id}}/update\", \"{}\"{})",
        clean, update_path, mw_suffix
    ));
    scaffold::append_route(&format!(
        "arah_post(\"/{}/{{id}}/delete\", \"{}\"{})",
        clean, delete_path, mw_suffix
    ));

    // 8. Otomatis tambahkan link ke Sidebar Admin jika admin_sidebar.viu.tn ada
    if has_admin {
        let _ = append_admin_sidebar_link(&clean, &title);
    }

    println!("[OK] Modul CRUD '{}' berhasil dipasang!", title);
    println!("  - {}", mig_file);
    println!("  - {} & {}", index_path, edit_path);
    println!("  - {}, {}, {}", store_path, update_path, delete_path);
    if has_admin {
        println!("  - Menu '{}' otomatis ditambahkan ke Sidebar Admin!", title);
    }
    println!("  Jalankan 'kantan migrasi' lalu buka http://localhost:1010/{}", clean);

    Ok(())
}

fn append_admin_sidebar_link(slug: &str, title: &str) -> Result<(), String> {
    let sidebar_path = "views/components/admin_sidebar.viu.tn";
    let content = fs::read_to_string(sidebar_path).map_err(|e| e.to_string())?;
    let href = format!("href=\"/{}\"", slug);
    if content.contains(&href) {
        return Ok(());
    }
    let marker = "{{-- CRUD_LINKS --}}";
    if !content.contains(marker) {
        return Ok(());
    }
    let link = format!(
        "<a href=\"/{slug}\" class=\"flex items-center gap-3 px-3 py-2 text-sm rounded-sm @mun(jalur == &quot;/{slug}&quot;) bg-[#DD6B3B] text-white font-medium @lain text-neutral-600 hover:bg-neutral-100 hover:text-neutral-900 @tuntung\">\n        <svg xmlns=\"http://www.w3.org/2000/svg\" class=\"w-4 h-4 shrink-0\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\"><path d=\"M4 6h16M4 12h16M4 18h16\"/></svg>\n        <span>{title}</span>\n      </a>\n      {marker}",
        slug = slug,
        title = title,
        marker = marker
    )
    .replace("&quot;", "\"");

    let updated = content.replace(marker, &link);
    fs::write(sidebar_path, updated).map_err(|e| e.to_string())
}

fn update_redirect_to_admin(path: &str) -> Result<(), String> {
    if let Ok(content) = fs::read_to_string(path) {
        if content.contains("alihkan(\"/\")") {
            let updated = content.replace("alihkan(\"/\")", "alihkan(\"/admin\")");
            fs::write(path, updated).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn write_file(path: &str, content: &str) -> Result<(), String> {
    fs::write(path, content).map_err(|e| format!("Gagal menulis '{}': {}", path, e))
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        None => String::new(),
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
    }
}
