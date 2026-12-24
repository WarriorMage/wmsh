use std::env;
use std::process;

pub(crate) const BUILTINS: [&str; 2] = ["cd", "exit"];

pub fn handle_built_ins(command: &[&str]) -> i32 {
    match command[0] {
        "cd" => cd(command),
        "exit" => exit(command),
        _ => unreachable!("other commands shouldn't have entered this fn"),
    };
    todo!()
}

fn cd(command: &[&str]) -> i32 {
    if command.len() > 2 {
        eprintln!("wmsh: cd - too many arguments");
        return 2;
    }
    let target_path = command.get(1);

    let target_path = match target_path {
        Some(&path) => path.into(),
        None => {
            let Some(path) = env::var_os("HOME") else {
                eprintln!("wmsh: cd - HOME not set");
                return 1;
            };
            path
        }
    };

    match env::set_current_dir(&target_path) {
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
                return 1;
            }
        }
    };
    process::exit(code)
}
