//! Launch-time MCP servers with resolved values. `Debug` redacts values.

use kas_domain::McpServerName;
use std::collections::BTreeMap;
use std::fmt::{Debug, Formatter};

/// Servers ready to launch, plus names skipped because a secret was missing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchServers {
    /// Enabled servers whose roles match and whose secrets resolved.
    pub servers: Vec<LaunchMcpServer>,
    /// Server names skipped, with a short reason.
    pub skipped: Vec<(String, String)>,
}

/// One MCP server with resolved env or header values.
#[derive(Clone, PartialEq, Eq)]
pub struct LaunchMcpServer {
    /// Server name.
    pub name: McpServerName,
    /// Transport with resolved values.
    pub transport: LaunchTransport,
}

/// Resolved transport. Values may be secrets; [`Debug`] hides them.
#[derive(Clone, PartialEq, Eq)]
pub enum LaunchTransport {
    /// Local process.
    Stdio {
        /// Executable.
        command: String,
        /// Arguments.
        args: Vec<String>,
        /// Resolved environment.
        env: BTreeMap<String, String>,
    },
    /// Remote HTTP endpoint.
    Http {
        /// URL.
        url: String,
        /// Resolved headers.
        headers: BTreeMap<String, String>,
    },
}

impl Debug for LaunchMcpServer {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("LaunchMcpServer")
            .field("name", &self.name)
            .field("transport", &self.transport)
            .finish()
    }
}

impl Debug for LaunchTransport {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Stdio { command, args, env } => formatter
                .debug_struct("Stdio")
                .field("command", command)
                .field("args", args)
                .field("env", &RedactedKeys(env))
                .finish(),
            Self::Http { url, headers } => formatter
                .debug_struct("Http")
                .field("url", url)
                .field("headers", &RedactedKeys(headers))
                .finish(),
        }
    }
}

struct RedactedKeys<'a>(&'a BTreeMap<String, String>);

impl Debug for RedactedKeys<'_> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("ProcessEnv(")?;
        formatter.write_str(&self.0.keys().cloned().collect::<Vec<_>>().join(","))?;
        formatter.write_str("=***)")
    }
}
