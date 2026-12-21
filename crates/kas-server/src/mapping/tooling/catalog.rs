//! Built-in catalog entries onto the wire. Required env names only.

use super::view::roles_out;
use kas_app::CatalogEntry;
use kas_domain::McpTransport;
use kas_protocol::{EnvBindingDto, McpCatalogEntryDto, McpTransportDto};

/// Maps one catalog template onto the wire DTO.
#[must_use]
pub(crate) fn catalog_entry(entry: &CatalogEntry) -> McpCatalogEntryDto {
    McpCatalogEntryDto {
        id: entry.id.to_owned(),
        name: entry.name.to_owned(),
        description: entry.description.to_owned(),
        transport: catalog_transport(&entry.transport),
        required_env: entry
            .required_env
            .iter()
            .map(|name| (*name).to_owned())
            .collect(),
        roles_hint: roles_out(&entry.roles_hint),
    }
}

fn catalog_transport(transport: &McpTransport) -> McpTransportDto {
    match transport {
        McpTransport::Stdio { command, args, env } => {
            let env = env.iter().map(|binding| named(binding.name())).collect();
            McpTransportDto::Stdio {
                command: command.clone(),
                args: args.clone(),
                env,
            }
        }
        McpTransport::Http { url, headers } => {
            let headers = headers
                .iter()
                .map(|binding| named(binding.name()))
                .collect();
            McpTransportDto::Http {
                url: url.clone(),
                headers,
            }
        }
    }
}

fn named(name: &str) -> EnvBindingDto {
    EnvBindingDto {
        name: name.to_owned(),
        secret: None,
        secret_name: None,
    }
}
