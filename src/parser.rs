use crate::ast::{BinOp, Expr, Stmt, UnaryOp};
use crate::token::{Token, TokenKind};

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Self { tokens, pos: 0 }
    }

    pub fn parse(&mut self) -> Result<Vec<Stmt>, String> {
        let mut stmts = Vec::new();
        self.skip_separators();

        while !self.is_eof() {
            stmts.push(self.parse_stmt()?);
            self.skip_separators();
        }

        Ok(stmts)
    }

    fn parse_stmt(&mut self) -> Result<Stmt, String> {
        match self.peek_kind() {
            TokenKind::Mun => self.parse_if(),
            TokenKind::Salaman => self.parse_while(),
            TokenKind::Ulang => self.parse_for(),
            TokenKind::Gawi => self.parse_fn(),
            TokenKind::Bulik => self.parse_return(),
            TokenKind::Ambil => {
                self.advance();
                let path = if self.peek_kind() == &TokenKind::LParen {
                    self.advance();
                    let p = self.parse_expr()?;
                    self.expect(&TokenKind::RParen, "Harus ada ')' penutup di perintah 'ambil'")?;
                    p
                } else {
                    self.parse_expr()?
                };
                self.expect_stmt_end()?;
                Ok(Stmt::Include(path))
            }
            TokenKind::Ampih => {
                self.advance();
                self.expect_stmt_end()?;
                Ok(Stmt::Break)
            }
            TokenKind::Tarus => {
                self.advance();
                self.expect_stmt_end()?;
                Ok(Stmt::Continue)
            }
            TokenKind::Tatap => {
                self.advance();
                let name = self.expect_ident("Nama konstanta diharapkan setelah 'tatap'")?;
                self.expect(&TokenKind::Eq, "Harus ada '=' setelah nama konstanta")?;
                let value = self.parse_expr()?;
                self.expect_stmt_end()?;
                Ok(Stmt::Assign {
                    name,
                    value,
                    is_const: true,
                })
            }
            TokenKind::Ident(_) => {
                if self.peek_next_kind() == &TokenKind::Eq {
                    let name = self.expect_ident("Nama variabel diharapkan")?;
                    self.advance(); // lewati '='
                    let value = self.parse_expr()?;
                    self.expect_stmt_end()?;
                    Ok(Stmt::Assign {
                        name,
                        value,
                        is_const: false,
                    })
                } else {
                    let expr = self.parse_expr()?;
                    self.expect_stmt_end()?;
                    Ok(Stmt::Expr(expr))
                }
            }
            _ => {
                let expr = self.parse_expr()?;
                self.expect_stmt_end()?;
                Ok(Stmt::Expr(expr))
            }
        }
    }

    fn parse_block(&mut self, owner: &str) -> Result<Vec<Stmt>, String> {
        self.skip_newlines();
        self.expect(
            &TokenKind::LBrace,
            &format!("Harus ada '{{' pembuka blok '{}'", owner),
        )?;
        self.skip_separators();

        let mut stmts = Vec::new();
        while !self.is_eof() && self.peek_kind() != &TokenKind::RBrace {
            stmts.push(self.parse_stmt()?);
            self.skip_separators();
        }

        self.expect(
            &TokenKind::RBrace,
            &format!("Blok '{}' harus ditutup dengan '}}'", owner),
        )?;
        Ok(stmts)
    }

    fn parse_if(&mut self) -> Result<Stmt, String> {
        self.advance(); // lewati 'mun'
        let cond = self.parse_expr()?;
        let then_body = self.parse_block("mun")?;

        let mut elifs = Vec::new();
        loop {
            self.skip_newlines();
            if self.peek_kind() == &TokenKind::Munlain {
                self.advance();
                let elif_cond = self.parse_expr()?;
                let elif_body = self.parse_block("munlain")?;
                elifs.push((elif_cond, elif_body));
            } else {
                break;
            }
        }

        self.skip_newlines();
        let else_body = if self.peek_kind() == &TokenKind::Lain {
            self.advance();
            Some(self.parse_block("lain")?)
        } else {
            None
        };

        Ok(Stmt::If {
            cond,
            then_body,
            elifs,
            else_body,
        })
    }

    fn parse_while(&mut self) -> Result<Stmt, String> {
        self.advance(); // lewati 'salaman'
        let cond = self.parse_expr()?;
        let body = self.parse_block("salaman")?;
        Ok(Stmt::While { cond, body })
    }

    fn parse_for(&mut self) -> Result<Stmt, String> {
        self.advance(); // lewati 'ulang'
        let has_paren = if self.peek_kind() == &TokenKind::LParen {
            self.advance();
            true
        } else {
            false
        };

        let var = self.expect_ident("Nama variabel loop diharapkan setelah 'ulang'")?;
        self.expect(&TokenKind::Di, "Harus ada 'di' setelah variabel 'ulang'")?;
        let iter = self.parse_expr()?;

        if has_paren {
            self.expect(&TokenKind::RParen, "Harus ada ')' penutup di perintah 'ulang'")?;
        }

        let body = self.parse_block("ulang")?;
        Ok(Stmt::ForIn { var, iter, body })
    }

    fn parse_fn(&mut self) -> Result<Stmt, String> {
        self.advance(); // lewati 'gawi'
        let name = self.expect_ident("Nama fungsi diharapkan setelah 'gawi'")?;
        self.expect(&TokenKind::LParen, "Harus ada '(' setelah nama fungsi")?;

        let mut params = Vec::new();
        if self.peek_kind() != &TokenKind::RParen {
            loop {
                params.push(self.expect_ident("Nama parameter diharapkan")?);
                if self.peek_kind() == &TokenKind::Comma {
                    self.advance();
                } else {
                    break;
                }
            }
        }

        self.expect(&TokenKind::RParen, "Harus ada ')' penutup parameter fungsi")?;
        let body = self.parse_block("gawi")?;

        Ok(Stmt::FnDef { name, params, body })
    }

    fn parse_return(&mut self) -> Result<Stmt, String> {
        self.advance(); // lewati 'bulik'
        if matches!(
            self.peek_kind(),
            TokenKind::Newline | TokenKind::Semicolon | TokenKind::Eof | TokenKind::RBrace
        ) {
            self.expect_stmt_end()?;
            Ok(Stmt::Return(None))
        } else {
            let expr = self.parse_expr()?;
            self.expect_stmt_end()?;
            Ok(Stmt::Return(Some(expr)))
        }
    }

    // === Ekspresi (urutan prioritas operator) ===

    fn parse_expr(&mut self) -> Result<Expr, String> {
        self.parse_or()
    }

    fn parse_or(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_and()?;
        while self.peek_kind() == &TokenKind::Atawa {
            self.advance();
            let right = self.parse_and()?;
            left = Expr::Binary {
                op: BinOp::Or,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_and(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_equality()?;
        while self.peek_kind() == &TokenKind::Wan {
            self.advance();
            let right = self.parse_equality()?;
            left = Expr::Binary {
                op: BinOp::And,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_equality(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_comparison()?;
        loop {
            let op = match self.peek_kind() {
                TokenKind::EqEq => BinOp::Eq,
                TokenKind::BangEq => BinOp::Neq,
                _ => break,
            };
            self.advance();
            let right = self.parse_comparison()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_comparison(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_range()?;
        loop {
            let op = match self.peek_kind() {
                TokenKind::Lt => BinOp::Lt,
                TokenKind::LtEq => BinOp::LtEq,
                TokenKind::Gt => BinOp::Gt,
                TokenKind::GtEq => BinOp::GtEq,
                _ => break,
            };
            self.advance();
            let right = self.parse_range()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_range(&mut self) -> Result<Expr, String> {
        let left = self.parse_term()?;
        if self.peek_kind() == &TokenKind::DotDot {
            self.advance();
            let right = self.parse_term()?;
            return Ok(Expr::Range {
                start: Box::new(left),
                end: Box::new(right),
            });
        }
        Ok(left)
    }

    fn parse_term(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_factor()?;
        loop {
            let op = match self.peek_kind() {
                TokenKind::Plus => BinOp::Add,
                TokenKind::Minus => BinOp::Sub,
                _ => break,
            };
            self.advance();
            let right = self.parse_factor()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_factor(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_unary()?;
        loop {
            let op = match self.peek_kind() {
                TokenKind::Star => BinOp::Mul,
                TokenKind::Slash => BinOp::Div,
                TokenKind::Percent => BinOp::Mod,
                _ => break,
            };
            self.advance();
            let right = self.parse_unary()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expr, String> {
        match self.peek_kind() {
            TokenKind::Minus => {
                self.advance();
                let expr = self.parse_unary()?;
                Ok(Expr::Unary {
                    op: UnaryOp::Neg,
                    expr: Box::new(expr),
                })
            }
            TokenKind::Kada => {
                self.advance();
                let expr = self.parse_unary()?;
                Ok(Expr::Unary {
                    op: UnaryOp::Not,
                    expr: Box::new(expr),
                })
            }
            _ => self.parse_postfix(),
        }
    }

    fn parse_postfix(&mut self) -> Result<Expr, String> {
        let mut expr = self.parse_primary()?;

        loop {
            match self.peek_kind() {
                TokenKind::LBracket => {
                    self.advance();
                    let index = self.parse_expr()?;
                    self.expect(&TokenKind::RBracket, "Harus ada ']' penutup indeks")?;
                    expr = Expr::Index {
                        target: Box::new(expr),
                        index: Box::new(index),
                    };
                }
                TokenKind::Dot => {
                    self.advance();
                    let field = self.expect_ident("Nama properti diharapkan setelah tanda titik '.'")?;
                    expr = Expr::Index {
                        target: Box::new(expr),
                        index: Box::new(Expr::Str(field)),
                    };
                }
                _ => break,
            }
        }

        Ok(expr)
    }

    fn parse_primary(&mut self) -> Result<Expr, String> {
        let tok = self.peek().clone();
        match tok.kind {
            TokenKind::Int(n) => {
                self.advance();
                Ok(Expr::Int(n))
            }
            TokenKind::Float(n) => {
                self.advance();
                Ok(Expr::Float(n))
            }
            TokenKind::Str(s) => {
                self.advance();
                Ok(Expr::Str(s))
            }
            TokenKind::Bujur => {
                self.advance();
                Ok(Expr::Bool(true))
            }
            TokenKind::Salah => {
                self.advance();
                Ok(Expr::Bool(false))
            }
            TokenKind::Puang => {
                self.advance();
                Ok(Expr::Null)
            }
            TokenKind::Ident(name) => {
                self.advance();
                if self.peek_kind() == &TokenKind::LParen {
                    self.advance();
                    self.skip_newlines();
                    let mut args = Vec::new();
                    if self.peek_kind() != &TokenKind::RParen {
                        loop {
                            args.push(self.parse_expr()?);
                            self.skip_newlines();
                            if self.peek_kind() == &TokenKind::Comma {
                                self.advance();
                                self.skip_newlines();
                                if self.peek_kind() == &TokenKind::RParen {
                                    break;
                                }
                            } else {
                                break;
                            }
                        }
                    }
                    self.expect(&TokenKind::RParen, "Harus ada ')' penutup argumen")?;
                    Ok(Expr::Call { callee: name, args })
                } else {
                    Ok(Expr::Ident(name))
                }
            }
            TokenKind::LParen => {
                self.advance();
                let expr = self.parse_expr()?;
                self.expect(&TokenKind::RParen, "Harus ada ')' penutup kurung")?;
                Ok(expr)
            }
            TokenKind::LBracket => {
                self.advance();
                self.skip_newlines();
                let mut items = Vec::new();
                if self.peek_kind() != &TokenKind::RBracket {
                    loop {
                        items.push(self.parse_expr()?);
                        self.skip_newlines();
                        if self.peek_kind() == &TokenKind::Comma {
                            self.advance();
                            self.skip_newlines();
                            if self.peek_kind() == &TokenKind::RBracket {
                                break;
                            }
                        } else {
                            break;
                        }
                    }
                }
                self.expect(&TokenKind::RBracket, "Harus ada ']' penutup daftar")?;
                Ok(Expr::List(items))
            }
            TokenKind::LBrace => {
                self.advance();
                self.skip_newlines();
                let mut entries = Vec::new();
                if self.peek_kind() != &TokenKind::RBrace {
                    loop {
                        let key = self.parse_expr()?;
                        self.expect(
                            &TokenKind::Colon,
                            "Harus ada ':' antara kunci dan nilai objek",
                        )?;
                        let val = self.parse_expr()?;
                        entries.push((key, val));
                        self.skip_newlines();
                        if self.peek_kind() == &TokenKind::Comma {
                            self.advance();
                            self.skip_newlines();
                            if self.peek_kind() == &TokenKind::RBrace {
                                break;
                            }
                        } else {
                            break;
                        }
                    }
                }
                self.expect(&TokenKind::RBrace, "Harus ada '}' penutup objek")?;
                Ok(Expr::Map(entries))
            }
            TokenKind::Lain => Err(format!(
                "[Baris {}] Kata kunci 'lain' tidak memiliki pasangan 'mun' sebelumnya.",
                tok.line
            )),
            TokenKind::Munlain => Err(format!(
                "[Baris {}] Kata kunci 'munlain' tidak memiliki pasangan 'mun' sebelumnya.",
                tok.line
            )),
            TokenKind::Tuntung => Err(format!(
                "[Baris {}] Di dalam blok kode gunakan '}}' untuk menutup blok, atau '@tuntung' di template HTML.",
                tok.line
            )),
            TokenKind::RBrace => Err(format!(
                "[Baris {}] Ditemukan '}}' atau '@tuntung' berlebih tanpa blok pembuka sebelumnya.",
                tok.line
            )),
            _ => Err(format!(
                "[Baris {}] Penulisan tidak valid di dekat token {:?}",
                tok.line, tok.kind
            )),
        }
    }

    // === Helper ===

    fn peek(&self) -> &Token {
        self.tokens
            .get(self.pos)
            .unwrap_or_else(|| self.tokens.last().unwrap())
    }

    fn peek_kind(&self) -> &TokenKind {
        &self.peek().kind
    }

    fn peek_next_kind(&self) -> &TokenKind {
        self.tokens
            .get(self.pos + 1)
            .map(|t| &t.kind)
            .unwrap_or(&TokenKind::Eof)
    }

    fn advance(&mut self) -> &Token {
        let idx = self.pos;
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
        }
        &self.tokens[idx]
    }

    fn is_eof(&self) -> bool {
        self.peek_kind() == &TokenKind::Eof
    }

    fn skip_newlines(&mut self) {
        while self.peek_kind() == &TokenKind::Newline {
            self.advance();
        }
    }

    fn skip_separators(&mut self) {
        while matches!(self.peek_kind(), TokenKind::Newline | TokenKind::Semicolon) {
            self.advance();
        }
    }

    fn expect(&mut self, expected: &TokenKind, msg: &str) -> Result<(), String> {
        if self.peek_kind() == expected {
            self.advance();
            Ok(())
        } else {
            let tok = self.peek();
            Err(format!(
                "[Baris {}] {} (ditemukan: {:?})",
                tok.line, msg, tok.kind
            ))
        }
    }

    fn expect_ident(&mut self, msg: &str) -> Result<String, String> {
        let tok = self.peek().clone();
        if let TokenKind::Ident(name) = tok.kind {
            self.advance();
            Ok(name)
        } else {
            Err(format!(
                "[Baris {}] {} (ditemukan: {:?})",
                tok.line, msg, tok.kind
            ))
        }
    }

    fn expect_stmt_end(&mut self) -> Result<(), String> {
        match self.peek_kind() {
            TokenKind::Newline | TokenKind::Semicolon => {
                self.advance();
                Ok(())
            }
            TokenKind::Eof | TokenKind::RBrace => Ok(()),
            other => Err(format!(
                "[Baris {}] Akhir baris diharapkan, tetapi ditemukan {:?}",
                self.peek().line,
                other
            )),
        }
    }
}
