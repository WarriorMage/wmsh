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
    *history_manager.command_history.get_curpos_command() = buffer.clone();

    history_manager.command_history.change_position(inc_or_dec);
    history_manager.edit_buffer = history_manager.command_history.get_curpos_command().clone();
    print!("{}", history_manager.edit_buffer);
    io::stdout().flush()?;
    Ok(())
}

fn move_cursor_position(cursor_pos: &mut Option<usize>, move_type: MovementType) {
    match cursor_pos {
        Some(x) => {
            if move_type == MovementType::Decrement {
                if *x > 0 {
                    *x = *x - 1
                }
            } else {
                *x = *x + 1
            }
        }
        None => unreachable!(
            "Every loop iteration sets Some for cursor_pos and this function is only used inside it."
        ),
    }
}

fn clear_and_print() {
    todo!();
}

pub fn handle_input(history_manager: &mut HistoryManager) -> Result<String, io::Error> {
    let _raw_mode = TerminalRawMode::raw_mode()?;
    let mut cursor_pos = None;

    loop {
        let inserted_string = &mut history_manager.edit_buffer;
        cursor_pos = match cursor_pos {
            Some(val) => Some(val),
            None => Some(inserted_string.len()),
        };
        

        match event::read()? {
            Event::Key(key) => match key.code {
                KeyCode::Char(cr) => {
                    inserted_string.insert(
                        cursor_pos
                            .expect("Cursor logic ensures the index lie within valid bounds."),
                        cr,
                    );
                    print!("{}", cr);
                    move_cursor_position(&mut cursor_pos, MovementType::Increment);
                    io::stdout().flush()?;
                }
                KeyCode::Backspace => {
                    if !inserted_string.is_empty() && cursor_pos > Some(0) {
                        inserted_string.remove(
                            cursor_pos.expect(
                                "Right key logic ensures the cursor_pos will be within bounds.",
                            ) - 1,
                        );
                        print!("\x1b[1D \x1b[1D");
                        move_cursor_position(&mut cursor_pos, MovementType::Decrement);
                        io::stdout().flush()?;
                    }
                }
                KeyCode::Up => {
                    handle_arrows(history_manager, MovementType::Decrement)?;
                }
                KeyCode::Down => {
                    handle_arrows(history_manager, MovementType::Increment)?;
                }
                KeyCode::Enter => {
                    print!("\r\n");
                    let current_command = history_manager.command_history.get_curpos_command();
                    *current_command = history_manager.edit_buffer.clone();
                    let ret_string = current_command.clone();
                    *history_manager.command_history.get_curinp_command() = current_command.clone();
                    history_manager.edit_buffer.clear();
                    history_manager.command_history.add_entry();
                    return Ok(ret_string);
                }
                KeyCode::Left => {
                    if cursor_pos > Some(0) {
                        print!("\x1b[1D");
                        move_cursor_position(&mut cursor_pos, MovementType::Decrement);
                        io::stdout().flush()?;
                    }
                }
                KeyCode::Right => {
                    if cursor_pos < Some(inserted_string.len()) {
                        print!("\x1b[1C");
                        move_cursor_position(&mut cursor_pos, MovementType::Increment);
                        io::stdout().flush()?;
                    }
                }
                _ => todo!(),
            },
            _ => todo!(),
        }
    }
}
