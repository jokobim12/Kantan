use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

// Ekstensi editor (syntax highlighting, logo WAJA, garis merah error) ditanam langsung ke dalam waja.exe
const EXT_PACKAGE_JSON: &str = include_str!("../editors/waja-vscode/package.json");
const EXT_LANG_CONFIG: &str = include_str!("../editors/waja-vscode/language-configuration.json");
const EXT_EXTENSION_JS: &str = include_str!("../editors/waja-vscode/extension.js");
const EXT_GRAMMAR_JSON: &str = include_str!("../editors/waja-vscode/syntaxes/waja.tmLanguage.json");
const EXT_ICON_SVG: &str = include_str!("../editors/waja-vscode/icons/waja-wordmark.svg");
const EXT_ICON_THEME: &str = include_str!("../editors/waja-vscode/icons/waja-icon-theme.json");

/// Memasang ekstensi Waja (warna syntax, logo WAJA, garis merah error) secara otomatis
/// ke semua editor yang terdeteksi (VS Code, Antigravity, Cursor, Windsurf).
pub fn install_editor_extension() -> Result<(), String> {
    let home = env::var("USERPROFILE")
        .or_else(|_| env::var("HOME"))
        .map_err(|_| "Tidak bisa menemukan folder home pengguna.".to_string())?;
    let home_path = PathBuf::from(home);

    let candidates = [
        ("VS Code", home_path.join(".vscode").join("extensions")),
        (
            "VS Code Insiders",
            home_path.join(".vscode-insiders").join("extensions"),
        ),
        (
            "Antigravity",
            home_path.join(".antigravity").join("extensions"),
        ),
        ("Cursor", home_path.join(".cursor").join("extensions")),
        ("Windsurf", home_path.join(".windsurf").join("extensions")),
    ];

    let mut installed_count = 0;

    for (label, ext_root) in &candidates {
        if !ext_root.is_dir() {
            continue;
        }

        // Bersihkan versi lama jika ada
        if let Ok(entries) = fs::read_dir(ext_root) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with("jokobim12.waja-lang") || name == "waja-vscode" {
                    let _ = fs::remove_dir_all(entry.path());
                }
            }
        }

        let target = ext_root.join("jokobim12.waja-lang-1.0.0");
        fs::create_dir_all(target.join("syntaxes"))
            .map_err(|e| format!("Gagal membuat folder ekstensi di {}: {}", label, e))?;
        fs::create_dir_all(target.join("icons"))
            .map_err(|e| format!("Gagal membuat folder ikon di {}: {}", label, e))?;

        write_file(&target.join("package.json"), EXT_PACKAGE_JSON)?;
        write_file(&target.join("language-configuration.json"), EXT_LANG_CONFIG)?;
        write_file(&target.join("extension.js"), EXT_EXTENSION_JS)?;
        write_file(
            &target.join("syntaxes/waja.tmLanguage.json"),
            EXT_GRAMMAR_JSON,
        )?;
        write_file(&target.join("icons/waja-wordmark.svg"), EXT_ICON_SVG)?;
        write_file(&target.join("icons/waja-icon-theme.json"), EXT_ICON_THEME)?;

        // Daftarkan ke extensions.json agar VS Code modern langsung mengenalinya otomatis
        let _ = register_in_extensions_json(ext_root, &target, "jokobim12.waja-lang", "1.0.0");

        println!("[OK] Ekstensi Waja terpasang di {} ({})", label, target.display());
        installed_count += 1;
    }

    if installed_count == 0 {
        return Err(
            "Tidak ditemukan folder ekstensi editor (.vscode / .cursor / .antigravity)."
                .to_string(),
        );
    }

    println!();
    println!("Selesai! Restart atau Reload editor kamu (Ctrl+Shift+P -> Developer: Reload Window).");
    Ok(())
}

