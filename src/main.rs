use std::process;

use agent_sandbox::cli::parse_cli;
use agent_sandbox::report::to_json;
use agent_sandbox::runner::run_sandboxed;

fn main() {
    let opts = parse_cli().unwrap_or_else(|e| {
        eprintln!("Argument error: {}", e);
        process::exit(2);
    });

    match run_sandboxed(&opts.config) {
        Ok(res) => {
            if opts.json_output {
                println!("{}", to_json(&res));
            } else {
                print!("{}", res.stdout);
                eprint!("{}", res.stderr);
            }
            if res.timed_out {
                process::exit(124);
            }
            process::exit(res.exit_code);
        }
        Err(e) => {
            eprintln!("Sandbox launch error: {}", e);
            process::exit(1);
        }
    }
}
