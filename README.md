<h1 align="center">WMSH — A Minimal Unix Shell in Rust</h1>

<p align="center">
  <b>WMSH</b> (Warrior Mage SHell) is a lightweight Unix-like shell written in Rust, featuring
  command execution, built-in commands, input/output redirection, pipes, and interactive
  line-editing with history support.
</p>

---

## ✨ Features

- Interactive shell prompt with user & directory display
- Execution of external system commands
- Built-in commands:
  - `cd` (with `~` expansion)
  - `exit`
- Input (`<`) and output (`>`) redirection
- Pipelining (`|`) via temporary files
- Command history navigation (↑ / ↓)
- In-line editing with cursor movement (← / →)
- Raw terminal mode handling
- Configurable history size via environment variable

---

## 🛠️ Tech Stack

- **Language:** Rust
- **Terminal Handling:** `crossterm`
- **Low-level I/O:** `rustix`
- **Error Handling:** `thiserror`

---

## 📁 Project Structure

wmsh/
├── src/
│ ├── main.rs # Shell entry point and execution loop
│ ├── lib.rs # Module declarations
│ ├── userdetails.rs # User and device information
│ ├── builtins.rs # Built-in shell commands
│ ├── cmd_handler.rs # Command parsing and execution
│ ├── input_handler.rs # Raw terminal input & editing
│ ├── history_manager.rs # Command history management
│ └── io_redirection.rs # I/O redirection logic
└── Cargo.toml


---

## ▶️ How It Works (High-Level)

1. **Prompt Rendering**
   - Displays `username@device:cwd$` with ANSI colors
   - Home directory is shortened to `~`

2. **Input Handling**
   - Terminal switched to raw mode
   - Supports character insertion, deletion, cursor movement
   - Command history navigation with arrow keys

3. **Command Parsing**
   - Splits input based on special characters: `<`, `>`, `|`
   - Each pipeline stage is converted into an executable unit

4. **Execution**
   - Built-ins are handled internally
   - External commands use `std::process::Command`
   - Pipes are implemented using temporary files

5. **I/O Redirection**
   - File descriptors are duplicated and restored safely
   - Supports chaining of redirections and pipes

---

## ⌨️ Built-in Commands

| Command | Description |
|-------|-------------|
| `cd <path>` | Change working directory |
| `exit` | Exit the shell |

---

## ⚙️ Environment Variables

| Variable | Purpose | Default |
|--------|--------|---------|
| `WMSHHISTSIZE` | Maximum history size | `500` |
| `LOGNAME` | Username for prompt | system value |
| `NAME` | Device name for prompt | system value |

---

## 🚧 Limitations

- Pipes implemented via temporary files (not true UNIX pipes)
- No background execution (`&`) yet
- No signal handling (Ctrl+C, Ctrl+Z)
- Limited special key support
- No globbing or variable expansion

---

## 📌 Future Improvements

- Native pipe support using OS pipes
- Signal handling
- Auto-completion
- Command aliases
- Environment variable expansion
- Background jobs & job control

---

## 📄 License

This project is licensed under the **MIT License**.
See the [LICENSE](LICENSE) file for details.

---

<p align="center">
  Built with ❤️ and Rust
</p>
