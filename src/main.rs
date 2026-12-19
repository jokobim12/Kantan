mod ast;
mod db;
mod diag;
mod eval;
mod kits;
mod lexer;
mod parser;
mod scaffold;
mod server;
mod template;
mod token;

use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::process;

use eval::{Interpreter, Value};
use lexer::Lexer;
use parser::Parser;

const VERSION: &str = "1.0.0";

fn main() {
    let args: Vec<String> = env::args().collect();

    if args.len() == 1 {
        run_repl();
        return;
    }

    match args[1].as_str() {
        "--versi" | "-v" | "--version" => {
            println!("Kantan v{}", VERSION);
        }
        "--bantuan" | "-h" | "--help" => {
            print_help();
        }
        "pasang-editor" => {
            if let Err(err) = scaffold::install_editor_extension() {
                eprintln!("Error: {}", err);
                process::exit(1);
            }
        }
        "baru" => {
            let name = match args.get(2) {
                Some(n) => n,
                None => {
                    eprintln!("Cara pakai: kantan baru <nama_proyek>");
                    process::exit(1);
                }
            };
            if let Err(err) = scaffold::create_project(name) {
                eprintln!("Error: {}", err);
                process::exit(1);
            }
        }
        "pasang" => {
            let kit = match args.get(2) {
                Some(k) => k.as_str(),
                None => {
                    eprintln!("Cara pakai: kantan pasang <auth|admin|crud> [nama]");
                    eprintln!("Contoh    : kantan pasang admin");
                    eprintln!("Contoh    : kantan pasang crud products");
                    process::exit(1);
                }
            };
            let arg = args.get(3).map(|s| s.as_str());
            if let Err(err) = kits::install_kit(kit, arg) {
                eprintln!("Error: {}", err);
                process::exit(1);
            }
        }
        "migrasi" => {
            if let Err(err) = scaffold::run_migrations() {
                eprintln!("Error: {}", err);
                process::exit(1);
            }
        }
        "bikin" => {
            let kind = args.get(2).map(|s| s.as_str());
            let name = args.get(3).map(|s| s.as_str());
            match (kind, name) {
                (Some(k), Some(n)) => {
                    if let Err(err) = scaffold::make_item(k, n) {
                        eprintln!("Error: {}", err);
                        process::exit(1);
                    }
                }
                _ => {
                    eprintln!("Cara pakai: kantan bikin <halaman|komponen|model|api|migrasi> <nama>");
                    eprintln!("Contoh    : kantan bikin migrasi produk");
                    process::exit(1);
                }
            }
        }
        "jalan" => {
            let default_dir = if Path::new("routes/web.tn").is_file()
                || Path::new("views/pages").is_dir()
            {
                "."
            } else {
                "."
            };
            let folder = args.get(2).map(|s| s.as_str()).unwrap_or(default_dir);
            let port: Option<u16> = args.get(3).and_then(|s| s.parse().ok());

            if let Err(err) = server::start_server(folder, port) {
                eprintln!("Error: {}", err);
                process::exit(1);
            }
        }
        "render" => {
            let path = match args.get(2) {
                Some(p) => p,
                None => {
                    eprintln!("Cara pakai: kantan render <file.viu.tn>");
                    process::exit(1);
                }
            };
            render_file(path);
        }
        path => {
            run_file(path);
        }
    }
}

fn run_file(path: &str) {
    let source = match fs::read_to_string(path) {
        Ok(content) => content,
        Err(err) => {
            eprintln!("Gagal membaca file '{}': {}", path, err);
            process::exit(1);
        }
    };

    let mut interpreter = Interpreter::new();
    let dir = Path::new(path)
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    interpreter.set_context(dir.to_path_buf(), None, false);
    interpreter.set_env(scaffold::load_dotenv(Path::new(".")));

    if let Err(err) = execute(&source, &mut interpreter) {
        eprintln!("{}", diag::format_error(path, &source, &err, None));
        process::exit(1);
    }
}

fn render_file(path: &str) {
    let source = match fs::read_to_string(path) {
        Ok(content) => content,
        Err(err) => {
            eprintln!("Gagal membaca file '{}': {}", path, err);
            process::exit(1);
        }
    };

    let mut interpreter = Interpreter::new();
    let dir = Path::new(path)
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    interpreter.set_context(dir.to_path_buf(), None, true);
    interpreter.set_env(scaffold::load_dotenv(Path::new(".")));

    match template::render_template(path, &source, &mut interpreter) {
        Ok(html) => print!("{}", html),
        Err(err) => {
            eprintln!("{}", err);
            process::exit(1);
        }
    }
}

fn run_repl() {
    println!(
        "Kantan v{} - Mode Interaktif (ketik 'kaluar' untuk berhenti)",
        VERSION
    );
    let mut interpreter = Interpreter::new();
    let stdin = io::stdin();

    loop {
        print!("kantan> ");
        let _ = io::stdout().flush();

        let mut line = String::new();
        if stdin.read_line(&mut line).is_err() {
            break;
        }

        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed == "kaluar" || trimmed == "exit" {
            break;
        }

        match execute(trimmed, &mut interpreter) {
            Ok(Value::Null) => {}
            Ok(val) => println!("{}", val),
            Err(err) => eprintln!("Error: {}", err),
        }
    }
}

fn execute(source: &str, interpreter: &mut Interpreter) -> Result<Value, String> {
    let mut lexer = Lexer::new(source);
    let tokens = lexer.tokenize()?;
    let mut parser = Parser::new(tokens);
    let stmts = parser.parse()?;
    interpreter.eval_program(&stmts)
}

fn print_help() {
    println!("Kantan v{} - Bahasa & Framework Full-Stack Ringan Berbahasa Banjar", VERSION);
    println!();
    println!("Cara pakai:");
    println!("  kantan baru <nama>                      Buat proyek web full-stack baru");
    println!("  kantan pasang <auth|admin|crud> [nama]  Pasang template siap pakai (Auth, Admin, & CRUD)");
    println!("  kantan bikin page <nama>                Generate halaman di views/pages/<nama>.viu.tn");
    println!("  kantan bikin component <nama>           Generate komponen di views/components/<nama>.viu.tn");
    println!("  kantan bikin model <nama>               Generate model di app/models/<nama>.tn");
    println!("  kantan bikin api <nama>                 Generate REST API di app/api/<nama>.tn");
    println!("  kantan bikin migration <nama>           Generate migrasi di database/migrations/");
    println!("  kantan migrasi                          Buat database & jalankan migrasi MySQL dari .env");
    println!("  kantan pasang-editor                    Pasang warna syntax, logo KANTAN & error checker ke VS Code");
    println!("  kantan jalan [folder] [port]            Nyalakan Web Server bawaan");
    println!("  kantan <file.tn>                        Jalankan script Kantan di terminal");
    println!("  kantan render <file.viu.tn>             Render template HTML Viu ke terminal");
    println!("  kantan                                  Buka mode interaktif (REPL)");
    println!("  kantan --versi                          Tampilkan versi Kantan");
}
