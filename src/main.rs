use wmsh::executor;
use wmsh::history_manager::HistoryManager;
use wmsh::input_handler;
use wmsh::parser;
use wmsh::tokenizer::Token;
use wmsh::userdetails::UserDetails;

fn main() -> Result<!, String> {
    // Data structure to store all commands previously executed, along with traversal logic
    let mut command_history: HistoryManager = HistoryManager::new();
    let userdetails = match UserDetails::build() {
        Ok(userdetails) => userdetails,
        Err(error) => {
            return Err(error.to_string());
        }
    };

    loop {
        if let Err(error) = UserDetails::print_user_details(&userdetails) {
            return Err(error.to_string());
        }

        let command = match input_handler::handle_input(&mut command_history) {
            Ok(command) => command,
            Err(error) => return Err(error.to_string()),
        };

        let tokens = match Token::tokenize_command_line(&command) {
            Ok(tokens) => tokens,
            Err(error) => {
                eprintln!("{}", error.to_string());
                continue;
            }
        };

        let ast = parser::parse_commandline(tokens);

        // haven't yet used the top level exit status
        let _ = executor::execute_command_line(&ast);
    }

    // user will use exit command to manually exit, that is why the success return type is !
}
