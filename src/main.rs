// use wmsh::builtins::ExitSignal;
// use wmsh::cmd_handler::RedirectInput;
// use wmsh::cmd_handler::RedirectOutput;
// use wmsh::cmd_handler::RedirectStage;
// use wmsh::userdetails::UserDetails;

fn main(){}
// fn main() -> Result<(), String> {
//     let userdetails = match UserDetails::build() {
//         Ok(userdetails) => userdetails,
//         Err(error) => {
//             return Err(error.to_string());
//         }
//     };

//     loop {
//         if let Err(error) = wmsh::cmd_handler::print_user_details(&userdetails) {
//             return Err(error.to_string());
//         }

//         let mut command = String::new();
//         let inputs_pre = match wmsh::cmd_handler::parse_command(&mut command) {
//             Ok(inputs) => inputs,
//             Err(error) => return Err(error.to_string()),
//         };
//         let mut command = inputs_pre.return_command().clone();

//         let fds_before_reset = match wmsh::cmd_handler::redirection_manager(
//             RedirectInput::BeforeRedirect(inputs_pre),
//             RedirectStage::Pre,
//         ) {
//             Ok(before_reset) => {
//                 let RedirectOutput::BeforeReset(fds_before_reset) = before_reset else {
//                     unreachable!();
//                 };
//                 fds_before_reset
//             }
//             Err(error) => return Err(error.to_string()),
//         };

//         let exit_signal = match wmsh::cmd_handler::execute_command(&mut command) {
//             Err(error) => {
//                 eprintln!("{}", error.to_string());
//                 continue;
//             }
//             Ok(signal) => signal,
//         };

//         match wmsh::cmd_handler::redirection_manager(
//             RedirectInput::AfterRedirect(fds_before_reset),
//             RedirectStage::Post,
//         ) {
//             Ok(_) => (),
//             Err(error) => return Err(error.to_string()),
//         }

//         if let ExitSignal::Exit = exit_signal {
//             break;
//         }
//     }

//     Ok(())
// }
