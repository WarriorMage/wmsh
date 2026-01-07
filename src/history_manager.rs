use std::collections::VecDeque;
use std::env;

pub struct CommandHistory {
    history: VecDeque<String>,
    position: usize,
    max_size: usize,
}

pub(crate) enum MovementType {
    Increment,
    Decrement,
}

impl CommandHistory {
    pub fn new() -> CommandHistory {
        let max_size = match env::var("WMSHHISTSIZE") {
            Ok(size_str) => size_str.parse().unwrap_or(500),
            Err(_) => 500,
        };
        CommandHistory {
            history: VecDeque::new(),
            position: 0,
            max_size,
        }
    }

    // Use an env to check max size, default 500 assumed -- to implement
    pub(crate) fn insert(&mut self, command: String) -> &str {
        if self.history.len() == self.max_size {
            self.history.pop_front();
        }
        self.history.push_back(command);
        self.position = self.history.len();
        self.history.back().expect("Can't be empty, just inserted")
    }
    pub(crate) fn change_position(&mut self, inc_or_dec: MovementType) {
        match inc_or_dec {
            MovementType::Increment => {
                if self.position < self.history.len() {
                    self.position += 1;
                }
            }
            MovementType::Decrement => {
                if self.position > 0 {
                    self.position -= 1;
                }
            }
        }
    }
    pub(crate) fn get_command(&self) -> &str {
        self.history
            .get(self.position)
            .expect("API makes sure position lies between 0 and length")
            .as_str()
    }
}
