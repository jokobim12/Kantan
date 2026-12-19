use crate::diag;
use crate::eval::Interpreter;
use crate::lexer::Lexer;
use crate::parser::Parser;

pub struct CompiledTemplate {
    pub code: String,
    /// Memetakan setiap baris kode Waja hasil kompilasi (indeks 0 = baris 1)
    /// kembali ke nomor baris asli di file template `.wj`.
    pub line_map: Vec<usize>,
}

/// Mengubah template HTML + Waja bergaya Laravel Blade
/// (`@waja ... @tuntung`, `@mun(...)`, `@munlain(...)`, `@lain`, `@ulang(...)`,
/// `@salaman(...)`, `@ambil(...)`, `@tuntung`, `{{ ... }}`, `{!! ... !!}`, `{{-- ... --}}`)
/// menjadi kode sumber Waja beserta peta nomor baris aslinya.
pub fn compile_template(template: &str) -> Result<CompiledTemplate, String> {
    let mut out = String::new();
    let mut line_map: Vec<usize> = Vec::new();
    let bytes = template.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    let mut text_start = 0;
    let mut cur_line: usize = 1;
    let mut text_start_line: usize = 1;

    while i < len {
        if bytes[i] == b'\n' {
            cur_line += 1;
            i += 1;
            continue;
        }

        // === Tag kurung kurawal: {{-- ... --}}, {!! ... !!}, {{ ... }} ===
        if bytes[i] == b'{' && i + 1 < len {
            // Komentar Blade: {{-- ... --}}
            if template[i..].starts_with("{{--") {
                push_raw_chunk(&mut out, &mut line_map, &template[text_start..i], text_start_line);
                let start = i + 4;
                let end = find_closing(template, start, "--}}").ok_or_else(|| {
                    format!(
                        "[Baris {}] Tag komentar '{{{{--' tidak ditutup dengan '--}}}}'.",
                        cur_line
                    )
                })?;
                cur_line += count_newlines(&template[start..end]);
                i = end + 4;
                text_start = i;
                text_start_line = cur_line;
                continue;
            }

            // Raw unescaped output: {!! ... !!}
            if template[i..].starts_with("{!!") {
                push_raw_chunk(&mut out, &mut line_map, &template[text_start..i], text_start_line);
                let start = i + 3;
                let end = find_closing(template, start, "!!}").ok_or_else(|| {
                    format!(
                        "[Baris {}] Tag '{{!!' tidak ditutup dengan '!!}}'.",
                        cur_line
                    )
                })?;
                let expr = template[start..end].trim();
                if !expr.is_empty() {
                    let expr_line = cur_line + count_leading_newlines(&template[start..end]);
                    push_code_lines(&mut out, &mut line_map, &format!("__raw({})", expr), expr_line);
                }
                cur_line += count_newlines(&template[start..end]);
                i = end + 3;
                text_start = i;
                text_start_line = cur_line;
                continue;
            }

            // Escaped output (aman dari XSS): {{ ... }}
            if template[i..].starts_with("{{") {
                push_raw_chunk(&mut out, &mut line_map, &template[text_start..i], text_start_line);
                let start = i + 2;
                let end = find_closing(template, start, "}}").ok_or_else(|| {
                    format!(
                        "[Baris {}] Tag '{{{{' tidak ditutup dengan '}}}}'.",
                        cur_line
                    )
                })?;
                let expr = template[start..end].trim();
                if !expr.is_empty() {
                    let expr_line = cur_line + count_leading_newlines(&template[start..end]);
                    push_code_lines(&mut out, &mut line_map, &format!("__esc({})", expr), expr_line);
                }
                cur_line += count_newlines(&template[start..end]);
                i = end + 2;
                text_start = i;
                text_start_line = cur_line;
                continue;
            }
        }

        // Deteksi penutup '}}' atau '!!}' tanpa pembuka
        if template[i..].starts_with("}}") {
            return Err(format!(
                "[Baris {}] Ditemukan penutup '}}}}' tanpa pembuka '{{{{' sebelumnya.",
                cur_line
            ));
        }
        if template[i..].starts_with("!!}") {
            return Err(format!(
                "[Baris {}] Ditemukan penutup '!!}}' tanpa pembuka '{{!!' sebelumnya.",
                cur_line
            ));
        }

        // === Directive Blade: @waja, @mun, @munlain, @lain, @ulang, @salaman, @ambil, @tuntung ===
        if bytes[i] == b'@' {
            if let Some((kw, after_kw)) = match_directive(&template[i + 1..]) {
                let abs_after_kw = i + 1 + after_kw;
                push_raw_chunk(&mut out, &mut line_map, &template[text_start..i], text_start_line);

                match kw {
                    "waja" => {
                        let end = find_directive_tuntung(template, abs_after_kw).ok_or_else(|| {
                            format!(
                                "[Baris {}] Blok '@waja' tidak ditutup dengan '@tuntung'.",
                                cur_line
                            )
                        })?;
                        let raw_code = &template[abs_after_kw..end];
                        let trimmed = raw_code.trim();
                        if !trimmed.is_empty() {
                            let start_line = cur_line + count_leading_newlines(raw_code);
                            push_code_lines(&mut out, &mut line_map, trimmed, start_line);
                        }
                        cur_line += count_newlines(raw_code);
                        i = end + "@tuntung".len();
                        text_start = i;
                        text_start_line = cur_line;
                        continue;
                    }
                    "mun" | "munlain" | "ulang" | "salaman" | "ambil" => {
                        let (inner, end_pos, nl_count) =
                            read_paren_expr(template, abs_after_kw, cur_line, kw)?;
                        let stmt_line = match kw {
                            "mun" => format!("mun ({}) {{", inner.trim()),
                            "munlain" => format!("}} munlain ({}) {{", inner.trim()),
                            "ulang" => format!("ulang ({}) {{", inner.trim()),
                            "salaman" => format!("salaman ({}) {{", inner.trim()),
                            "ambil" => format!("ambil ({})", inner.trim()),
                            _ => unreachable!(),
                        };
                        push_code_lines(&mut out, &mut line_map, &stmt_line, cur_line);
                        cur_line += nl_count;
                        i = end_pos;
                        text_start = i;
                        text_start_line = cur_line;
                        continue;
                    }
                    "lain" => {
                        push_code_lines(&mut out, &mut line_map, "} lain {", cur_line);
                        i = abs_after_kw;
                        text_start = i;
                        text_start_line = cur_line;
                        continue;
                    }
                    "tuntung" => {
                        push_code_lines(&mut out, &mut line_map, "}", cur_line);
                        i = abs_after_kw;
                        text_start = i;
                        text_start_line = cur_line;
                        continue;
                    }
                    _ => {}
                }
            }
        }

        i += 1;
    }

    if text_start < len {
        push_raw_chunk(&mut out, &mut line_map, &template[text_start..], text_start_line);
    }

    Ok(CompiledTemplate {
        code: out,
        line_map,
    })
}

