use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use crate::diag;
use crate::eval::{self, Interpreter, RouteEntry};
use crate::lexer::Lexer;
use crate::parser::Parser;
use crate::scaffold;
use crate::template;

const MAX_CONCURRENT_CONNS: usize = 128;
const MAX_HEADER_BYTES: usize = 16 * 1024;
const MAX_HEADERS: usize = 100;
const IO_TIMEOUT_SECS: u64 = 10;

struct ConnGuard(Arc<AtomicUsize>);
impl Drop for ConnGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

pub fn start_server(root_dir: &str, port_override: Option<u16>) -> Result<(), String> {
    let root = PathBuf::from(root_dir);
    if !root.exists() {
        return Err(format!(
            "Folder '{}' tidak ditemukan. Buat proyek baru dengan 'kantan baru nama_proyek'.",
            root_dir
        ));
    }

    let mut env_vars = scaffold::load_dotenv(&root);
    // Pastikan APP_KEY selalu tersedia untuk penandatanganan cookie (HMAC-SHA256)
    if env_vars
        .get("APP_KEY")
        .map_or(true, |k| k.trim().is_empty())
    {
        env_vars.insert("APP_KEY".to_string(), eval::random_hex(32));
    }
    let port = port_override
        .or_else(|| env_vars.get("PORT").and_then(|p| p.parse().ok()))
        .unwrap_or(1010);
    let is_framework = root.join("routes").join("web.tn").is_file()
        || root.join("views").join("pages").is_dir();

    // Jalankan Tailwind CSS offline (--watch) otomatis jika ada views/app.css
    let tailwind_aktif = start_tailwind_offline(&root);

    let addr = format!("127.0.0.1:{}", port);
    let listener = TcpListener::bind(&addr)
        .map_err(|e| format!("Gagal menyalakan server di http://localhost:{}: {}", port, e))?;

    println!("==========================================");
    println!("  Kantan Web Server sudah jalan!");
    println!("  Alamat : http://localhost:{}", port);
    if root.join("routes").join("web.tn").is_file() {
        println!("  Mode   : Kantan Framework (routes/web.tn)");
    } else if is_framework {
        println!("  Mode   : Kantan Framework");
    } else {
        println!("  Folder : {}", root_dir);
    }
    if tailwind_aktif {
        println!("  CSS    : Tailwind Offline (auto-watch aktif)");
    }
    println!("  Tekan Ctrl+C untuk berhenti");
    println!("==========================================");

    let active_conns = Arc::new(AtomicUsize::new(0));

    for stream in listener.incoming() {
        match stream {
            Ok(mut stream) => {
                let prev = active_conns.fetch_add(1, Ordering::Relaxed);
                if prev >= MAX_CONCURRENT_CONNS {
                    active_conns.fetch_sub(1, Ordering::Relaxed);
                    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
                    send_response(
                        &mut stream,
                        "503 Service Unavailable",
                        "text/plain; charset=utf-8",
                        b"Server sedang sibuk. Silakan coba beberapa saat lagi.",
                    );
                    continue;
                }
                let guard_counter = Arc::clone(&active_conns);
                let root_clone = root.clone();
                let env_clone = env_vars.clone();
                thread::spawn(move || {
                    let _guard = ConnGuard(guard_counter);
                    handle_connection(stream, &root_clone, is_framework, env_clone);
                });
            }
            Err(e) => eprintln!("Gagal menerima koneksi: {}", e),
        }
    }

    Ok(())
}

