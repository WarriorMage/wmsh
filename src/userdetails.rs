//! Contains logic needed to extract user details from env vars and to display them

use std::env::{self, VarError};
use std::io::{self, Write};

/// Struct to hold details regarding the user of the shell program.
pub struct UserDetails {
    user_name: String,
    device_name: String,
}

impl UserDetails {
    /// Builds a userdetails struct by fetching details like user and device names from environment 
    /// variables. Fails if the required sources can't be found.
    pub fn build() -> Result<Self, VarError> {
        let user_name = match env::var("LOGNAME") {
            Ok(user_name) => user_name,
            Err(x) => return Err(x),
        };
        let device_name = match env::var("NAME") {
            Ok(device_name) => device_name,
            Err(x) => return Err(x),
        };
        Ok(UserDetails {
            user_name,
            device_name,
        })
    }

    /// Takes in a ref to a built userdetails struct, and prints details beautifully to the terminal.
    /// Returns an error if it couldn't fetch some details or fails printing.
    pub fn print_user_details(&self) -> Result<(), io::Error> {
        let path = env::current_dir()?;
        // convert OsString lossily into String for display purposes
        let display_path = path.to_string_lossy().into_owned();

        // Derive the user's home directory and replace its occurrence in the
        // display path with ~
        let home_directory = format!("/home/{}", self.user_name);
        let display_path = display_path.replace(&home_directory, "~");

        print!(
            // \x1b - ASCII 27: Escape sequence marker
            // [32m - Foreground colour: Green
            // [33m - Foreground colour: Yellow
            // [0m - Reset formatting
            "\x1b[32m{}@{}\x1b[0m:\x1b[33m{}\x1b[0m$ ",
            self.user_name, self.device_name, display_path
        );
        // have to manually flush since stdout is line buffered and we are not
        // filling a line
        io::stdout().flush()?;
        Ok(())
    }
}
