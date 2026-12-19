use std::collections::hash_map::RandomState;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::fs;
use std::hash::{BuildHasher, Hasher};
use std::path::{Component, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::ast::{BinOp, Expr, Stmt, UnaryOp};
use crate::db::DbConn;
use crate::diag;
use crate::lexer::Lexer;
use crate::parser::Parser;
use crate::template;

pub struct HttpResponse {
    pub status: u16,
    pub content_type: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

#[derive(Debug, Clone)]
pub struct RouteEntry {
    pub method: String,
    pub pattern: String,
    pub target: String,
    pub middleware: Option<String>,
}

#[derive(Debug, Clone)]
pub enum Value {
    Int(i64),
    Float(f64),
    Str(String),
    Bool(bool),
    Null,
    List(Vec<Value>),
    Map(BTreeMap<String, Value>),
    Function {
        params: Vec<String>,
        body: Vec<Stmt>,
    },
}

impl Value {
    pub fn is_truthy(&self) -> bool {
        match self {
            Value::Bool(b) => *b,
            Value::Null => false,
            Value::Int(n) => *n != 0,
            Value::Float(f) => *f != 0.0,
            Value::Str(s) => !s.is_empty(),
            Value::List(items) => !items.is_empty(),
            Value::Map(map) => !map.is_empty(),
            Value::Function { .. } => true,
        }
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Int(_) => "angka",
            Value::Float(_) => "desimal",
            Value::Str(_) => "teks",
            Value::Bool(_) => "logika",
            Value::Null => "puang",
            Value::List(_) => "daftar",
            Value::Map(_) => "objek",
            Value::Function { .. } => "gawi",
        }
    }
}

impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Value::Int(a), Value::Int(b)) => a == b,
            (Value::Float(a), Value::Float(b)) => a == b,
            (Value::Int(a), Value::Float(b)) => (*a as f64) == *b,
            (Value::Float(a), Value::Int(b)) => *a == (*b as f64),
            (Value::Str(a), Value::Str(b)) => a == b,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Null, Value::Null) => true,
            (Value::List(a), Value::List(b)) => a == b,
            (Value::Map(a), Value::Map(b)) => a == b,
            _ => false,
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Int(n) => write!(f, "{}", n),
            Value::Float(n) => write!(f, "{}", n),
            Value::Str(s) => write!(f, "{}", s),
            Value::Bool(true) => write!(f, "bujur"),
            Value::Bool(false) => write!(f, "salah"),
            Value::Null => write!(f, "puang"),
            Value::List(items) => {
                let parts: Vec<String> = items.iter().map(|v| v.to_string()).collect();
                write!(f, "[{}]", parts.join(", "))
            }
            Value::Map(map) => {
                let parts: Vec<String> = map
                    .iter()
                    .map(|(k, v)| format!("\"{}\": {}", k, v))
                    .collect();
                write!(f, "{{{}}}", parts.join(", "))
            }
            Value::Function { .. } => write!(f, "<gawi>"),
        }
    }
}

struct Scope {
    vars: HashMap<String, Value>,
    consts: HashSet<String>,
}

impl Scope {
    fn new() -> Self {
        Self {
            vars: HashMap::new(),
            consts: HashSet::new(),
        }
    }
}

enum Signal {
    None,
    Return(Value),
    Break,
    Continue,
}

pub struct Interpreter {
    scopes: Vec<Scope>,
    frames: Vec<usize>,
    html_out: String,
    _is_template_mode: bool,
    base_dir: PathBuf,
    web_root: Option<PathBuf>,
    req_method: String,
    req_path: String,
    req_get: HashMap<String, String>,
    req_post: HashMap<String, String>,
    req_params: HashMap<String, String>,
    req_cookies: HashMap<String, String>,
    env_vars: HashMap<String, String>,
    res_status: u16,
    res_content_type: String,
    res_headers: Vec<(String, String)>,
    res_body_override: Option<String>,
    halted: bool,
    routes: Vec<RouteEntry>,
    db: Option<DbConn>,
}

impl Interpreter {
    pub fn new() -> Self {
        Self {
            scopes: vec![Scope::new()],
            frames: vec![0],
            html_out: String::new(),
            _is_template_mode: false,
            base_dir: PathBuf::from("."),
            web_root: None,
            req_method: String::from("GET"),
            req_path: String::from("/"),
            req_get: HashMap::new(),
            req_post: HashMap::new(),
            req_params: HashMap::new(),
            req_cookies: HashMap::new(),
            env_vars: HashMap::new(),
            res_status: 200,
            res_content_type: String::from("text/html; charset=utf-8"),
            res_headers: Vec::new(),
            res_body_override: None,
            halted: false,
            routes: Vec::new(),
            db: None,
        }
    }

    pub fn is_halted(&self) -> bool {
        self.halted
    }

    pub fn take_routes(&mut self) -> Vec<RouteEntry> {
        std::mem::take(&mut self.routes)
    }

    pub fn set_context(
        &mut self,
        base_dir: PathBuf,
        web_root: Option<PathBuf>,
        is_template_mode: bool,
    ) {
        self.base_dir = base_dir;
        self.web_root = web_root;
        self._is_template_mode = is_template_mode;
    }

    pub fn set_env(&mut self, vars: HashMap<String, String>) {
        self.env_vars = vars;
    }

    pub fn attach_db(&mut self, conn: DbConn) {
        self.db = Some(conn);
    }

    pub fn set_request(
        &mut self,
        method: String,
        path: String,
        get: HashMap<String, String>,
        post: HashMap<String, String>,
        params: HashMap<String, String>,
        cookies: HashMap<String, String>,
    ) {
        self.req_method = method;
        self.req_path = path;
        self.req_get = get;
        self.req_post = post;
        self.req_params = params;
        self.req_cookies = cookies;
    }

    pub fn take_html(&mut self) -> String {
        std::mem::take(&mut self.html_out)
    }

    pub fn take_response(&mut self) -> HttpResponse {
        let body = match self.res_body_override.take() {
            Some(b) => b,
            None => std::mem::take(&mut self.html_out),
        };
        HttpResponse {
            status: self.res_status,
            content_type: self.res_content_type.clone(),
            headers: std::mem::take(&mut self.res_headers),
            body,
        }
    }

    pub fn eval_program(&mut self, stmts: &[Stmt]) -> Result<Value, String> {
        let mut last = Value::Null;
        for stmt in stmts {
            if self.halted {
                break;
            }
            match self.eval_stmt(stmt, &mut last)? {
                Signal::None => {}
                Signal::Return(_) => {
                    return Err("'bulik' hanya boleh dipakai di dalam fungsi 'gawi'.".to_string());
                }
                Signal::Break => {
                    return Err("'ampih' hanya boleh dipakai di dalam perulangan.".to_string());
                }
                Signal::Continue => {
                    return Err("'tarus' hanya boleh dipakai di dalam perulangan.".to_string());
                }
            }
        }
        Ok(last)
    }

