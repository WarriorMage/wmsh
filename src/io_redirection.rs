use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};

use rustix::fs::OFlags;
use rustix::fs::{self, Mode};

#[derive(PartialEq, Eq, Debug)]
pub struct Redirector<'a> {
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

impl<'a> Redirector<'a> {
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

fn one_redirection(redir: &Redirector, backup: bool) -> io::Result<Option<Backup>> {
    let flags = match redir.get_type() {
        RedirectorType::RedirectIn => OFlags::RDONLY,
        RedirectorType::RedirectOutTrunc => OFlags::WRONLY | OFlags::CREATE | OFlags::TRUNC,
        RedirectorType::RedirectOutApp => OFlags::WRONLY | OFlags::CREATE | OFlags::APPEND,
    };

    let target_fd = redir.get_targetfd();
    let mut backup_fd = None;

    if backup && is_fd_open(target_fd)? {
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
    Ok(if backup {
        Some(Backup {
            original_fd: target_fd,
            backup_fd,
        })
    } else {
        None
    })
}

pub fn setup_redirections(
    redirs: &[Redirector],
    save_backup: bool,
) -> io::Result<Option<Vec<Backup>>> {
    let mut backup_vec = Vec::new();
    for redir in redirs {
        match one_redirection(redir, save_backup) {
            Ok(x) => {
                if let Some(backup_info) = x {
                    backup_vec.push(backup_info);
                }
            }
            Err(e) => {
                if save_backup {
                    restore_redirections(backup_vec);
                }
                return Err(e);
            }
        };
    }
    Ok(if save_backup { Some(backup_vec) } else { None })
}

pub fn restore_redirections(backups: Vec<Backup>) {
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