/// Menentukan apakah file adalah template Vista (`.vista.wj`).
pub fn is_vista_file(path: &str) -> bool {
    path.ends_with(".vista.wj")
}

/// Menjalankan template `.wj` tanpa mengosongkan buffer HTML (dipakai oleh Web Server).
pub fn run_template(
    file_label: &str,
    template: &str,
    interpreter: &mut Interpreter,
) -> Result<(), String> {
    let compiled = compile_template(template)
        .map_err(|e| diag::format_error(file_label, template, &e, None))?;

    let mut lexer = Lexer::new(&compiled.code);
    let tokens = lexer
        .tokenize()
        .map_err(|e| diag::format_error(file_label, template, &e, Some(&compiled.line_map)))?;

    let mut parser = Parser::new(tokens);
    let stmts = parser
        .parse()
        .map_err(|e| diag::format_error(file_label, template, &e, Some(&compiled.line_map)))?;

    interpreter
        .eval_program(&stmts)
        .map_err(|e| diag::format_error(file_label, template, &e, Some(&compiled.line_map)))?;

    Ok(())
}

/// Merender isi template `.wj` menggunakan interpreter yang diberikan dan mengembalikan HTML.
pub fn render_template(
    file_label: &str,
    template: &str,
    interpreter: &mut Interpreter,
) -> Result<String, String> {
    run_template(file_label, template, interpreter)?;
    Ok(interpreter.take_html())
}

