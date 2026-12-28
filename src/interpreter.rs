use std::{
    borrow::Cow,
    fmt,
    io::{self, StdoutLock, Write},
};

use crate::{
    error::{Error, Fault, Result},
    lexer::{Token, Tokens},
};

const MAX_DEPTH: usize = 64;
const MAX_STRING: usize = 1 << 20;

#[derive(Clone, PartialEq)]
enum Value<'a> {
    Int(i64),
    Str(Cow<'a, str>),
    Bool(bool),
}

impl fmt::Display for Value<'_> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Int(n) => write!(f, "{n}"),
            Self::Str(s) => write!(f, "{s}"),
            Self::Bool(b) => write!(f, "{b}"),
        }
    }
}

impl Value<'_> {
    fn truthy(&self) -> bool {
        match self {
            Self::Int(n) => *n != 0,
            Self::Str(s) => !s.is_empty(),
            Self::Bool(b) => *b,
        }
    }

    fn kind(&self) -> &'static str {
        match self {
            Self::Int(_) => "an int",
            Self::Str(_) => "a string",
            Self::Bool(_) => "a bool",
        }
    }
}

#[derive(Clone, Copy)]
enum Origin<'a> {
    Original,
    Skidable,
    Pasted(&'a str),
}

struct Var<'a> {
    id: usize,
    value: Value<'a>,
    origin: Origin<'a>,
}

#[derive(Clone, Copy)]
struct Name {
    id: usize,
    pos: usize,
}

struct Interpreter<'a> {
    tokens: Tokens<'a>,
    pos: usize,
    depth: usize,
    vars: Vec<Var<'a>>,
    source: &'a str,
    out: StdoutLock<'static>,
}

pub fn run<'a>(tokens: Tokens<'a>, source: &'a str) -> Result<()> {
    if !tokens
        .list
        .windows(2)
        .any(|pair| pair == [Token::Skid, Token::LeftParen])
    {
        return Err(Error::NoSkid.into());
    }
    let source = source.strip_suffix('\n').unwrap_or(source);
    let mut skid = Interpreter {
        tokens,
        pos: 0,
        depth: 0,
        vars: Vec::new(),
        source: source.strip_suffix('\r').unwrap_or(source),
        out: io::stdout().lock(),
    };
    if skid.eat(Token::Import) {
        skid.expect(Token::Skid)?;
        skid.expect(Token::Semicolon)?;
    } else if let Some(pos) = skid.tokens.list.iter().position(|token| token.is_stdlib()) {
        return Err(skid.error(pos, Fault::NotImported(skid.text(pos).into())));
    }
    skid.expect(Token::Skid)?;
    skid.expect(Token::LeftParen)?;
    skid.expect(Token::RightParen)?;
    skid.block()?;
    skid.expect(Token::End)
}

fn level(token: Token) -> u8 {
    match token {
        Token::Equal | Token::Less | Token::Greater => 1,
        Token::Plus | Token::Minus => 2,
        Token::Star | Token::Slash | Token::Percent => 3,
        _ => 0,
    }
}

