use std::{fmt, io, path::PathBuf};

pub type Result<T> = std::result::Result<T, Box<Error>>;

pub enum Error {
    Usage,
    Read(PathBuf, io::Error),
    Write(io::Error),
    NoSkid,
    At(usize, Fault),
}

pub enum Fault {
    UnknownChar(char),
    UnclosedString,
    Expected(String, String),
    TooDeep,
    NotImported(String),
    Undefined(String),
    Taken(String),
    NotSkidable(String),
    BadOperands(String, &'static str, &'static str),
    BadNegation(&'static str),
    Overflow,
    DividedByZero,
    LongString,
}

impl Fault {
    pub fn at(self, line: usize) -> Box<Error> {
        Box::new(Error::At(line, self))
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Usage => write!(f, "usage: skid file.skid"),
            Self::Read(path, err) => write!(f, "can't read {}: {err}", path.display()),
            Self::Write(err) => write!(f, "can't leak: {err}"),
            Self::NoSkid => write!(f, "no skid() found. nothing to run."),
            Self::At(line, fault) => write!(f, "line {line}: {fault}"),
        }
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::UnknownChar(c) => write!(f, "{c:?} doesn't belong here"),
            Self::UnclosedString => write!(f, "you never closed that string"),
            Self::Expected(wanted, got) => write!(f, "expected {wanted}, got {got}"),
            Self::TooDeep => write!(f, "nested too deep. touch grass."),
            Self::NotImported(name) => write!(f, "{name}? you forgot to import skid;"),
            Self::Undefined(name) => write!(f, "nobody ever wrote {name}"),
            Self::Taken(name) => write!(f, "{name} is taken. think of your own name."),
            Self::NotSkidable(name) => write!(f, "{name} isn't skidable. write your own code."),
            Self::BadOperands(op, left, right) => {
                write!(f, "can't use {op} on {left} and {right}")
            }
            Self::BadNegation(operand) => write!(f, "can't negate {operand}"),
            Self::Overflow => write!(f, "number too big. 64 bits is all you get."),
            Self::DividedByZero => write!(f, "divided by zero. ratio."),
            Self::LongString => write!(f, "string over 1 MiB. nobody's reading that."),
        }
    }
}
