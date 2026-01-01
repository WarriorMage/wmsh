use rustix::fs::OFlags;
use rustix::fs::{self, Mode};
use rustix::io as rustixio;
use std::error::Error;
use std::mem::ManuallyDrop;
use std::os::fd::{FromRawFd, OwnedFd};
use std::process::Command;
use std::{
    env,
    io::{self, Write},
};

use crate::builtins::ExitSignal;
use crate::userdetails::UserDetails;

const BUILT_IN_COMMANDS: [&str; 2] = ["cd", "exit"];
const SPECIAL_CHARS: [char; 2] = ['<', '>'];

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

    if let Some(index) = command.find(SPECIAL_CHARS) {
        // Should be valid UTF-8 boundary as it is the result of find()
        let special_char = command[index..]
            .chars()
            .next()
            .expect("special_char guaranteed to exist as find retuned Some");

        let(x, y) = command.split_at_checked(index).expect("index <= len and valid UTF-8 always as earlier");
        // redirect_io(y, special_char)?;
        return Ok(x.split_whitespace()); // No point at all buddy
    }

    Ok(command.split_whitespace())
}

fn redirect_io(file: &str, operation: char) -> Result<(), io::Error> {
    let redirect_config = match operation {
        '<' => (0, OFlags::RDONLY),
        '>' => (1, OFlags::WRONLY | OFlags::CREATE | OFlags::TRUNC),
        _ => unreachable!(),
    };
    let mut reg_stdio = ManuallyDrop::new(unsafe { OwnedFd::from_raw_fd(redirect_config.0) });
    let new_stdio = rustixio::dup(&*reg_stdio)?;

    let file_handle = fs::open(file, redirect_config.1, Mode::from_bits_truncate(0o644))?;

    rustixio::dup2(file_handle, &mut *reg_stdio)?;
    // Do process
    rustixio::dup2(new_stdio, &mut *reg_stdio)?;
    Ok(())
}

pub fn execute_command<'a>(
    input_iter: &mut impl Iterator<Item = &'a str>,
) -> Result<ExitSignal, Box<dyn Error>> {
    let command = input_iter.next().ok_or(io::Error::new(io::ErrorKind::InvalidInput, "Command not recognizable"))?;

    if BUILT_IN_COMMANDS.contains(&command) {
        crate::builtins::handle_built_in(command, input_iter)
    } else {
        let mut command = Command::new(command);
        command.args(input_iter).status()?;
        Ok(ExitSignal::Continue)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_command() {
        let command = "cd > output.txt";
        assert_eq!(
            command[command.find(SPECIAL_CHARS).unwrap()..]
                .chars()
                .next()
                .unwrap(),
            '>'
        );
    }
}