fn register_in_extensions_json(
    ext_root: &Path,
    target_dir: &Path,
    ext_id: &str,
    version: &str,
) -> Result<(), String> {
    let reg_path = ext_root.join("extensions.json");
    if !reg_path.is_file() {
        return Ok(());
    }

    let content = fs::read_to_string(&reg_path).map_err(|e| e.to_string())?;
    let rel = target_dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| format!("{}-{}", ext_id, version));

    let norm_path = target_dir.to_string_lossy().replace('\\', "/");
    let uri_path = if norm_path.starts_with('/') {
        norm_path
    } else {
        format!("/{}", norm_path)
    };

    let entry = format!(
        "{{\"identifier\":{{\"id\":\"{}\"}},\"version\":\"{}\",\"location\":{{\"$mid\":1,\"path\":\"{}\",\"scheme\":\"file\"}},\"relativeLocation\":\"{}\"}}",
        ext_id, version, uri_path, rel
    );

    // Jika sudah ada entri lama untuk ext_id, ganti saja versinya atau lewati jika sudah sama
    if content.contains(&format!("\"id\":\"{}\"", ext_id))
        && content.contains(&format!("\"relativeLocation\":\"{}\"", rel))
    {
        return Ok(());
    }

    let trimmed = content.trim();
    if !trimmed.starts_with('[') || !trimmed.ends_with(']') {
        return Ok(());
    }

    let inner = trimmed[1..trimmed.len() - 1].trim();
    let updated = if inner.is_empty() {
        format!("[{}]", entry)
    } else {
        format!("[{},{}]", inner, entry)
    };

    fs::write(&reg_path, updated).map_err(|e| e.to_string())
}

/// Membaca file `.env` dari folder proyek menjadi HashMap.
pub fn load_dotenv(dir: &Path) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let env_path = dir.join(".env");
    let content = match fs::read_to_string(env_path) {
        Ok(c) => c,
        Err(_) => return map,
    };

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim().to_string();
            let mut val = v.trim().to_string();
            if (val.starts_with('"') && val.ends_with('"') && val.len() >= 2)
                || (val.starts_with('\'') && val.ends_with('\'') && val.len() >= 2)
            {
                val = val[1..val.len() - 1].to_string();
            }
            map.insert(key, val);
        }
    }

    map
}

