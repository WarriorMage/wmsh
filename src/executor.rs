use std::ffi::CString;
use std::io;
use std::io::ErrorKind;
use std::process as std_process;
use std::ptr;
use std::str::FromStr;

use rustix::process::{self, WaitOptions};
use rustix::termios::Pid;

use crate::parser::{Ast, Combiner, Node};
use crate::tokenizer::SingleCommand;
use crate::{builtins, io_redirection};

unsafe extern "C" {
    static mut environ: *mut *mut libc::c_char;
}

fn exec_ext_command(arg_list: &[&str]) -> i32 {
    let arg_list = arg_list
        .iter()
        .map(|&s| CString::from_str(s).expect("command can't contain NUL"))
        .collect::<Vec<_>>();

    let mut arg_list = arg_list.iter().map(|s| s.as_ptr()).collect::<Vec<_>>();
    arg_list.push(ptr::null());
    let file = arg_list[0];
    let arg_list = arg_list.as_ptr();

    unsafe { libc::execvpe(file, arg_list, environ as *const *const libc::c_char) };
    let e = io::Error::last_os_error();
    eprintln!("wmsh: {e}");

    match e.kind() {
        ErrorKind::NotFound | ErrorKind::NotADirectory => 127,
        _ => 126,
    }
}

fn wait_and_reap(pid: Pid) -> io::Result<i32> {
    let (_, status) = loop {
        match process::waitpid(Some(pid), WaitOptions::empty()) {
            Err(e) => match e.kind() {
                ErrorKind::Interrupted => continue,
                _ => return Err(e.into()),
            },
            Ok(status) => break status.expect("blocking wait should return Some"),
        }
    };

    Ok(if let Some(exit_status) = status.exit_status() {
        exit_status
    } else if let Some(term_signal) = status.terminating_signal() {
        128 + term_signal
    } else {
        unreachable!("only exits and signal terminations are reported in empty wait")
    })
}

fn forkexec_one_command(command: &SingleCommand<'_>) -> io::Result<Pid> {
    let pid = unsafe { libc::fork() };

    if pid < 0 {
        return Err(io::Error::last_os_error());
    } else if pid == 0 {
        // child
        match io_redirection::setup_redirections(command.redirectors(), false) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("wmsh: {e}");
                std_process::exit(1);
            }
        };

        let arg_list = command.arg_list();
        std_process::exit(if arg_list.is_empty() {
            0
        } else if builtins::BUILTINS.contains(&arg_list[0]) {
            builtins::handle_built_ins(arg_list)
        } else {
            exec_ext_command(arg_list)
        });
    } else {
        // parent just returns
        Ok(Pid::from_raw(pid).expect("parent gets non zero pid from fork"))
    }
}

fn execute_node(idx: usize, tree: &Ast<'_>) -> i32 {
    let arena = tree.tree();
    let node = &arena[idx];
    match node {
        Node::CombinerNode {
            combiner,
            left,
            right,
        } => {
            let left_status = execute_node(*left, tree);
            match combiner {
                Combiner::CombineAlways => execute_node(*right, tree),
                Combiner::CombineAnd => {
                    if left_status != 0 {
                        left_status
                    } else {
                        execute_node(*right, tree)
                    }
                }
                Combiner::CombineOr => {
                    if left_status == 0 {
                        left_status
                    } else {
                        execute_node(*right, tree)
                    }
                }
            }
        }
        Node::CommandNode(cmd) => {
            let arg_list = cmd.arg_list();
            let redirs = cmd.redirectors();
            if arg_list.is_empty() || builtins::BUILTINS.contains(&arg_list[0]) {
                let backup = match io_redirection::setup_redirections(redirs, true) {
                    Ok(b) => b,
                    Err(e) => {
                        eprintln!("wmsh: {e}");
                        return 1;
                    }
                }
                .expect("save_backup is true");

                let mut ret = 0;
                if !arg_list.is_empty() {
                    ret = builtins::handle_built_ins(arg_list);
                }
                io_redirection::restore_redirections(backup);
                ret
            } else {
                match forkexec_one_command(cmd) {
                    Ok(pid) => match wait_and_reap(pid) {
                        Ok(ret) => ret,
                        Err(e) => {
                            eprintln!("wmsh: {e}");
                            1
                        }
                    },
                    Err(e) => {
                        eprintln!("wmsh: {e}");
                        1
                    }
                }
            }
        }
        Node::PipelineNode { pipeline } => {
            let pipeline_len = pipeline.len();
            todo!()
        }
    }
}

pub fn execute_command_line(ast: &Ast<'_>) -> i32 {
    if ast.tree().is_empty() {
        0
    } else {
        execute_node(ast.root().expect("non empty tree"), ast)
    }
}
