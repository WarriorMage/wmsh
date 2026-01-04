use rustix::fs::OFlags;
use rustix::fs::{self, Mode};
use rustix::io as rustixio;
use std::error::Error;
use std::mem::ManuallyDrop;
use std::os::fd::{FromRawFd, OwnedFd};
use std::process::Command;
use std::str::SplitWhitespace;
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

#[derive(Clone)]
pub struct OperationList<'a> {
    objects: Vec<SplitWhitespace<'a>>,
    separators: Vec<char>,
}

impl<'a> OperationList<'a> {
    pub fn return_command(&self) -> &SplitWhitespace<'a> {
        &self.objects[0]
    }
}

#[derive(PartialEq, Debug)]
enum Conjunction {
    _And,
    Pipe,
}

// Always, len(commands) = len(conjunctions) + 1
pub struct CommandList<'a> {
    commands: Vec<OperationList<'a>>,
    conjunctions: Vec<Conjunction>,
}

pub fn parse_command(command: &mut String) -> Result<CommandList<'_>, io::Error> {
    #[cfg(not(test))]{
    handle_input(command)?;
    }
    let mut objects: Vec<SplitWhitespace<'_>> = vec![];
    let mut separators: Vec<char> = vec![];
    let mut command_list: CommandList<'_> = CommandList {
        commands: Vec::new(),
        conjunctions: Vec::new(),
    };

    let mut remaining_slice = &command[..];

    while let Some(index) = remaining_slice.find(SPECIAL_CHARS) {
        // Should be valid UTF-8 boundary as it is the result of find()
        let special_char = remaining_slice[index..]
            .chars()
            .next()
            .expect("special_char guaranteed to exist as find retuned Some");

        let (left, _) = remaining_slice
            .split_at_checked(index)
            .expect("index <= len and valid UTF-8 always as earlier");
        objects.push(left.split_whitespace());

        if special_char != '|' {
            separators.push(special_char);
        } else {
            command_list.commands.push(OperationList {
                objects,
                separators,
            });
            command_list.conjunctions.push(Conjunction::Pipe);
            objects = vec![];
            separators = vec![];
        }

        if let Some(valid_slice) = remaining_slice.get(index + 1..) {
            remaining_slice = valid_slice;
        } else {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                format!("No argument after special character {}", special_char),
            ));
        }
    }
    objects.push(remaining_slice.split_whitespace());
    command_list.commands.push(OperationList {
        objects,
        separators,
    });
    command_list.conjunctions.push(Conjunction::Pipe);

    Ok(command_list)
}

pub fn redirection_manager(
    redirect_input: RedirectInput,
    stage: RedirectStage,
) -> Result<RedirectOutput, io::Error> {
    if stage == RedirectStage::Pre {
        let mut fd_originals: Vec<_> = Vec::new();
        match redirect_input {
            RedirectInput::BeforeRedirect(mut operation_list) => {
                for i in 0..operation_list.separators.len() {
                    let saved_output = redirect_io_pre(
                        operation_list.objects[i + 1]
                            .next()
                            .expect("There are n + 1 objects for n separators"),
                        operation_list.separators[i],
                    )?;
                    fd_originals.push(saved_output);
                }
                return Ok(RedirectOutput::BeforeReset(fd_originals));
            }
            RedirectInput::AfterRedirect(_) => {
                panic!("RedirectInput should be of type BeforeRedirect for Pre stage!")
            }
        }
    } else {
        match redirect_input {
            RedirectInput::BeforeRedirect(_) => {
                panic!("RedirectInput should be of type AfterRedirect for Post stage!")
            }
            RedirectInput::AfterRedirect(redirect_vec) => {
                redirect_io_post(redirect_vec)?;
                return Ok(RedirectOutput::AfterReset(()));
            }
        }
    }
}

#[derive(Copy, Clone, PartialEq)]
pub enum RedirectStage {
    Pre,
    Post,
}

pub enum RedirectInput<'a> {
    BeforeRedirect(OperationList<'a>),
    AfterRedirect(Vec<(OwnedFd, ManuallyDrop<OwnedFd>)>),
}

pub enum RedirectOutput {
    BeforeReset(Vec<(OwnedFd, ManuallyDrop<OwnedFd>)>),
    AfterReset(()),
}

fn redirect_io_pre(
    file: &str,
    operation: char,
) -> Result<(OwnedFd, ManuallyDrop<OwnedFd>), io::Error> {
    let redirect_config = match operation {
        '<' => (0, OFlags::RDONLY),
        '>' => (1, OFlags::WRONLY | OFlags::CREATE | OFlags::TRUNC),
        _ => unreachable!(),
    };
    let mut reg_stdio = ManuallyDrop::new(unsafe { OwnedFd::from_raw_fd(redirect_config.0) });
    let new_stdio = rustixio::dup(&*reg_stdio)?;

    let file_handle = fs::open(file, redirect_config.1, Mode::from_bits_truncate(0o644))?;
    rustixio::dup2(file_handle, &mut *reg_stdio)?;
    // } else {
    //     rustixio::dup2(new_stdio, &mut *reg_stdio)?;
    // }
    Ok((new_stdio, reg_stdio))
}

fn redirect_io_post(redirect_vec: Vec<(OwnedFd, ManuallyDrop<OwnedFd>)>) -> Result<(), io::Error> {
    for mut redirect_pair in redirect_vec {
        rustixio::dup2(redirect_pair.0, &mut *redirect_pair.1)?;
    }
    Ok(())
}

pub fn execute_command<'a>(
    input_iter: &mut impl Iterator<Item = &'a str>,
) -> Result<ExitSignal, Box<dyn Error>> {
    let command = input_iter.next().ok_or(io::Error::new(
        ErrorKind::InvalidInput,
        "Command not recognizable",
    ))?;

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
    fn command_parses_correctly() {
        let mut test_input = String::from("ls -l --show > output.txt | grep");
        let command_list = parse_command(&mut test_input).unwrap();
        eprintln!("{:?}", command_list.commands[0].objects[0].clone().collect::<Vec<_>>());
        eprintln!("{}", command_list.commands[0].separators[0]);
        eprintln!("{:?}", command_list.commands[0].objects[1].clone().collect::<Vec<_>>());
        eprintln!("{:?}", command_list.conjunctions[0]);
        eprintln!("{:?}", command_list.commands[1].objects[0].clone().collect::<Vec<_>>());
        panic!();
    }
}
