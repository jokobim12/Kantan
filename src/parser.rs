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
        self.skip_newlines();

        while !self.is_eof() {
            stmts.push(self.parse_stmt()?);
            self.skip_newlines();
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
                let path = self.parse_expr()?;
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
                // Cek apakah ini assignment: `ngaran = nilai`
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

    fn parse_if(&mut self) -> Result<Stmt, String> {
        self.advance(); // lewati 'mun'
        let cond = self.parse_expr()?;
        self.expect(&TokenKind::Colon, "Harus ada ':' setelah kondisi 'mun'")?;
        self.skip_newlines();

        let then_body = self.parse_block_until(&[
            TokenKind::Munlain,
            TokenKind::Lain,
            TokenKind::Tuntung,
        ])?;

        let mut elifs = Vec::new();
        while self.peek_kind() == &TokenKind::Munlain {
            self.advance(); // lewati 'munlain'
            let elif_cond = self.parse_expr()?;
            self.expect(&TokenKind::Colon, "Harus ada ':' setelah kondisi 'munlain'")?;
            self.skip_newlines();
            let elif_body = self.parse_block_until(&[
                TokenKind::Munlain,
                TokenKind::Lain,
                TokenKind::Tuntung,
            ])?;
            elifs.push((elif_cond, elif_body));
        }

        let else_body = if self.peek_kind() == &TokenKind::Lain {
            self.advance(); // lewati 'lain'
            self.expect(&TokenKind::Colon, "Harus ada ':' setelah 'lain'")?;
            self.skip_newlines();
            Some(self.parse_block_until(&[TokenKind::Tuntung])?)
        } else {
            None
        };

        self.expect(&TokenKind::Tuntung, "Blok 'mun' harus ditutup dengan 'tuntung'")?;
        self.expect_stmt_end()?;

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
        self.expect(&TokenKind::Colon, "Harus ada ':' setelah kondisi 'salaman'")?;
        self.skip_newlines();

        let body = self.parse_block_until(&[TokenKind::Tuntung])?;
        self.expect(
            &TokenKind::Tuntung,
            "Blok 'salaman' harus ditutup dengan 'tuntung'",
        )?;
        self.expect_stmt_end()?;

        Ok(Stmt::While { cond, body })
    }

    fn parse_for(&mut self) -> Result<Stmt, String> {
        self.advance(); // lewati 'ulang'
        let var = self.expect_ident("Nama variabel loop diharapkan setelah 'ulang'")?;
        self.expect(&TokenKind::Di, "Harus ada 'di' setelah variabel 'ulang'")?;
        let iter = self.parse_expr()?;
        self.expect(&TokenKind::Colon, "Harus ada ':' setelah ekspresi 'ulang'")?;
        self.skip_newlines();

        let body = self.parse_block_until(&[TokenKind::Tuntung])?;
        self.expect(
            &TokenKind::Tuntung,
            "Blok 'ulang' harus ditutup dengan 'tuntung'",
        )?;
        self.expect_stmt_end()?;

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
        self.expect(&TokenKind::Colon, "Harus ada ':' setelah deklarasi fungsi")?;
        self.skip_newlines();

        let body = self.parse_block_until(&[TokenKind::Tuntung])?;
        self.expect(
            &TokenKind::Tuntung,
            "Blok 'gawi' harus ditutup dengan 'tuntung'",
        )?;
        self.expect_stmt_end()?;

        Ok(Stmt::FnDef { name, params, body })
    }

    fn parse_return(&mut self) -> Result<Stmt, String> {
        self.advance(); // lewati 'bulik'
        if matches!(
            self.peek_kind(),
            TokenKind::Newline | TokenKind::Eof | TokenKind::Tuntung
        ) {
            self.expect_stmt_end()?;
            Ok(Stmt::Return(None))
        } else {
            let expr = self.parse_expr()?;
            self.expect_stmt_end()?;
            Ok(Stmt::Return(Some(expr)))
        }
    }

    fn parse_block_until(&mut self, stop_tokens: &[TokenKind]) -> Result<Vec<Stmt>, String> {
        let mut stmts = Vec::new();
        self.skip_newlines();

        while !self.is_eof() && !stop_tokens.contains(self.peek_kind()) {
            stmts.push(self.parse_stmt()?);
            self.skip_newlines();
        }

        Ok(stmts)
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

        while self.peek_kind() == &TokenKind::LBracket {
            self.advance();
            let index = self.parse_expr()?;
            self.expect(&TokenKind::RBracket, "Harus ada ']' penutup indeks")?;
            expr = Expr::Index {
                target: Box::new(expr),
                index: Box::new(index),
            };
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
                "[Baris {}] Kata kunci 'lain' tidak memiliki pasangan 'mun' sebelumnya (kemungkinan lupa menulis '{{% mun ...: %}}' di atasnya).",
                tok.line
            )),
            TokenKind::Munlain => Err(format!(
                "[Baris {}] Kata kunci 'munlain' tidak memiliki pasangan 'mun' sebelumnya.",
                tok.line
            )),
            TokenKind::Tuntung => Err(format!(
                "[Baris {}] Kata kunci 'tuntung' berlebih atau tidak memiliki blok pembuka ('mun', 'ulang', 'salaman', atau 'gawi').",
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
            TokenKind::Newline => {
                self.advance();
                Ok(())
            }
            TokenKind::Eof | TokenKind::Tuntung | TokenKind::Lain | TokenKind::Munlain => Ok(()),
            other => Err(format!(
                "[Baris {}] Akhir baris diharapkan, tetapi ditemukan {:?}",
                self.peek().line,
                other
            )),
        }
    }
}
