//! Parses the lexed set of tokens into an abstract binary search Tree

use crate::tokenizer::{Separators, SingleCommand, Token};

/// Defines and, or, always combiners at the parser level. Separators type including pipe was good for
/// the lexer, but this stage needs more distinction, as 'pipe' is not a combiner and has distinct logic.
pub enum Combiner {
    CombineAlways,
    CombineAnd,
    CombineOr,
}

impl TryFrom<Separators> for Combiner {
    type Error = (); // no error type as we have no info to pass, only that an error occurred.

    /// Try to convert tokenizer separator -> parser combiner, failing only for pipes as it isn't one.
    fn try_from(value: Separators) -> Result<Self, Self::Error> {
        match value {
            Separators::CombineAlways => Ok(Self::CombineAlways),
            Separators::CombineAnd => Ok(Self::CombineAnd),
            Separators::CombineOr => Ok(Self::CombineOr),
            Separators::Pipe => Err(()),
        }
    }
}

/// Represents an AST node which can contain combiners, pipelines, and single commands. Owned by the AST.
pub(crate) enum Node<'a> {
    CombinerNode {
        combiner: Combiner,
        left: usize,
        right: usize,
    },
    PipelineNode {
        // i am using singlecommand type for now for simplicity, as pipelines can only contain single
        // commands as members, but this can be extended to contain usize, then pipelines can refer
        // to multiple types of nodes in the arena, but requires more matching and invariants.
        pipeline: Vec<SingleCommand<'a>>,
    },
    CommandNode(SingleCommand<'a>),
}

/// The 'grand' tree type. Owns all the nodes, maintaining an arena of indices in a vector. Also stores
/// the root directly for easy traversal. The ultimate goal of this module is to produce a value of this
/// type correctly so the executor can use it.
pub struct Ast<'a> {
    root: Option<usize>,
    tree: Vec<Node<'a>>,
}

impl<'a> Ast<'a> {
    // creates an empty ast. Represents an empty command. Parser can build upon this.
    // do NOT make this public. always expose through a parse command type of function.
    fn new() -> Self {
        Ast {
            root: None,
            tree: Vec::new(),
        }
    }

    // public getters to get read only access to tree internals
    pub(crate) fn root(&self) -> Option<usize> {
        self.root
    }

    pub(crate) fn tree(&self) -> &[Node<'_>] {
        &self.tree
    }

    /// insert a new node into the arena based tree. the tree consumes the node, and returns the index
    /// into which it was inserted into.
    fn insert(&mut self, node: Node<'a>) -> usize {
        self.tree.push(node);
        self.tree.len() - 1
    }
}

/// Receive a tokens of commands on level 1 of parsing, and returns a vector of commands which were
/// separated by a pipe token so a pipeline node can own them.
/// ## Panics
/// If other seps like && || are in the token list. They should have been parsed before calling this fn.
fn build_pipeline<'a>(command_line: Vec<Token<'a>>) -> Vec<SingleCommand<'a>> {
    let cmd_iter = command_line.into_iter().filter_map(|tok| match tok {
        Token::Command(cmd_node) => Some(cmd_node),
        Token::Separator(Separators::Pipe) => None, // ignore pipe tokens, we are making a pipeline node
        _ => panic!("should call this fn only after resolving other separators"),
    });
    let mut pipeline_vec = Vec::new();
    for cmd in cmd_iter {
        pipeline_vec.push(cmd);
    }
    // A | B | C => Node(|) -> owns: vec![A, B, C] (conceptually)
    pipeline_vec
}

/// Recursive function, which takes a vector of tokens and parses into an AST, inserting into the 
/// supplied tree.
/// ## Panics
/// If you provide an empty command line. The caller should ensure to handle that case separately.
fn parse_subtree<'a>(mut command_line: Vec<Token<'a>>, level: u8, tree: &mut Ast<'a>) -> usize {
    // Input should be a non empty command line
    assert!(!command_line.is_empty());

    // if level is 1, build a pipeline node with a vector of all the contained commands
    if level == 1 {
        let pipeline = build_pipeline(command_line);
        if pipeline.len() == 1 {
            // if only one command is present in level 1, there is no pipe, so it should be a single
            // command node
            return tree.insert(Node::CommandNode(
                pipeline.into_iter().next().expect("length is 1"),
            ));
        }
        // more than one command -> pipeline
        return tree.insert(Node::PipelineNode { pipeline });
    }

    // build the required list of separators appropriately for the level
    let sep_list = if level == 3 {
        vec![Token::Separator(Separators::CombineAlways)]
    } else if level == 2 {
        vec![
            Token::Separator(Separators::CombineAnd),
            Token::Separator(Separators::CombineOr),
        ]
    } else {
        panic!("lvl 1 handled above, only 2 and 3 are allowed")
    };

    // guaranteed last not sep and no consecutive separators so idx != command_line.len() - 1
    let Some(idx) = command_line
        .iter()
        .rposition(|token| sep_list.contains(token))
    else {
        // descend a level if no sep of current level found
        return parse_subtree(command_line, level - 1, tree);
    };

    // because no consecutive seps, and no trailing seps right_vec should be non empty
    let right_vec = command_line.split_off(idx + 1);
    let Token::Separator(sep) = command_line
        .pop()
        .expect("the sep exists at idx, we just saw")
    else {
        unreachable!("level > 0, should be a separator");
    };

    let left = parse_subtree(command_line, level, tree);    // left portion may have more seps in same
    // level but NOT in right since we already parsed all such seps in right before arriving here
    let right = parse_subtree(right_vec, level - 1, tree);
    tree.insert(Node::CombinerNode {
        combiner: sep.try_into().expect("should only feed in combiner seps"),
        left,
        right,
    })
}

// The public interface of the module. must be maintained correct.
/// Gets in a list of tokens and parses it into an AST, and returns the formed AST.
pub fn parse_commandline(command_line: Vec<Token<'_>>) -> Ast<'_> {
    let mut tree = Ast::new();
    // if command line is empty, return a fresh AST, do NOT pass it in this function.
    if !command_line.is_empty() {
        tree.root = Some(parse_subtree(command_line, 3, &mut tree));
    }
    tree
}