    fn eval_block(&mut self, stmts: &[Stmt]) -> Result<Signal, String> {
        self.scopes.push(Scope::new());
        let mut dummy = Value::Null;
        let mut signal = Signal::None;

        for stmt in stmts {
            if self.halted {
                break;
            }
            let s = self.eval_stmt(stmt, &mut dummy)?;
            if !matches!(s, Signal::None) {
                signal = s;
                break;
            }
        }

        self.scopes.pop();
        Ok(signal)
    }

    fn eval_stmt(&mut self, stmt: &Stmt, last: &mut Value) -> Result<Signal, String> {
        match stmt {
            Stmt::Assign {
                name,
                value,
                is_const,
            } => {
                let val = self.eval_expr(value)?;
                self.set_var(name, val, *is_const)?;
                *last = Value::Null;
                Ok(Signal::None)
            }
            Stmt::Expr(expr) => {
                *last = self.eval_expr(expr)?;
                Ok(Signal::None)
            }
            Stmt::If {
                cond,
                then_body,
                elifs,
                else_body,
            } => {
                if self.eval_expr(cond)?.is_truthy() {
                    return self.eval_block(then_body);
                }
                for (elif_cond, elif_body) in elifs {
                    if self.eval_expr(elif_cond)?.is_truthy() {
                        return self.eval_block(elif_body);
                    }
                }
                if let Some(body) = else_body {
                    return self.eval_block(body);
                }
                Ok(Signal::None)
            }
            Stmt::While { cond, body } => {
                while self.eval_expr(cond)?.is_truthy() {
                    match self.eval_block(body)? {
                        Signal::None | Signal::Continue => {}
                        Signal::Break => break,
                        Signal::Return(v) => return Ok(Signal::Return(v)),
                    }
                }
                Ok(Signal::None)
            }
            Stmt::ForIn { var, iter, body } => {
                let iterable = self.eval_expr(iter)?;
                let items = match iterable {
                    Value::List(v) => v,
                    Value::Str(s) => s.chars().map(|c| Value::Str(c.to_string())).collect(),
                    other => {
                        return Err(format!(
                            "Tidak bisa mengulang tipe '{}'. Gunakan daftar, rentang (1..5), atau teks.",
                            other.type_name()
                        ));
                    }
                };

                for item in items {
                    self.scopes.push(Scope::new());
                    self.scopes
                        .last_mut()
                        .unwrap()
                        .vars
                        .insert(var.clone(), item);

                    let mut dummy = Value::Null;
                    let mut sig = Signal::None;
                    for s in body {
                        let res = self.eval_stmt(s, &mut dummy)?;
                        if !matches!(res, Signal::None) {
                            sig = res;
                            break;
                        }
                    }
                    self.scopes.pop();

                    match sig {
                        Signal::None | Signal::Continue => {}
                        Signal::Break => break,
                        Signal::Return(v) => return Ok(Signal::Return(v)),
                    }
                }
                Ok(Signal::None)
            }
            Stmt::FnDef { name, params, body } => {
                let func = Value::Function {
                    params: params.clone(),
                    body: body.clone(),
                };
                self.set_var(name, func, false)?;
                Ok(Signal::None)
            }
            Stmt::Return(expr) => {
                let val = match expr {
                    Some(e) => self.eval_expr(e)?,
                    None => Value::Null,
                };
                Ok(Signal::Return(val))
            }
            Stmt::Include(path_expr) => {
                let rel = self.eval_expr(path_expr)?.to_string();
                let resolved = self.resolve_include(&rel)?;
                let file_label = resolved.display().to_string();
                let content = fs::read_to_string(&resolved).map_err(|e| {
                    format!("Gagal membaca file '{}': {}", file_label, e)
                })?;

                let prev_dir = self.base_dir.clone();
                if let Some(parent) = resolved.parent() {
                    self.base_dir = parent.to_path_buf();
                }

                let (code, line_map) = if template::is_viu_file(&file_label) {
                    let compiled = template::compile_template(&content)
                        .map_err(|e| diag::format_error(&file_label, &content, &e, None))?;
                    (compiled.code, Some(compiled.line_map))
                } else {
                    (content.clone(), None)
                };

                let map_ref = line_map.as_deref();
                let mut lexer = Lexer::new(&code);
                let tokens = lexer
                    .tokenize()
                    .map_err(|e| diag::format_error(&file_label, &content, &e, map_ref))?;
                let mut parser = Parser::new(tokens);
                let inc_stmts = parser
                    .parse()
                    .map_err(|e| diag::format_error(&file_label, &content, &e, map_ref))?;

                let mut dummy = Value::Null;
                let mut sig = Signal::None;
                for s in &inc_stmts {
                    if self.halted {
                        break;
                    }
                    let res = self
                        .eval_stmt(s, &mut dummy)
                        .map_err(|e| diag::format_error(&file_label, &content, &e, map_ref))?;
                    if !matches!(res, Signal::None) {
                        sig = res;
                        break;
                    }
                }

                self.base_dir = prev_dir;
                Ok(sig)
            }
            Stmt::Break => Ok(Signal::Break),
            Stmt::Continue => Ok(Signal::Continue),
        }
    }

