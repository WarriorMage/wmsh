<h1 align="center">WMSH — A Minimal Unix Shell in Rust</h1>

<p align="center">
  <b>WMSH</b> (Warrior Mage SHell) is a lightweight shell for Unix-like systems written in Rust, featuring
  command execution, built-in commands, input/output redirection, pipes, and interactive
  line-editing with history support.
</p>

---

## ❔ To use
   To use this program, clone the repository, then cd into the directory, and type `cargo run` once you 
   got the requirements. The dependencies should be built automatically, thanks to Cargo, and the shell 
   launches.

## 💾 Requirements

- The Rust Compiler and Cargo (latest stable version recommended)
- Linux (other Unix-like systems may work but are untested)

## ✨ Features

- Interactive shell prompt with user & directory display
- Execution of external system commands with fork-exec-wait mechanism
- Built-in commands: cd and exit
- Input (`<`), truncating (`>`) and appending (`>>`) output redirection of arbitrary file descriptors
- Pipelining (`|`) via kernel buffers for concurrent execution
- Chaining of commands through (`&&`), (`||`) and (`;`) operators
- Command history navigation (↑ / ↓)
- In-line editing with cursor movement (← / →)
- Raw terminal mode handling

---

## 🛠️ Tech Stack

- **Language:** Rust
- **Terminal Handling:** `crossterm`
- **Safe Rust process & I/O management:** `rustix`
- **Error Handling:** `thiserror`
- **Low-level syscalls:** `libc`

---

## 📁 Project Structure

```
wmsh/
├── src/
│   ├── main.rs               # Shell entry point and execution loop
│   ├── lib.rs                # Module declarations
│   ├── userdetails.rs        # User and device information
│   ├── builtins.rs           # Built-in shell commands
│   ├── tokenizer.rs          # Lexes raw string command into recognizable tokens
│   ├── parser.rs             # Parses the tokens into an AST
│   ├── executor.rs           # Executes different types of nodes like command, pipeline, combiners
│   ├── process_handler.rs    # Low level fork-exec-wait mechanism
│   ├── input_handler.rs      # Raw terminal input & editing
│   ├── history_manager.rs    # Command history management
│   └── io_redirection.rs     # I/O redirection logic
└── Cargo.toml etc..,
```

---

## ▶️ How It Works (High-Level)

1. **Prompt Rendering**
   - Displays `username@device:cwd$` with ANSI colors
   - Home directory is shortened to `~`

2. **Input Handling**
   - Terminal switched to raw mode
   - Supports character insertion, deletion, cursor movement
   - Command history navigation with arrow keys

3. **Lexing**:
   - Input raw string is converted into a vector of string slices
   - The string slices are identified as different types of tokens

4. **Command Parsing**
   - Recursively split the list of tokens according to operator precedence
   - Builds an AST with commands and pipelines as leaf

5. **Execution**
   - Built-ins are handled internally
   - External commands use libc syscalls and execute as a child
   - Pipes are implemented using rustix and processes run concurrently

6. **I/O Redirection**
   - File descriptors are duplicated and restored safely as required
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

- Not a scripting language yet, no conditionals and loops
- No background execution (`&`) yet
- No signal handling (Ctrl+C, Ctrl+Z)
- No autocompletion with TAB keys
- No subshell support or quoting
- No globbing or variable expansion

---

## 📌 Future Improvements

- Variables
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
