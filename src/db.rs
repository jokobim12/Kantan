use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Write};
use std::net::TcpStream;

use crate::eval::Value;

/// Membangun URL koneksi MySQL dari variabel `.env` (format ala Laravel: DB_HOST, DB_PORT, DB_DATABASE, DB_USERNAME, DB_PASSWORD).
pub fn build_url_from_env(
    env: &HashMap<String, String>,
    include_db: bool,
) -> Result<String, String> {
    if let Some(url) = env.get("DB_URL") {
        if !url.trim().is_empty() && !env.contains_key("DB_DATABASE") {
            return Ok(url.clone());
        }
    }

    let host = env
        .get("DB_HOST")
        .filter(|s| !s.is_empty())
        .map(|s| s.as_str())
        .unwrap_or("127.0.0.1");
    let port = env
        .get("DB_PORT")
        .filter(|s| !s.is_empty())
        .map(|s| s.as_str())
        .unwrap_or("3306");
    let user = env
        .get("DB_USERNAME")
        .filter(|s| !s.is_empty())
        .map(|s| s.as_str())
        .unwrap_or("root");
    let pass = env.get("DB_PASSWORD").map(|s| s.as_str()).unwrap_or("");

    if include_db {
        let db = env
            .get("DB_DATABASE")
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                "DB_DATABASE belum diisi di file .env. Contoh: DB_DATABASE=toko_banjar".to_string()
            })?;
        Ok(format!("mysql://{}:{}@{}:{}/{}", user, pass, host, port, db))
    } else {
        Ok(format!("mysql://{}:{}@{}:{}", user, pass, host, port))
    }
}

/// Memastikan database di `DB_DATABASE` sudah ada (otomatis menjalankan CREATE DATABASE IF NOT EXISTS).
pub fn ensure_database(env: &HashMap<String, String>) -> Result<String, String> {
    let db_name = env
        .get("DB_DATABASE")
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            "DB_DATABASE belum diisi di file .env. Contoh: DB_DATABASE=toko_banjar".to_string()
        })?
        .clone();

    if !db_name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Err(format!(
            "Nama DB_DATABASE '{}' tidak valid. Gunakan huruf, angka, atau garis bawah '_'.",
            db_name
        ));
    }

    let server_url = build_url_from_env(env, false)?;
    let mut conn = DbConn::connect(&server_url)?;
    let sql = format!(
        "CREATE DATABASE IF NOT EXISTS `{}` CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci",
        db_name
    );
    conn.execute(&sql, &[])?;
    Ok(db_name)
}

/// Driver MySQL murni Rust (0 dependensi luar!) memakai protokol MySQL v10.
/// Mendukung MySQL 5.7/8.0 & MariaDB (Laragon, XAMPP, server Linux).
pub struct DbConn {
    stream: TcpStream,
}