    fn eval_expr(&mut self, expr: &Expr) -> Result<Value, String> {
        match expr {
            Expr::Int(n) => Ok(Value::Int(*n)),
            Expr::Float(n) => Ok(Value::Float(*n)),
            Expr::Str(s) => Ok(Value::Str(s.clone())),
            Expr::Bool(b) => Ok(Value::Bool(*b)),
            Expr::Null => Ok(Value::Null),
            Expr::Ident(name) => self
                .get_var(name)
                .ok_or_else(|| format!("Variabel '{}' belum didefinisikan.", name)),
            Expr::List(items) => {
                let mut vals = Vec::with_capacity(items.len());
                for item in items {
                    vals.push(self.eval_expr(item)?);
                }
                Ok(Value::List(vals))
            }
            Expr::Map(entries) => {
                let mut map = BTreeMap::new();
                for (k_expr, v_expr) in entries {
                    let k = self.eval_expr(k_expr)?.to_string();
                    let v = self.eval_expr(v_expr)?;
                    map.insert(k, v);
                }
                Ok(Value::Map(map))
            }
            Expr::Index { target, index } => {
                let target_val = self.eval_expr(target)?;
                let idx_val = self.eval_expr(index)?;
                if let Value::Map(map) = target_val {
                    let key = idx_val.to_string();
                    return Ok(map.get(&key).cloned().unwrap_or(Value::Null));
                }
                let idx = match idx_val {
                    Value::Int(i) if i >= 0 => i as usize,
                    Value::Int(i) => return Err(format!("Indeks tidak boleh negatif: {}", i)),
                    other => {
                        return Err(format!(
                            "Indeks harus berupa angka, bukan '{}'.",
                            other.type_name()
                        ));
                    }
                };
                match target_val {
                    Value::List(items) => items.get(idx).cloned().ok_or_else(|| {
                        format!(
                            "Indeks {} di luar batas daftar (panjang: {}).",
                            idx,
                            items.len()
                        )
                    }),
                    Value::Str(s) => s
                        .chars()
                        .nth(idx)
                        .map(|c| Value::Str(c.to_string()))
                        .ok_or_else(|| format!("Indeks {} di luar batas teks.", idx)),
                    other => Err(format!("Tipe '{}' tidak bisa diindeks.", other.type_name())),
                }
            }
            Expr::Range { start, end } => {
                let s = self.eval_expr(start)?;
                let e = self.eval_expr(end)?;
                match (s, e) {
                    (Value::Int(a), Value::Int(b)) => {
                        let list = (a..=b).map(Value::Int).collect();
                        Ok(Value::List(list))
                    }
                    _ => Err("Rentang '..' harus memakai angka bulat, contoh: 1..5".to_string()),
                }
            }
            Expr::Unary { op, expr } => {
                let val = self.eval_expr(expr)?;
                match op {
                    UnaryOp::Neg => match val {
                        Value::Int(n) => Ok(Value::Int(-n)),
                        Value::Float(f) => Ok(Value::Float(-f)),
                        other => Err(format!(
                            "Operator '-' tidak bisa dipakai untuk tipe '{}'.",
                            other.type_name()
                        )),
                    },
                    UnaryOp::Not => Ok(Value::Bool(!val.is_truthy())),
                }
            }
            Expr::Binary { op, left, right } => {
                // Short-circuit untuk 'wan' & 'atawa'
                if matches!(op, BinOp::And) {
                    let l = self.eval_expr(left)?;
                    if !l.is_truthy() {
                        return Ok(Value::Bool(false));
                    }
                    let r = self.eval_expr(right)?;
                    return Ok(Value::Bool(r.is_truthy()));
                }
                if matches!(op, BinOp::Or) {
                    let l = self.eval_expr(left)?;
                    if l.is_truthy() {
                        return Ok(Value::Bool(true));
                    }
                    let r = self.eval_expr(right)?;
                    return Ok(Value::Bool(r.is_truthy()));
                }

                let l = self.eval_expr(left)?;
                let r = self.eval_expr(right)?;
                self.eval_binary(op, l, r)
            }
            Expr::Call { callee, args } => self.eval_call(callee, args),
        }
    }

    fn eval_binary(&self, op: &BinOp, l: Value, r: Value) -> Result<Value, String> {
        match op {
            BinOp::Eq => Ok(Value::Bool(l == r)),
            BinOp::Neq => Ok(Value::Bool(l != r)),
            BinOp::Add => match (l, r) {
                (Value::Int(a), Value::Int(b)) => Ok(Value::Int(a + b)),
                (Value::Float(a), Value::Float(b)) => Ok(Value::Float(a + b)),
                (Value::Int(a), Value::Float(b)) => Ok(Value::Float(a as f64 + b)),
                (Value::Float(a), Value::Int(b)) => Ok(Value::Float(a + b as f64)),
                (Value::Str(a), Value::Str(b)) => Ok(Value::Str(format!("{}{}", a, b))),
                (Value::Str(a), b) => Ok(Value::Str(format!("{}{}", a, b))),
                (a, Value::Str(b)) => Ok(Value::Str(format!("{}{}", a, b))),
                (a, b) => Err(format!(
                    "Tidak bisa menjumlahkan tipe '{}' dengan '{}'.",
                    a.type_name(),
                    b.type_name()
                )),
            },
            BinOp::Sub => self.num_op(l, r, |a, b| a - b, |a, b| a - b, "-"),
            BinOp::Mul => self.num_op(l, r, |a, b| a * b, |a, b| a * b, "*"),
            BinOp::Div => match (l, r) {
                (_, Value::Int(0)) => Err("Tidak bisa membagi dengan 0.".to_string()),
                (_, Value::Float(b)) if b == 0.0 => Err("Tidak bisa membagi dengan 0.".to_string()),
                (Value::Int(a), Value::Int(b)) => {
                    if a % b == 0 {
                        Ok(Value::Int(a / b))
                    } else {
                        Ok(Value::Float(a as f64 / b as f64))
                    }
                }
                (Value::Float(a), Value::Float(b)) => Ok(Value::Float(a / b)),
                (Value::Int(a), Value::Float(b)) => Ok(Value::Float(a as f64 / b)),
                (Value::Float(a), Value::Int(b)) => Ok(Value::Float(a / b as f64)),
                (a, b) => Err(format!(
                    "Tidak bisa membagi tipe '{}' dengan '{}'.",
                    a.type_name(),
                    b.type_name()
                )),
            },
            BinOp::Mod => match (l, r) {
                (_, Value::Int(0)) => Err("Tidak bisa melakukan modulo dengan 0.".to_string()),
                (Value::Int(a), Value::Int(b)) => Ok(Value::Int(a % b)),
                (a, b) => Err(format!(
                    "Operator '%' hanya untuk angka bulat, bukan '{}' dan '{}'.",
                    a.type_name(),
                    b.type_name()
                )),
            },
            BinOp::Lt => self.cmp_op(l, r, |a, b| a < b, "<"),
            BinOp::LtEq => self.cmp_op(l, r, |a, b| a <= b, "<="),
            BinOp::Gt => self.cmp_op(l, r, |a, b| a > b, ">"),
            BinOp::GtEq => self.cmp_op(l, r, |a, b| a >= b, ">="),
            BinOp::And | BinOp::Or => unreachable!(),
        }
    }

    fn num_op<FI, FF>(
        &self,
        l: Value,
        r: Value,
        fi: FI,
        ff: FF,
        sym: &str,
    ) -> Result<Value, String>
    where
        FI: Fn(i64, i64) -> i64,
        FF: Fn(f64, f64) -> f64,
    {
        match (l, r) {
            (Value::Int(a), Value::Int(b)) => Ok(Value::Int(fi(a, b))),
            (Value::Float(a), Value::Float(b)) => Ok(Value::Float(ff(a, b))),
            (Value::Int(a), Value::Float(b)) => Ok(Value::Float(ff(a as f64, b))),
            (Value::Float(a), Value::Int(b)) => Ok(Value::Float(ff(a, b as f64))),
            (a, b) => Err(format!(
                "Operator '{}' tidak bisa dipakai untuk '{}' dan '{}'.",
                sym,
                a.type_name(),
                b.type_name()
            )),
        }
    }

