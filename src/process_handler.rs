//! Deals with process creation, including mechanisms like forking, waiting, and
//! execing external processes.

use std::ffi::CString;
use std::io;
use std::io::ErrorKind;
use std::process as std_process;
use std::ptr;
use std::str::FromStr;

use rustix::fd::OwnedFd;
use rustix::process::{self, WaitOptions};
use rustix::stdio;
use rustix::termios::Pid;

use crate::tokenizer::SingleCommand;
use crate::{builtins, io_redirection};

unsafe extern "C" {
    /// reference to the list of env vars of the current process, will be used
    /// in exec for the forked children to inherit
    static mut environ: *mut *mut libc::c_char;
}

/// Logic to execute external commands, uses libc and execvpe encapsulated in a safe Rust wrapper
/// ## Panics
/// If a string slice had NUL character, shouldn't occur since the lexer rejected those commands.
fn exec_ext_command(arg_list: &[&str]) -> i32 {
    // Create a Vec of NUL terminated CStrings from &strs
    let arg_list = arg_list
        .iter()
        // if as_ptr() was done right here the CString will be temporary, and the pointers will dangle.
        // Borrow checker won't give errors for raw pointers, that is why dereferencing them is unsafe.
        .map(|&s| CString::from_str(s).expect("command can't contain NUL, rejected earlier"))
        .collect::<Vec<_>>();

    // create a vec of *const c_char pointing to the CStrings in the previous vector. The above vec had
    // to be created since rust &str don't terminate in NUL.
    // shadowing only makes the old name unusable in that context, the value lives. The pointers here
    // don't dangle.
    let mut arg_list = arg_list.iter().map(|s| s.as_ptr()).collect::<Vec<_>>();
    // execvpe requires this vector to terminate with a nullptr
    arg_list.push(ptr::null());
    let file = arg_list[0];
    let arg_list = arg_list.as_ptr(); // execvpe requires a raw pointer, not a smart pointer like Vec

    unsafe { libc::execvpe(file, arg_list, environ as *const *const libc::c_char) };
    // the following lines only execute if exec fail as it never returns on success

    let e = io::Error::last_os_error();
    eprintln!("wmsh: {e}");

    match e.kind() {
        ErrorKind::NotFound | ErrorKind::NotADirectory => 127, // cmd not found
        _ => 126,                                              // cmd found but couldn't execute
    }
}

/// Waits for the process with given pid, and return the exit status, or terminating signal.
pub(crate) fn wait_and_reap(pid: Pid) -> io::Result<i32> {
    let (_, status) = loop {
        match process::waitpid(Some(pid), WaitOptions::empty()) {
            Err(e) => match e.kind() {
                // if waiting failed due to an interrupt, retry it
                ErrorKind::Interrupted => continue,
                _ => return Err(e.into()), // if anything else happened (it shouldn't), return a failure
            },
            Ok(status) => break status.expect("blocking wait should return Some"),
        }
    };

    Ok(if let Some(exit_status) = status.exit_status() {
        exit_status
    } else if let Some(term_signal) = status.terminating_signal() {
        128 + term_signal // follow POSIX convention: return 128 + signal no if a signal terminated
    // the process
    } else {
        unreachable!("only exits and signal terminations are reported in empty wait")
    })
}

/// Represents whether this pipe is meant for read or write by a child
#[derive(PartialEq)]
pub enum PipeType {
    ChildRead,
    ChildWrite,
}

/// Stores both ends of a pipe, along with the manner in which is meant to be used
/// in the parent-child relationship as `PipeType` as a child in a pipeline can
/// take both pipes to read from and write to
pub struct PipeBuffer {
    pub read_end: OwnedFd,
    pub write_end: OwnedFd,
    pub pipe_type: PipeType,
}

/// Takes in a command to execute in a child process, along with any piping redirection to be done
/// before possibly overriding with explicit ones. Returns the pid of child if successful, along with
/// passed in pipes so that the parent can use it again.
/// ## Panics
/// If pipes with the same types are passed or more than 2 pipes are passed.
// again, stupid user (or rather stupid me since this fn is crate private).
pub(crate) fn forkexec_one_command(
    command: &SingleCommand<'_>,
    pipe_connections: Vec<PipeBuffer>,
) -> (io::Result<Pid>, Vec<PipeBuffer>) {
    let connections = pipe_connections.len();

    // A child can only take atmost 2 pipes, and each of them should be used in
    // a different manner
    assert!(
        !(connections > 2
            || connections == 2 && pipe_connections[0].pipe_type == pipe_connections[1].pipe_type),
        "pipe connections should have no or 2 elements with different ends"
    );

    let pid = unsafe { libc::fork() };

    if pid < 0 {
        return (Err(io::Error::last_os_error()), pipe_connections);
    } else if pid == 0 {
        // child

        // Rust runtime sets SIG_IGN for SIGPIPE upon launching the shell which survives fork() and will
        // survive exec() too, it makes the child writer ignore SIGPIPE when the next process closes its
        // read end, by say explicit redirection or termination and makes it returns EPIPE from write()
        // which will print a broken error message on the screen. Change the behaviour to SIG_DFL so
        // that the writer is terminated on SIGPIPE which is the default kernel behaviour.
        if unsafe { libc::signal(libc::SIGPIPE, libc::SIG_DFL) } == libc::SIG_ERR {
            eprintln!("wmsh: warning - failed to restore default broken-pipe handling");
        }

        for connection in pipe_connections {
            // RAII cleanup done each iteration for 'connection', vec is moved in
            let dup2_result = if connection.pipe_type == PipeType::ChildRead {
                // no need to save original stds within child processes as they will terminate anyways

                // NOTE: dup2 clears FD_CLOEXEC on the destination if it differs so stdout/in won't be
                // closed here upon execing. the original pipe ends are dropped here anyways, even if
                // not since FD_CLOEXEC is set they will be closed at exec()
                stdio::dup2_stdin(connection.read_end) // dup to stdio if reading from pipe
            } else {
                stdio::dup2_stdout(connection.write_end) // or to stdout if writing to the pipe
            };
            if let Err(e) = dup2_result {
                eprintln!("wmsh: {e}");
                // terminate ONLY the affected process if piping could not succeed
                std_process::exit(1);
            }
        }

        // Order is important: explicit redirections override piping
        match io_redirection::setup_redirections(command.redirectors(), false) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("wmsh: {e}");
                std_process::exit(1); // again terminate only the process that fails
            }
        };

        let arg_list = command.arg_list();
        std_process::exit(if arg_list.is_empty() {
            // empty is success
            0
        } else if builtins::BUILTINS.contains(&arg_list[0]) {
            builtins::handle_built_ins(arg_list)
        } else {
            exec_ext_command(arg_list)
        });
    } else {
        // parent just returns
        (
            Ok(Pid::from_raw(pid).expect("parent gets non zero pid from fork")),
            // hack: the parent caller needs the write end passed in back so it can be passed in as read
            // end to the next command in pipeline, so return the vector back to avoid RAII cleanup
            // within this function. Didn't pass reference to this function since the child needs
            // ownership for automatic cleanup in there.
            pipe_connections,
        )
    }
}
