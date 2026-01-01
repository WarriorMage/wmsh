use std::env::{self, VarError};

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
}