    fn cmp_op<F>(&self, l: Value, r: Value, f: F, sym: &str) -> Result<Value, String>
    where
        F: Fn(f64, f64) -> bool,
    {
        match (l, r) {
            (Value::Int(a), Value::Int(b)) => Ok(Value::Bool(f(a as f64, b as f64))),
            (Value::Float(a), Value::Float(b)) => Ok(Value::Bool(f(a, b))),
            (Value::Int(a), Value::Float(b)) => Ok(Value::Bool(f(a as f64, b))),
            (Value::Float(a), Value::Int(b)) => Ok(Value::Bool(f(a, b as f64))),
            (a, b) => Err(format!(
                "Operator '{}' tidak bisa membandingkan '{}' dan '{}'.",
                sym,
                a.type_name(),
                b.type_name()
            )),
        }
    }

    fn eval_call(&mut self, callee: &str, args: &[Expr]) -> Result<Value, String> {
        let mut arg_vals = Vec::with_capacity(args.len());
        for a in args {
            arg_vals.push(self.eval_expr(a)?);
        }

        // Fungsi bawaan (built-in)
        match callee {
            "padah" => {
                let parts: Vec<String> = arg_vals.iter().map(|v| v.to_string()).collect();
                println!("{}", parts.join(" "));
                return Ok(Value::Null);
            }
            "panjang" => {
                if arg_vals.len() != 1 {
                    return Err("panjang() memerlukan tepat 1 argumen.".to_string());
                }
                return match &arg_vals[0] {
                    Value::Str(s) => Ok(Value::Int(s.chars().count() as i64)),
                    Value::List(items) => Ok(Value::Int(items.len() as i64)),
                    Value::Map(map) => Ok(Value::Int(map.len() as i64)),
                    other => Err(format!(
                        "panjang() tidak bisa dipakai untuk tipe '{}'.",
                        other.type_name()
                    )),
                };
            }
            "teks" => {
                if arg_vals.len() != 1 {
                    return Err("teks() memerlukan tepat 1 argumen.".to_string());
                }
                return Ok(Value::Str(arg_vals[0].to_string()));
            }
            "angka" => {
                if arg_vals.len() != 1 {
                    return Err("angka() memerlukan tepat 1 argumen.".to_string());
                }
                return match &arg_vals[0] {
                    Value::Int(n) => Ok(Value::Int(*n)),
                    Value::Float(f) => Ok(Value::Int(*f as i64)),
                    Value::Str(s) => {
                        let trimmed = s.trim();
                        if let Ok(i) = trimmed.parse::<i64>() {
                            Ok(Value::Int(i))
                        } else if let Ok(f) = trimmed.parse::<f64>() {
                            Ok(Value::Float(f))
                        } else {
                            Err(format!("Tidak bisa mengubah '{}' menjadi angka.", s))
                        }
                    }
                    other => Err(format!(
                        "Tidak bisa mengubah tipe '{}' menjadi angka.",
                        other.type_name()
                    )),
                };
            }
            "jenis" => {
                if arg_vals.len() != 1 {
                    return Err("jenis() memerlukan tepat 1 argumen.".to_string());
                }
                return Ok(Value::Str(arg_vals[0].type_name().to_string()));
            }
            "__raw" => {
                for v in &arg_vals {
                    self.html_out.push_str(&v.to_string());
                }
                return Ok(Value::Null);
            }
            "__esc" => {
                for v in &arg_vals {
                    self.html_out.push_str(&escape_html(&v.to_string()));
                }
                return Ok(Value::Null);
            }
            "req_get" => {
                if arg_vals.is_empty() || arg_vals.len() > 2 {
                    return Err("req_get(kunci) atau req_get(kunci, default) memerlukan 1 atau 2 argumen.".to_string());
                }
                let key = arg_vals[0].to_string();
                if let Some(val) = self.req_get.get(&key) {
                    return Ok(Value::Str(val.clone()));
                }
                let default_val = arg_vals.get(1).cloned().unwrap_or(Value::Str(String::new()));
                return Ok(default_val);
            }
            "req_post" => {
                if arg_vals.is_empty() || arg_vals.len() > 2 {
                    return Err("req_post(kunci) atau req_post(kunci, default) memerlukan 1 atau 2 argumen.".to_string());
                }
                let key = arg_vals[0].to_string();
                if let Some(val) = self.req_post.get(&key) {
                    return Ok(Value::Str(val.clone()));
                }
                let default_val = arg_vals.get(1).cloned().unwrap_or(Value::Str(String::new()));
                return Ok(default_val);
            }
            "req_param" => {
                if arg_vals.is_empty() || arg_vals.len() > 2 {
                    return Err("req_param(kunci) atau req_param(kunci, default) memerlukan 1 atau 2 argumen.".to_string());
                }
                let key = arg_vals[0].to_string();
                if let Some(val) = self.req_params.get(&key) {
                    return Ok(Value::Str(val.clone()));
                }
                let default_val = arg_vals.get(1).cloned().unwrap_or(Value::Str(String::new()));
                return Ok(default_val);
            }
            "req_metode" => {
                return Ok(Value::Str(self.req_method.clone()));
            }
            "req_jalur" => {
                return Ok(Value::Str(self.req_path.clone()));
            }
            "kirim_json" => {
                if arg_vals.is_empty() || arg_vals.len() > 2 {
                    return Err("kirim_json(data) atau kirim_json(data, status) memerlukan 1 atau 2 argumen.".to_string());
                }
                if let Some(Value::Int(code)) = arg_vals.get(1) {
                    self.res_status = *code as u16;
                }
                self.res_content_type = String::from("application/json; charset=utf-8");
                self.res_body_override = Some(value_to_json(&arg_vals[0]));
                self.halted = true;
                return Ok(Value::Null);
            }
            "alihkan" => {
                if arg_vals.is_empty() || arg_vals.len() > 2 {
                    return Err("alihkan(url) atau alihkan(url, status) memerlukan 1 atau 2 argumen.".to_string());
                }
                let url = sanitize_header_value(&arg_vals[0].to_string());
                self.res_status = match arg_vals.get(1) {
                    Some(Value::Int(code)) => *code as u16,
                    _ => 302,
                };
                self.res_headers.push((String::from("Location"), url));
                self.res_body_override = Some(String::new());
                self.halted = true;
                return Ok(Value::Null);
            }
            "kuki_simpan" => {
                if arg_vals.len() < 2 || arg_vals.len() > 3 {
                    return Err("kuki_simpan(nama, nilai) atau kuki_simpan(nama, nilai, detik) memerlukan 2 atau 3 argumen.".to_string());
                }
                let name = sanitize_cookie_name(&arg_vals[0].to_string());
                if name.is_empty() {
                    return Err("Nama cookie pada kuki_simpan() tidak valid.".to_string());
                }
                let val = arg_vals[1].to_string();
                let secs = match arg_vals.get(2) {
                    Some(Value::Int(s)) => Some(*s),
                    _ => None,
                };
                self.set_signed_cookie(&name, &val, secs);
                return Ok(Value::Bool(true));
            }
            "kuki_baca" => {
                if arg_vals.is_empty() || arg_vals.len() > 2 {
                    return Err("kuki_baca(nama) atau kuki_baca(nama, default) memerlukan 1 atau 2 argumen.".to_string());
                }
                let name = sanitize_cookie_name(&arg_vals[0].to_string());
                if let Some(val) = self.read_signed_cookie(&name) {
                    return Ok(Value::Str(val));
                }
                let default_val = arg_vals.get(1).cloned().unwrap_or(Value::Str(String::new()));
                return Ok(default_val);
            }
            "kuki_hapus" => {
                if arg_vals.len() != 1 {
                    return Err("kuki_hapus(nama) memerlukan 1 argumen.".to_string());
                }
                let name = sanitize_cookie_name(&arg_vals[0].to_string());
                if name.is_empty() {
                    return Err("Nama cookie pada kuki_hapus() tidak valid.".to_string());
                }
                let secure_flag = if self.is_cookie_secure() { "; Secure" } else { "" };
                let cookie = format!("{}=; Path=/; Max-Age=0; HttpOnly; SameSite=Lax{}", name, secure_flag);
                self.res_headers.push((String::from("Set-Cookie"), cookie));
                self.req_cookies.remove(&name);
                return Ok(Value::Bool(true));
            }
            "csrf_token" => {
                let tok = self.ensure_csrf_token();
                return Ok(Value::Str(tok));
            }
            "csrf_field" => {
                let tok = self.ensure_csrf_token();
                return Ok(Value::Str(format!(
                    "<input type=\"hidden\" name=\"_csrf\" value=\"{}\" />",
                    escape_html(&tok)
                )));
            }
            "csrf_cek" => {
                let expected = self.read_signed_cookie("kantan_csrf").unwrap_or_default();
                let submitted = self.req_post.get("_csrf").cloned().unwrap_or_default();
                let valid = !expected.is_empty()
                    && !submitted.is_empty()
                    && constant_time_eq(expected.as_bytes(), submitted.as_bytes());
                return Ok(Value::Bool(valid));
            }
            "status_http" => {
                if arg_vals.len() != 1 {
                    return Err("status_http(kode) memerlukan 1 argumen angka.".to_string());
                }
                match arg_vals[0] {
                    Value::Int(code) => {
                        self.res_status = code as u16;
                        return Ok(Value::Null);
                    }
                    _ => return Err("Kode status_http harus berupa angka, contoh: 201 atau 404.".to_string()),
                }
            }
            "header_http" => {
                if arg_vals.len() != 2 {
                    return Err("header_http(nama, nilai) memerlukan 2 argumen.".to_string());
                }
                let hname = sanitize_header_name(&arg_vals[0].to_string());
                if hname.is_empty() {
                    return Err("Nama header pada header_http() tidak valid.".to_string());
                }
                let hval = sanitize_header_value(&arg_vals[1].to_string());
                self.res_headers.push((hname, hval));
                return Ok(Value::Null);
            }
            "env" => {
                if arg_vals.is_empty() || arg_vals.len() > 2 {
                    return Err("env(kunci) atau env(kunci, default) memerlukan 1 atau 2 argumen.".to_string());
                }
                let key = arg_vals[0].to_string();
                if let Some(val) = self.env_vars.get(&key) {
                    return Ok(Value::Str(val.clone()));
                }
                if let Ok(val) = std::env::var(&key) {
                    return Ok(Value::Str(val));
                }
                let default_val = arg_vals.get(1).cloned().unwrap_or(Value::Str(String::new()));
                return Ok(default_val);
            }
            "arah_get" | "arah_post" | "arah_put" | "arah_delete" | "arah_semua" => {
                if arg_vals.len() < 2 || arg_vals.len() > 3 {
                    return Err(format!(
                        "{}(pola, file_target) atau {}(pola, file_target, middleware) memerlukan 2 atau 3 argumen.",
                        callee, callee
                    ));
                }
                let method = match callee {
                    "arah_get" => "GET",
                    "arah_post" => "POST",
                    "arah_put" => "PUT",
                    "arah_delete" => "DELETE",
                    _ => "ANY",
                };
                self.routes.push(RouteEntry {
                    method: method.to_string(),
                    pattern: arg_vals[0].to_string(),
                    target: arg_vals[1].to_string(),
                    middleware: arg_vals.get(2).map(|v| v.to_string()),
                });
                return Ok(Value::Null);
            }
            "db_sambung" => {
                if arg_vals.len() > 1 {
                    return Err(
                        "db_sambung() (otomatis dari .env) atau db_sambung(url) menerima maksimal 1 argumen."
                            .to_string(),
                    );
                }
                let url = if let Some(u) = arg_vals.first() {
                    u.to_string()
                } else {
                    crate::db::build_url_from_env(&self.env_vars, true)?
                };
                let conn = DbConn::connect(&url)?;
                self.db = Some(conn);
                return Ok(Value::Bool(true));
            }
            "db_cari" => {
                if arg_vals.is_empty() || arg_vals.len() > 2 {
                    return Err(
                        "db_cari(sql) atau db_cari(sql, [param]) memerlukan 1 atau 2 argumen."
                            .to_string(),
                    );
                }
                let sql = arg_vals[0].to_string();
                let params = match arg_vals.get(1) {
                    Some(Value::List(items)) => items.clone(),
                    Some(other) => {
                        return Err(format!(
                            "Parameter kedua db_cari() harus berupa daftar [...], bukan '{}'.",
                            other.type_name()
                        ));
                    }
                    None => Vec::new(),
                };
                let db = self.db.as_mut().ok_or_else(|| {
                    "Belum tersambung ke database. Panggil db_sambung(\"mysql://...\") terlebih dahulu."
                        .to_string()
                })?;
                return db.query(&sql, &params);
            }
            "db_gawi" => {
                if arg_vals.is_empty() || arg_vals.len() > 2 {
                    return Err(
                        "db_gawi(sql) atau db_gawi(sql, [param]) memerlukan 1 atau 2 argumen."
                            .to_string(),
                    );
                }
                let sql = arg_vals[0].to_string();
                let params = match arg_vals.get(1) {
                    Some(Value::List(items)) => items.clone(),
                    Some(other) => {
                        return Err(format!(
                            "Parameter kedua db_gawi() harus berupa daftar [...], bukan '{}'.",
                            other.type_name()
                        ));
                    }
                    None => Vec::new(),
                };
                let db = self.db.as_mut().ok_or_else(|| {
                    "Belum tersambung ke database. Panggil db_sambung(\"mysql://...\") terlebih dahulu."
                        .to_string()
                })?;
                let affected = db.execute(&sql, &params)?;
                return Ok(Value::Int(affected));
            }
            // === Schema Builder Migrasi ===
            "skema_bikin" => {
                if arg_vals.len() != 2 {
                    return Err("skema_bikin(nama_tabel, [kolom...]) memerlukan 2 argumen.".to_string());
                }
                let table = validate_sql_ident(&arg_vals[0].to_string(), "nama tabel")?;
                let cols = match &arg_vals[1] {
                    Value::List(items) => items
                        .iter()
                        .map(|v| v.to_string())
                        .filter(|s| !s.trim().is_empty())
                        .collect::<Vec<String>>(),
                    other => {
                        return Err(format!(
                            "Argumen kedua skema_bikin() harus berupa daftar [...], bukan '{}'.",
                            other.type_name()
                        ));
                    }
                };
                if cols.is_empty() {
                    return Err("skema_bikin() memerlukan minimal 1 kolom.".to_string());
                }
                let sql = format!(
                    "CREATE TABLE IF NOT EXISTS `{}` ({})",
                    table,
                    cols.join(", ")
                );
                let db = self.db.as_mut().ok_or_else(|| {
                    "Belum tersambung ke database. Panggil db_sambung() terlebih dahulu.".to_string()
                })?;
                db.execute(&sql, &[])?;
                return Ok(Value::Bool(true));
            }
            "skema_hapus" => {
                if arg_vals.len() != 1 {
                    return Err("skema_hapus(nama_tabel) memerlukan 1 argumen.".to_string());
                }
                let table = validate_sql_ident(&arg_vals[0].to_string(), "nama tabel")?;
                let sql = format!("DROP TABLE IF EXISTS `{}`", table);
                let db = self.db.as_mut().ok_or_else(|| {
                    "Belum tersambung ke database. Panggil db_sambung() terlebih dahulu.".to_string()
                })?;
                db.execute(&sql, &[])?;
                return Ok(Value::Bool(true));
            }
            "kolom_id" => {
                let raw = arg_vals
                    .first()
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "id".to_string());
                let name = validate_sql_ident(&raw, "nama kolom")?;
                return Ok(Value::Str(format!("`{}` INT AUTO_INCREMENT PRIMARY KEY", name)));
            }
            "kolom_teks" => {
                if arg_vals.is_empty() || arg_vals.len() > 2 {
                    return Err("kolom_teks(nama) atau kolom_teks(nama, panjang) memerlukan 1 atau 2 argumen.".to_string());
                }
                let name = validate_sql_ident(&arg_vals[0].to_string(), "nama kolom")?;
                let len = match arg_vals.get(1) {
                    Some(Value::Int(n)) if *n > 0 => *n,
                    _ => 255,
                };
                return Ok(Value::Str(format!("`{}` VARCHAR({}) NOT NULL", name, len)));
            }
            "kolom_unik" => {
                if arg_vals.is_empty() || arg_vals.len() > 2 {
                    return Err("kolom_unik(nama) atau kolom_unik(nama, panjang) memerlukan 1 atau 2 argumen.".to_string());
                }
                let name = validate_sql_ident(&arg_vals[0].to_string(), "nama kolom")?;
                let len = match arg_vals.get(1) {
                    Some(Value::Int(n)) if *n > 0 => *n,
                    _ => 255,
                };
                return Ok(Value::Str(format!("`{}` VARCHAR({}) UNIQUE NOT NULL", name, len)));
            }
            "kolom_teks_panjang" => {
                if arg_vals.len() != 1 {
                    return Err("kolom_teks_panjang(nama) memerlukan 1 argumen.".to_string());
                }
                let name = validate_sql_ident(&arg_vals[0].to_string(), "nama kolom")?;
                return Ok(Value::Str(format!("`{}` TEXT", name)));
            }
            "kolom_angka" => {
                if arg_vals.len() != 1 {
                    return Err("kolom_angka(nama) memerlukan 1 argumen.".to_string());
                }
                let name = validate_sql_ident(&arg_vals[0].to_string(), "nama kolom")?;
                return Ok(Value::Str(format!("`{}` INT NOT NULL DEFAULT 0", name)));
            }
            "kolom_desimal" => {
                if arg_vals.len() != 1 {
                    return Err("kolom_desimal(nama) memerlukan 1 argumen.".to_string());
                }
                let name = validate_sql_ident(&arg_vals[0].to_string(), "nama kolom")?;
                return Ok(Value::Str(format!("`{}` DOUBLE NOT NULL DEFAULT 0", name)));
            }
            "kolom_logika" => {
                if arg_vals.len() != 1 {
                    return Err("kolom_logika(nama) memerlukan 1 argumen.".to_string());
                }
                let name = validate_sql_ident(&arg_vals[0].to_string(), "nama kolom")?;
                return Ok(Value::Str(format!("`{}` TINYINT(1) NOT NULL DEFAULT 0", name)));
            }
            "kolom_tanggal" => {
                if arg_vals.len() != 1 {
                    return Err("kolom_tanggal(nama) memerlukan 1 argumen.".to_string());
                }
                let name = validate_sql_ident(&arg_vals[0].to_string(), "nama kolom")?;
                return Ok(Value::Str(format!("`{}` DATE", name)));
            }
            "kolom_relasi" => {
                if arg_vals.len() != 2 {
                    return Err("kolom_relasi(nama_kolom, tabel_tujuan) memerlukan 2 argumen.".to_string());
                }
                let col = validate_sql_ident(&arg_vals[0].to_string(), "nama kolom")?;
                let ref_tbl = validate_sql_ident(&arg_vals[1].to_string(), "tabel tujuan")?;
                return Ok(Value::Str(format!(
                    "`{}` INT NOT NULL, FOREIGN KEY (`{}`) REFERENCES `{}`(`id`) ON DELETE CASCADE",
                    col, col, ref_tbl
                )));
            }
            "kolom_waktu" => {
                return Ok(Value::Str(
                    "`dibuat_pada` TIMESTAMP DEFAULT CURRENT_TIMESTAMP, `diubah_pada` TIMESTAMP DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP"
                        .to_string(),
                ));
            }
            "sandi_acak" => {
                if arg_vals.len() != 1 {
                    return Err("sandi_acak(password) memerlukan 1 argumen.".to_string());
                }
                let raw = arg_vals[0].to_string();
                let hashed = hash_password(&raw);
                return Ok(Value::Str(hashed));
            }
            "sandi_cek" => {
                if arg_vals.len() != 2 {
                    return Err("sandi_cek(password, hash) memerlukan 2 argumen.".to_string());
                }
                let raw = arg_vals[0].to_string();
                let stored = arg_vals[1].to_string();
                return Ok(Value::Bool(verify_password(&raw, &stored)));
            }
            _ => {}
        }

