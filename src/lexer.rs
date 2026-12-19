use crate::token::{Token, TokenKind};

pub struct Lexer {
    chars: Vec<char>,
    pos: usize,
    line: usize,
}

impl Lexer {
    pub fn new(input: &str) -> Self {
        Self {
            chars: input.chars().collect(),
            pos: 0,
            line: 1,
        }
    }

    pub fn tokenize(&mut self) -> Result<Vec<Token>, String> {
        let mut tokens = Vec::new();

        while let Some(ch) = self.peek() {
            match ch {
                ' ' | '\t' | '\r' => {
                    self.advance();
                }
                '#' => {
                    // Komentar satu baris ala Python
                    while let Some(c) = self.peek() {
                        if c == '\n' {
                            break;
                        }
                        self.advance();
                    }
                }
                '\n' => {
                    tokens.push(Token::new(TokenKind::Newline, self.line));
                    self.line += 1;
                    self.advance();
                }
                '+' => {
                    tokens.push(Token::new(TokenKind::Plus, self.line));
                    self.advance();
                }
                '-' => {
                    tokens.push(Token::new(TokenKind::Minus, self.line));
                    self.advance();
                }
                '*' => {
                    tokens.push(Token::new(TokenKind::Star, self.line));
                    self.advance();
                }
                '/' => {
                    if self.peek_next() == Some('/') {
                        // Komentar satu baris ala PHP/JS: // ...
                        while let Some(c) = self.peek() {
                            if c == '\n' {
                                break;
                            }
                            self.advance();
                        }
                    } else {
                        tokens.push(Token::new(TokenKind::Slash, self.line));
                        self.advance();
                    }
                }
                '%' => {
                    tokens.push(Token::new(TokenKind::Percent, self.line));
                    self.advance();
                }
                ':' => {
                    tokens.push(Token::new(TokenKind::Colon, self.line));
                    self.advance();
                }
                ';' => {
                    tokens.push(Token::new(TokenKind::Semicolon, self.line));
                    self.advance();
                }
                ',' => {
                    tokens.push(Token::new(TokenKind::Comma, self.line));
                    self.advance();
                }
                '(' => {
                    tokens.push(Token::new(TokenKind::LParen, self.line));
                    self.advance();
                }
                ')' => {
                    tokens.push(Token::new(TokenKind::RParen, self.line));
                    self.advance();
                }
                '[' => {
                    tokens.push(Token::new(TokenKind::LBracket, self.line));
                    self.advance();
                }
                ']' => {
                    tokens.push(Token::new(TokenKind::RBracket, self.line));
                    self.advance();
                }
                '{' => {
                    tokens.push(Token::new(TokenKind::LBrace, self.line));
                    self.advance();
                }
                '}' => {
                    tokens.push(Token::new(TokenKind::RBrace, self.line));
                    self.advance();
                }
                '=' => {
                    self.advance();
                    if self.peek() == Some('=') {
                        self.advance();
                        tokens.push(Token::new(TokenKind::EqEq, self.line));
                    } else {
                        tokens.push(Token::new(TokenKind::Eq, self.line));
                    }
                }
                '!' => {
                    self.advance();
                    if self.peek() == Some('=') {
                        self.advance();
                        tokens.push(Token::new(TokenKind::BangEq, self.line));
                    } else {
                        return Err(format!(
                            "[Baris {}] Karakter '!' tidak dikenal. Gunakan 'kada' untuk negasi atau '!=' untuk tidak sama dengan.",
                            self.line
                        ));
                    }
                }
                '<' => {
                    self.advance();
                    if self.peek() == Some('=') {
                        self.advance();
                        tokens.push(Token::new(TokenKind::LtEq, self.line));
                    } else {
                        tokens.push(Token::new(TokenKind::Lt, self.line));
                    }
                }
                '>' => {
                    self.advance();
                    if self.peek() == Some('=') {
                        self.advance();
                        tokens.push(Token::new(TokenKind::GtEq, self.line));
                    } else {
                        tokens.push(Token::new(TokenKind::Gt, self.line));
                    }
                }
                '.' => {
                    self.advance();
                    if self.peek() == Some('.') {
                        self.advance();
                        tokens.push(Token::new(TokenKind::DotDot, self.line));
                    } else {
                        tokens.push(Token::new(TokenKind::Dot, self.line));
                    }
                }
                '"' | '\'' => {
                    let s = self.read_string(ch)?;
                    tokens.push(Token::new(TokenKind::Str(s), self.line));
                }
                c if c.is_ascii_digit() => {
                    let tok = self.read_number()?;
                    tokens.push(tok);
                }
                c if c.is_alphabetic() || c == '_' => {
                    let tok = self.read_ident();
                    tokens.push(tok);
                }
                other => {
                    return Err(format!(
                        "[Baris {}] Karakter tidak dikenal: '{}'",
                        self.line, other
                    ));
                }
            }
        }

        tokens.push(Token::new(TokenKind::Eof, self.line));
        Ok(tokens)
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn peek_next(&self) -> Option<char> {
        self.chars.get(self.pos + 1).copied()
    }

    fn advance(&mut self) -> Option<char> {
        let ch = self.chars.get(self.pos).copied();
        if ch.is_some() {
            self.pos += 1;
        }
        ch
    }

    fn read_string(&mut self, quote: char) -> Result<String, String> {
        let start_line = self.line;
        self.advance(); // lewati tanda kutip pembuka
        let mut out = String::new();

        while let Some(ch) = self.advance() {
            if ch == quote {
                return Ok(out);
            }
            if ch == '\n' {
                self.line += 1;
            }
            if ch == '\\' {
                match self.advance() {
                    Some('n') => out.push('\n'),
                    Some('t') => out.push('\t'),
                    Some('r') => out.push('\r'),
                    Some('\\') => out.push('\\'),
                    Some('"') => out.push('"'),
                    Some('\'') => out.push('\''),
                    Some(c) => out.push(c),
                    None => {
                        return Err(format!(
                            "[Baris {}] Teks (string) tidak ditutup dengan tanda kutip.",
                            start_line
                        ));
                    }
                }
            } else {
                out.push(ch);
            }
        }

        Err(format!(
            "[Baris {}] Teks (string) tidak ditutup dengan tanda kutip.",
            start_line
        ))
    }

    fn read_number(&mut self) -> Result<Token, String> {
        let line = self.line;
        let mut raw = String::new();
        let mut is_float = false;

        while let Some(ch) = self.peek() {
            if ch.is_ascii_digit() {
                raw.push(ch);
                self.advance();
            } else if ch == '.' && !is_float {
                // Jangan makan '..' (range operator)
                if self.peek_next() == Some('.') {
                    break;
                }
                if self.peek_next().map_or(false, |c| c.is_ascii_digit()) {
                    is_float = true;
                    raw.push(ch);
                    self.advance();
                } else {
                    break;
                }
            } else {
                break;
            }
        }

        if is_float {
            raw.parse::<f64>()
                .map(|n| Token::new(TokenKind::Float(n), line))
                .map_err(|_| format!("[Baris {}] Angka desimal tidak valid: {}", line, raw))
        } else {
            raw.parse::<i64>()
                .map(|n| Token::new(TokenKind::Int(n), line))
                .map_err(|_| format!("[Baris {}] Angka tidak valid: {}", line, raw))
        }
    }

    fn read_ident(&mut self) -> Token {
        let line = self.line;
        let mut text = String::new();

        while let Some(ch) = self.peek() {
            if ch.is_alphanumeric() || ch == '_' {
                text.push(ch);
                self.advance();
            } else {
                break;
            }
        }

        let kind = match text.as_str() {
            "mun" => TokenKind::Mun,
            "munlain" => TokenKind::Munlain,
            "lain" => TokenKind::Lain,
            "ulang" => TokenKind::Ulang,
            "di" => TokenKind::Di,
            "salaman" => TokenKind::Salaman,
            "ampih" => TokenKind::Ampih,
            "tarus" => TokenKind::Tarus,
            "gawi" => TokenKind::Gawi,
            "bulik" => TokenKind::Bulik,
            "tuntung" => TokenKind::Tuntung,
            "bujur" => TokenKind::Bujur,
            "salah" => TokenKind::Salah,
            "puang" => TokenKind::Puang,
            "wan" => TokenKind::Wan,
            "atawa" => TokenKind::Atawa,
            "kada" => TokenKind::Kada,
            "tatap" => TokenKind::Tatap,
            "ambil" => TokenKind::Ambil,
            _ => TokenKind::Ident(text),
        };

        Token::new(kind, line)
    }
}