impl DbConn {
    pub fn connect(url: &str) -> Result<Self, String> {
        let cfg = parse_mysql_url(url)?;
        let addr = format!("{}:{}", cfg.host, cfg.port);
        let mut stream = TcpStream::connect(&addr).map_err(|e| {
            format!(
                "Gagal menyambung ke MySQL di {} (pastikan server MySQL sudah menyala): {}",
                addr, e
            )
        })?;

        // 1. Baca Initial Handshake Packet (v10)
        let (handshake, seq) = read_packet(&mut stream)?;
        if handshake.is_empty() {
            return Err("Handshake MySQL kosong.".to_string());
        }
        if handshake[0] == 0xFF {
            return Err(parse_err_packet(&handshake));
        }
        if handshake[0] != 10 {
            return Err(format!(
                "Versi protokol MySQL tidak didukung: {}",
                handshake[0]
            ));
        }

        let (salt, server_plugin) = parse_handshake_v10(&handshake)?;

        // 2. Kirim HandshakeResponse41
        let mut cap: u32 = 0x0000_0001 // CLIENT_LONG_PASSWORD
            | 0x0000_0200 // CLIENT_PROTOCOL_41
            | 0x0000_8000 // CLIENT_SECURE_CONNECTION
            | 0x0008_0000; // CLIENT_PLUGIN_AUTH
        if !cfg.database.is_empty() {
            cap |= 0x0000_0008; // CLIENT_CONNECT_WITH_DB
        }

        let auth_resp = if cfg.password.is_empty() {
            Vec::new()
        } else {
            mysql_native_auth(&cfg.password, &salt)
        };

        let plugin_to_send = if cfg.password.is_empty() && !server_plugin.is_empty() {
            server_plugin.as_str()
        } else {
            "mysql_native_password"
        };

        let mut payload = Vec::new();
        payload.extend_from_slice(&cap.to_le_bytes());
        payload.extend_from_slice(&0x0100_0000u32.to_le_bytes()); // max packet 16MB
        payload.push(45); // utf8mb4_general_ci
        payload.extend_from_slice(&[0u8; 23]); // reserved
        payload.extend_from_slice(cfg.user.as_bytes());
        payload.push(0);
        payload.push(auth_resp.len() as u8);
        payload.extend_from_slice(&auth_resp);
        if !cfg.database.is_empty() {
            payload.extend_from_slice(cfg.database.as_bytes());
            payload.push(0);
        }
        payload.extend_from_slice(plugin_to_send.as_bytes());
        payload.push(0);

        write_packet(&mut stream, seq.wrapping_add(1), &payload)?;

        // 3. Tangani balasan autentikasi (OK / ERR / AuthSwitch / AuthMoreData)
        loop {
            let (resp, rseq) = read_packet(&mut stream)?;
            if resp.is_empty() {
                return Err("Balasan autentikasi MySQL kosong.".to_string());
            }
            match resp[0] {
                0x00 => break, // OK!
                0xFF => return Err(parse_err_packet(&resp)),
                0xFE => {
                    // AuthSwitchRequest: 0xFE + plugin_name\0 + salt
                    let rest = &resp[1..];
                    let nul = rest.iter().position(|&b| b == 0).unwrap_or(rest.len());
                    let new_salt = if nul + 1 < rest.len() {
                        let s = &rest[nul + 1..];
                        s.strip_suffix(&[0]).unwrap_or(s)
                    } else {
                        &[]
                    };
                    let reply = if cfg.password.is_empty() {
                        Vec::new()
                    } else {
                        mysql_native_auth(&cfg.password, new_salt)
                    };
                    write_packet(&mut stream, rseq.wrapping_add(1), &reply)?;
                }
                0x01 => {
                    // caching_sha2_password AuthMoreData
                    if resp.get(1) == Some(&0x03) {
                        // Fast auth success -> lanjut baca OK packet berikutnya
                        continue;
                    }
                    return Err(
                        "Autentikasi caching_sha2_password memerlukan password kosong atau mysql_native_password."
                            .to_string(),
                    );
                }
                other => {
                    return Err(format!(
                        "Balasan autentikasi MySQL tidak dikenal: 0x{:02X}",
                        other
                    ));
                }
            }
        }

        Ok(Self { stream })
    }

    pub fn query(&mut self, sql: &str, params: &[Value]) -> Result<Value, String> {
        let final_sql = bind_params(sql, params)?;
        let mut cmd = Vec::with_capacity(1 + final_sql.len());
        cmd.push(0x03); // COM_QUERY
        cmd.extend_from_slice(final_sql.as_bytes());
        write_packet(&mut self.stream, 0, &cmd)?;

        let (first, _) = read_packet(&mut self.stream)?;
        if first.is_empty() {
            return Err("Respon query MySQL kosong.".to_string());
        }
        if first[0] == 0xFF {
            return Err(parse_err_packet(&first));
        }
        if first[0] == 0x00 {
            return Ok(Value::List(Vec::new()));
        }

        let (col_count, _) = read_lenenc_int(&first, 0)?;
        let col_count = col_count as usize;

        // Baca definisi kolom
        let mut columns: Vec<(String, u8)> = Vec::with_capacity(col_count);
        for _ in 0..col_count {
            let (col_pkt, _) = read_packet(&mut self.stream)?;
            columns.push(parse_column_def(&col_pkt)?);
        }

        // Baca EOF setelah definisi kolom
        let (eof_pkt, _) = read_packet(&mut self.stream)?;
        if eof_pkt.first() == Some(&0xFF) {
            return Err(parse_err_packet(&eof_pkt));
        }

        // Baca baris data sampai EOF
        let mut rows = Vec::new();
        loop {
            let (row_pkt, _) = read_packet(&mut self.stream)?;
            if row_pkt.is_empty() {
                break;
            }
            if row_pkt[0] == 0xFF {
                return Err(parse_err_packet(&row_pkt));
            }
            if row_pkt[0] == 0xFE && row_pkt.len() < 9 {
                break; // EOF
            }

            let mut map = BTreeMap::new();
            let mut pos = 0;
            for (col_name, col_type) in &columns {
                if pos >= row_pkt.len() {
                    map.insert(col_name.clone(), Value::Null);
                    continue;
                }
                if row_pkt[pos] == 0xFB {
                    pos += 1;
                    map.insert(col_name.clone(), Value::Null);
                } else {
                    let (s, next_pos) = read_lenenc_str(&row_pkt, pos)?;
                    pos = next_pos;
                    let val = convert_mysql_text(&s, *col_type);
                    map.insert(col_name.clone(), val);
                }
            }
            rows.push(Value::Map(map));
        }

        Ok(Value::List(rows))
    }

