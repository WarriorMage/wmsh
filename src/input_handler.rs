use std::io::{self, Write};

use crossterm::event::{self, Event, KeyCode};
use crossterm::terminal;

use crate::history_manager::{HistoryManager, MovementType};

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
    history_manager: &mut HistoryManager,
    inc_or_dec: MovementType,
) -> Result<(), io::Error> {
    let buffer = &history_manager.edit_buffer;
    for _ in 0..buffer.len() {
        print!("\x1b[1D \x1b[1D");
    }
    *history_manager.command_history.get_mut_curpos_command() = buffer.clone();

    history_manager.command_history.change_position(inc_or_dec);
    history_manager.edit_buffer = history_manager.command_history.get_mut_curpos_command().clone();
    print!("{}", history_manager.edit_buffer);
    io::stdout().flush()?;
    Ok(())
}

fn move_cursor_position(cursor_pos: &mut usize, move_type: MovementType) {
    if move_type == MovementType::Decrement {
        if *cursor_pos > 0 {
            *cursor_pos = *cursor_pos - 1
        }
    } else {
        *cursor_pos = *cursor_pos + 1
    }
}

pub fn handle_input(history_manager: &mut HistoryManager) -> Result<String, io::Error> {
    let _raw_mode = TerminalRawMode::raw_mode()?;
    let mut cursor_pos = 0;
    let mut update_pos = true;

    loop {
        let inserted_string = &mut history_manager.edit_buffer;
        cursor_pos = match update_pos {
            false => cursor_pos,
            true => inserted_string.len(),
        };
        update_pos = false;

        match event::read()? {
            Event::Key(key) => match key.code {
                KeyCode::Char(cr) => {
                    inserted_string.insert(cursor_pos, cr);
                    // unwrap() with the same assertion as above.
                    print!("{}", &inserted_string[cursor_pos..]);
                    for _ in 0..inserted_string[cursor_pos..].len() - 1 {
                        print!("\x1b[1D");
                    }
                    move_cursor_position(&mut cursor_pos, MovementType::Increment);
                    io::stdout().flush()?;
                }
                KeyCode::Backspace => {
                    if cursor_pos > 0 {
                        inserted_string.remove(cursor_pos - 1);
                        move_cursor_position(&mut cursor_pos, MovementType::Decrement);
                        print!("\x1b[1D{} ", &inserted_string[cursor_pos..]);
                        for _ in 0..=inserted_string[cursor_pos..].len() {
                            print!("\x1b[1D");
                        }
                        io::stdout().flush()?;
                    }
                }
                KeyCode::Delete => {
                    if cursor_pos < inserted_string.len() {
                        inserted_string.remove(cursor_pos);
                        print!("{} ", &inserted_string[cursor_pos..]);
                        for _ in 0..=inserted_string[cursor_pos..].len() {
                            print!("\x1b[1D");
                        }
                        io::stdout().flush()?;
                    }
                }
                KeyCode::Up => {
                    handle_arrows(history_manager, MovementType::Decrement)?;
                    update_pos = true;
                }
                KeyCode::Down => {
                    handle_arrows(history_manager, MovementType::Increment)?;
                    update_pos = true;
                }
                KeyCode::Enter => {
                    print!("\r\n");
                    let current_command = history_manager.command_history.get_mut_curpos_command();
                    *current_command = history_manager.edit_buffer.clone();
                    let ret_string = current_command.clone();
                    *history_manager.command_history.get_mut_curinp_command() = current_command.clone();
                    history_manager.edit_buffer.clear();
                    history_manager.command_history.add_entry();
                    return Ok(ret_string);
                }
                KeyCode::Left => {
                    if cursor_pos > 0 {
                        print!("\x1b[1D");
                        move_cursor_position(&mut cursor_pos, MovementType::Decrement);
                        io::stdout().flush()?;
                    }
                }
                KeyCode::Right => {
                    if cursor_pos < inserted_string.len() {
                        print!("\x1b[1C");
                        move_cursor_position(&mut cursor_pos, MovementType::Increment);
                        io::stdout().flush()?;
                    }
                }
                _ => todo!("Wait, I will implement this key soon!"),
            },
            _ => todo!("Non keyboard interaction like resizing has not been implemented yet."),
        }
    }
}