        // Fungsi buatan user (gawi)
        let func = self
            .get_var(callee)
            .ok_or_else(|| format!("Fungsi '{}' tidak ditemukan.", callee))?;

        let (params, body) = match func {
            Value::Function { params, body } => (params, body),
            other => {
                return Err(format!(
                    "'{}' bertipe '{}', bukan fungsi 'gawi'.",
                    callee,
                    other.type_name()
                ));
            }
        };

        if arg_vals.len() != params.len() {
            return Err(format!(
                "Fungsi '{}' memerlukan {} argumen, tetapi diberikan {}.",
                callee,
                params.len(),
                arg_vals.len()
            ));
        }

        let mut fn_scope = Scope::new();
        for (p, v) in params.into_iter().zip(arg_vals.into_iter()) {
            fn_scope.vars.insert(p, v);
        }

        self.frames.push(self.scopes.len());
        self.scopes.push(fn_scope);

        let mut dummy = Value::Null;
        let mut ret = Value::Null;
        for stmt in &body {
            match self.eval_stmt(stmt, &mut dummy)? {
                Signal::None => {}
                Signal::Return(v) => {
                    ret = v;
                    break;
                }
                Signal::Break => {
                    self.scopes.pop();
                    self.frames.pop();
                    return Err("'ampih' tidak boleh dipakai di luar perulangan.".to_string());
                }
                Signal::Continue => {
                    self.scopes.pop();
                    self.frames.pop();
                    return Err("'tarus' tidak boleh dipakai di luar perulangan.".to_string());
                }
            }
        }

