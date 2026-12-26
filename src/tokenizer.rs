//! Lexes the raw string command into a set of tokens so it is easy to parse

use crate::io_redirection::Redirector;
use thiserror::Error;

/// Describes different types of errors that could be returned by the lexer / tokenizer wrt misplaced
/// separators and redirectors.
/// ## Example
/// ```
/// assert_eq!(Token::tokenize_command_line("&& cd"), Err(LexerError::LeadingSep));
/// ```
#[derive(Debug, Error)]
pub enum LexerError {
    #[error("Leading separator found")]
    LeadingSep,
    #[error("Trailing separator found")]
    TrailingSep,
    #[error("Missing redirection target")]
    TrailingRedirection,
    #[error("Consecutive separators found")]
    ConsecutiveSep,
    #[error("Consecutive redirections found")]
    ConsecutiveRedirection,
    #[error("Null byte found in input")]
    ContainsNul,
}

/// Takes in a SINGLE command with only arguments and redirections, and lexes it into an intermediate
/// representation of vector of words and redirectors for easy tokenization.
fn lex_one_command(command: &str) -> Vec<&str> {
    // intentionally placed longer redirectors first so longer redirectors aren't mistaken for repeated
    // smaller redirectors like >> as 2 >s
    const REDIRECTORS: [&str; 3] = [">>", ">", "<"];
    let command = command.trim();
    let command_len = command.len();

    let mut cur_idx = 0; // left_idx anchors to the start of an intermediate token, while cur_idx 
    let mut left_idx = 0; // traverses through it to figure out its boundary

    let mut intermediate = Vec::new();

    'outer: while cur_idx < command_len {
        for redir in REDIRECTORS {
            if command[cur_idx..].starts_with(redir) {
                let redir_len = redir.len();

                let mut rev_trav = cur_idx;
                if rev_trav != 0 {
                    rev_trav -= 1;
                    let mut fd_prefix = false;

                    // loop to find if a number precedes the redirector operator for fd redirection
                    while command[rev_trav..].starts_with(|c: char| c.is_ascii_digit()) {
                        if rev_trav == 0 {
                            // if the command starts with the number, don't check for preceding
                            // bytes, it IS an fd redir
                            fd_prefix = true;
                            break;
                        }
                        rev_trav -= 1;
                    }

                    // a whitespace should precede the number else the number is part of previous
                    // argument or redirection file (if the number is not the cmd leader)
                    if command[rev_trav..].starts_with(char::is_whitespace) {
                        // add 1 to get back to the first digit
                        rev_trav += 1;
                    // if it fails everything, roll back
                    } else if !fd_prefix {
                        rev_trav = cur_idx;
                    }
                }

                if left_idx != rev_trav {
                    intermediate.push(command[left_idx..rev_trav].trim()); // preceding int. token
                }
                intermediate.push(&command[rev_trav..cur_idx + redir_len]); // redirector

                left_idx = cur_idx + redir_len;
                cur_idx = left_idx;
                continue 'outer;
            }
        }

        // definitely not the start of command we had trimmed
        // detect the end of a int. token with a whitespace
        if command[cur_idx..].starts_with(char::is_whitespace) {
            // ignore repeating whitespaces
            if left_idx != cur_idx {
                intermediate.push(command[left_idx..cur_idx].trim());
            }
            left_idx = cur_idx + 1;
        }
        cur_idx += 1;
    }

    // avoid pushing a empty int. token which is possible if say, the string ends with a redirector
    // which is a malformed command which will be rejected anyways
    if left_idx != cur_idx {
        // push the last int. token after all redirectors and whitespaces not covered by the above loop
        intermediate.push(command[left_idx..cur_idx].trim());
    }
    intermediate
}

/// Describe the result of tokenizing the input, splits it into separators like &&, ; and commands
/// including redirections.
#[derive(PartialEq, Eq, Debug)]
pub enum Token<'a> {
    Separator(Separators),
    Command(SingleCommand<'a>),
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tokenizing_sep_works() {
        println!(
            "{:#?}",
            Token::tokenize_command_line("cat < input.txt && ls -l >> output.txt")
        );
    }
}

