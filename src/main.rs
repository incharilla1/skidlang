mod error;
mod interpreter;
mod lexer;

use std::{
    env, fs,
    io::{self, Write},
    process::ExitCode,
};

use error::{Error, Result};

fn run() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let (Some(path), None) = (args.next(), args.next()) else {
        return Err(Error::Usage.into());
    };
    if path == "--version" {
        writeln!(io::stdout(), "skid {}", env!("CARGO_PKG_VERSION")).map_err(Error::Write)?;
        return Ok(());
    }
    let source = fs::read_to_string(&path).map_err(|err| Error::Read(path.into(), err))?;
    interpreter::run(lexer::lex(&source)?, &source)
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("{err}");
            ExitCode::FAILURE
        }
    }
}