        self.scopes.pop();
        self.frames.pop();
        Ok(ret)
    }

    fn app_key(&self) -> String {
        if let Some(k) = self.env_vars.get("APP_KEY") {
            if !k.trim().is_empty() {
                return k.clone();
            }
        }
        if let Ok(k) = std::env::var("APP_KEY") {
            if !k.trim().is_empty() {
                return k;
            }
        }
        "kantan-default-dev-key".to_string()
    }

    fn is_cookie_secure(&self) -> bool {
        if let Some(v) = self.env_vars.get("COOKIE_SECURE") {
            if v.eq_ignore_ascii_case("true") || v == "1" {
                return true;
            }
        }
        self.env_vars
            .get("APP_URL")
            .map_or(false, |u| u.starts_with("https://"))
    }

    fn sign_cookie_value(&self, name: &str, raw_val: &str) -> String {
        let encoded = percent_encode_cookie(raw_val);
        let key = self.app_key();
        let mac = hmac_sha256(key.as_bytes(), format!("{}={}", name, encoded).as_bytes());
        format!("{}.{}", encoded, to_hex(&mac))
    }

    fn set_signed_cookie(&mut self, name: &str, val: &str, secs: Option<i64>) {
        let signed = self.sign_cookie_value(name, val);
        let secure_flag = if self.is_cookie_secure() { "; Secure" } else { "" };
        let mut cookie = format!(
            "{}={}; Path=/; HttpOnly; SameSite=Lax{}",
            name, signed, secure_flag
        );
        if let Some(s) = secs {
            cookie.push_str(&format!("; Max-Age={}", s));
        }
        self.res_headers.push((String::from("Set-Cookie"), cookie));
        self.req_cookies.insert(name.to_string(), signed);
    }

    fn read_signed_cookie(&self, name: &str) -> Option<String> {
        let raw = self.req_cookies.get(name)?;
        let (encoded, sig_hex) = raw.rsplit_once('.')?;
        let key = self.app_key();
        let expected = to_hex(&hmac_sha256(
            key.as_bytes(),
            format!("{}={}", name, encoded).as_bytes(),
        ));
        if !constant_time_eq(sig_hex.as_bytes(), expected.as_bytes()) {
            return None;
        }
        Some(percent_decode_cookie(encoded))
    }

    fn ensure_csrf_token(&mut self) -> String {
        if let Some(existing) = self.read_signed_cookie("kantan_csrf") {
            if existing.len() >= 32 {
                return existing;
            }
        }
        let tok = random_hex(24);
        self.set_signed_cookie("kantan_csrf", &tok, Some(7200));
        tok
    }

    fn resolve_include(&self, rel: &str) -> Result<PathBuf, String> {
        let rel_path = PathBuf::from(rel);
        // Cegah path traversal keluar dari root proyek web
        if let Some(root) = &self.web_root {
            let root_canon = fs::canonicalize(root).unwrap_or_else(|_| root.clone());
            let candidates = [
                self.base_dir.join(&rel_path),
                root.join(rel.trim_start_matches('/')),
            ];
            for cand in candidates {
                if cand.is_file() {
                    if let Ok(canon) = fs::canonicalize(&cand) {
                        if canon.starts_with(&root_canon) {
                            return Ok(canon);
                        }
                    }
                    return Err(format!(
                        "Akses file '{}' ditolak karena berada di luar folder proyek.",
                        rel
                    ));
                }
            }
            return Err(format!("File '{}' tidak ditemukan untuk perintah 'ambil'.", rel));
        }

        // Mode script CLI biasa (tetap cegah komponen invalid)
        if rel_path
            .components()
            .any(|c| matches!(c, Component::Prefix(_)))
        {
            return Err(format!("Jalur file '{}' tidak valid untuk perintah 'ambil'.", rel));
        }
        let local = self.base_dir.join(rel);
        if local.is_file() {
            return Ok(local);
        }
        Err(format!("File '{}' tidak ditemukan untuk perintah 'ambil'.", rel))
    }

    fn get_var(&self, name: &str) -> Option<Value> {
        for scope in self.scopes.iter().rev() {
            if let Some(v) = scope.vars.get(name) {
                return Some(v.clone());
            }
        }
        None
    }

    fn set_var(&mut self, name: &str, val: Value, is_const: bool) -> Result<(), String> {
        let frame_start = *self.frames.last().unwrap();

        for i in (frame_start..self.scopes.len()).rev() {
            if self.scopes[i].vars.contains_key(name) {
                if self.scopes[i].consts.contains(name) {
                    return Err(format!(
                        "Konstanta '{}' bersifat 'tatap', tidak bisa diubah nilainya.",
                        name
                    ));
                }
                if is_const {
                    self.scopes[i].consts.insert(name.to_string());
                }
                self.scopes[i].vars.insert(name.to_string(), val);
                return Ok(());
            }
        }

        let current = self.scopes.last_mut().unwrap();
        if is_const {
            current.consts.insert(name.to_string());
        }
        current.vars.insert(name.to_string(), val);
        Ok(())
    }
}

fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

fn value_to_json(val: &Value) -> String {
    match val {
        Value::Null => "null".to_string(),
        Value::Bool(true) => "true".to_string(),
        Value::Bool(false) => "false".to_string(),
        Value::Int(n) => n.to_string(),
        Value::Float(f) => {
            if f.is_finite() {
                f.to_string()
            } else {
                "null".to_string()
            }
        }
        Value::Str(s) => format!("\"{}\"", escape_json_str(s)),
        Value::List(items) => {
            let parts: Vec<String> = items.iter().map(value_to_json).collect();
            format!("[{}]", parts.join(","))
        }
        Value::Map(map) => {
            let parts: Vec<String> = map
                .iter()
                .map(|(k, v)| format!("\"{}\":{}", escape_json_str(k), value_to_json(v)))
                .collect();
            format!("{{{}}}", parts.join(","))
        }
        Value::Function { .. } => "\"<gawi>\"".to_string(),
    }
}

fn escape_json_str(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn validate_sql_ident(name: &str, label: &str) -> Result<String, String> {
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err(format!(
            "{} '{}' tidak valid. Hanya boleh memakai huruf, angka, dan garis bawah '_'.",
            label, name
        ));
    }
    Ok(name.to_string())
}

fn sanitize_header_name(input: &str) -> String {
    input
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect()
}

