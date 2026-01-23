use std::mem::ManuallyDrop;
use std::os::fd::{FromRawFd, OwnedFd};
use std::io;

use rustix::io as rustixio;
use rustix::pipe;
use rustix::fs::OFlags;
use rustix::fs::{self, Mode};

use crate::cmd_handler::OperationList;

pub fn redirection_manager(
    redirect_input: RedirectInput,
    stage: RedirectStage,
) -> Result<RedirectOutput, io::Error> {
    if stage == RedirectStage::Pre {
        let mut fd_originals: Vec<_> = Vec::new();
        match redirect_input {
            RedirectInput::BeforeRedirect(operation_list) => {
                for i in 0..operation_list.separators.len() {
                    let mut object_iterator = operation_list.objects[i + 1].split_whitespace();
                    let saved_output = redirect_io_pre(
                        object_iterator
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
    BeforeRedirect(&'a OperationList<'a>),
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
pipe::pipe();
    let file_handle = fs::open(file, redirect_config.1, Mode::from_bits_truncate(0o644))?;
    rustixio::dup2(file_handle, &mut *reg_stdio)?;
    Ok((new_stdio, reg_stdio))
}

fn redirect_io_post(redirect_vec: Vec<(OwnedFd, ManuallyDrop<OwnedFd>)>) -> Result<(), io::Error> {
    for mut redirect_pair in redirect_vec {
        rustixio::dup2(redirect_pair.0, &mut *redirect_pair.1)?;
    }
    Ok(())
}