#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    // Literal
    Int(i64),
    Float(f64),
    Str(String),
    Ident(String),

    // Kata kunci Banjar
    Mun,     // if
    Munlain, // elif
    Lain,    // else
    Ulang,   // for
    Di,      // in
    Salaman, // while
    Ampih,   // break
    Tarus,   // continue
    Gawi,    // def / fn
    Bulik,   // return
    Tuntung, // end
    Bujur,   // true
    Salah,   // false
    Puang,   // null / None
    Wan,     // and
    Atawa,   // or
    Kada,    // not
    Tatap,   // const
    Ambil,   // include / import

    // Operator
    Plus,     // +
    Minus,    // -
    Star,     // *
    Slash,    // /
    Percent,  // %
    Eq,       // =
    EqEq,     // ==
    BangEq,   // !=
    Lt,       // <
    LtEq,     // <=
    Gt,       // >
    GtEq,     // >=
    Dot,      // .
    DotDot,   // ..

    // Simbol
    Colon,     // :
    Semicolon, // ;
    Comma,     // ,
    LParen,   // (
    RParen,   // )
    LBracket, // [
    RBracket, // ]
    LBrace,   // {
    RBrace,   // }

    Newline,
    Eof,
}

#[derive(Debug, Clone)]
pub struct Token {
    pub kind: TokenKind,
    pub line: usize,
}

impl Token {
    pub fn new(kind: TokenKind, line: usize) -> Self {
        Self { kind, line }
    }
}
