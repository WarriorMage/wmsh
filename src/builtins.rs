use thiserror::Error;
use std::{env, io, error::Error};

#[warn(unused_must_use)]
pub enum ExitSignal {
    Exit,
    Continue,
}

pub(crate) fn handle_built_in<'a>(
    command: &str,
    input_iter: &mut impl Iterator<Item = &'a str>,
) -> Result<ExitSignal, Box<dyn Error>> {
    match command {
        "cd" => cd(input_iter)?,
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

fn cd<'a>(input_iter: &mut impl Iterator<Item = &'a str>) -> Result<(), CdError> {
    let path = input_iter.next().ok_or(CdError::NotEnoughArguments)?;
    let path = path.replace("~", &env::var("HOME")?);
    env::set_current_dir(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cd_changes_directory() {
        let string = String::from("cd ~");
        let mut iterator = string.split_whitespace();
        iterator.next();
        let restore = env::current_dir().unwrap();
        cd(&mut iterator).unwrap();
        assert_eq!(
            env::current_dir().unwrap().to_string_lossy(),
            "/home/shriram"
        );
        env::set_current_dir(restore).unwrap();
    }
}