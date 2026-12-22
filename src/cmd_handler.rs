use std::borrow::Cow;
use std::error::Error;
use std::io::{self, ErrorKind};
use std::mem::MaybeUninit;
use std::process::Command;
use std::ptr;
use std::str::FromStr;

use libc::posix_spawn_file_actions_addopen;
use rustix::fd::RawFd;
use rustix::fs::{Mode, OFlags};
use rustix::termios::Pid;

use crate::builtins::ExitSignal;
use crate::io_redirection::{RedirectorType, Redirectors};

#[derive(PartialEq, Eq, Hash, Debug)]
pub enum Separators {
    Pipe,
    CombineAnd,
    CombineOr,
    CombineAlways,
}

impl Separators {
    fn get_sep(sep_string: &str) -> Separators {
        match sep_string {
            ";" => Self::CombineAlways,
            "&&" => Self::CombineAnd,
            "||" => Self::CombineOr,
            "|" => Self::Pipe,
            _ => panic!("Expected a separator string, got {sep_string}"),
        }
    }
}

#[derive(PartialEq, Eq, Debug)]
pub struct CommandNode<'a> {
    arg_list: Vec<&'a str>,
    redirectors: Vec<Redirectors<'a>>,
}

impl<'a> CommandNode<'a> {
    fn new() -> Self {
        Self {
            arg_list: Vec::new(),
            redirectors: Vec::new(),
        }
    }

    pub fn build(command: &'a str) -> Result<Self, LexerError> {
        const REDIRECTORS: [&str; 3] = [">>", ">", "<"];
        let mut node = Self::new();
        let intermediate = lex_one_command(command);
        let intermediate_len = intermediate.len();

        let mut idx = 0;
        while idx < intermediate_len {
            let mut redirection_found = false;

            for redir in REDIRECTORS {
                if let Some(fd_str) = intermediate[idx].strip_suffix(redir) {
                    if idx == intermediate_len - 1 {
                        return Err(LexerError::TrailingRedirection);
                    } else {
                        for redir in REDIRECTORS {
                            if intermediate[idx + 1].ends_with(redir) {
                                return Err(LexerError::ConsecutiveRedirection);
                            }
                        }
                    }

                    redirection_found = true;
                    let mut raw_fd = None;
                    if !fd_str.is_empty() {
                        raw_fd = Some(fd_str.parse().expect("Should be parsable to RawFd"));
                    }
                    node.redirectors
                        .push(Redirectors::new(raw_fd, intermediate[idx + 1], redir));
                    idx += 2;

                    break;
                }
            }

            if !redirection_found {
                node.arg_list.push(intermediate[idx]);
                idx += 1;
            }
        }
        Ok(node)
    }
}

#[derive(PartialEq, Eq, Debug)]
pub enum Token<'a> {
    Separator(Separators),
    Command(CommandNode<'a>),
}

impl<'a> Token<'a> {
    fn lex_command_line(command: &'a str) -> Result<Vec<Self>, LexerError> {
        if command.is_empty() {
            return Ok(Vec::new());
        }

        const DELIMITERS: [&str; 4] = ["&&", "||", ";", "|"];
        let command_len = command.len();
        let mut left_idx = 0;
        let mut token_vec = Vec::new();
        let mut cur_idx = 0;

        'outer: while cur_idx < command_len {
            for delim in DELIMITERS {
                if command[cur_idx..].starts_with(delim) {
                    if left_idx == cur_idx {
                        return if left_idx == 0 {
                            Err(LexerError::LeadingSep)
                        } else {
                            Err(LexerError::ConsecutiveSep)
                        };
                    }

                    let delim_len = delim.len();

                    token_vec.push(Token::Command(CommandNode::build(
                        &command[left_idx..cur_idx],
                    )?));
                    token_vec.push(Token::Separator(Separators::get_sep(
                        &command[cur_idx..cur_idx + delim_len],
                    )));
                    left_idx = cur_idx + delim_len;
                    cur_idx = left_idx;
                    continue 'outer;
                }
            }
            cur_idx += 1;
        }

        if left_idx == cur_idx {
            return Err(LexerError::TrailingSep);
        }
        token_vec.push(Token::Command(CommandNode::build(
            &command[left_idx..cur_idx],
        )?));

        Ok(token_vec)
    }
}

pub struct Ast<'a> {
    tree: Vec<Node<'a>>,
}

impl<'a> Ast<'a> {
    const ROOT_IDX: usize = 0;

    pub fn new() -> Self {
        Ast { tree: Vec::new() }
    }

    pub fn get_tree(&self) -> &[Node<'_>] {
        &self.tree
    }

    pub fn insert(
        &mut self,
        token: Token<'a>,
        parent: Option<usize>,
        as_child: Option<Child>,
    ) -> usize {
        self.tree.push(Node::new(token, parent));
        let idx = self.tree.len() - 1;

        if let Some(parent) = parent {
            let Some(as_child) = as_child else {
                panic!("the node has parent, it has to be a child of some type");
            };
            let parent = &mut self.tree[parent];

            match as_child {
                Child::Left => {
                    if let Some(_) = parent.left {
                        panic!("can't assign left child when already one exists")
                    }
                    parent.left = Some(idx)
                }
                Child::Right => {
                    if let Some(_) = parent.right {
                        panic!("can't assign right child when already one exists")
                    }
                    parent.right = Some(idx)
                }
            }
        }
        idx
    }
}

pub struct Node<'a> {
    token: Token<'a>,
    pub left: Option<usize>,
    pub right: Option<usize>,
    parent: Option<usize>,
}

#[derive(PartialEq, Debug)]
pub enum Child {
    Left,
    Right,
}

