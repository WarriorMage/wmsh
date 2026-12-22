use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};

use rustix::fs::OFlags;
use rustix::fs::{self, Mode};
use rustix::io as rustixio;

#[derive(PartialEq, Eq, Debug)]
pub struct Redirectors<'a> {
    target_fd: RawFd,
    file_path: &'a str, // the file
    redir_type: RedirectorType,
}

#[derive(PartialEq, Eq, Clone, Copy, Debug)]
pub enum RedirectorType {
    RedirectIn,
    RedirectOutTrunc,
    RedirectOutApp,
}

impl<'a> Redirectors<'a> {
    pub fn new(target_fd: Option<RawFd>, file_path: &'a str, redir_type_str: &str) -> Self {
        Self {
            target_fd: target_fd.unwrap_or_else(|| match redir_type_str {
                ">>" => 1,
                ">" => 1,
                "<" => 0,
                _ => panic!("Expected a redirector, found {redir_type_str}"),
            }),
            file_path,
            redir_type: match redir_type_str {
                ">>" => RedirectorType::RedirectOutApp,
                ">" => RedirectorType::RedirectOutTrunc,
                "<" => RedirectorType::RedirectIn,
                _ => panic!("Expected a redirector, found {redir_type_str}"),
            },
        }
    }

    pub fn get_targetfd(&self) -> RawFd {
        self.target_fd
    }

    pub fn get_filepath(&self) -> &str {
        self.file_path
    }

    pub fn get_type(&self) -> RedirectorType {
        self.redir_type
    }
}

fn is_fd_open(fd: RawFd) -> Result<bool, io::Error> {
    if fd < 0 {
        panic!("fd should be non negative");
    }
    let res = unsafe { libc::fcntl(fd, libc::F_GETFD) };
    if res == -1 {
        let err = io::Error::last_os_error();
        if let Some(libc::EBADF) = err.raw_os_error() {
            return Ok(false);
        }
        return Err(err);
    }
    Ok(true)
}

pub struct Backup {
    original_fd: RawFd,
    backup_fd: Option<OwnedFd>,
}

fn one_redirection(redir: Redirectors) -> io::Result<Backup> {
    let flags = match redir.get_type() {
        RedirectorType::RedirectIn => OFlags::RDONLY,
        RedirectorType::RedirectOutTrunc => OFlags::WRONLY | OFlags::CREATE | OFlags::TRUNC,
        RedirectorType::RedirectOutApp => OFlags::WRONLY | OFlags::CREATE | OFlags::APPEND,
    };

    let target_fd = redir.get_targetfd();
    let mut backup_fd = None;

    if is_fd_open(target_fd)? {
        let backup_fd_raw = unsafe { libc::dup(target_fd) };
        if backup_fd_raw == -1 {
            return Err(io::Error::last_os_error());
        }
        backup_fd = Some(unsafe { OwnedFd::from_raw_fd(backup_fd_raw) });
    }

    let file_fd = fs::open(redir.get_filepath(), flags, Mode::from_bits_truncate(0o666))?; // file_fd: fd got after opening the file
    if unsafe { libc::dup2(file_fd.as_raw_fd(), target_fd) } == -1 {
        return Err(io::Error::last_os_error());
    };
    Ok(Backup {
        original_fd: target_fd,
        backup_fd,
    })
}

pub fn setup_redirections(redirs: Vec<Redirectors>, save_backup: bool) -> io::Result<Vec<Backup>> {
    let mut backup_vec = Vec::new();
    for redir in redirs {
        let backup_info = match one_redirection(redir) {
            Ok(x) => x,
            Err(e) => {
                if save_backup {
                    restore_redirections(backup_vec);
                }
                return Err(e);
            }
        };

        backup_vec.push(backup_info);
    }
    Ok(backup_vec)
}

fn restore_redirections(backups: Vec<Backup>) {
    for backup in backups.into_iter().rev() {
        if let Some(backup_fd) = backup.backup_fd {
            if unsafe { libc::dup2(backup_fd.as_raw_fd(), backup.original_fd) } == -1 {
                eprintln!(
                    "Couldn't restore fd: {}. Please restart your session if it feels broken :(.",
                    backup.original_fd
                );
            }
        } else {
            if unsafe { libc::close(backup.original_fd) } == -1 {
                eprintln!("Failed to close {}", backup.original_fd);
            }
        }
    }
}

// use crate::cmd_handler::OperationList;

// #[derive(Copy, Clone, PartialEq)]
// pub enum RedirectStage {
//     Pre,
//     Post,
// }

// pub enum RedirectInput<'a> {
//     BeforeRedirect(&'a OperationList<'a>),
//     AfterRedirect(Vec<(OwnedFd, ManuallyDrop<OwnedFd>)>),
// }

// pub enum RedirectOutput {
//     BeforeReset(Vec<(OwnedFd, ManuallyDrop<OwnedFd>)>),
//     AfterReset(()),
// }

// pub fn redirection_manager(
//     redirect_input: RedirectInput,
//     stage: RedirectStage,
// ) -> Result<RedirectOutput, io::Error> {
//     if stage == RedirectStage::Pre {
//         let mut fd_originals: Vec<_> = Vec::new();
//         match redirect_input {
//             RedirectInput::BeforeRedirect(operation_list) => {
//                 for i in 0..operation_list.separators.len() {
//                     let mut object_iterator = operation_list.objects[i + 1].split_whitespace();
//                     let saved_output = redirect_io_pre(
//                         object_iterator
//                             .next()
//                             .expect("There are n + 1 objects for n separators"),
//                         operation_list.separators[i],
//                     )?;
//                     fd_originals.push(saved_output);
//                 }
//                 return Ok(RedirectOutput::BeforeReset(fd_originals));
//             }
//             RedirectInput::AfterRedirect(_) => {
//                 panic!("RedirectInput should be of type BeforeRedirect for Pre stage!")
//             }
//         }
//     } else {
//         match redirect_input {
//             RedirectInput::BeforeRedirect(_) => {
//                 panic!("RedirectInput should be of type AfterRedirect for Post stage!")
//             }
//             RedirectInput::AfterRedirect(redirect_vec) => {
//                 redirect_io_post(redirect_vec)?;
//                 return Ok(RedirectOutput::AfterReset(()));
//             }
//         }
//     }
// }

// fn redirect_io_pre(
//     file: &str,
//     operation: char,
// ) -> Result<(OwnedFd, ManuallyDrop<OwnedFd>), io::Error> {
//     let redirect_config = match operation {
//         '<' => (0, OFlags::RDONLY),
//         '>' => (1, OFlags::WRONLY | OFlags::CREATE | OFlags::TRUNC),
//         _ => unreachable!(),
//     };

//     let mut reg_stdio = ManuallyDrop::new(unsafe { OwnedFd::from_raw_fd(redirect_config.0) });
//     let new_stdio = rustixio::dup(&*reg_stdio)?;
//     let file_handle = fs::open(file, redirect_config.1, Mode::from_bits_truncate(0o644))?;
//     rustixio::dup2(file_handle, &mut *reg_stdio)?;
//     Ok((new_stdio, reg_stdio))
// }

// fn redirect_io_post(redirect_vec: Vec<(OwnedFd, ManuallyDrop<OwnedFd>)>) -> Result<(), io::Error> {
//     for mut redirect_pair in redirect_vec.into_iter().rev() {
//         rustixio::dup2(redirect_pair.0, &mut *redirect_pair.1)?;
//     }
//     Ok(())
// }
