//! Executes the requested commands in the desired order using the built AST

use std::mem;

use rustix::pipe::{self, PipeFlags};

use crate::parser::{Ast, Combiner, Node};
use crate::process_handler::{self, PipeBuffer, PipeType};
use crate::tokenizer::SingleCommand;
use crate::{builtins, io_redirection};

// Dispatcher to different executors based on if the current node is a command, a
// pipeline, or a combiner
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

/// Recursive, calls back execute node for the right child depending on the
/// combiner and the return value of the left node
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

/// Executes a command node, behaves differently based on if it is a redirection
/// only command, builtin or an external program.
fn execute_one_command(cmd: &SingleCommand) -> i32 {
    let arg_list = cmd.arg_list();
    let redirs = cmd.redirectors();
    if arg_list.is_empty() || builtins::BUILTINS.contains(&arg_list[0]) {
        // do not fork into a new process, run in parent for builtins and redirections only

        // save backups since the modifications are within the parent
        let backup = match io_redirection::setup_redirections(redirs, true) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("wmsh: {e}");
                return 1;
            }
        }
        .expect("save_backup is true");

        let mut ret = 0;
        // arg_list empty in redirection only commands, mostly just used to create files and such
        if !arg_list.is_empty() {
            ret = builtins::handle_built_ins(arg_list);
        }
        io_redirection::restore_redirections(backup);
        ret
    } else {
        // empty vector passed in as we don't have pipes to set up, but still have
        // to satisfy the signature
        match process_handler::forkexec_one_command(cmd, Vec::new()) {
            (Ok(pid), _) => match process_handler::wait_and_reap(pid) {
                // passed in vector is empty: ignore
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

/// executes a pipeline node, by creating all required pipes and connecting them with children
/// ## Panics
/// pls don't enter a pipeline with less than 2 commands, it doesn't make sense
fn execute_pipeline(pipeline: &Vec<SingleCommand>) -> i32 {
    let pipeline_len = pipeline.len();
    assert!(
        pipeline_len > 1,
        "pipeline should have more than one element" // yeah it should or else you are stupid
    );

    let mut pid_vec = Vec::new();
    let mut old_pipe = None; // first proc only writes, no old pipe to read from
    let mut ret = None;

    for proc in 0..pipeline_len {
        let new_pipe = if proc < pipeline_len - 1 {
            // last proc only needs the old pipe to read from,

            // good practice: pipe created with FD_CLOEXEC so original pipe ends are closed on exec()
            // (even though RAII does the work in the current implementation)
            // and this won't help in non exec paths like built ins or redirection only
            Some(match pipe::pipe_with(PipeFlags::CLOEXEC) {
                // no new pipe to write... will it write to the void?
                Ok(pipe) => pipe,
                Err(e) => {
                    eprintln!("wmsh: {e}");

                    // so basically, if you try to wait without dropping the old pipe in parent: the
                    // last child with a successful pipe will fill the write buffer. the parent holds
                    // the read end. has it open. now parent waits for the child to finish. child waits
                    // for the open parent pipe to read. BOOM! DEADLOCK! so pls close
                    mem::drop(old_pipe);

                    for pid in pid_vec {
                        if let Err(e) = process_handler::wait_and_reap(pid) {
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
                pipe_type: PipeType::ChildWrite,
            });
        }
        if let Some((read_end, write_end)) = old_pipe {
            // current read pipe on index 1
            pipe_connections.push(PipeBuffer {
                read_end,
                write_end,
                pipe_type: PipeType::ChildRead,
            });
        }

        // pipe processes should be always launched in a new process irrespective of it is builtin or an
        // external program. else may lead to unexpected behaviour.
        let (result, old_pipe_vec) =
            process_handler::forkexec_one_command(&pipeline[proc], pipe_connections);

        old_pipe = if proc < pipeline_len - 1 {
            let old_pipe = old_pipe_vec
                .into_iter()
                .next()
                .expect("atleast 1 pipe exists"); // this is why we used index 0
            // ignore the old index 1 which is the old read end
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
                    // if the last process failed to launch, don't scan for last pid of pid vec for
                    // its return value, rather return the shell exit code of 1
                    ret = Some(1);
                }
            }
        }
    }
    for i in 0..pid_vec.len() {
        let code = process_handler::wait_and_reap(pid_vec[i]); // best effort reaping
        if let Err(ref e) = code {
            eprintln!("wmsh: {e}");
        }
        if i == pid_vec.len() - 1 && ret.is_none() {
            // only if ret is not set due to a launch failure
            ret = Some(match code {
                Ok(r) => r,  // the exit status of the entire pipeline is the exit status of the last
                Err(_) => 1, // process in the pipeline
            });
        }
    }
    ret.expect("assigned Some in every possible flow")
}

/// Takes in the AST, executes all the parsed commands, and returns the exit status.
pub fn execute_command_line(ast: &Ast<'_>) -> i32 {
    if ast.tree().is_empty() {
        0 // empty commands always succeed
    } else {
        execute_node(ast.root().expect("non empty tree"), ast)
    }
}
