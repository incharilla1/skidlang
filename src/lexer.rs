use std::{collections::HashMap, fmt};

use crate::error::{Fault, Result};

#[derive(Clone, Copy, PartialEq)]
pub enum Token {
    Name(usize),
    Int(i64),
    Str,
    Import,
    Skid,
    Original,
    Skidable,
    Pasted,
    If,
    Else,
    While,
    True,
    False,
    Leak,
    IsSkidable,
    IsPasted,
    Credits,
    Source,
    Equal,
    Less,
    Greater,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Assign,
    Semicolon,
    LeftParen,
    RightParen,
    // index of the matching brace
    LeftBrace(usize),
    RightBrace,
    End,
}

const WORDS: &[(&str, Token)] = &[
    ("import", Token::Import),
    ("skid", Token::Skid),
    ("original", Token::Original),
    ("skidable", Token::Skidable),
    ("pasted", Token::Pasted),
    ("if", Token::If),
    ("else", Token::Else),
    ("while", Token::While),
    ("true", Token::True),
    ("false", Token::False),
    ("leak", Token::Leak),
    ("isskidable", Token::IsSkidable),
    ("ispasted", Token::IsPasted),
    ("credits", Token::Credits),
    ("source", Token::Source),
];

// longest first
const SYMBOLS: &[(&str, Token)] = &[
    ("==", Token::Equal),
    ("<", Token::Less),
    (">", Token::Greater),
    ("+", Token::Plus),
    ("-", Token::Minus),
    ("*", Token::Star),
    ("/", Token::Slash),
    ("%", Token::Percent),
    ("=", Token::Assign),
    (";", Token::Semicolon),
    ("(", Token::LeftParen),
    (")", Token::RightParen),
    ("{", Token::LeftBrace(0)),
    ("}", Token::RightBrace),
];

impl Token {
    pub fn is_stdlib(self) -> bool {
        matches!(
            self,
            Self::Leak | Self::IsSkidable | Self::IsPasted | Self::Credits | Self::Source
        )
    }
}

impl fmt::Display for Token {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match WORDS.iter().chain(SYMBOLS).find(|(_, token)| token == self) {
            Some((text, _)) => write!(f, "`{text}`"),
            None => write!(f, "end of file"),
        }
    }
}

pub struct Span<'a> {
    pub line: usize,
    pub text: &'a str,
}

pub struct Tokens<'a> {
    pub list: Vec<Token>,
    pub spans: Vec<Span<'a>>,
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

pub fn lex(source: &str) -> Result<Tokens<'_>> {
    let mut list = Vec::new();
    let mut spans: Vec<Span> = Vec::new();
    let mut open = Vec::new();
    let mut ids = HashMap::new();
    let mut line = 1;
    let mut rest = source;
    while let Some(c) = rest.chars().next() {
        if c.is_whitespace() {
            if c == '\n' {
                line += 1;
            }
            rest = &rest[c.len_utf8()..];
            continue;
        }
        if rest.starts_with("//") {
            rest = &rest[rest.find('\n').unwrap_or(rest.len())..];
            continue;
        }
        let (token, len) = if c == '"' {
            match rest[1..].split_once('"') {
                Some((text, _)) if !text.contains('\n') => (Token::Str, text.len() + 2),
                _ => return Err(Fault::UnclosedString.at(line)),
            }
        } else if is_word(c) {
            let word = &rest[..rest.find(|c| !is_word(c)).unwrap_or(rest.len())];
            let token = if c.is_ascii_digit() {
                if let Some(c) = word.chars().find(|c| !c.is_ascii_digit()) {
                    return Err(Fault::UnknownChar(c).at(line));
                }
                Token::Int(word.parse().map_err(|_| Fault::Overflow.at(line))?)
            } else if let Some((_, token)) = WORDS.iter().find(|(text, _)| *text == word) {
                *token
            } else {
                let next = ids.len();
                Token::Name(*ids.entry(word).or_insert(next))
            };
            (token, word.len())
        } else {
            match SYMBOLS.iter().find(|(text, _)| rest.starts_with(text)) {
                Some((text, token)) => (*token, text.len()),
                None => return Err(Fault::UnknownChar(c).at(line)),
            }
        };
        if token == Token::LeftBrace(0) {
            open.push(list.len());
        } else if token == Token::RightBrace
            && let Some(start) = open.pop()
        {
            list[start] = Token::LeftBrace(list.len());
        }
        let text;
        (text, rest) = rest.split_at(len);
        list.push(token);
        spans.push(Span { line, text });
    }
    let line = spans.last().map_or(line, |span| span.line);
    let text = "end of file";
    if !open.is_empty() {
        return Err(Fault::Expected(Token::RightBrace.to_string(), text.to_string()).at(line));
    }
    list.push(Token::End);
    spans.push(Span { line, text });
    Ok(Tokens { list, spans })
}
