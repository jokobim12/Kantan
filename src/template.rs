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

/// Mengubah template HTML + Waja (`{% ... %}`, `{{ ... }}`, `{{{ ... }}}`, `{# ... #}`)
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

        // Deteksi tag penutup '%}' tanpa pembuka '{%'
        if bytes[i] == b'%' && i + 1 < len && bytes[i + 1] == b'}' {
            return Err(format!(
                "[Baris {}] Ditemukan penutup '%}}' tanpa pembuka '{{%' sebelumnya. Periksa apakah kamu lupa menulis '{{%'.",
                cur_line
            ));
        }

        // Deteksi tag penutup '}}' tanpa pembuka '{{'
        if bytes[i] == b'}' && i + 1 < len && bytes[i + 1] == b'}' {
            return Err(format!(
                "[Baris {}] Ditemukan penutup '}}}}' tanpa pembuka '{{{{' sebelumnya. Periksa apakah kamu lupa menulis '{{{{'.",
                cur_line
            ));
        }

        if bytes[i] == b'{' && i + 1 < len {
            let next = bytes[i + 1];

            // Komentar template: {# ... #}
            if next == b'#' {
                push_raw_chunk(&mut out, &mut line_map, &template[text_start..i], text_start_line);
                let start = i + 2;
                let end = find_closing(template, start, "#}").ok_or_else(|| {
                    format!(
                        "[Baris {}] Tag komentar '{{#' tidak ditutup dengan '#}}'.",
                        cur_line
                    )
                })?;
                cur_line += count_newlines(&template[start..end]);
                i = end + 2;
                text_start = i;
                text_start_line = cur_line;
                continue;
            }

            // Raw unescaped output: {{{ ... }}}
            if next == b'{' && i + 2 < len && bytes[i + 2] == b'{' {
                push_raw_chunk(&mut out, &mut line_map, &template[text_start..i], text_start_line);
                let start = i + 3;
                let end = find_closing(template, start, "}}}").ok_or_else(|| {
                    format!(
                        "[Baris {}] Tag '{{{{{{' tidak ditutup dengan '}}}}}}'.",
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
            if next == b'{' {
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

            // Blok logika Waja: {% ... %}
            if next == b'%' {
                push_raw_chunk(&mut out, &mut line_map, &template[text_start..i], text_start_line);
                let start = i + 2;
                let end = find_closing(template, start, "%}").ok_or_else(|| {
                    format!(
                        "[Baris {}] Tag '{{%' tidak ditutup dengan '%}}'.",
                        cur_line
                    )
                })?;
                let raw_code = &template[start..end];
                let code = raw_code.trim();
                if !code.is_empty() {
                    let code_start_line = cur_line + count_leading_newlines(raw_code);
                    push_code_lines(&mut out, &mut line_map, code, code_start_line);
                }
                cur_line += count_newlines(raw_code);
                i = end + 2;
                text_start = i;
                text_start_line = cur_line;
                continue;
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
