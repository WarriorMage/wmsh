use crate::tokenizer::{Separators, Token};

pub struct Ast<'a> {
    tree: Vec<Node<'a>>,
}

impl<'a> Ast<'a> {
    pub const ROOT_IDX: usize = 0;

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