fn handle_connection(
    mut stream: TcpStream,
    root: &Path,
    is_framework: bool,
    env_vars: HashMap<String, String>,
) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(IO_TIMEOUT_SECS)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(IO_TIMEOUT_SECS)));

    let debug_mode = !matches!(
        env_vars.get("APP_DEBUG").map(|s| s.trim().to_ascii_lowercase()).as_deref(),
        Some("false") | Some("0")
    );

    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    });

    // Baca request line dengan batas ukuran agar aman dari serangan memori (header raksasa)
    let mut total_header_bytes: usize = 0;
    let request_line = match read_bounded_line(&mut reader, MAX_HEADER_BYTES) {
        Ok(Some(line)) => {
            total_header_bytes += line.len();
            line
        }
        Ok(None) => return,
        Err(()) => {
            send_response(
                &mut stream,
                "431 Request Header Fields Too Large",
                "text/plain; charset=utf-8",
                b"Header permintaan terlalu besar.",
            );
            return;
        }
    };

    let parts: Vec<&str> = request_line.split_whitespace().collect();
    if parts.len() < 2 {
        return;
    }
    let method = parts[0].to_string();
    let raw_target = parts[1];

    // Baca header untuk mencari Content-Length & Cookie (dengan batas jumlah & ukuran)
    let mut content_length: usize = 0;
    let mut cookies = HashMap::new();
    let mut header_count: usize = 0;
    loop {
        let remaining = MAX_HEADER_BYTES.saturating_sub(total_header_bytes);
        if remaining == 0 || header_count >= MAX_HEADERS {
            send_response(
                &mut stream,
                "431 Request Header Fields Too Large",
                "text/plain; charset=utf-8",
                b"Header permintaan terlalu besar.",
            );
            return;
        }
        let line = match read_bounded_line(&mut reader, remaining) {
            Ok(Some(l)) => l,
            Ok(None) => break,
            Err(()) => {
                send_response(
                    &mut stream,
                    "431 Request Header Fields Too Large",
                    "text/plain; charset=utf-8",
                    b"Header permintaan terlalu besar.",
                );
                return;
            }
        };
        total_header_bytes += line.len();
        header_count += 1;

        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                content_length = v.trim().parse().unwrap_or(0);
            } else if k.eq_ignore_ascii_case("cookie") {
                for pair in v.split(';') {
                    if let Some((ck, cv)) = pair.trim().split_once('=') {
                        cookies.insert(ck.trim().to_string(), cv.trim().to_string());
                    }
                }
            }
        }
    }

    // Baca body POST jika ada
    let mut post_params = HashMap::new();
    if content_length > 0 && content_length <= 2 * 1024 * 1024 {
        let mut body_buf = vec![0u8; content_length];
        if reader.read_exact(&mut body_buf).is_ok() {
            let body_str = String::from_utf8_lossy(&body_buf);
            post_params = parse_urlencoded(&body_str);
        }
    }

    // Pisahkan path dan query string
    let (raw_path, query_str) = match raw_target.split_once('?') {
        Some((p, q)) => (p, q),
        None => (raw_target, ""),
    };
    let path_str = url_decode(raw_path);
    let get_params = parse_urlencoded(query_str);

    println!("[{}] {}", method, raw_target);

    // Cek apakah proyek memakai routing eksplisit: routes/web.tn
    let mut middleware_file: Option<PathBuf> = None;
    let route_file = root.join("routes").join("web.tn");
    let (target_file, route_params) = if route_file.is_file() {
        match resolve_from_arah(&route_file, root, &method, &path_str, &env_vars) {
            Ok(Some((file, params, mw))) => {
                middleware_file = mw;
                (file, params)
            }
            Ok(None) => {
                // Jika tidak cocok di routes/web.tn, cek aset statis di public/
                if let Some(static_file) = resolve_static_public(root, &path_str) {
                    (static_file, HashMap::new())
                } else {
                    let html = error_page(
                        "404 - Halaman Tidak Ditemukan",
                        &format!("Rute [{}] '{}' belum didaftarkan di routes/web.tn.", method, path_str),
                    );
                    send_response(&mut stream, "404 Not Found", "text/html; charset=utf-8", html.as_bytes());
                    return;
                }
            }
            Err(err) => {
                eprintln!("Error di routes/web.tn:\n{}", err);
                let html = safe_error_page(debug_mode, "Error di routes/web.tn", &err);
                send_response(
                    &mut stream,
                    "500 Internal Server Error",
                    "text/html; charset=utf-8",
                    html.as_bytes(),
                );
                return;
            }
        }
    } else {
        match resolve_file(root, &path_str, is_framework) {
            Some(res) => res,
            None => {
                let html = error_page(
                    "404 - Halaman Tidak Ditemukan",
                    &format!("Jalur '{}' tidak ditemukan di dalam proyek.", path_str),
                );
                send_response(&mut stream, "404 Not Found", "text/html; charset=utf-8", html.as_bytes());
                return;
            }
        }
    };

    // Jika file berekstensi .tn (termasuk .viu.tn) -> jalankan dengan mesin Kantan
    if target_file.extension().and_then(|e| e.to_str()) == Some("tn") {
        let source = match fs::read_to_string(&target_file) {
            Ok(s) => s,
            Err(e) => {
                let html = safe_error_page(debug_mode, "500 - Gagal Membaca File", &e.to_string());
                send_response(
                    &mut stream,
                    "500 Internal Server Error",
                    "text/html; charset=utf-8",
                    html.as_bytes(),
                );
                return;
            }
        };

        let mut interpreter = Interpreter::new();
        let file_dir = target_file
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| root.to_path_buf());
        interpreter.set_context(file_dir, Some(root.to_path_buf()), true);
        interpreter.set_env(env_vars);
        interpreter.set_request(
            method,
            path_str,
            get_params,
            post_params,
            route_params,
            cookies,
        );

        // Jalankan middleware terlebih dahulu jika terdaftar di arah/web.wj
        if let Some(mw_path) = middleware_file {
            match fs::read_to_string(&mw_path) {
                Ok(mw_src) => {
                    let mw_label = mw_path.display().to_string();
                    let mw_res = if template::is_viu_file(&mw_label) {
                        template::run_template(&mw_label, &mw_src, &mut interpreter)
                    } else {
                        run_pure_kantan(&mw_label, &mw_src, &mut interpreter)
                    };
                    if let Err(err) = mw_res {
                        eprintln!("Error middleware di {}:\n{}", mw_label, err);
                        let html = safe_error_page(debug_mode, "Error di Middleware Kantan", &err);
                        send_response(
                            &mut stream,
                            "500 Internal Server Error",
                            "text/html; charset=utf-8",
                            html.as_bytes(),
                        );
                        return;
                    }
                    if interpreter.is_halted() {
                        let resp = interpreter.take_response();
                        let status_line = status_text(resp.status);
                        send_response_with_headers(
                            &mut stream,
                            status_line,
                            &resp.content_type,
                            &resp.headers,
                            resp.body.as_bytes(),
                        );
                        return;
                    }
                }
                Err(e) => {
                    let html = safe_error_page(
                        debug_mode,
                        "500 - Middleware Tidak Ditemukan",
                        &format!("Gagal membaca middleware '{}': {}", mw_path.display(), e),
                    );
                    send_response(
                        &mut stream,
                        "500 Internal Server Error",
                        "text/html; charset=utf-8",
                        html.as_bytes(),
                    );
                    return;
                }
            }
        }

        let file_label = target_file.display().to_string();
        let exec_res = if template::is_viu_file(&file_label) {
            template::run_template(&file_label, &source, &mut interpreter)
        } else {
            run_pure_kantan(&file_label, &source, &mut interpreter)
        };
        match exec_res {
            Ok(()) => {
                let resp = interpreter.take_response();
                let status_line = status_text(resp.status);
                send_response_with_headers(
                    &mut stream,
                    status_line,
                    &resp.content_type,
                    &resp.headers,
                    resp.body.as_bytes(),
                );
            }
            Err(err) => {
                eprintln!("Error di {}:\n{}", file_label, err);
                let html = safe_error_page(debug_mode, "Error di Kode Kantan", &err);
                send_response(
                    &mut stream,
                    "500 Internal Server Error",
                    "text/html; charset=utf-8",
                    html.as_bytes(),
                );
            }
        }
    } else {
        // File statis (CSS, JS, gambar, HTML biasa, dll.)
        match fs::read(&target_file) {
            Ok(bytes) => {
                let mime = guess_mime(&target_file);
                send_response(&mut stream, "200 OK", mime, &bytes);
            }
            Err(e) => {
                let html = safe_error_page(debug_mode, "500 - Gagal Membaca File", &e.to_string());
                send_response(
                    &mut stream,
                    "500 Internal Server Error",
                    "text/html; charset=utf-8",
                    html.as_bytes(),
                );
            }
        }
    }
}

