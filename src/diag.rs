/// Memformat pesan error agar menampilkan nama file, nomor baris asli, dan cuplikan kode.
pub fn format_error(
    file: &str,
    source: &str,
    raw_err: &str,
    line_map: Option<&[usize]>,
) -> String {
    // Jika sudah diformat (misal dari file yang di-include lewat 'ambil'), langsung kembalikan.
    if raw_err.starts_with("File  :") {
        return raw_err.to_string();
    }

    let (parsed_line, clean_msg) = parse_line_prefix(raw_err);
    let actual_line = parsed_line.map(|n| {
        if let Some(map) = line_map {
            if n >= 1 && n <= map.len() {
                map[n - 1]
            } else {
                n
            }
        } else {
            n
        }
    });

    let mut out = String::new();
    out.push_str(&format!("File  : {}\n", file));
    if let Some(line_no) = actual_line {
        out.push_str(&format!("Baris : {}\n", line_no));
    }
    out.push_str(&format!("Pesan : {}\n", clean_msg));

    if let Some(line_no) = actual_line {
        let lines: Vec<&str> = source.lines().collect();
        if line_no >= 1 && line_no <= lines.len() {
            out.push('\n');
            let start = line_no.saturating_sub(2).max(1);
            let end = (line_no + 1).min(lines.len());
            for idx in start..=end {
                let marker = if idx == line_no { ">" } else { " " };
                out.push_str(&format!("{} {:>4} | {}\n", marker, idx, lines[idx - 1]));
            }
        }
    }

    out.trim_end().to_string()
}

fn parse_line_prefix(err: &str) -> (Option<usize>, &str) {
    if let Some(rest) = err.strip_prefix("[Baris ") {
        if let Some(close) = rest.find(']') {
            if let Ok(num) = rest[..close].trim().parse::<usize>() {
                let msg = rest[close + 1..].trim_start();
                return (Some(num), msg);
            }
        }
    }
    (None, err)
}
