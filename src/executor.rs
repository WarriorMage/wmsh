use std::ffi::CString;
use std::io;
use std::io::ErrorKind;
use std::mem;
use std::process as std_process;
use std::ptr;
use std::str::FromStr;

use rustix::fd::OwnedFd;
use rustix::pipe;
use rustix::process::{self, WaitOptions};
use rustix::stdio;
use rustix::termios::Pid;

use crate::executor::PipeType::{ChildRead, ChildWrite};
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

#[derive(PartialEq)]
enum PipeType {
    ChildRead,
    ChildWrite,
}
struct PipeBuffer {
    read_end: OwnedFd,
    write_end: OwnedFd,
    pipe_type: PipeType,
}

fn forkexec_one_command(
    command: &SingleCommand<'_>,
    pipe_connections: Vec<PipeBuffer>,
) -> (io::Result<Pid>, Vec<PipeBuffer>) {
    let connections = pipe_connections.len();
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
        for connection in pipe_connections {
            // RAII cleanup done when the loop ends, vec is moved in
            let dup2_result = if connection.pipe_type == PipeType::ChildRead {
                stdio::dup2_stdin(connection.read_end)
            } else {
                stdio::dup2_stdout(connection.write_end)
            };
            if let Err(e) = dup2_result {
                eprintln!("wmsh: {e}");
                std_process::exit(1);
            }
        }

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
        (
            Ok(Pid::from_raw(pid).expect("parent gets non zero pid from fork")),
            pipe_connections,
        )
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
        } => execute_combiner(combiner, *left, *right, tree),
        Node::CommandNode(cmd) => execute_one_command(cmd),
        Node::PipelineNode { pipeline } => execute_pipeline(pipeline),
    }
}

fn execute_combiner(combiner: &Combiner, left: usize, right: usize, tree: &Ast<'_>) -> i32 {
    let left_status = execute_node(left, tree);
    match combiner {
        Combiner::CombineAlways => execute_node(right, tree),
        Combiner::CombineAnd => {
            if left_status != 0 {
                left_status
            } else {
                execute_node(right, tree)
            }
        }
        Combiner::CombineOr => {
            if left_status == 0 {
                left_status
            } else {
                execute_node(right, tree)
            }
        }
    }
}

fn execute_one_command(cmd: &SingleCommand) -> i32 {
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
        match forkexec_one_command(cmd, Vec::new()) {
            (Ok(pid), _) => match wait_and_reap(pid) {
                // passed in vector is empty
                Ok(ret) => ret,
                Err(e) => {
                    eprintln!("wmsh: {e}");
                    1
                }
            },
            (Err(e), _) => {
                eprintln!("wmsh: {e}");
                1
            }
        }
    }
}

fn execute_pipeline(pipeline: &Vec<SingleCommand>) -> i32 {
    let pipeline_len = pipeline.len();
    assert!(
        pipeline_len > 1,
        "pipeline should have more than one element"
    );

    let mut pid_vec = Vec::new();
    let mut old_pipe = None;
    let mut ret = None;

    for proc in 0..pipeline_len {
        let new_pipe = if proc < pipeline_len - 1 {
            Some(match pipe::pipe() {
                Ok(pipe) => pipe,
                Err(e) => {
                    eprintln!("wmsh: {e}");
                    mem::drop(old_pipe);
                    for pid in pid_vec {
                        if let Err(e) = wait_and_reap(pid) {
                            // best effort reaping
                            eprintln!("wmsh: {e}");
                        }
                    }
                    return 1;
                }
            })
        } else {
            None
        };

        let mut pipe_connections = Vec::new();

        if let Some((read_end, write_end)) = new_pipe {
            // write pipe on index 0: for easy index access as read pipe for next process
            pipe_connections.push(PipeBuffer {
                read_end,
                write_end,
                pipe_type: ChildWrite,
            });
        }
        if let Some((read_end, write_end)) = old_pipe {
            // read pipe on index 1
            pipe_connections.push(PipeBuffer {
                read_end,
                write_end,
                pipe_type: ChildRead,
            });
        }

        let (result, old_pipe_vec) = forkexec_one_command(&pipeline[proc], pipe_connections);

        old_pipe = if proc < pipeline_len - 1 {
            let old_pipe = old_pipe_vec
                .into_iter()
                .next()
                .expect("atleast 1 pipe exists");
            Some((old_pipe.read_end, old_pipe.write_end))
        } else {
            None
        };

        match result {
            Ok(pid) => {
                pid_vec.push(pid);
            }
            Err(e) => {
                eprintln!("wmsh: {e}");
                if proc == pipeline_len - 1 {
                    ret = Some(1);
                }
            }
        }
    }
    for i in 0..pid_vec.len() {
        let code = wait_and_reap(pid_vec[i]); // best effort reaping
        if let Err(ref e) = code {
            eprintln!("wmsh: {e}");
        }
        if i == pid_vec.len() - 1 && ret.is_none() {
            ret = Some(match code {
                Ok(r) => r,
                Err(_) => 1,
            });
        }
    }
    ret.expect("assigned Some in every possible flow")
}

pub fn execute_command_line(ast: &Ast<'_>) -> i32 {
    if ast.tree().is_empty() {
        0
    } else {
        execute_node(ast.root().expect("non empty tree"), ast)
    }
}