impl<'a> Interpreter<'a> {
    fn text(&self, pos: usize) -> &'a str {
        self.tokens.spans[pos].text
    }

    fn error(&self, pos: usize, fault: Fault) -> Box<Error> {
        fault.at(self.tokens.spans[pos].line)
    }

    fn unexpected(&self, wanted: &str) -> Box<Error> {
        let pos = self.pos - 1;
        let got = match self.tokens.list[pos] {
            Token::End => Token::End.to_string(),
            _ => format!("`{}`", self.text(pos)),
        };
        self.error(pos, Fault::Expected(wanted.into(), got))
    }

    fn peek(&self) -> Token {
        self.tokens.list[self.pos]
    }

    fn next(&mut self) -> Token {
        let token = self.peek();
        self.pos += 1;
        token
    }

    fn eat(&mut self, token: Token) -> bool {
        let found = self.peek() == token;
        if found {
            self.pos += 1;
        }
        found
    }

    fn expect(&mut self, token: Token) -> Result<()> {
        if self.next() == token {
            Ok(())
        } else {
            Err(self.unexpected(&token.to_string()))
        }
    }

    fn name(&mut self) -> Result<Name> {
        let pos = self.pos;
        match self.next() {
            Token::Name(id) => Ok(Name { id, pos }),
            _ => Err(self.unexpected("a variable name")),
        }
    }

    fn var(&mut self, name: Name) -> Result<&mut Var<'a>> {
        match self.vars.iter().position(|var| var.id == name.id) {
            Some(i) => Ok(&mut self.vars[i]),
            None => Err(self.error(name.pos, Fault::Undefined(self.text(name.pos).into()))),
        }
    }

    fn declare(&mut self, name: Name, value: Value<'a>, origin: Origin<'a>) -> Result<()> {
        let Name { id, pos } = name;
        if self.vars.iter().any(|var| var.id == id) {
            return Err(self.error(pos, Fault::Taken(self.text(pos).into())));
        }
        self.vars.push(Var { id, value, origin });
        Ok(())
    }

    fn nested<T>(&mut self, run: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        if self.depth == MAX_DEPTH {
            return Err(self.error(self.pos, Fault::TooDeep));
        }
        self.depth += 1;
        let result = run(self)?;
        self.depth -= 1;
        Ok(result)
    }

    fn left_brace(&mut self) -> Result<usize> {
        match self.next() {
            Token::LeftBrace(end) => Ok(end),
            _ => Err(self.unexpected("`{`")),
        }
    }

    fn block(&mut self) -> Result<()> {
        self.left_brace()?;
        let outer = self.vars.len();
        while !self.eat(Token::RightBrace) {
            self.nested(Self::stmt)?;
        }
        self.vars.truncate(outer);
        Ok(())
    }

    fn skip_block(&mut self) -> Result<()> {
        self.pos = self.left_brace()? + 1;
        Ok(())
    }

    fn stmt(&mut self) -> Result<()> {
        let pos = self.pos;
        match self.next() {
            Token::Original => {
                let name = self.name()?;
                let value = self.assigned()?;
                self.declare(name, value, Origin::Original)
            }
            Token::Skidable => {
                let name = self.name()?;
                let value = self.assigned()?;
                self.declare(name, value, Origin::Skidable)
            }
            Token::Pasted => {
                let name = self.name()?;
                self.expect(Token::Assign)?;
                let from = self.name()?;
                self.expect(Token::Semicolon)?;
                let text = self.text(from.pos);
                let var = self.var(from)?;
                if matches!(var.origin, Origin::Original) {
                    return Err(self.error(from.pos, Fault::NotSkidable(text.into())));
                }
                let value = var.value.clone();
                self.declare(name, value, Origin::Pasted(text))
            }
            Token::Name(id) => {
                let value = self.assigned()?;
                let var = self.var(Name { id, pos })?;
                var.value = value;
                if matches!(var.origin, Origin::Pasted(_)) {
                    var.origin = Origin::Skidable;
                }
                Ok(())
            }
            Token::If => self.branches(),
            Token::While => {
                while self.expr(0)?.truthy() {
                    self.block()?;
                    self.pos = pos + 1;
                }
                self.skip_block()
            }
            Token::Leak => {
                self.expect(Token::LeftParen)?;
                let value = self.expr(0)?;
                self.expect(Token::RightParen)?;
                self.expect(Token::Semicolon)?;
                Ok(writeln!(self.out, "{value}").map_err(Error::Write)?)
            }
            _ => Err(self.unexpected("a statement")),
        }
    }

    fn assigned(&mut self) -> Result<Value<'a>> {
        self.expect(Token::Assign)?;
        let value = self.expr(0)?;
        self.expect(Token::Semicolon)?;
        Ok(value)
    }

    fn branches(&mut self) -> Result<()> {
        while !self.expr(0)?.truthy() {
            self.skip_block()?;
            if !self.eat(Token::Else) {
                return Ok(());
            }
            if !self.eat(Token::If) {
                return self.block();
            }
        }
        self.block()?;
        while self.eat(Token::Else) {
            while !matches!(
                self.peek(),
                Token::LeftBrace(_) | Token::Semicolon | Token::End
            ) {
                self.pos += 1;
            }
            self.skip_block()?;
        }
        Ok(())
    }

    fn expr(&mut self, min: u8) -> Result<Value<'a>> {
        let mut left = self.value()?;
        loop {
            let pos = self.pos;
            let op = self.peek();
            if level(op) <= min {
                return Ok(left);
            }
            self.pos += 1;
            let right = self.expr(level(op))?;
            left = self.apply(op, pos, left, right)?;
        }
    }

    fn apply(&self, op: Token, pos: usize, left: Value<'a>, right: Value<'a>) -> Result<Value<'a>> {
        use Value::{Bool, Int, Str};
        let int = |n: Option<i64>| n.map(Int).ok_or(Fault::Overflow);
        let result = match (op, left, right) {
            (Token::Equal, left, right) => return Ok(Bool(left == right)),
            (Token::Less, Int(a), Int(b)) => return Ok(Bool(a < b)),
            (Token::Greater, Int(a), Int(b)) => return Ok(Bool(a > b)),
            (Token::Plus, Int(a), Int(b)) => int(a.checked_add(b)),
            (Token::Minus, Int(a), Int(b)) => int(a.checked_sub(b)),
            (Token::Star, Int(a), Int(b)) => int(a.checked_mul(b)),
            (Token::Slash | Token::Percent, Int(_), Int(0)) => Err(Fault::DividedByZero),
            (Token::Slash, Int(a), Int(b)) => int(a.checked_div(b)),
            (Token::Percent, Int(a), Int(b)) => return Ok(Int(a.wrapping_rem(b))),
            (Token::Plus, Str(a), Str(b)) if a.len() + b.len() > MAX_STRING => {
                Err(Fault::LongString)
            }
            (Token::Plus, Str(a), Str(b)) => return Ok(Str(a + b)),
            (_, left, right) => Err(Fault::BadOperands(
                self.text(pos).into(),
                left.kind(),
                right.kind(),
            )),
        };
        result.map_err(|fault| self.error(pos, fault))
    }

    fn value(&mut self) -> Result<Value<'a>> {
        let pos = self.pos;
        Ok(match self.next() {
            Token::Int(n) => Value::Int(n),
            Token::Str => Value::Str(self.text(pos).trim_matches('"').into()),
            Token::True => Value::Bool(true),
            Token::False => Value::Bool(false),
            Token::Name(id) => self.var(Name { id, pos })?.value.clone(),
            Token::Minus => match self.nested(Self::value)? {
                Value::Int(n) => match n.checked_neg() {
                    Some(n) => Value::Int(n),
                    None => return Err(self.error(pos, Fault::Overflow)),
                },
                other => return Err(self.error(pos, Fault::BadNegation(other.kind()))),
            },
            Token::LeftParen => {
                let value = self.nested(|skid| skid.expr(0))?;
                self.expect(Token::RightParen)?;
                value
            }
            Token::IsSkidable => Value::Bool(!matches!(self.origin_arg()?, Origin::Original)),
            Token::IsPasted => Value::Bool(matches!(self.origin_arg()?, Origin::Pasted(_))),
            Token::Credits => Value::Str(match self.origin_arg()? {
                Origin::Pasted(from) => from.into(),
                Origin::Original | Origin::Skidable => "me".into(),
            }),
            Token::Source => {
                self.expect(Token::LeftParen)?;
                self.expect(Token::RightParen)?;
                Value::Str(self.source.into())
            }
            _ => return Err(self.unexpected("a value")),
        })
    }

    fn origin_arg(&mut self) -> Result<Origin<'a>> {
        self.expect(Token::LeftParen)?;
        let name = self.name()?;
        self.expect(Token::RightParen)?;
        Ok(self.var(name)?.origin)
    }
}