fn match_directive(after_at: &str) -> Option<(&'static str, usize)> {
    const DIRECTIVES: &[&str] = &[
        "munlain", "salaman", "tuntung", "ulang", "ambil", "waja", "lain", "mun",
    ];
    for &kw in DIRECTIVES {
        if let Some(rest) = after_at.strip_prefix(kw) {
            let next_ok = rest
                .chars()
                .next()
                .map_or(true, |c| !c.is_alphanumeric() && c != '_' && c != '.');
            if next_ok {
                return Some((kw, kw.len()));
            }
        }
    }
    None
}

fn find_directive_tuntung(s: &str, start: usize) -> Option<usize> {
    let mut pos = start;
    while let Some(offset) = s[pos..].find("@tuntung") {
        let abs = pos + offset;
        let after = abs + "@tuntung".len();
        let next_ok = s[after..]
            .chars()
            .next()
            .map_or(true, |c| !c.is_alphanumeric() && c != '_');
        if next_ok {
            return Some(abs);
        }
        pos = after;
    }
    None
}

fn read_paren_expr(
    s: &str,
    start: usize,
    line: usize,
    kw: &str,
) -> Result<(String, usize, usize), String> {
    let bytes = s.as_bytes();
    let mut i = start;
    let mut nl = 0;

    // Lewati spasi/tab sebelum '('
    while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
        i += 1;
    }

    if i >= bytes.len() || bytes[i] != b'(' {
        return Err(format!(
            "[Baris {}] Directive '@{}' harus diikuti tanda kurung '(...)'. Contoh: @{}(...)",
            line, kw, kw
        ));
    }

    i += 1; // lewati '('
    let expr_start = i;
    let mut depth: usize = 1;
    let mut in_single = false;
    let mut in_double = false;
    let mut prev_bs = false;

    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\n' {
            nl += 1;
        }
        if b == b'\'' && !in_double && !prev_bs {
            in_single = !in_single;
        } else if b == b'"' && !in_single && !prev_bs {
            in_double = !in_double;
        } else if !in_single && !in_double {
            if b == b'(' {
                depth += 1;
            } else if b == b')' {
                depth -= 1;
                if depth == 0 {
                    let inner = s[expr_start..i].to_string();
                    return Ok((inner, i + 1, nl));
                }
            }
        }
        prev_bs = b == b'\\' && !prev_bs;
        i += 1;
    }

    Err(format!(
        "[Baris {}] Tanda kurung '(' pada '@{}' tidak ditutup dengan ')'.",
        line, kw
    ))
}

fn find_closing(s: &str, start: usize, delim: &str) -> Option<usize> {
    s[start..].find(delim).map(|offset| start + offset)
}

fn count_newlines(s: &str) -> usize {
    s.bytes().filter(|&b| b == b'\n').count()
}

fn count_leading_newlines(s: &str) -> usize {
    let mut count = 0;
    for ch in s.chars() {
        if ch == '\n' {
            count += 1;
        } else if ch.is_whitespace() {
            continue;
        } else {
            break;
        }
    }
    count
}

fn push_code_lines(out: &mut String, line_map: &mut Vec<usize>, code: &str, start_line: usize) {
    for (offset, line) in code.lines().enumerate() {
        out.push_str(line);
        out.push('\n');
        line_map.push(start_line + offset);
    }
}

fn push_raw_chunk(out: &mut String, line_map: &mut Vec<usize>, chunk: &str, start_line: usize) {
    if chunk.is_empty() {
        return;
    }
    out.push_str("__raw(\"");
    for ch in chunk.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push_str("\")\n");
    line_map.push(start_line);
}
