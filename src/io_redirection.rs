//! Deals with the redirection of stdin/out/err and other file descriptors

use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};

use rustix::fs::OFlags;
use rustix::fs::{self, Mode};

/// Defines the type of redirection, target fd, and source file. Basically contains all information
/// needed to correctly redirect
#[derive(PartialEq, Eq, Debug)]
pub(crate) struct Redirector<'a> {
    target_fd: RawFd,
    file_path: &'a str, // the file
    redir_type: RedirectorType,
}

#[derive(PartialEq, Eq, Clone, Copy, Debug)]
enum RedirectorType {
    RedirectIn,
    RedirectOutTrunc,
    RedirectOutApp,
}

impl<'a> Redirector<'a> {
    /// Constructs a new redirector object from the fd, file path, and the redir type as a string.
    /// ## Panics
    /// If the redir type string isn't one of the ">>", "<", ">". like seriously what else do you expect?
    pub(crate) fn new(target_fd: Option<RawFd>, file_path: &'a str, redir_type_str: &str) -> Self {
        Self {
            target_fd: target_fd.unwrap_or_else(|| match redir_type_str {
                ">>" => 1,
                ">" => 1,   // if target_fd was not provided use the default values
                "<" => 0,   // stdin for <, stdout for > and >>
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
}

/// Use fcntl with F_GETFD to check if the given fd is open or not
/// ## Panics
/// fd MUST be greater or equal to than 0
fn is_fd_open(fd: RawFd) -> Result<bool, io::Error> {
    if fd < 0 {
        panic!("fd should be non negative");
    }
    let res = unsafe { libc::fcntl(fd, libc::F_GETFD) };
    if res == -1 {  // not open if it returns -1
        let err = io::Error::last_os_error();
        // it should return EBADF for bad (here, non open) fd. something is off it doesn't
        if let Some(libc::EBADF) = err.raw_os_error() {
            return Ok(false);
        }
        return Err(err);
    }
    Ok(true)
}

/// to store in which fd, the original file is backed up, if the original fd is redirected to some other 
/// file, and the original file needs to be restored. (file could also mean stdout etc.., adhere to the 
/// unix philosophy... everything is a file! 
pub(crate) struct Backup {
    original_fd: RawFd,
    backup_fd: Option<OwnedFd>,
}

/// Performs one redirection as mentioned in redir, and backs up the original fd if needed and requested
/// Returns the backup if successful and created, or None if not requested. Can fail if the system calls
/// do not coordinate.
fn one_redirection(redir: &Redirector, backup: bool) -> io::Result<Option<Backup>> {
    let flags = match redir.redir_type {
        RedirectorType::RedirectIn => OFlags::RDONLY,
        RedirectorType::RedirectOutTrunc => OFlags::WRONLY | OFlags::CREATE | OFlags::TRUNC,
        RedirectorType::RedirectOutApp => OFlags::WRONLY | OFlags::CREATE | OFlags::APPEND,
    };

    let target_fd = redir.target_fd;
    let mut backup_fd = None;

    // create backup only if requested && needed (not needed if no file was open in the original fd)
    if backup && is_fd_open(target_fd)? {
        let backup_fd_raw = unsafe { libc::dup(target_fd) };
        if backup_fd_raw == -1 {
            return Err(io::Error::last_os_error());
        }
        backup_fd = Some(unsafe { OwnedFd::from_raw_fd(backup_fd_raw) });
    }

    let file_fd = fs::open(redir.file_path, flags, Mode::from_bits_truncate(0o666))?; // file_fd: fd got after opening the file
    if unsafe { libc::dup2(file_fd.as_raw_fd(), target_fd) } == -1 {
        return Err(io::Error::last_os_error());
    };
    Ok(if backup {  // on request
        Some(Backup {
            original_fd: target_fd,
            backup_fd,
        })
    } else {
        None
    })
}

/// Dispatches a bunch of requested redirections. Saves backup of original fds if required, and restores
/// them in case of failure.
pub fn setup_redirections(
    redirs: &[Redirector],
    save_backup: bool,
) -> io::Result<Option<Vec<Backup>>> {
    let mut backup_vec = Vec::new();
    for redir in redirs {
        match one_redirection(redir, save_backup) { // dispatch
            Ok(x) => {
                if let Some(backup_info) = x {  // push only if backup returned
                    backup_vec.push(backup_info);
                }
            }
            Err(e) => {
                if save_backup {    // restore if setup fails and backup exists
                    restore_redirections(backup_vec);
                }
                return Err(e);
            }
        };
    }
    Ok(if save_backup { Some(backup_vec) } else { None })
}

/// Restores applies redirections using a backup vector. Note that this function is best effort, it can
/// fail if system calls it makes fail. In that case, the session can be broken as printed in diagnostics.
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
            // if no backup exists, just close the original fd
            // no file should have been pointed to by the original fd before redirection
            if unsafe { libc::close(backup.original_fd) } == -1 {
                eprintln!("Failed to close {}", backup.original_fd);
            }
        }
    }
}
