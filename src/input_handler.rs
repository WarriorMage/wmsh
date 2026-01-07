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

fn handle_arrows(
    command_history: &mut CommandHistory,
    inc_or_dec: MovementType,
) -> Result<(), io::Error> {
    let buffer = command_history.get_curpos_command();
    for _ in 0..buffer.len() {
        print!("\x08 \x08");
        io::stdout().flush()?;
    }

    command_history.change_position(inc_or_dec);
    print!("{}", command_history.get_curpos_command());
    io::stdout().flush()?;
    Ok(())
}

pub fn handle_input(command_history: &mut CommandHistory) -> Result<(), io::Error> {
    let _raw_mode = TerminalRawMode::raw_mode();

    loop {
        let inserted_string = command_history.get_curinp_command();

        match event::read()? {
            Event::Key(key) => match key.code {
                KeyCode::Char(cr) => {
                    inserted_string.push(cr);
                    print!("{}", cr);
                    io::stdout().flush()?;
                }
                KeyCode::Backspace => {
                    if !inserted_string.is_empty() {
                        inserted_string.pop();
                        print!("\x08 \x08");
                        io::stdout().flush()?;
                    }
                }
                KeyCode::Up => {
                    handle_arrows(command_history, MovementType::Decrement)?;
                }
                KeyCode::Down => {
                    handle_arrows(command_history, MovementType::Increment)?;
                }
                KeyCode::Enter => {
                    print!("\r\n");
                    command_history.add_entry();
                    break;
                }
                _ => todo!(),
            },
            _ => todo!(),
        }
    }
    Ok(())
}
