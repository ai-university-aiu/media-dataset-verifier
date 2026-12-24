// Define a function called main - Purpose: Run the command line and exit with its code
fn main() {
    // Silence the default panic text - Purpose: A decoder that stops is caught and reported as damage
    std::panic::set_hook(Box::new(|_| {}));
    // Run with the process arguments - Purpose: Normal output goes to standard output
    let code = std::panic::catch_unwind(|| media_dataset_verifier::command_line::command_line_run(std::env::args().collect(), &mut std::io::stdout())).unwrap_or(4);
    // Exit with the code - Purpose: Build jobs read it
    std::process::exit(code);
}
