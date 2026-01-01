use wmsh::builtins::ExitSignal;
use wmsh::userdetails::UserDetails;

fn main() -> Result<(), String> {
    let userdetails = match UserDetails::build() {
        Ok(userdetails) => userdetails,
        Err(error) => {
            return Err(error.to_string());
        }
    };

    loop {
        if let Err(error) = wmsh::cmd_handler::print_user_details(&userdetails) {
            return Err(error.to_string());
        }

        let mut command = String::new();
        let mut input_iter = match wmsh::cmd_handler::parse_command(&mut command) {
            Ok(input_iter) => input_iter,
            Err(error) => return Err(error.to_string()),
        };

        match wmsh::cmd_handler::execute_command(&mut input_iter) {
            Err(error) => {
                eprintln!("{}", error.to_string());
                continue;
            }
            Ok(ExitSignal::Continue) => continue,
            Ok(ExitSignal::Exit) => break,
        }
    }

    Ok(())
}