fn start_tailwind_offline(root: &Path) -> bool {
    let input = root.join("views").join("app.css");
    if !input.is_file() {
        return false;
    }

    // 1. Build awal sinkron agar public/kantan.css langsung siap pada request pertama
    let initial = Command::new("tailwindcss")
        .args(["-i", "views/app.css", "-o", "public/kantan.css", "--minify"])
        .current_dir(root)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();

    if initial.is_err() {
        return false;
    }

    // 2. Jalankan auto-watch di background agar setiap edit .viu.tn otomatis update CSS offline
    let _ = Command::new("tailwindcss")
        .args(["-i", "views/app.css", "-o", "public/kantan.css", "--watch"])
        .current_dir(root)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();

    true
}

fn run_pure_kantan(
    file_label: &str,
    source: &str,
    interpreter: &mut Interpreter,
) -> Result<(), String> {
    let mut lexer = Lexer::new(source);
    let tokens = lexer
        .tokenize()
        .map_err(|e| diag::format_error(file_label, source, &e, None))?;
    let mut parser = Parser::new(tokens);
    let stmts = parser
        .parse()
        .map_err(|e| diag::format_error(file_label, source, &e, None))?;
    interpreter
        .eval_program(&stmts)
        .map_err(|e| diag::format_error(file_label, source, &e, None))?;
    Ok(())
}