impl<'a> Node<'a> {
    pub fn new(token: Token<'a>, parent: Option<usize>) -> Self {
        Node {
            token,
            left: None,
            right: None,
            parent,
        }
    }

    pub fn get_token(&self) -> &Token<'_> {
        &self.token
    }
}

#[derive(Debug)]
pub enum LexerError {
    LeadingSep,
    TrailingSep,
    TrailingRedirection,
    ConsecutiveSep,
    ConsecutiveRedirection,
}

fn lex_one_command(command: &str) -> Vec<&str> {
    const REDIRECTORS: [&str; 3] = [">>", ">", "<"];
    let command = command.trim();
    let command_len = command.len();

    let mut cur_idx = 0;
    let mut left_idx = 0;

    let mut intermediate = Vec::new();

    'outer: while cur_idx < command_len {
        for redir in REDIRECTORS {
            if command[cur_idx..].starts_with(redir) {
                let redir_len = redir.len();

                let mut rev_trav = cur_idx;
                if rev_trav != 0 {
                    rev_trav -= 1;
                    let mut fd_prefix = false;
                    while command[rev_trav..].starts_with(|c: char| c.is_ascii_digit()) {
                        if rev_trav == 0 {
                            fd_prefix = true;
                            break;
                        }
                        rev_trav -= 1;
                    }
                    if command[rev_trav..].starts_with(char::is_whitespace) {
                        rev_trav += 1;
                    } else if !fd_prefix {
                        rev_trav = cur_idx;
                    }
                }

                if left_idx != rev_trav {
                    intermediate.push(command[left_idx..rev_trav].trim());
                }
                intermediate.push(&command[rev_trav..cur_idx + redir_len]);

                left_idx = cur_idx + redir_len;
                cur_idx = left_idx;
                continue 'outer;
            }
        }

        // definitely not the start of command we had trimmed
        if command[cur_idx..].starts_with(char::is_whitespace) {
            if left_idx != cur_idx {
                intermediate.push(&command[left_idx..cur_idx].trim());
            }
            left_idx = cur_idx + 1;
        }
        cur_idx += 1;
    }

    if left_idx != cur_idx {
        intermediate.push(&command[left_idx..cur_idx].trim());
    }
    intermediate
}

pub fn parse_commandline<'a>(
    mut command_line: Vec<Token<'a>>,
    parent: Option<usize>,
    as_child: Option<Child>,
    level: u8,
    tree: &mut Ast<'a>,
) {
    if command_line.is_empty() {
        return;
    }

    const SEPARATORS: [(u8, Token); 4] = [
        (3, Token::Separator(Separators::CombineAlways)),
        (2, Token::Separator(Separators::CombineAnd)),
        (2, Token::Separator(Separators::CombineOr)),
        (1, Token::Separator(Separators::Pipe)),
    ];

    let sep_list: Vec<_> = SEPARATORS
        .into_iter()
        .filter_map(|(pre, op)| if pre == level { Some(op) } else { None })
        .collect();

    // guaranteed last not sep and no consecutive separators so idx != command_line.len()
    let Some(idx) = command_line
        .iter()
        .rposition(|token| sep_list.contains(token))
    else {
        if level > 1 {
            parse_commandline(command_line, parent, as_child, level - 1, tree);
        } else {
            assert_eq!(
                command_line.len(),
                1,
                "with no seps the command line should have only 1 cmd, but had {}",
                command_line.len()
            );
            tree.insert(command_line.into_iter().next().unwrap(), parent, as_child);
        }
        return;
    };
    let right_vec = command_line.split_off(idx + 1);
    let cur_idx = tree.insert(
        command_line
            .pop()
            .expect("the sep exists at idx, we just saw"),
        parent,
        as_child,
    );
    parse_commandline(command_line, Some(cur_idx), Some(Child::Left), level, tree);
    parse_commandline(
        right_vec,
        Some(cur_idx),
        Some(Child::Right),
        level - 1,
        tree,
    );
}

#[derive(Debug)]
pub struct OperationList<'a> {
    pub(crate) objects: Vec<Cow<'a, str>>, // Moo!
    pub(crate) separators: Vec<char>,
}

impl<'a> OperationList<'a> {
    pub fn return_command(&self) -> Option<&str> {
        match self.objects.get(0) {
            Some(slice) => Some(&**slice),
            None => None,
        }
    }
}

use rustix::process::{self, WaitOptions};
use std::ffi::CString;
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
            posix_spawn_file_actions_addopen(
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

fn execute_one_ext_command(command: &CommandNode<'_>) -> io::Result<i32> {
    let mut file_actions = PosixFileActions::build()?;

    for redirection in &command.redirectors {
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
        command.arg_list.get(0).expect("external command exists"),
        &file_actions,
        &command.arg_list,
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
        }
        _ => {}
    }
}

// pub fn execute_command(command: &OperationList) -> Result<ExitSignal, Box<dyn Error>> {
//     const BUILT_IN_COMMANDS: [&str; 2] = ["cd", "exit"];

//     let core_command = command.return_command().ok_or(io::Error::new(
//         ErrorKind::InvalidInput,
//         "Command not recognizable",
//     ))?;
//     let command_name = match core_command.split_whitespace().next() {
//         Some(command) => command,
//         None => return Ok(ExitSignal::Continue),
//     };

//     if BUILT_IN_COMMANDS.contains(&command_name) {
//         Ok(crate::builtins::handle_built_in(core_command)?)
//     } else {
//         let mut exec_command = Command::new(command_name);
//         let arguments = match core_command.find(' ') {
//             Some(index) => core_command[index..].split_whitespace(),
//             None => "".split_whitespace(),
//         };
//         exec_command.args(arguments).status()?;
//         Ok(ExitSignal::Continue)
//     }
// }
