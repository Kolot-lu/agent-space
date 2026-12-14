//! Provider CLI login / logout adapters and auth-status parsing.

mod claude;
mod cli;
mod cursor;
mod plan;
mod status;
mod url;

pub use cli::CliProviderAuth;
pub(super) use status::{parse_provider_auth, status_args, status_fix_command};
pub use url::{allows_sign_in_url, extract_https_url};