    pub fn execute(&mut self, sql: &str, params: &[Value]) -> Result<i64, String> {
        let final_sql = bind_params(sql, params)?;
        let mut cmd = Vec::with_capacity(1 + final_sql.len());
        cmd.push(0x03); // COM_QUERY
        cmd.extend_from_slice(final_sql.as_bytes());
        write_packet(&mut self.stream, 0, &cmd)?;

        let (resp, _) = read_packet(&mut self.stream)?;
        if resp.is_empty() {
            return Err("Respon eksekusi MySQL kosong.".to_string());
        }
        if resp[0] == 0xFF {
            return Err(parse_err_packet(&resp));
        }
        if resp[0] == 0x00 {
            let (affected, _) = read_lenenc_int(&resp, 1)?;
            return Ok(affected as i64);
        }

        Ok(0)
    }
}

struct MysqlConfig {
    user: String,
    password: String,
    host: String,
    port: u16,
    database: String,
}

fn parse_mysql_url(url: &str) -> Result<MysqlConfig, String> {
    let stripped = url
        .strip_prefix("mysql://")
        .ok_or_else(|| "URL database harus dimulai dengan 'mysql://'".to_string())?;

    let (auth_part, host_db) = match stripped.split_once('@') {
        Some((a, h)) => (a, h),
        None => ("root:", stripped),
    };

    let (user, password) = match auth_part.split_once(':') {
        Some((u, p)) => (u.to_string(), p.to_string()),
        None => (auth_part.to_string(), String::new()),
    };

    let (host_port, database) = match host_db.split_once('/') {
        Some((hp, db)) => (hp, db.to_string()),
        None => (host_db, String::new()),
    };

    let (host, port) = match host_port.split_once(':') {
        Some((h, p)) => (
            h.to_string(),
            p.parse::<u16>().unwrap_or(3306),
        ),
        None => (host_port.to_string(), 3306),
    };

    Ok(MysqlConfig {
        user,
        password,
        host: if host.is_empty() {
            "127.0.0.1".to_string()
        } else {
            host
        },
        port,
        database,
    })
}

fn read_packet(stream: &mut TcpStream) -> Result<(Vec<u8>, u8), String> {
    let mut header = [0u8; 4];
    stream
        .read_exact(&mut header)
        .map_err(|e| format!("Koneksi MySQL terputus: {}", e))?;
    let len = (header[0] as usize) | ((header[1] as usize) << 8) | ((header[2] as usize) << 16);
    let seq = header[3];
    let mut payload = vec![0u8; len];
    stream
        .read_exact(&mut payload)
        .map_err(|e| format!("Gagal membaca paket MySQL: {}", e))?;
    Ok((payload, seq))
}

fn write_packet(stream: &mut TcpStream, seq: u8, payload: &[u8]) -> Result<(), String> {
    let len = payload.len();
    let header = [
        (len & 0xFF) as u8,
        ((len >> 8) & 0xFF) as u8,
        ((len >> 16) & 0xFF) as u8,
        seq,
    ];
    stream
        .write_all(&header)
        .and_then(|_| stream.write_all(payload))
        .and_then(|_| stream.flush())
        .map_err(|e| format!("Gagal mengirim paket ke MySQL: {}", e))
}

