use wmsh::builtins::ExitSignal;
use wmsh::history_manager::HistoryManager;
use wmsh::io_redirection::RedirectInput;
use wmsh::io_redirection::RedirectOutput;
use wmsh::io_redirection::RedirectStage;
use wmsh::userdetails::UserDetails;

fn main() -> Result<(), String> {
    let mut command_history: HistoryManager = HistoryManager::new();
    let userdetails = match UserDetails::build() {
        Ok(userdetails) => userdetails,
        Err(error) => {
            return Err(error.to_string());
        }
    };

    'outer: loop {
        if let Err(error) = wmsh::cmd_handler::print_user_details(&userdetails) {
            return Err(error.to_string());
        }

        // if let Err(error) = wmsh::input_handler::handle_input(&mut command_history) {
        //     return Err(error.to_string());
        // }

        let command = match wmsh::input_handler::handle_input(&mut command_history) {
            Ok(command) => command,
            Err(error) => return Err(error.to_string()),
        };

        let inputs = match wmsh::cmd_handler::parse_command(&command) {
            Ok(inputs) => inputs,
            Err(error) => {
                eprintln!("{}", error.to_string());
                continue;
            }
        };

        for commands in &inputs.commands {
            let fds_before_reset = match wmsh::io_redirection::redirection_manager(
                RedirectInput::BeforeRedirect(commands),
                RedirectStage::Pre,
            ) {
                Ok(before_reset) => {
                    let RedirectOutput::BeforeReset(fds_before_reset) = before_reset else {
                        unreachable!();
                    };
                    fds_before_reset
                }
                Err(error) => {
                    eprintln!("{}", error.to_string());
                    continue;
                }
            };

            let exit_signal = match wmsh::cmd_handler::execute_command(commands) {
                Err(error) => {
                    eprintln!("{}", error.to_string());
                    continue;
                }
                Ok(signal) => signal,
            };

            match wmsh::io_redirection::redirection_manager(
                RedirectInput::AfterRedirect(fds_before_reset),
                RedirectStage::Post,
            ) {
                Ok(_) => (),
                Err(error) => return Err(error.to_string()),
            }

            if let ExitSignal::Exit = exit_signal {
                break 'outer;
            }
        }
    }

    Ok(())
}