fn resolve_from_arah(
    route_file: &Path,
    root: &Path,
    method: &str,
    url_path: &str,
    env_vars: &HashMap<String, String>,
) -> Result<Option<(PathBuf, HashMap<String, String>, Option<PathBuf>)>, String> {
    let src = fs::read_to_string(route_file)
        .map_err(|e| format!("Gagal membaca arah/web.tn: {}", e))?;
    let label = route_file.display().to_string();

    let mut interp = Interpreter::new();
    interp.set_context(root.to_path_buf(), Some(root.to_path_buf()), false);
    interp.set_env(env_vars.clone());
    run_pure_kantan(&label, &src, &mut interp)?;

    let routes: Vec<RouteEntry> = interp.take_routes();
    for route in routes {
        if route.method != "ANY" && !route.method.eq_ignore_ascii_case(method) {
            continue;
        }
        if let Some(params) = match_route_pattern(&route.pattern, url_path) {
            let target = root.join(route.target.trim_start_matches('/'));
            if !target.is_file() {
                return Err(format!(
                    "File target '{}' yang didaftarkan untuk '{}' di arah/web.tn tidak ditemukan.",
                    route.target, route.pattern
                ));
            }
            let mw = route
                .middleware
                .map(|m| root.join(m.trim_start_matches('/')));
            return Ok(Some((target, params, mw)));
        }
    }

    Ok(None)
}

fn match_route_pattern(pattern: &str, url_path: &str) -> Option<HashMap<String, String>> {
    let pat_segs: Vec<&str> = pattern.trim_matches('/').split('/').filter(|s| !s.is_empty()).collect();
    let url_segs: Vec<&str> = url_path.trim_matches('/').split('/').filter(|s| !s.is_empty()).collect();

    if pat_segs.len() != url_segs.len() {
        return None;
    }

    let mut params = HashMap::new();
    for (p, u) in pat_segs.iter().zip(url_segs.iter()) {
        if p.starts_with('{') && p.ends_with('}') && p.len() > 2 {
            let key = &p[1..p.len() - 1];
            params.insert(key.to_string(), (*u).to_string());
        } else if p != u {
            return None;
        }
    }

    Some(params)
}

