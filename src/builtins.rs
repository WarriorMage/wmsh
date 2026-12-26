//! Defines built in commands such as cd/exit and there execution logic

use std::env;
use std::process;

/// Used by executor functions to determine if the program is builtin
pub(crate) const BUILTINS: [&str; 2] = ["cd", "exit"];

/// Dispatches inputted built in functions as mentioned in BUILTINS constant to appropriate executors
/// ## Panics
/// If any other function not mentioned in BUILTINS is supplied as input or if any built in functions
/// panic.
pub(crate) fn handle_built_ins(command: &[&str]) -> i32 {
    match command[0] {  // command[0] contains the first arg: which is the function name
        "cd" => cd(command),
        "exit" => exit(command),
        _ => unreachable!("other commands shouldn't have entered this fn"),
    }
}

fn cd(command: &[&str]) -> i32 {
    if command.len() > 2 {
        eprintln!("wmsh: cd - too many arguments");
        return 2;   // 2 - return value for syntax errors within the shell
    }
    let target_path = command.get(1);

    let target_path = match target_path {
        Some(&path) => path.into(),
        None => {   // if no path was provided, HOME is the default fallback
            let Some(path) = env::var_os("HOME") else {
                eprintln!("wmsh: cd - HOME not set");   // but if HOME itself is not set, cd can't 
                return 1;                               // do anything meaningful, so fail
            };
            path
        }
    };

    match env::set_current_dir(&target_path) {  // uses chdir() under the hood which can fail
        Ok(_) => 0,
        Err(e) => {
            eprintln!("wmsh: cd {} - {e}", target_path.to_string_lossy());
            1
        }
    }
}

fn exit(command: &[&str]) -> i32 {
    if command.len() > 2 {
        eprintln!("wmsh: exit - too many arguments");
        return 2;
    }
    let code = if command.len() == 1 {
        0
    } else {
        match command[1].parse::<i32>() {
            Ok(num) => num,
            Err(e) => {
                eprintln!("wmsh: exit - {e}");
                return 2;   // non parsable exit code like 'x'
            }
        }
    };

    // WARNING: This exit function does NOT run any rust destructors, so if any system global state 
    // depends on RAII cleanup before termination for proper restoration, modifications will have to be 
    // made or else it can end up broken. (like deletion of temporary files, or terminal state)
    process::exit(code) // proper way to exit from WMSH
}
