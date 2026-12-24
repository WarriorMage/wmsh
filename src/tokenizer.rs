use crate::io_redirection::Redirector;

#[derive(Debug)]
pub enum LexerError {
    LeadingSep,
    TrailingSep,
    TrailingRedirection,
    ConsecutiveSep,
    ConsecutiveRedirection,
    ContainsNul,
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

#[derive(PartialEq, Eq, Debug)]
pub enum Token<'a> {
    Separator(Separators),
    Command(SingleCommand<'a>),
}

impl<'a> Token<'a> {
    pub fn tokenize_command_line(command: &'a str) -> Result<Vec<Self>, LexerError> {
        if command.is_empty() {
            return Ok(Vec::new());
        }
        if command.as_bytes().contains(&0){ // any valid token must not contain \0
            return Err(LexerError::ContainsNul);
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

                    token_vec.push(Token::Command(SingleCommand::build(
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
        token_vec.push(Token::Command(SingleCommand::build(
            &command[left_idx..cur_idx],
        )?));

        Ok(token_vec)
    }
}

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
pub struct SingleCommand<'a> {
    arg_list: Vec<&'a str>,
    redirectors: Vec<Redirector<'a>>,
}

impl<'a> SingleCommand<'a> {
    fn new() -> Self {
        Self {
            arg_list: Vec::new(),
            redirectors: Vec::new(),
        }
    }

    pub fn arg_list(&self) -> &[&str] {
        &self.arg_list
    }
    pub fn redirectors(&self) -> &[Redirector<'_>] {
        &self.redirectors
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
                        .push(Redirector::new(raw_fd, intermediate[idx + 1], redir));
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
