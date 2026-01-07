use std::io::{self, Write};

use crossterm::event::{self, Event, KeyCode};
use crossterm::terminal;

use crate::history_manager::{CommandHistory, MovementType};

struct TerminalRawMode;

impl TerminalRawMode {
    fn raw_mode() -> Result<TerminalRawMode, io::Error> {
        terminal::enable_raw_mode()?;
        Ok(TerminalRawMode)
    }
}

impl Drop for TerminalRawMode {
    fn drop(&mut self) {
        let _ = terminal::disable_raw_mode();
    }
}

fn clear_command(buffer: &mut String) -> Result<(), io::Error> {
    while !buffer.is_empty() {
        buffer.pop();
        print!("\x08 \x08");
        io::stdout().flush()?;
    }
    Ok(())
}

fn retrieve_history_cmd(buffer: &mut String, command_history: &CommandHistory) {
    let history_cmd = command_history.get_command();
    buffer.push_str(history_cmd);
    print!("{history_cmd}");
}

pub(crate) fn handle_input(
    buffer: &mut String,
    command_history: &mut CommandHistory,
) -> Result<(), io::Error> {
    let _raw_mode = TerminalRawMode::raw_mode();
    loop {
        match event::read()? {
            Event::Key(key) => match key.code {
                KeyCode::Char(cr) => {
                    buffer.push(cr);
                    print!("{}", cr);
                    io::stdout().flush()?;
                }
                KeyCode::Backspace => {
                    if !buffer.is_empty() {
                        buffer.pop();
                        print!("\x08 \x08");
                        io::stdout().flush()?;
                    }
                }
                KeyCode::Up => {
                    clear_command(buffer)?;
                    command_history.change_position(MovementType::Decrement);
                    retrieve_history_cmd(buffer, command_history);
                }
                KeyCode::Down => {
                    clear_command(buffer)?;
                    command_history.change_position(MovementType::Increment);
                    retrieve_history_cmd(buffer, command_history);
                }
                KeyCode::Enter => {
                    command_history.insert(buffer.clone());
                    print!("\r\n");
                    break;
                }
                _ => todo!(),
            },
            _ => todo!(),
        }
    }
    Ok(())
}