fn resolve_static_public(root: &Path, url_path: &str) -> Option<PathBuf> {
    let trimmed = url_path.trim_start_matches('/');
    let mut clean = PathBuf::new();
    for comp in Path::new(trimmed).components() {
        match comp {
            Component::Normal(seg) => clean.push(seg),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    if clean.as_os_str().is_empty() {
        return None;
    }
    let static_file = root.join("public").join(&clean);
    if static_file.is_file() {
        return Some(static_file);
    }
    None
}

fn resolve_file(
    root: &Path,
    url_path: &str,
    is_framework: bool,
) -> Option<(PathBuf, HashMap<String, String>)> {
    let trimmed = url_path.trim_start_matches('/');
    let mut clean = PathBuf::new();

    for comp in Path::new(trimmed).components() {
        match comp {
            Component::Normal(seg) => clean.push(seg),
            Component::CurDir => {}
            // Cegah path traversal (..)
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }

    if is_framework {
        // 1. Endpoint API: /api/... -> app/api/...
        if clean.starts_with("api") {
            if let Some(found) = resolve_in_dir(&root.join("app"), &clean) {
                return Some(found);
            }
        }
        // 2. Views: views/pages/...
        let views_pages = root.join("views").join("pages");
        if views_pages.is_dir() {
            if let Some(found) = resolve_in_dir(&views_pages, &clean) {
                return Some(found);
            }
        }
        // 3. File statis publik: public/...
        if !clean.as_os_str().is_empty() {
            let static_file = root.join("public").join(&clean);
            if static_file.is_file() {
                return Some((static_file, HashMap::new()));
            }
        }
        return None;
    }

    resolve_in_dir(root, &clean)
}

fn resolve_in_dir(base: &Path, clean: &Path) -> Option<(PathBuf, HashMap<String, String>)> {
    if clean.as_os_str().is_empty() {
        for candidate in &["index.viu.tn", "index.tn", "index.html"] {
            let p = base.join(candidate);
            if p.is_file() {
                return Some((p, HashMap::new()));
            }
        }
        return None;
    }

    let direct = base.join(clean);
    if direct.is_file() {
        return Some((direct, HashMap::new()));
    }

    // Dukung URL bersih: /tentang -> tentang.viu.tn atau tentang.tn
    let with_viu = base.join(format!("{}.viu.tn", clean.to_string_lossy()));
    if with_viu.is_file() {
        return Some((with_viu, HashMap::new()));
    }
    let with_tn = base.join(format!("{}.tn", clean.to_string_lossy()));
    if with_tn.is_file() {
        return Some((with_tn, HashMap::new()));
    }

    // Dukung folder: /produk -> produk/index.viu.tn atau produk/index.tn
    for candidate in &["index.viu.tn", "index.tn"] {
        let dir_index = direct.join(candidate);
        if dir_index.is_file() {
            return Some((dir_index, HashMap::new()));
        }
    }

    // Dukung Dynamic Routing: misal /produk/42 -> produk/[id].wj
    let segments: Vec<String> = clean
        .components()
        .filter_map(|c| match c {
            Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect();
    if !segments.is_empty() {
        let mut params = HashMap::new();
        if let Some(found) = resolve_dynamic(base, &segments, &mut params) {
            return Some((found, params));
        }
    }

    None
}

fn resolve_dynamic(
    dir: &Path,
    segments: &[String],
    params: &mut HashMap<String, String>,
) -> Option<PathBuf> {
    if segments.is_empty() || !dir.is_dir() {
        return None;
    }

    let seg = &segments[0];
    let rest = &segments[1..];

    if rest.is_empty() {
        // 1. Cek kecocokan statis terlebih dahulu
        let exact_wj = dir.join(format!("{}.wj", seg));
        if exact_wj.is_file() {
            return Some(exact_wj);
        }
        let exact_index = dir.join(seg).join("index.wj");
        if exact_index.is_file() {
            return Some(exact_index);
        }

        // 2. Cari file dinamis [param].wj atau folder [param]/index.wj
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                let path = entry.path();
                if path.is_file() && name.starts_with('[') && name.ends_with("].wj") {
                    let key = &name[1..name.len() - 4];
                    params.insert(key.to_string(), seg.clone());
                    return Some(path);
                }
                if path.is_dir() && name.starts_with('[') && name.ends_with(']') {
                    let idx = path.join("index.wj");
                    if idx.is_file() {
                        let key = &name[1..name.len() - 1];
                        params.insert(key.to_string(), seg.clone());
                        return Some(idx);
                    }
                }
            }
        }
        return None;
    }

    // Masih ada segmen lanjutan: coba folder statis dulu
    let static_sub = dir.join(seg);
    if static_sub.is_dir() {
        if let Some(found) = resolve_dynamic(&static_sub, rest, params) {
            return Some(found);
        }
    }

    // Jika tidak ada folder statis, coba folder dinamis [param]/
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = entry.path();
            if path.is_dir() && name.starts_with('[') && name.ends_with(']') {
                let key = name[1..name.len() - 1].to_string();
                params.insert(key.clone(), seg.clone());
                if let Some(found) = resolve_dynamic(&path, rest, params) {
                    return Some(found);
                }
                params.remove(&key);
            }
        }
    }

    None
}

fn read_bounded_line<R: BufRead>(reader: &mut R, max_len: usize) -> Result<Option<String>, ()> {
    let mut buf = Vec::new();
    let mut limited = reader.take((max_len + 1) as u64);
    let n = limited.read_until(b'\n', &mut buf).unwrap_or(0);
    if n == 0 {
        return Ok(None);
    }
    if buf.len() > max_len {
        return Err(());
    }
    Ok(Some(String::from_utf8_lossy(&buf).into_owned()))
}

fn safe_error_page(debug_mode: bool, title: &str, msg: &str) -> String {
    if debug_mode {
        error_page(title, msg)
    } else {
        error_page(
            "500 - Kesalahan Server",
            "Terjadi kesalahan internal pada server. Silakan coba lagi nanti.",
        )
    }
}

fn send_response(stream: &mut TcpStream, status: &str, content_type: &str, body: &[u8]) {
    send_response_with_headers(stream, status, content_type, &[], body);
}

fn send_response_with_headers(
    stream: &mut TcpStream,
    status: &str,
    content_type: &str,
    extra_headers: &[(String, String)],
    body: &[u8],
) {
    let safe_status: String = status.chars().filter(|&c| c != '\r' && c != '\n').collect();
    let safe_ct: String = content_type
        .chars()
        .filter(|&c| c != '\r' && c != '\n')
        .collect();
    let mut header = format!(
        "HTTP/1.1 {}\r\n\
         Content-Type: {}\r\n\
         Content-Length: {}\r\n\
         X-Content-Type-Options: nosniff\r\n\
         X-Frame-Options: SAMEORIGIN\r\n\
         Referrer-Policy: strict-origin-when-cross-origin\r\n",
        safe_status,
        safe_ct,
        body.len()
    );
    for (k, v) in extra_headers {
        let sk: String = k
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        let sv: String = v
            .chars()
            .filter(|&c| c != '\r' && c != '\n' && c != '\0')
            .collect();
        if !sk.is_empty() {
            header.push_str(&format!("{}: {}\r\n", sk, sv));
        }
    }
    header.push_str("Connection: close\r\n\r\n");

    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn status_text(code: u16) -> &'static str {
    match code {
        200 => "200 OK",
        201 => "201 Created",
        204 => "204 No Content",
        301 => "301 Moved Permanently",
        302 => "302 Found",
        400 => "400 Bad Request",
        401 => "401 Unauthorized",
        403 => "403 Forbidden",
        404 => "404 Not Found",
        405 => "405 Method Not Allowed",
        500 => "500 Internal Server Error",
        _ => "200 OK",
    }
}

fn guess_mime(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" => "application/javascript; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

fn parse_urlencoded(input: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for pair in input.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k, v) = match pair.split_once('=') {
            Some((k, v)) => (k, v),
            None => (pair, ""),
        };
        map.insert(url_decode(k), url_decode(v));
    }
    map
}

