use std::collections::VecDeque;
use std::env;

pub struct CommandHistory {
    history: VecDeque<String>,
    position: usize,
    max_size: usize,
}

pub struct HistoryManager{
    pub command_history: CommandHistory,
    pub edit_buffer: String,
}

impl HistoryManager{
    pub fn new() -> HistoryManager{
        HistoryManager { command_history: CommandHistory::new(), edit_buffer: String::new() }
    }
}

#[derive(PartialEq)]
pub(crate) enum MovementType {
    Increment,
    Decrement,
}

impl CommandHistory {
    fn new() -> CommandHistory {
        let max_size = match env::var("WMSHHISTSIZE") {
            Ok(size_str) => size_str.parse().unwrap_or(500),
            Err(_) => 500,
        };

        let mut new_history = CommandHistory {
            history: VecDeque::new(),
            position: 0,
            max_size,
        };
        new_history.add_entry();
        new_history
    }

    // Use an env to check max size, default 500 assumed -- to implement
    pub(crate) fn add_entry(&mut self) -> &str {
        if self.history.len() == self.max_size {
            self.history.pop_front();
        }
        self.history.push_back(String::new());
        self.position = self.history.len() - 1;
        self.history.back().expect("Can't be empty, just inserted")
    }

    pub(crate) fn change_position(&mut self, inc_or_dec: MovementType) {
        match inc_or_dec {
            MovementType::Increment => {
                if self.position < self.history.len() - 1 {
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
    pub(crate) fn get_curinp_command(&mut self) -> &mut String {
        self.history
            .get_mut(self.history.len() - 1)
            .expect("self.history.len() - 1 is within valid bounds, as constructor inserts an element anyways")
    }
    pub(crate) fn get_curpos_command(&mut self) -> &mut String {
        self.history
            .get_mut(self.position)
            .expect("API guarantees position is within bounds.")
    }
    pub fn get_last_command(&mut self) -> &String {
        self.history
            .get(self.history.len() - 2)
            .expect("Not meant to be used without atleast entering one command.")
    }
}
