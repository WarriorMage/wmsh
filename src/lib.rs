pub mod userdetails;

use std::error::Error;
use std::process::Command;
use std::{
    env,
    io::{self, Write},
};
use thiserror::Error;

use userdetails::UserDetails;

// struct BuiltInHandler<'a> {
//     cmd_name: &'static str,
//     cmd_fn: &'a fn(&mut dyn Iterator<Item = &'a str>) -> (),
// }

// impl<'a> PartialEq for BuiltInHandler<'_> {
//     fn eq(&self, other: &Self) -> bool {
//         self.cmd_name == other.cmd_name && self.cmd_fn == other.cmd_fn
//     }
// }

// enum BuiltInArgs<'a> {
//     CdArgs(&'a mut dyn Iterator<Item = &'a str>),
//     PwdArgs(),
// }

pub fn print_user_details(userdetails: &UserDetails) -> Result<(), io::Error> {
    let path = env::current_dir()?;
    let display_path = path.to_string_lossy().into_owned();

    let home_directory = format!("/home/{}", userdetails.user_name);
    let _ = display_path.replace(&home_directory, "~");

    print!(
        "{}@{}:{}$ ",
        userdetails.user_name, userdetails.device_name, display_path
    );
    io::stdout().flush().unwrap();
    Ok(())
}

fn handle_input(buffer: &mut String) -> Result<usize, io::Error> {
    io::stdin().read_line(buffer)
}

pub fn parse_command(command: &mut String) -> Result<impl Iterator<Item = &str>, io::Error> {
    handle_input(command)?;
    Ok(command.split_whitespace())
}

#[warn(unused_must_use)]
pub enum ExitSignal {
    Exit,
    Continue,
}

pub fn handle_command<'a>(
    input_iter: &mut impl Iterator<Item = &'a str>,
) -> Result<ExitSignal, Box<dyn Error>> {
    let command = input_iter.next().ok_or("Can't parse the program")?;
    const BUILT_IN_COMMANDS: [&str; 2] = ["cd", "exit"];

    if BUILT_IN_COMMANDS.contains(&command) {
        handle_built_in(command, input_iter)
    } else {
        let mut command = Command::new(command);
        command.args(input_iter).status()?;
        Ok(ExitSignal::Continue)
    }
}

fn handle_built_in<'a>(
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
