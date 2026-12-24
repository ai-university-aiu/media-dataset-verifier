// Apply the attribute below to the next item - Purpose: Control how the compiler treats it
#[derive(Debug, Clone, PartialEq)]
// Define the enumeration called VerifierError - Purpose: One kind of failure for each failing exit code
pub enum VerifierError {
    // The configuration or schema is wrong - Purpose: Exit code two
    Configuration(String),
    // An input or location cannot be read - Purpose: Exit code three
    Unreadable(String),
    // Something unexpected failed - Purpose: Exit code four
    Internal(String),
}

// Implement the methods of VerifierError - Purpose: Give each failure its code and message
impl VerifierError {
    // Define a function called error_model_exit_code - Purpose: Translate a failure into the process exit code
    pub fn error_model_exit_code(&self) -> i32 {
        // Match on the kind - Purpose: Follow the specified exit codes
        match self { VerifierError::Configuration(_) => 2, VerifierError::Unreadable(_) => 3, VerifierError::Internal(_) => 4 }
    }
    // Define a function called error_model_message - Purpose: Give the text shown to the user
    pub fn error_model_message(&self) -> &str {
        // Match on the kind - Purpose: Every kind carries its own text
        match self { VerifierError::Configuration(text) | VerifierError::Unreadable(text) | VerifierError::Internal(text) => text }
    }
}
