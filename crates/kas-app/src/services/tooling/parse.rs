//! Parse pasted MCP JSON and repository MCP files with one parser.

use crate::{AppError, AppResult};
use kas_domain::{EnvBinding, EnvValue, McpServerInput, McpServerName, McpTransport, RoleFilter};
use serde_json::{Map, Value};

/// One server parsed from MCP JSON. Plain values stay in `input` until the user path moves secrets.
#[derive(Clone, PartialEq, Eq)]
pub struct ParsedServer {
    /// Validated server input. Secret-looking plains are still present until moved.
    pub input: McpServerInput,
    /// Env or header names whose values look secret.
    pub secret_keys: Vec<String>,
}

impl std::fmt::Debug for ParsedServer {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ParsedServer")
            .field("name", self.input.name())
            .field("secret_keys", &self.secret_keys)
            .finish_non_exhaustive()
    }
}

/// Accepts `{"mcpServers":{..}}`, `{"servers":{..}}` or one server entry.
///
/// # Errors
/// Returns [`AppError::Validation`] when the JSON is not an object of servers or an entry is invalid.
pub fn parse_mcp_json(text: &str) -> AppResult<Vec<ParsedServer>> {
    let value: Value = serde_json::from_str(text)
        .map_err(|err| AppError::Validation(format!("invalid MCP JSON: {err}")))?;
    let Value::Object(root) = value else {
        return Err(AppError::Validation("MCP JSON must be an object".into()));
    };
    if let Some(map) = object_map(&root, "mcpServers").or_else(|| object_map(&root, "servers")) {
        return parse_map(map);
    }
    let name = match root.get("name").and_then(Value::as_str) {
        Some(name) => name.to_owned(),
        None => "server".to_owned(),
    };
    parse_one(&name, &Value::Object(root)).map(|item| vec![item])
}

fn object_map<'a>(root: &'a Map<String, Value>, key: &str) -> Option<&'a Map<String, Value>> {
    root.get(key).and_then(Value::as_object)
}

fn parse_map(map: &Map<String, Value>) -> AppResult<Vec<ParsedServer>> {
    let mut items = Vec::with_capacity(map.len());
    for (name, value) in map {
        items.push(parse_one(name, value)?);
    }
    Ok(items)
}

fn parse_one(name: &str, value: &Value) -> AppResult<ParsedServer> {
    let obj = value
        .as_object()
        .ok_or_else(|| AppError::Validation(format!("MCP server `{name}` must be an object")))?;
    let transport = parse_transport(name, obj)?;
    let input = McpServerInput::new(
        McpServerName::new(name).map_err(AppError::from)?,
        transport,
        RoleFilter::All,
    )
    .map_err(AppError::from)?;
    let secret_keys = secret_keys(input.transport());
    Ok(ParsedServer { input, secret_keys })
}

fn parse_transport(name: &str, obj: &Map<String, Value>) -> AppResult<McpTransport> {
    if is_http(obj) {
        parse_http(name, obj)
    } else {
        parse_stdio(name, obj)
    }
}

fn is_http(obj: &Map<String, Value>) -> bool {
    obj.contains_key("url")
        || obj
            .get("type")
            .and_then(Value::as_str)
            .is_some_and(|kind| kind.eq_ignore_ascii_case("http"))
}

fn parse_stdio(name: &str, obj: &Map<String, Value>) -> AppResult<McpTransport> {
    let command = obj
        .get("command")
        .and_then(Value::as_str)
        .ok_or_else(|| AppError::Validation(format!("MCP server `{name}` needs a command")))?
        .to_owned();
    let args = string_list(obj.get("args"))?;
    let env = bindings(obj.get("env"), false)?;
    Ok(McpTransport::Stdio { command, args, env })
}

fn parse_http(name: &str, obj: &Map<String, Value>) -> AppResult<McpTransport> {
    let url = obj
        .get("url")
        .and_then(Value::as_str)
        .ok_or_else(|| AppError::Validation(format!("MCP server `{name}` needs a url")))?
        .to_owned();
    let headers = bindings(obj.get("headers"), true)?;
    Ok(McpTransport::Http { url, headers })
}

fn string_list(value: Option<&Value>) -> AppResult<Vec<String>> {
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    let items = value
        .as_array()
        .ok_or_else(|| AppError::Validation("MCP args must be an array".into()))?;
    items
        .iter()
        .map(|item| {
            item.as_str()
                .map(str::to_owned)
                .ok_or_else(|| AppError::Validation("MCP args must be strings".into()))
        })
        .collect()
}

fn bindings(value: Option<&Value>, headers: bool) -> AppResult<Vec<EnvBinding>> {
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    let map = value
        .as_object()
        .ok_or_else(|| AppError::Validation("MCP env and headers must be objects".into()))?;
    let mut items = Vec::with_capacity(map.len());
    for (name, raw) in map {
        let text = raw.as_str().ok_or_else(|| {
            AppError::Validation(format!("MCP binding `{name}` must be a string"))
        })?;
        let plain = EnvValue::Plain {
            value: text.to_owned(),
        };
        let binding = if headers {
            EnvBinding::header(name, plain)
        } else {
            EnvBinding::env(name, plain)
        }
        .map_err(AppError::from)?;
        items.push(binding);
    }
    Ok(items)
}

pub(crate) fn secret_keys(transport: &McpTransport) -> Vec<String> {
    bindings_of(transport)
        .iter()
        .filter(|binding| looks_secret(binding.name(), binding.value()))
        .map(|binding| binding.name().to_owned())
        .collect()
}

pub(super) fn bindings_of(transport: &McpTransport) -> &[EnvBinding] {
    match transport {
        McpTransport::Stdio { env, .. } => env,
        McpTransport::Http { headers, .. } => headers,
    }
}

pub(super) fn looks_secret(name: &str, value: &EnvValue) -> bool {
    let EnvValue::Plain { value } = value else {
        return false;
    };
    looks_secret_name(name) || value.len() >= 20
}

pub(super) fn looks_secret_name(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    upper.contains("KEY")
        || upper.contains("TOKEN")
        || upper.contains("SECRET")
        || upper.contains("PASSWORD")
}