impl<'a> Token<'a> {
    /// Converts the given string command into a set of tokens. The tokens still refer to the portions
    /// owned by the input string. Returns a LexerError in case of unexpected sorts of input.
    /// ## Example
    /// ```
    /// use crate::tokenizer;
    /// assert_eq!(
    ///     Token::tokenize_command_line("cat < input.txt && ls -l >> output.txt"),
    ///     Ok(vec![
    ///         Token::Command(SingleCommand::build("cat < input.txt").unwrap()),
    ///         Token::Separator(Separators::CombineAnd),
    ///        Token::Command(SingleCommand::build("ls -l >> output.txt").unwrap()),
    ///     ])
    /// );
    /// ```
    pub fn tokenize_command_line(command: &'a str) -> Result<Vec<Self>, LexerError> {
        if command.is_empty() {
            return Ok(Vec::new());
        }
        if command.as_bytes().contains(&0) {
            // any valid token must not contain \0
            return Err(LexerError::ContainsNul);
        }

        // intentionally placed longer separators first so that || is not mistaken for 2 |s for example
        const DELIMITERS: [&str; 4] = ["&&", "||", ";", "|"];
        let command_len = command.len();
        let mut left_idx = 0; // again, anchors after the last tokenized entity while cur_idx explores.
        let mut token_vec = Vec::new();
        let mut cur_idx = 0;

        'outer: while cur_idx < command_len {
            for delim in DELIMITERS {
                if command[cur_idx..].starts_with(delim) {
                    if command[left_idx..cur_idx].trim().is_empty() {
                        return if left_idx == 0 {
                            // left_idx = 0, this is the first token
                            Err(LexerError::LeadingSep)
                        } else {
                            // we found a separator, but the previous token was a sep as well
                            Err(LexerError::ConsecutiveSep)
                        };
                    }

                    let delim_len = delim.len();

                    // tokenize the detected separator along with the previous command
                    token_vec.push(Token::Command(SingleCommand::build(
                        &command[left_idx..cur_idx], // the last token was built till left_idx
                    )?));
                    token_vec.push(Token::Separator(Separators::get_sep(
                        // <-- sep pushed last
                        &command[cur_idx..cur_idx + delim_len],
                    )));
                    left_idx = cur_idx + delim_len; // advance left_idx after the tokens built
                    cur_idx = left_idx;
                    continue 'outer;
                }
            }
            cur_idx += 1;
        }

        if left_idx == cur_idx {
            // the loop pushes sep last, and after the loop we are done means
            // the sep was pushed last which is not valid
            return Err(LexerError::TrailingSep);
        }
        token_vec.push(Token::Command(SingleCommand::build(
            // construct the remainder command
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
    /// Takes a string slice and returns the matching separator enum variant.
    /// ## Panics
    /// If you give non separator string slice, other than ; && || | as input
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

/// Struct representing a single command, holding a list of all arguments to the command, and
/// redirections to be applied.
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

    pub(crate) fn arg_list(&self) -> &[&str] {
        &self.arg_list
    }
    pub(crate) fn redirectors(&self) -> &[Redirector<'_>] {
        &self.redirectors
    }

    /// Takes in a single command string with redirectors, and returns a SingleCommand struct for parsing
    /// in case of success, or lexererror if the input is not as expected.
    // stupid user.
    pub(crate) fn build(command: &'a str) -> Result<Self, LexerError> {
        const REDIRECTORS: [&str; 3] = [">>", ">", "<"];
        let mut node = Self::new();
        // get easier intermediate representation of Vec<&str> for easier tokenizing
        let intermediate = lex_one_command(command);
        let intermediate_len = intermediate.len();

        let mut idx = 0;
        while idx < intermediate_len {
            let mut redirection_found = false;

            for redir in REDIRECTORS {
                // strip suffix returns Some with the prefix if the suffix is redir or none otherwise
                if let Some(fd_str) = intermediate[idx].strip_suffix(redir) {
                    if idx == intermediate_len - 1 {
                        return Err(LexerError::TrailingRedirection); // last token can't be redir
                    } else {
                        for redir in REDIRECTORS {
                            if intermediate[idx + 1].ends_with(redir) {
                                // is the next token a redir as well?
                                return Err(LexerError::ConsecutiveRedirection);
                            }
                        }
                    }

                    redirection_found = true;
                    let mut raw_fd = None;
                    if !fd_str.is_empty() {
                        // if fd no is provided like 9<, use it; else pass None for defaults
                        raw_fd = Some(fd_str.parse().expect("Should be parsable to RawFd"));
                    }
                    node.redirectors
                        .push(Redirector::new(raw_fd, intermediate[idx + 1], redir));
                    idx += 2; // push the token next to redirector as the target and advance
                    // index by 2, skipping it
                    break;
                }
            }

            // the intermediate token is not a redirector, or does not follow one. push it as an argument
            if !redirection_found {
                node.arg_list.push(intermediate[idx]);
                idx += 1;
            }
        }
        Ok(node)
    }
}
