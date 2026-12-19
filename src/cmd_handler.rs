use std::borrow::Cow;
use std::collections::HashSet;
use std::error::Error;
use std::io::{self, ErrorKind};
use std::process::Command;

use crate::builtins::ExitSignal;

const BUILT_IN_COMMANDS: [&str; 2] = ["cd", "exit"];

#[derive(PartialEq, Eq, Hash)]
enum Separators {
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

#[derive(PartialEq, Eq, Hash)]
enum Redirectors<'a> {
    RedirectIn(&'a str),
    RedirectOutTrunc(&'a str),
    RedirectOutApp(&'a str),
}

impl<'a> Redirectors<'a> {
    fn new(redir_string: &str, redir_arg: &'a str) -> Self {
        match redir_string {
            ">>" => Self::RedirectOutApp(redir_arg),
            ">" => Self::RedirectOutTrunc(redir_arg),
            "<" => Self::RedirectIn(redir_arg),
            _ => panic!("Expected a redirector, found {redir_string}"),
        }
    }
}

#[derive(PartialEq, Eq, Hash)]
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
            if REDIRECTORS.contains(&intermediate[idx]) {
                if idx == intermediate_len - 1 {
                    return Err(LexerError::TrailingRedirection);
                } else if REDIRECTORS.contains(&intermediate[idx + 1]) {
                    return Err(LexerError::ConsecutiveRedirection);
                }

                node.redirectors
                    .push(Redirectors::new(intermediate[idx], intermediate[idx + 1]));
                idx += 2;
            } else {
                node.arg_list.push(intermediate[idx]);
                idx += 1;
            }
        }
        Ok(node)
    }
}

#[derive(PartialEq, Eq, Hash)]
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

    fn insert(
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
                if left_idx != cur_idx {
                    intermediate.push(command[left_idx..cur_idx].trim());
                }
                intermediate.push(&command[cur_idx..cur_idx + redir_len]);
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

    intermediate.push(&command[left_idx..cur_idx].trim());
    intermediate
}

pub fn parse_commandline<'a>(
    mut command_line: Vec<Token<'a>>,
    parent: Option<usize>,
    as_child: Option<Child>,
    level: u8,
    tree: &mut Ast<'a>,
) {
    // let mut command = command.trim();
    const SEPARATORS: [(u8, Token); 4] = [
        (3, Token::Separator(Separators::CombineAlways)),
        (2, Token::Separator(Separators::CombineAnd)),
        (2, Token::Separator(Separators::CombineOr)),
        (1, Token::Separator(Separators::Pipe)),
    ];

    let sep_list: HashSet<_> = SEPARATORS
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
    todo!()
}

pub fn execute_command(command: &OperationList) -> Result<ExitSignal, Box<dyn Error>> {
    let core_command = command.return_command().ok_or(io::Error::new(
        ErrorKind::InvalidInput,
        "Command not recognizable",
    ))?;
    let command_name = match core_command.split_whitespace().next() {
        Some(command) => command,
        None => return Ok(ExitSignal::Continue),
    };

    if BUILT_IN_COMMANDS.contains(&command_name) {
        Ok(crate::builtins::handle_built_in(core_command)?)
    } else {
        let mut exec_command = Command::new(command_name);
        let arguments = match core_command.find(' ') {
            Some(index) => core_command[index..].split_whitespace(),
            None => "".split_whitespace(),
        };
        exec_command.args(arguments).status()?;
        Ok(ExitSignal::Continue)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lexing_works() {
        assert_eq!(
            lex_one_command("ls -l>>>input.txt "),
            vec!["ls", "-l", ">>", ">", "input.txt"]
        );
    }
}