fn url_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;

    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                } else {
                    out.push(b'%');
                    i += 1;
                }
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }

    String::from_utf8_lossy(&out).into_owned()
}

fn error_page(title: &str, msg: &str) -> String {
    let mut file_val = String::new();
    let mut line_val = String::new();
    let mut pesan_val = String::new();
    let mut code_lines_html = String::new();
    let mut in_code = false;

    for raw_line in msg.lines() {
        if !in_code {
            if let Some(v) = raw_line.strip_prefix("File  :") {
                file_val = v.trim().to_string();
                continue;
            }
            if let Some(v) = raw_line.strip_prefix("Baris :") {
                line_val = v.trim().to_string();
                continue;
            }
            if let Some(v) = raw_line.strip_prefix("Pesan :") {
                pesan_val = v.trim().to_string();
                continue;
            }
            if raw_line.trim().is_empty() && !pesan_val.is_empty() {
                in_code = true;
                continue;
            }
            continue;
        }

        let escaped = html_escape(raw_line);
        if raw_line.starts_with('>') {
            code_lines_html.push_str(&format!(
                "<div class=\"code-line err-line\">{}</div>",
                escaped
            ));
        } else {
            code_lines_html.push_str(&format!("<div class=\"code-line\">{}</div>", escaped));
        }
    }

    if pesan_val.is_empty() {
        pesan_val = msg.to_string();
    }

    let meta_html = if !file_val.is_empty() {
        let baris_badge = if !line_val.is_empty() {
            format!("<span class=\"badge-line\">Baris {}</span>", html_escape(&line_val))
        } else {
            String::new()
        };
        format!(
            "<div class=\"meta\"><span class=\"file-path\">{}</span>{}</div>",
            html_escape(&file_val),
            baris_badge
        )
    } else {
        String::new()
    };

    let code_box = if !code_lines_html.is_empty() {
        format!("<div class=\"code-box\">{}</div>", code_lines_html)
    } else {
        String::new()
    };

    format!(
        "<!DOCTYPE html><html lang=\"id\"><head><meta charset=\"utf-8\">\
        <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
        <title>{title}</title>\
        <style>\
        *{{box-sizing:border-box}}\
        body{{margin:0;min-height:100vh;background:#f8fafc;color:#0f172a;font-family:system-ui,-apple-system,Segoe UI,Roboto,sans-serif;padding:2.5rem 1rem}}\
        .card{{max-width:780px;margin:0 auto;background:#ffffff;border:1px solid #e2e8f0;border-top:4px solid #dc2626;border-radius:14px;box-shadow:0 10px 30px rgba(15,23,42,.06);overflow:hidden}}\
        .header{{padding:1.5rem 1.75rem 1rem;border-bottom:1px solid #f1f5f9}}\
        .pill{{display:inline-block;background:#fef2f2;color:#dc2626;border:1px solid #fecaca;font-size:.75rem;font-weight:700;padding:.2rem .6rem;border-radius:999px;text-transform:uppercase;letter-spacing:.04em}}\
        h1{{margin:.6rem 0 0;font-size:1.45rem;color:#0f172a}}\
        .body{{padding:1.5rem 1.75rem;display:flex;flex-direction:column;gap:1rem}}\
        .pesan{{background:#fef2f2;border:1px solid #fecaca;color:#991b1b;padding:1rem 1.15rem;border-radius:10px;font-size:.98rem;line-height:1.55;font-weight:500}}\
        .meta{{display:flex;align-items:center;justify-content:space-between;flex-wrap:wrap;gap:.5rem;font-size:.875rem;color:#475569}}\
        .file-path{{font-family:ui-monospace,SFMono-Regular,Menlo,Consolas,monospace;background:#f1f5f9;padding:.3rem .65rem;border-radius:6px;color:#0f172a;font-weight:600}}\
        .badge-line{{background:#fee2e2;color:#b91c1c;font-weight:700;padding:.25rem .65rem;border-radius:6px;font-size:.8rem}}\
        .code-box{{background:#ffffff;border:1px solid #e2e8f0;border-radius:10px;overflow-x:auto;padding:.5rem 0;font-family:ui-monospace,SFMono-Regular,Menlo,Consolas,monospace;font-size:.875rem;line-height:1.65}}\
        .code-line{{padding:.1rem 1rem;white-space:pre;color:#334155}}\
        .err-line{{background:#fee2e2;color:#991b1b;font-weight:700;border-left:4px solid #dc2626;padding-left:.75rem}}\
        </style></head>\
        <body><div class=\"card\">\
        <div class=\"header\"><span class=\"pill\">Kantan Error</span><h1>{title}</h1></div>\
        <div class=\"body\">{meta}<div class=\"pesan\">{pesan}</div>{code}</div>\
        </div></body></html>",
        title = html_escape(title),
        meta = meta_html,
        pesan = html_escape(&pesan_val),
        code = code_box
    )
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
