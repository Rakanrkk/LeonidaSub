use std::env;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let json_out = args.iter().any(|a| a == "--json");
    match leonida_pack::run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            if json_out {
                if err
                    .downcast_ref::<leonida_pack::JsonReportedError>()
                    .is_none()
                {
                    println!("{}", leonida_pack::format_error_json(&err));
                }
            } else {
                eprintln!("Error: {err:#}");
            }
            ExitCode::FAILURE
        }
    }
}
