use crate::tokenizer::{Separators, SingleCommand, Token};

pub enum Combiner {
    CombineAlways,
    CombineAnd,
    CombineOr,
}

impl TryFrom<Separators> for Combiner {
    type Error = ();

    fn try_from(value: Separators) -> Result<Self, Self::Error> {
        match value {
            Separators::CombineAlways => Ok(Self::CombineAlways),
            Separators::CombineAnd => Ok(Self::CombineAnd),
            Separators::CombineOr => Ok(Self::CombineOr),
            Separators::Pipe => Err(()),
        }
    }
}

pub enum Node<'a> {
    CombinerNode {
        combiner: Combiner,
        left: usize,
        right: usize,
    },
    PipelineNode {
        pipeline: Vec<SingleCommand<'a>>,
    },
    CommandNode(SingleCommand<'a>),
}

pub struct Ast<'a> {
    root: Option<usize>,
    tree: Vec<Node<'a>>,
}

impl<'a> Ast<'a> {
    pub fn new() -> Self {
        Ast {
            root: None,
            tree: Vec::new(),
        }
    }

    pub fn root(&self) -> Option<usize> {
        self.root
    }

    pub fn tree(&self) -> &[Node<'_>] {
        &self.tree
    }

    pub fn insert(&mut self, node: Node<'a>) -> usize {
        self.tree.push(node);
        self.tree.len() - 1
    }
}

fn build_pipeline<'a>(command_line: Vec<Token<'a>>) -> Vec<SingleCommand<'a>> {
    let cmd_iter = command_line.into_iter().filter_map(|tok| match tok {
        Token::Command(cmd_node) => Some(cmd_node),
        Token::Separator(Separators::Pipe) => None,
        _ => panic!("should call this fn only after resolving other separators"),
    });
    let mut pipeline_vec = Vec::new();
    for cmd in cmd_iter {
        pipeline_vec.push(cmd);
    }
    pipeline_vec
}

// Input should be a non empty command line
fn parse_subtree<'a>(mut command_line: Vec<Token<'a>>, level: u8, tree: &mut Ast<'a>) -> usize {
    if level == 1 {
        let pipeline = build_pipeline(command_line);
        if pipeline.len() == 1 {
            return tree.insert(Node::CommandNode(
                pipeline.into_iter().next().expect("length is 1"),
            ));
        }
        return tree.insert(Node::PipelineNode { pipeline });
    }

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

    // guaranteed last not sep and no consecutive separators so idx != command_line.len()
    let Some(idx) = command_line
        .iter()
        .rposition(|token| sep_list.contains(token))
    else {
        return parse_subtree(command_line, level - 1, tree);
    };

    let right_vec = command_line.split_off(idx + 1);
    let Token::Separator(sep) = command_line
        .pop()
        .expect("the sep exists at idx, we just saw")
    else {
        unreachable!("level > 0, should be a separator");
    };

    let left = parse_subtree(command_line, level, tree);
    let right = parse_subtree(right_vec, level - 1, tree);
    tree.insert(Node::CombinerNode {
        combiner: sep.try_into().expect("should only feed in combiner seps"),
        left,
        right,
    })
}

pub fn parse_commandline(command_line: Vec<Token<'_>>) -> Ast<'_> {
    let mut tree = Ast::new();
    if !command_line.is_empty() {
        tree.root = Some(parse_subtree(command_line, 3, &mut tree));
    }
    tree
}