fn sanitize_header_value(input: &str) -> String {
    input
        .chars()
        .filter(|&c| c != '\r' && c != '\n' && c != '\0')
        .collect()
}

fn sanitize_cookie_name(input: &str) -> String {
    input
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect()
}

fn percent_encode_cookie(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for &b in input.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

fn percent_decode_cookie(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(v) = u8::from_str_radix(hex, 16) {
                    out.push(v);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff: u8 = 0;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

static RAND_COUNTER: AtomicU64 = AtomicU64::new(1);

/// Menghasilkan string hex acak menggunakan entropi OS dari Rust stdlib (`RandomState`) + SHA-256.
pub fn random_hex(num_bytes: usize) -> String {
    let mut out = Vec::with_capacity(num_bytes);
    while out.len() < num_bytes {
        let mut seed = Vec::with_capacity(48);
        for _ in 0..3 {
            let mut h = RandomState::new().build_hasher();
            h.write_u64(RAND_COUNTER.fetch_add(1, Ordering::Relaxed));
            seed.extend_from_slice(&h.finish().to_le_bytes());
        }
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        seed.extend_from_slice(&nanos.to_le_bytes());
        seed.extend_from_slice(&std::process::id().to_le_bytes());
        let block = sha256(&seed);
        let need = (num_bytes - out.len()).min(block.len());
        out.extend_from_slice(&block[..need]);
    }
    to_hex(&out)
}

fn hmac_sha256(key: &[u8], msg: &[u8]) -> [u8; 32] {
    let mut key_block = [0u8; 64];
    if key.len() > 64 {
        let h = sha256(key);
        key_block[..32].copy_from_slice(&h);
    } else {
        key_block[..key.len()].copy_from_slice(key);
    }

    let mut ipad = [0x36u8; 64];
    let mut opad = [0x5cu8; 64];
    for i in 0..64 {
        ipad[i] ^= key_block[i];
        opad[i] ^= key_block[i];
    }

    let mut inner = Vec::with_capacity(64 + msg.len());
    inner.extend_from_slice(&ipad);
    inner.extend_from_slice(msg);
    let inner_hash = sha256(&inner);

    let mut outer = Vec::with_capacity(64 + 32);
    outer.extend_from_slice(&opad);
    outer.extend_from_slice(&inner_hash);
    sha256(&outer)
}

fn pbkdf2_hmac_sha256(password: &[u8], salt: &[u8], iterations: u32) -> [u8; 32] {
    let mut salt_block = Vec::with_capacity(salt.len() + 4);
    salt_block.extend_from_slice(salt);
    salt_block.extend_from_slice(&1u32.to_be_bytes());

    let mut u = hmac_sha256(password, &salt_block);
    let mut out = u;
    for _ in 1..iterations {
        u = hmac_sha256(password, &u);
        for i in 0..32 {
            out[i] ^= u[i];
        }
    }
    out
}

const PBKDF2_ITERATIONS: u32 = 60_000;

fn hash_password(password: &str) -> String {
    let salt_hex = random_hex(16);
    let dk = pbkdf2_hmac_sha256(password.as_bytes(), salt_hex.as_bytes(), PBKDF2_ITERATIONS);
    format!("kantan2${}${}", salt_hex, to_hex(&dk))
}

fn verify_password(password: &str, stored: &str) -> bool {
    let parts: Vec<&str> = stored.split('$').collect();
    if parts.len() != 3 {
        return false;
    }
    let salt = parts[1];
    let expected = parts[2];
    match parts[0] {
        "kantan2" => {
            let dk = pbkdf2_hmac_sha256(password.as_bytes(), salt.as_bytes(), PBKDF2_ITERATIONS);
            let actual = to_hex(&dk);
            constant_time_eq(actual.as_bytes(), expected.as_bytes())
        }
        // Dukungan kompatibilitas mundur untuk hash lama (kantan$...)
        "kantan" => {
            let actual = to_hex(&sha256(format!("{}:{}", salt, password).as_bytes()));
            constant_time_eq(actual.as_bytes(), expected.as_bytes())
        }
        _ => false,
    }
}

fn to_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push_str(&format!("{:02x}", b));
    }
    out
}

/// Implementasi SHA-256 murni Rust (0 dependensi eksternal)
fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];

    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];

    let bit_len = (data.len() as u64) * 8;
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = [0u8; 32];
    for (i, val) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&val.to_be_bytes());
    }
    out
}
