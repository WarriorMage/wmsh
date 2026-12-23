use std::ffi::CString;
use std::io;
use std::mem::MaybeUninit;
use std::ptr;
use std::str::FromStr;

use rustix::fd::RawFd;
use rustix::fs::{Mode, OFlags};
use rustix::process::{self, WaitOptions};
use rustix::termios::Pid;

use crate::parser::{Ast, Node};
use crate::tokenizer::{Separators, SingleCommand, Token};
use crate::io_redirection::RedirectorType;

unsafe extern "C" {
    static mut environ: *mut *mut libc::c_char;
}

struct PosixFileActions {
    file_actions: libc::posix_spawn_file_actions_t,
}

impl PosixFileActions {
    pub fn build() -> io::Result<Self> {
        let mut actions: MaybeUninit<libc::posix_spawn_file_actions_t> = MaybeUninit::uninit();
        let rc = unsafe { libc::posix_spawn_file_actions_init(actions.as_mut_ptr()) };
        if rc == 0 {
            Ok(Self {
                file_actions: unsafe { actions.assume_init() },
            })
        } else {
            Err(io::Error::from_raw_os_error(rc))
        }
    }

    pub fn add_open(
        &mut self,
        fd: RawFd,
        file_path: &str,
        flags: OFlags,
        mode: Mode,
    ) -> io::Result<()> {
        let file_path = CString::from_str(file_path)?; // implements From ig
        let file_path = file_path.as_ptr();

        let rc = unsafe {
            libc::posix_spawn_file_actions_addopen(
                &mut self.file_actions,
                fd,
                file_path,
                flags.bits() as libc::c_int,
                mode.bits(),
            )
        };
        if rc == 0 {
            Ok(())
        } else {
            Err(io::Error::from_raw_os_error(rc))
        }
    }
}

impl Drop for PosixFileActions {
    fn drop(&mut self) {
        unsafe { libc::posix_spawn_file_actions_destroy(&mut self.file_actions) };
    }
}

fn execute_one_ext_command(command: &SingleCommand<'_>) -> io::Result<i32> {
    let mut file_actions = PosixFileActions::build()?;

    for redirection in command.redirectors() {
        let file_path = redirection.get_filepath();
        let target_fd = redirection.get_targetfd();
        let flags = match redirection.get_type() {
            RedirectorType::RedirectIn => OFlags::RDONLY,
            RedirectorType::RedirectOutTrunc => OFlags::WRONLY | OFlags::CREATE | OFlags::TRUNC,
            RedirectorType::RedirectOutApp => OFlags::WRONLY | OFlags::CREATE | OFlags::APPEND,
        };
        let mode = Mode::from_bits_truncate(0o666);

        file_actions.add_open(target_fd, file_path, flags, mode)?;
    }

    let child_pid = spawnp(
        command.arg_list().get(0).expect("external command exists"),
        &file_actions,
        command.arg_list(),
    )?;

    let (_, status) = process::waitpid(Some(child_pid), WaitOptions::empty())?
        .expect("blocking wait always returns Some");

    Ok(if let Some(exit_status) = status.exit_status() {
        exit_status
    } else if let Some(term_signal) = status.terminating_signal() {
        128 + term_signal
    } else {
        unreachable!("only exits and signal terminations are reported in empty wait")
    })
}

fn spawnp(exec_path: &str, file_actions: &PosixFileActions, argv: &[&str]) -> io::Result<Pid> {
    let exec_path = CString::from_str(exec_path)?;
    let exec_path = exec_path.as_ptr(); // shadowing does not drop the previous value

    let mut c_arg_vec = Vec::new();
    let mut c_ptr_vec = Vec::new();
    for &arg in argv {
        let c_arg = CString::from_str(arg)?;
        c_ptr_vec.push(c_arg.as_ptr() as *mut libc::c_char);
        c_arg_vec.push(c_arg);
    }
    c_ptr_vec.push(ptr::null_mut());

    let mut pid: libc::pid_t = 0;
    let rc = unsafe {
        libc::posix_spawnp(
            &mut pid,
            exec_path,
            &file_actions.file_actions,
            ptr::null(),
            c_ptr_vec.as_ptr(),
            environ,
        )
    };
    if rc == 0 {
        Ok(Pid::from_raw(pid).expect("successful spawn should give non zero pid"))
    } else {
        Err(io::Error::from_raw_os_error(rc))
    }
}

fn execute_node(node: &Node<'_>, tree: &Ast<'_>) {
    let token = node.get_token();
    match token {
        Token::Separator(Separators::Pipe) => {
            rustix::pipe::pipe();
            todo!("lemme think about pipe logic")
        }
        Token::Separator(sep) => {
            execute_node(&tree.get_tree()[node.left.unwrap()], tree);
            match sep {
                Separators::CombineAlways => {}
                Separators::CombineAnd => {}
                Separators::CombineOr => {}
                Separators::Pipe => unreachable!("covered earlier"),
            }
        }
        _ => {}
    }
}

pub fn execute_command_line(ast: &Ast<'_>) {
    let tree = ast.get_tree();
    if tree.is_empty() {
        return;
    }

    let cur_index = Ast::ROOT_IDX;
    let item = &tree[cur_index];
    let token = item.get_token();
    match token {
        Token::Separator(Separators::Pipe) => {
            rustix::pipe::pipe();
            todo!("lemme think about pipe logic")
        }
        Token::Separator(sep) => {
            1;
            match sep {
                Separators::CombineAlways => {}
                Separators::CombineAnd => {}
                Separators::CombineOr => {}
                Separators::Pipe => unreachable!("covered earlier"),
            }
        }
        _ => {}
    }
}
