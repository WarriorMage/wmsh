use std::env::{self, VarError};
use std::io::{self, Write};

pub struct UserDetails {
    pub(crate) user_name: String,
    pub(crate) device_name: String,
}

impl UserDetails {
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

    pub fn print_user_details(&self) -> Result<(), io::Error> {
        let path = env::current_dir()?;
        let display_path = path.to_string_lossy().into_owned();

        let home_directory = format!("/home/{}", self.user_name);
        let display_path = display_path.replace(&home_directory, "~");

        print!(
            "\x1b[32m{}@{}\x1b[0m:\x1b[33m{}\x1b[0m$ ",
            self.user_name, self.device_name, display_path
        );
        io::stdout().flush()?;
        Ok(())
    }
}
