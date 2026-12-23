use std::{env, error::Error, io};
use thiserror::Error;

pub(crate) const BUILT_INS: [&str; 2] = ["cd", "exit"];

#[warn(unused_must_use)]
pub enum ExitSignal {
    Exit,
    Continue,
}

pub(crate) fn handle_built_in<'a>(command: &str) -> Result<ExitSignal, Box<dyn Error>> {
    match command
        .split_whitespace()
        .next()
        .expect("No command case handled in execute_command()")
    {
        "cd" => cd(command)?,
        "exit" => return Ok(ExitSignal::Exit),
        _ => unreachable!(),
    };
    Ok(ExitSignal::Continue)
}

#[derive(Debug, Error)]
enum CdError {
    #[error("cd: Not Enough Arguments")]
    NotEnoughArguments,
    #[error("cd: Can't find location of HOME")]
    HomeError(#[from] env::VarError),
    #[error(transparent)]
    Io(#[from] io::Error),
}

fn cd<'a>(command: &str) -> Result<(), CdError> {
    let path = command
        .split_whitespace()
        .nth(1)
        .unwrap_or("~");
    let path = path.replace("~", &env::var("HOME")?);
    env::set_current_dir(path)?;
    Ok(())
}