/// Membuat proyek full-stack Waja baru dengan struktur rapi ala Laravel (`waja baru <nama>`).
pub fn create_project(name: &str) -> Result<(), String> {
    let root = Path::new(name);
    if root.exists() {
        return Err(format!(
            "Folder '{}' sudah ada. Gunakan nama proyek lain.",
            name
        ));
    }

    let dirs = ["halaman", "halaman/artikel", "komponen", "model", "api", "publik"];
    for d in &dirs {
        fs::create_dir_all(root.join(d))
            .map_err(|e| format!("Gagal membuat folder '{}': {}", d, e))?;
    }

    let env_content = format!(
        "# Konfigurasi Aplikasi Waja\n\
         APP_NAMA=\"{}\"\n\
         PORT=1010\n\
         DB_URL=\"mysql://root:@127.0.0.1:3306/{}\"\n",
        name,
        name.replace('-', "_")
    );
    write_file(&root.join(".env"), &env_content)?;

    let toml_content = format!(
        "[proyek]\n\
         nama = \"{}\"\n\
         versi = \"1.0.0\"\n\
         waja = \"1.0.0\"\n",
        name
    );
    write_file(&root.join("waja.toml"), &toml_content)?;

    let kepala = r#"{# Layout <head> dan pembuka halaman bersama #}
<!DOCTYPE html>
<html lang="id">
<head>
  <meta charset="UTF-8">
  <meta name="viewport" content="width=device-width, initial-scale=1.0">
  <title>{{ judul }} - {{ env("APP_NAMA", "Waja") }}</title>
  <script src="https://cdn.tailwindcss.com"></script>
</head>
<body class="h-screen overflow-hidden bg-neutral-100 text-neutral-900 antialiased flex flex-col">
  {% ambil "komponen/navbar.wj" %}
  <main class="flex-1 flex items-center justify-center px-6">
"#;
    write_file(&root.join("komponen/kepala.wj"), kepala)?;

    let navbar = r#"{# Komponen Header Bersama #}
{% jalur = req_jalur() %}
<header class="h-14 shrink-0 bg-white border-b border-neutral-200">
  <div class="max-w-5xl h-full mx-auto px-6 flex items-center justify-between">
    <a href="/" class="flex items-center gap-3">
      <img src="/waja-logo.svg" alt="Waja" class="h-7 w-7" />
      <span class="px-2 py-0.5 text-xs font-mono bg-neutral-100 border border-neutral-200 text-neutral-600 rounded-sm">v1.0.0</span>
    </a>
    <nav class="flex items-center gap-6 text-sm">
      <a href="/" class="{% mun jalur == "/": %}text-[#DD6B3B] font-medium{% lain: %}text-neutral-600 hover:text-neutral-900{% tuntung %}">Beranda</a>
      <a href="/tentang" class="{% mun jalur == "/tentang": %}text-[#DD6B3B] font-medium{% lain: %}text-neutral-600 hover:text-neutral-900{% tuntung %}">Tentang</a>
      <a href="/artikel/waja-framework" class="{% mun jalur == "/artikel/waja-framework": %}text-[#DD6B3B] font-medium{% lain: %}text-neutral-600 hover:text-neutral-900{% tuntung %}">Dynamic Route</a>
      <a href="/api/halo" target="_blank" class="text-neutral-600 hover:text-neutral-900">JSON API</a>
    </nav>
  </div>
</header>
"#;
    write_file(&root.join("komponen/navbar.wj"), navbar)?;

    let kaki = r#"  </main>
  <footer class="h-12 shrink-0 bg-white border-t border-neutral-200">
    <div class="max-w-5xl h-full mx-auto px-6 flex items-center justify-between text-xs text-neutral-500">
      <span>Waja v1.0.0 - Rust Native Engine</span>
      <span>Waja Sampai Kaputing</span>
    </div>
  </footer>
</body>
</html>
"#;
    write_file(&root.join("komponen/kaki.wj"), kaki)?;

    let index = r#"{% judul = "Beranda" %}
{% ambil "komponen/kepala.wj" %}

<div class="max-w-5xl w-full bg-white border border-neutral-200 rounded-sm grid grid-cols-1 lg:grid-cols-12">

  <!-- Kolom Kiri -->
  <div class="lg:col-span-7 p-9 border-b lg:border-b-0 lg:border-r border-neutral-200 flex flex-col justify-between gap-7">
    <div>
      <p class="text-xs font-semibold uppercase tracking-widest text-[#DD6B3B]">Waja Framework</p>
      <h1 class="mt-2.5 text-3xl font-bold tracking-tight text-neutral-900 leading-snug">
        Bangun web full-stack dengan bahasa Banjar.
      </h1>
      <p class="mt-3 text-sm text-neutral-600 leading-relaxed">
        Runtime native berbasis Rust tanpa dependensi eksternal. Mendukung template HTML, Tailwind CSS, dynamic routing, dan koneksi MySQL secara bawaan.
      </p>
    </div>

    <div class="border-t border-neutral-200 divide-y divide-neutral-200 text-sm">
      <div class="py-3 flex items-baseline gap-4">
        <span class="font-mono text-xs text-neutral-400">01</span>
        <span class="text-neutral-700">Edit halaman utama di <code class="px-1.5 py-0.5 bg-neutral-100 border border-neutral-200 rounded-sm font-mono text-xs text-neutral-900">halaman/index.wj</code></span>
      </div>
      <div class="py-3 flex items-baseline gap-4">
        <span class="font-mono text-xs text-neutral-400">02</span>
        <span class="text-neutral-700">Buat file baru lewat <code class="px-1.5 py-0.5 bg-neutral-100 border border-neutral-200 rounded-sm font-mono text-xs text-neutral-900">waja bikin halaman nama</code></span>
      </div>
      <div class="py-3 flex items-baseline gap-4">
        <span class="font-mono text-xs text-neutral-400">03</span>
        <span class="text-neutral-700">Atur <code class="px-1.5 py-0.5 bg-neutral-100 border border-neutral-200 rounded-sm font-mono text-xs text-neutral-900">DB_URL</code> di <code class="px-1.5 py-0.5 bg-neutral-100 border border-neutral-200 rounded-sm font-mono text-xs text-neutral-900">.env</code> untuk koneksi database MySQL</span>
      </div>
    </div>

    <div class="flex items-center gap-3">
      <a href="/tentang" class="px-4 py-2 bg-[#DD6B3B] hover:bg-[#c55a2d] text-white text-sm font-medium rounded-sm">
        Mulai Eksplorasi
      </a>
      <a href="/api/halo" target="_blank" class="px-4 py-2 bg-white hover:bg-neutral-50 text-neutral-800 text-sm font-medium border border-neutral-300 rounded-sm">
        Buka Endpoint API
      </a>
    </div>
  </div>

  <!-- Kolom Kanan -->
  <div class="lg:col-span-5 p-9 bg-neutral-50 flex flex-col justify-center">
    <p class="text-xs font-semibold uppercase tracking-widest text-neutral-500">Struktur Proyek</p>
    <div class="mt-3 bg-white border border-neutral-200 rounded-sm divide-y divide-neutral-200 text-xs">
      <div class="px-3.5 py-3 flex items-center justify-between">
        <span class="font-mono font-semibold text-neutral-900">halaman/</span>
        <span class="text-neutral-500">Rute dan tampilan</span>
      </div>
      <div class="px-3.5 py-3 flex items-center justify-between">
        <span class="font-mono font-semibold text-neutral-900">komponen/</span>
        <span class="text-neutral-500">Bagian UI bersama</span>
      </div>
      <div class="px-3.5 py-3 flex items-center justify-between">
        <span class="font-mono font-semibold text-neutral-900">model/</span>
        <span class="text-neutral-500">Logika dan query DB</span>
      </div>
      <div class="px-3.5 py-3 flex items-center justify-between">
        <span class="font-mono font-semibold text-neutral-900">api/</span>
        <span class="text-neutral-500">Endpoint REST JSON</span>
      </div>
      <div class="px-3.5 py-3 flex items-center justify-between">
        <span class="font-mono font-semibold text-neutral-900">publik/</span>
        <span class="text-neutral-500">Aset CSS dan gambar</span>
      </div>
      <div class="px-3.5 py-3 flex items-center justify-between">
        <span class="font-mono font-semibold text-neutral-900">.env</span>
        <span class="text-neutral-500">Konfigurasi dan MySQL</span>
      </div>
    </div>
  </div>

</div>

{% ambil "komponen/kaki.wj" %}
"#;
    write_file(&root.join("halaman/index.wj"), index)?;
    write_file(&root.join("publik/waja-logo.svg"), EXT_ICON_SVG)?;

    let tentang = r#"{% judul = "Tentang" %}
{% ambil "komponen/kepala.wj" %}

<div class="max-w-5xl w-full bg-white border border-neutral-200 rounded-sm grid grid-cols-1 lg:grid-cols-12">

  <!-- Kolom Kiri: Profil Pencipta & Waja -->
  <div class="lg:col-span-7 p-9 border-b lg:border-b-0 lg:border-r border-neutral-200 flex flex-col justify-between gap-6">
    <div>
      <p class="text-xs font-semibold uppercase tracking-widest text-[#DD6B3B]">Tentang Waja</p>
      <h1 class="mt-2.5 text-3xl font-bold tracking-tight text-neutral-900">Waja</h1>
      <p class="mt-3 text-sm text-neutral-600 leading-relaxed">
        <strong>Waja</strong> diciptakan sebagai bahasa pemrograman dan framework web full-stack berbahasa Banjar yang ringan, cepat, dan dibangun murni menggunakan Rust tanpa dependensi eksternal.
      </p>
    </div>

    <div class="flex items-center gap-3">
      <a href="/" class="px-4 py-2 bg-[#DD6B3B] hover:bg-[#c55a2d] text-white text-sm font-medium rounded-sm">
        Kembali ke Beranda
      </a>
      <a href="https://github.com/jokobim12/Waja" target="_blank" class="px-4 py-2 bg-white hover:bg-neutral-50 text-neutral-800 text-sm font-medium border border-neutral-300 rounded-sm">
        Repositori GitHub
      </a>
    </div>
  </div>

  <!-- Kolom Kanan: Ringkasan Identitas -->
  <div class="lg:col-span-5 p-9 bg-neutral-50 flex flex-col justify-center">
    <p class="text-xs font-semibold uppercase tracking-widest text-neutral-500">Informasi Pencipta</p>
    <div class="mt-3 bg-white border border-neutral-200 rounded-sm divide-y divide-neutral-200 text-xs">
      <div class="px-3.5 py-3 flex items-center justify-between gap-4">
        <span class="text-neutral-500">Nama</span>
        <span class="font-medium text-neutral-900 text-right">Joko Bimantaro</span>
      </div>
      <div class="px-3.5 py-3 flex items-center justify-between gap-4">
        <span class="text-neutral-500">Identitas</span>
        <span class="font-mono font-semibold text-neutral-900 text-right">Jokobim</span>
      </div>
      <div class="px-3.5 py-3 flex items-center justify-between gap-4">
        <span class="text-neutral-500">Bidang</span>
        <span class="font-medium text-neutral-900 text-right">Full-Stack Web &amp; Game Dev</span>
      </div>
      <div class="px-3.5 py-3 flex items-center justify-between gap-4">
        <span class="text-neutral-500">Program Studi</span>
        <span class="font-medium text-neutral-900 text-right">D3 Teknologi Informasi</span>
      </div>
      <div class="px-3.5 py-3 flex items-center justify-between gap-4">
        <span class="text-neutral-500">Kampus</span>
        <span class="font-medium text-neutral-900 text-right">Politeknik Negeri Tanah Laut</span>
      </div>
      <div class="px-3.5 py-3 flex items-center justify-between gap-4">
        <span class="text-neutral-500">Asal</span>
        <span class="font-medium text-neutral-900 text-right">Kalimantan Selatan</span>
      </div>
    </div>
  </div>

</div>

{% ambil "komponen/kaki.wj" %}
"#;
    write_file(&root.join("halaman/tentang.wj"), tentang)?;

    let api_halo = r#"{# Endpoint REST API: GET /api/halo #}
{%
  kirim_json({
    "status": "ok",
    "aplikasi": env("APP_NAMA", "Waja App"),
    "pencipta": "Joko Bimantaro (Jokobim)",
    "pesan": "Halo dari Waja REST API!"
  })
%}
"#;
    write_file(&root.join("api/halo.wj"), api_halo)?;

    let css = "/* File CSS statis publik (diakses lewat /gaya.css) */\n";
    write_file(&root.join("publik/gaya.css"), css)?;

    let artikel_slug = r#"{# Contoh Dynamic Routing: akses di /artikel/halo-banjar atau /artikel/apa-saja #}
{%
  slug = req_param("slug", "tanpa-slug")
  judul = "Artikel: " + slug
%}
{% ambil "komponen/kepala.wj" %}

<div class="max-w-5xl w-full bg-white border border-neutral-200 rounded-sm p-9 space-y-6">
  <div>
    <p class="text-xs font-semibold uppercase tracking-widest text-[#DD6B3B]">Dynamic Route</p>
    <h1 class="mt-2 text-2xl font-bold text-neutral-900">
      Parameter URL: <span class="font-mono text-[#DD6B3B]">{{ slug }}</span>
    </h1>
    <p class="mt-2 text-sm text-neutral-600">
      Halaman ini dirender dari <code class="px-1.5 py-0.5 bg-neutral-100 border border-neutral-200 rounded-sm font-mono text-xs text-neutral-900">halaman/artikel/[slug].wj</code> menggunakan <code class="px-1.5 py-0.5 bg-neutral-100 border border-neutral-200 rounded-sm font-mono text-xs text-neutral-900">req_param("slug")</code>.
    </p>
  </div>

  <div class="flex flex-wrap items-center gap-3 pt-2 border-t border-neutral-200 text-sm">
    <a href="/artikel/bingka-kentang" class="px-3.5 py-2 bg-neutral-100 hover:bg-neutral-200 text-neutral-800 border border-neutral-200 rounded-sm font-mono text-xs">/artikel/bingka-kentang</a>
    <a href="/artikel/waja-framework" class="px-3.5 py-2 bg-neutral-100 hover:bg-neutral-200 text-neutral-800 border border-neutral-200 rounded-sm font-mono text-xs">/artikel/waja-framework</a>
    <a href="/" class="px-3.5 py-2 bg-white hover:bg-neutral-50 text-neutral-700 border border-neutral-300 rounded-sm text-xs font-medium">Kembali ke Beranda</a>
  </div>
</div>

{% ambil "komponen/kaki.wj" %}
"#;
    write_file(&root.join("halaman/artikel/[slug].wj"), artikel_slug)?;

    let model_contoh = r#"# Contoh Model/Layanan — impor di halaman lewat: {% ambil "model/contoh.wj" %}

gawi format_rupiah(nilai):
    bulik "Rp " + teks(nilai)
tuntung
"#;
    write_file(&root.join("model/contoh.wj"), model_contoh)?;

    println!("Proyek Waja '{}' berhasil dibuat!", name);
    println!();
    println!("Struktur proyek:");
    println!("  {}/", name);
    println!("  ├── .env");
    println!("  ├── waja.toml");
    println!("  ├── halaman/     (Views & Dynamic Routing [id].wj)");
    println!("  ├── komponen/    (Layout, Navbar, Footer)");
    println!("  ├── model/       (Logika bisnis & query database)");
    println!("  ├── api/         (REST JSON API)");
    println!("  └── publik/      (CSS, JS, Gambar)");
    println!();
    println!("Langkah selanjutnya:");
    println!("  cd {}", name);
    println!("  waja jalan");

    Ok(())
}