fn parse_handshake_v10(pkt: &[u8]) -> Result<(Vec<u8>, String), String> {
    // Byte 0: protocol version (10), lalu server_version\0
    let nul = pkt[1..]
        .iter()
        .position(|&b| b == 0)
        .ok_or_else(|| "Format handshake MySQL tidak valid.".to_string())?;
    let mut pos = 1 + nul + 1; // lewati version + \0
    pos += 4; // connection_id

    if pos + 8 > pkt.len() {
        return Err("Paket handshake MySQL terlalu pendek.".to_string());
    }
    let mut salt = pkt[pos..pos + 8].to_vec();
    pos += 8; // auth_plugin_data_part_1
    pos += 1; // filler

    if pos + 2 <= pkt.len() {
        pos += 2; // capability_flags_1
    }
    if pos + 1 + 2 + 2 + 1 + 10 <= pkt.len() {
        pos += 1; // charset
        pos += 2; // status flags
        pos += 2; // capability_flags_2
        let auth_len = pkt[pos] as usize;
        pos += 1;
        pos += 10; // reserved

        let part2_len = auth_len.saturating_sub(8).max(13);
        if pos + part2_len <= pkt.len() {
            let part2 = &pkt[pos..pos + part2_len];
            let trimmed = part2.strip_suffix(&[0]).unwrap_or(part2);
            salt.extend_from_slice(trimmed);
            pos += part2_len;
        }
    }

    let plugin = if pos < pkt.len() {
        let rest = &pkt[pos..];
        let end = rest.iter().position(|&b| b == 0).unwrap_or(rest.len());
        String::from_utf8_lossy(&rest[..end]).into_owned()
    } else {
        String::new()
    };

    Ok((salt, plugin))
}

fn parse_column_def(pkt: &[u8]) -> Result<(String, u8), String> {
    let mut pos = 0;
    // catalog, schema, table, org_table, name, org_name
    let (_, p) = read_lenenc_str(pkt, pos)?;
    pos = p;
    let (_, p) = read_lenenc_str(pkt, pos)?;
    pos = p;
    let (_, p) = read_lenenc_str(pkt, pos)?;
    pos = p;
    let (_, p) = read_lenenc_str(pkt, pos)?;
    pos = p;
    let (name, p) = read_lenenc_str(pkt, pos)?;
    pos = p;
    let (_, p) = read_lenenc_str(pkt, pos)?;
    pos = p;

    // 1 byte fixed-len fields (0x0c), 2 bytes charset, 4 bytes column_length, 1 byte column_type
    let col_type = pkt.get(pos + 7).copied().unwrap_or(0xFD);
    Ok((name, col_type))
}

fn convert_mysql_text(s: &str, col_type: u8) -> Value {
    match col_type {
        // TINY, SHORT, LONG, LONGLONG, INT24
        0x01 | 0x02 | 0x03 | 0x08 | 0x09 => s
            .parse::<i64>()
            .map(Value::Int)
            .unwrap_or_else(|_| Value::Str(s.to_string())),
        // DECIMAL, FLOAT, DOUBLE, NEWDECIMAL
        0x00 | 0x04 | 0x05 | 0xF6 => s
            .parse::<f64>()
            .map(Value::Float)
            .unwrap_or_else(|_| Value::Str(s.to_string())),
        _ => Value::Str(s.to_string()),
    }
}

fn parse_err_packet(pkt: &[u8]) -> String {
    if pkt.len() < 3 {
        return "Error MySQL tidak dikenal.".to_string();
    }
    let code = u16::from_le_bytes([pkt[1], pkt[2]]);
    let msg_start = if pkt.get(3) == Some(&b'#') && pkt.len() >= 9 {
        9
    } else {
        3
    };
    let msg = String::from_utf8_lossy(&pkt[msg_start..]);
    format!("Error MySQL [{}]: {}", code, msg)
}

fn read_lenenc_int(data: &[u8], pos: usize) -> Result<(u64, usize), String> {
    let first = *data
        .get(pos)
        .ok_or_else(|| "Data paket MySQL terpotong.".to_string())?;
    match first {
        0..=250 => Ok((first as u64, pos + 1)),
        0xFC => {
            if pos + 3 > data.len() {
                return Err("Data paket MySQL terpotong.".to_string());
            }
            let v = u16::from_le_bytes([data[pos + 1], data[pos + 2]]) as u64;
            Ok((v, pos + 3))
        }
        0xFD => {
            if pos + 4 > data.len() {
                return Err("Data paket MySQL terpotong.".to_string());
            }
            let v = (data[pos + 1] as u64)
                | ((data[pos + 2] as u64) << 8)
                | ((data[pos + 3] as u64) << 16);
            Ok((v, pos + 4))
        }
        0xFE => {
            if pos + 9 > data.len() {
                return Err("Data paket MySQL terpotong.".to_string());
            }
            let mut b = [0u8; 8];
            b.copy_from_slice(&data[pos + 1..pos + 9]);
            Ok((u64::from_le_bytes(b), pos + 9))
        }
        _ => Err("Format length-encoded integer MySQL tidak valid.".to_string()),
    }
}

