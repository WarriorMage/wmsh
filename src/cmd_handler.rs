use std::borrow::Cow;
// use std::collections::HashMap;
use std::error::Error;
use std::process::Command;
use std::{
    env,
    io::{self, ErrorKind, Write},
};

use crate::builtins::ExitSignal;
use crate::userdetails::UserDetails;

const BUILT_IN_COMMANDS: [&str; 2] = ["cd", "exit"];
const SPECIAL_CHARS: [char; 3] = ['<', '>', '|'];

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

#[derive(Debug)]
pub struct OperationList<'a> {
    pub(crate) objects: Vec<Cow<'a, str>>,
    pub(crate) separators: Vec<char>,
}

impl<'a> OperationList<'a> {
    pub fn return_command(&self) -> Option<&str> {
        match self.objects.get(0) {
            Some(slice) => Some(&**slice),
            None => None,
        }
    }
}

#[derive(Debug)]
pub struct CommandList<'a> {
    pub commands: Vec<OperationList<'a>>,
}

pub fn parse_command(command: &mut String) -> Result<CommandList<'_>, io::Error> {
    #[cfg(not(test))]
    {
        handle_input(command)?;
    }
    let command = command.trim();
    let mut objects: Vec<Cow<str>> = vec![];
    let mut separators: Vec<char> = vec![];
    let mut command_list: CommandList<'_> = CommandList {
        commands: Vec::new(),
    };

    let mut remaining_slice = &command[..];
    let mut follows_pipe = false;

    while let Some(index) = remaining_slice.find(SPECIAL_CHARS) {
        // Should be valid UTF-8 boundary as it is the result of find()
        let special_char = remaining_slice[index..]
            .chars()
            .next()
            .expect("special_char guaranteed to exist as find retuned Some");

        let (left, _) = remaining_slice
            .split_at_checked(index)
            .expect("index <= len and valid UTF-8 always as earlier");
        objects.push(Cow::Borrowed(left.trim()));

        if follows_pipe {
            separators.push('<');
            objects.push(Cow::Owned(format!(
                "temp{}.txt",
                command_list.commands.len()
            )));
            follows_pipe = false;
        }

        if special_char != '|' {
            separators.push(special_char);
        } else {
            separators.push('>');
            objects.push(Cow::Owned(format!(
                "temp{}.txt",
                command_list.commands.len() + 1
            )));

            follows_pipe = true;
            command_list.commands.push(OperationList {
                objects,
                separators,
            });
            objects = vec![];
            separators = vec![];
        }

        let valid_slice = remaining_slice.get(index + 1..).expect("get() here would at worst return empty \"\" ");
        if !valid_slice.is_empty() {
            remaining_slice = valid_slice;
        } else {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                format!("No argument after special character {}", special_char),
            ));
        }
    }

    objects.push(Cow::Borrowed(remaining_slice.trim()));
    if follows_pipe {
        separators.push('<');
        objects.push(Cow::Owned(format!(
            "temp{}.txt",
            command_list.commands.len()
        )));
    }
    command_list.commands.push(OperationList {
        objects,
        separators,
    });

    Ok(command_list)
}

pub fn execute_command(command: &OperationList) -> Result<ExitSignal, Box<dyn Error>> {
    let core_command = command.return_command().ok_or(io::Error::new(
        ErrorKind::InvalidInput,
        "Command not recognizable",
    ))?;
    let command_name = match core_command.split_whitespace().next() {
        Some(command) => command,
        None => return Ok(ExitSignal::Continue),
    };

    if BUILT_IN_COMMANDS.contains(&command_name) {
        Ok(crate::builtins::handle_built_in(core_command)?)
    } else {
        let mut exec_command = Command::new(command_name);
        let arguments = match core_command.find(' ') {
            Some(index) => core_command[index..].split_whitespace(),
            None => "".split_whitespace(),
        };
        exec_command.args(arguments).status()?;
        Ok(ExitSignal::Continue)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_should_fail_to_parse() {
        let mut command = String::from("ls >\n");
        assert_eq!(
            parse_command(&mut command).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
    }
}