/// Generator ala `php artisan make:...`:
/// `waja bikin halaman <nama>`, `waja bikin komponen <nama>`, `waja bikin api <nama>`
pub fn make_item(kind: &str, name: &str) -> Result<(), String> {
    let clean = name.trim_end_matches(".wj");
    match kind {
        "halaman" => {
            let path = Path::new("halaman").join(format!("{}.wj", clean));
            if path.exists() {
                return Err(format!("File '{}' sudah ada.", path.display()));
            }
            if let Some(p) = path.parent() {
                fs::create_dir_all(p).map_err(|e| e.to_string())?;
            }
            let title = capitalize(clean);
            let content = format!(
                "{{% judul = \"{}\" %}}\n\
                 {{% ambil \"komponen/kepala.wj\" %}}\n\n\
                 <div class=\"max-w-5xl w-full bg-white border border-neutral-200 rounded-sm p-9\">\n  \
                   <h1 class=\"text-2xl font-bold text-neutral-900\">{}</h1>\n  \
                   <p class=\"mt-2 text-sm text-neutral-600\">Halaman baru siap diedit di <code class=\"px-1.5 py-0.5 bg-neutral-100 border border-neutral-200 rounded-sm font-mono text-xs\">{}</code>.</p>\n\
                 </div>\n\n\
                 {{% ambil \"komponen/kaki.wj\" %}}\n",
                title,
                title,
                path.display()
            );
            write_file(&path, &content)?;
            println!("Halaman dibuat: {} (akses di http://localhost:1010/{})", path.display(), clean);
            Ok(())
        }
        "komponen" => {
            let path = Path::new("komponen").join(format!("{}.wj", clean));
            if path.exists() {
                return Err(format!("File '{}' sudah ada.", path.display()));
            }
            if let Some(p) = path.parent() {
                fs::create_dir_all(p).map_err(|e| e.to_string())?;
            }
            let content = format!(
                "{{# Komponen {} - pakai lewat: {{% ambil \"komponen/{}.wj\" %}} #}}\n\
                 <div class=\"p-4 rounded-xl bg-white border border-slate-200\">\n  \
                   Komponen {}\n\
                 </div>\n",
                clean, clean, clean
            );
            write_file(&path, &content)?;
            println!("Komponen dibuat: {}", path.display());
            Ok(())
        }
        "api" => {
            let path = Path::new("api").join(format!("{}.wj", clean));
            if path.exists() {
                return Err(format!("File '{}' sudah ada.", path.display()));
            }
            if let Some(p) = path.parent() {
                fs::create_dir_all(p).map_err(|e| e.to_string())?;
            }
            let content = format!(
                "{{# Endpoint REST API: /api/{} #}}\n\
                 {{%\n  \
                   kirim_json({{\n    \
                     \"status\": \"ok\",\n    \
                     \"endpoint\": \"/api/{}\",\n    \
                     \"data\": []\n  \
                   }})\n\
                 %}}\n",
                clean, clean
            );
            write_file(&path, &content)?;
            println!("API dibuat: {} (akses di http://localhost:1010/api/{})", path.display(), clean);
            Ok(())
        }
        "model" => {
            let path = Path::new("model").join(format!("{}.wj", clean));
            if path.exists() {
                return Err(format!("File '{}' sudah ada.", path.display()));
            }
            if let Some(p) = path.parent() {
                fs::create_dir_all(p).map_err(|e| e.to_string())?;
            }
            let content = format!(
                "# Model {} — impor lewat: {{% ambil \"model/{}.wj\" %}}\n\n\
                 gawi semua_{}():\n  \
                   bulik db_cari(\"SELECT * FROM {} ORDER BY id DESC\")\n\
                 tuntung\n",
                clean, clean, clean, clean
            );
            write_file(&path, &content)?;
            println!("Model dibuat: {}", path.display());
            Ok(())
        }
        other => Err(format!(
            "Jenis '{}' tidak dikenal. Pilih: halaman, komponen, model, atau api.\nContoh: waja bikin halaman produk",
            other
        )),
    }
}

fn write_file(path: &Path, content: &str) -> Result<(), String> {
    fs::write(path, content)
        .map_err(|e| format!("Gagal menulis file '{}': {}", path.display(), e))
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        None => String::new(),
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
    }
}