fn read_lenenc_str(data: &[u8], pos: usize) -> Result<(String, usize), String> {
    let (len, start) = read_lenenc_int(data, pos)?;
    let end = start + (len as usize);
    if end > data.len() {
        return Err("String paket MySQL terpotong.".to_string());
    }
    let s = String::from_utf8_lossy(&data[start..end]).into_owned();
    Ok((s, end))
}

fn bind_params(sql: &str, params: &[Value]) -> Result<String, String> {
    if params.is_empty() {
        return Ok(sql.to_string());
    }

    let mut out = String::with_capacity(sql.len() + params.len() * 16);
    let mut param_idx = 0;
    let mut in_single = false;
    let mut in_double = false;
    let mut prev_backslash = false;

    for ch in sql.chars() {
        if ch == '\'' && !in_double && !prev_backslash {
            in_single = !in_single;
            out.push(ch);
        } else if ch == '"' && !in_single && !prev_backslash {
            in_double = !in_double;
            out.push(ch);
        } else if ch == '?' && !in_single && !in_double {
            let val = params.get(param_idx).ok_or_else(|| {
                format!(
                    "Jumlah parameter '?' tidak cocok (perlu lebih dari {} parameter).",
                    params.len()
                )
            })?;
            param_idx += 1;
            out.push_str(&format_sql_value(val));
        } else {
            out.push(ch);
        }
        prev_backslash = ch == '\\' && !prev_backslash;
    }

    Ok(out)
}

fn format_sql_value(val: &Value) -> String {
    match val {
        Value::Null => "NULL".to_string(),
        Value::Int(n) => n.to_string(),
        Value::Float(f) => f.to_string(),
        Value::Bool(b) => if *b { "1" } else { "0" }.to_string(),
        other => {
            let raw = other.to_string();
            let mut escaped = String::with_capacity(raw.len() + 2);
            escaped.push('\'');
            for ch in raw.chars() {
                match ch {
                    '\\' => escaped.push_str("\\\\"),
                    '\'' => escaped.push_str("\\'"),
                    '\0' => escaped.push_str("\\0"),
                    '\n' => escaped.push_str("\\n"),
                    '\r' => escaped.push_str("\\r"),
                    c => escaped.push(c),
                }
            }
            escaped.push('\'');
            escaped
        }
    }
}

/// Autentikasi `mysql_native_password`: SHA1(pass) XOR SHA1(salt || SHA1(SHA1(pass)))
fn mysql_native_auth(password: &str, salt: &[u8]) -> Vec<u8> {
    let h1 = sha1(password.as_bytes());
    let h2 = sha1(&h1);
    let mut buf = Vec::with_capacity(salt.len() + 20);
    buf.extend_from_slice(&salt[..salt.len().min(20)]);
    buf.extend_from_slice(&h2);
    let h3 = sha1(&buf);
    h1.iter().zip(h3.iter()).map(|(a, b)| a ^ b).collect()
}

/// Implementasi SHA-1 murni Rust (tanpa crate eksternal)
fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h0: u32 = 0x6745_2301;
    let mut h1: u32 = 0xEFCD_AB89;
    let mut h2: u32 = 0x98BA_DCFE;
    let mut h3: u32 = 0x1032_5476;
    let mut h4: u32 = 0xC3D2_E1F0;

    let bit_len = (data.len() as u64) * 8;
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }

        let (mut a, mut b, mut c, mut d, mut e) = (h0, h1, h2, h3, h4);
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A82_7999u32),
                20..=39 => (b ^ c ^ d, 0x6ED9_EBA1u32),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1B_BCDC),
                _ => (b ^ c ^ d, 0xCA62_C1D6),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }

        h0 = h0.wrapping_add(a);
        h1 = h1.wrapping_add(b);
        h2 = h2.wrapping_add(c);
        h3 = h3.wrapping_add(d);
        h4 = h4.wrapping_add(e);
    }

    let mut out = [0u8; 20];
    for (i, h) in [h0, h1, h2, h3, h4].iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&h.to_be_bytes());
    }
    out
}
