//! One-shot MCP sessions. Only resource discovery and the approved resource read are exposed.
use super::clean;
use crate::speech::process::Owned;
use futures_util::StreamExt;
use reqwest::{header::HeaderValue, Client, Url};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Command, Stdio as Pipe},
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
use tokio::sync::mpsc;

const MAX_WIRE: usize = 65_536;
const MAX_RESOURCE: usize = 8_192;
const PROTOCOL: &str = "2025-11-25";

#[derive(Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Resource {
    pub name: String,
    pub uri: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(tag = "transport", rename_all = "camelCase", deny_unknown_fields)]
pub(crate) enum Connection {
    Http {
        endpoint: String,
    },
    Stdio {
        executable: String,
        args: Vec<String>,
    },
}

#[derive(Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Source {
    pub name: String,
    pub connection: Connection,
    pub resource: Option<Resource>,
}

fn endpoint(input: &str) -> Result<Url, String> {
    let endpoint = Url::parse(input).map_err(|_| "Enter the MCP endpoint")?;
    let loopback = matches!(
        endpoint.host_str(),
        Some("127.0.0.1" | "localhost" | "[::1]")
    );
    if !(endpoint.scheme() == "https" || (endpoint.scheme() == "http" && loopback))
        || endpoint.host_str().is_none()
        || !endpoint.username().is_empty()
        || endpoint.password().is_some()
        || endpoint.query().is_some()
        || endpoint.fragment().is_some()
        || input.len() > 512
    {
        return Err("Use an HTTPS endpoint or loopback HTTP address without credentials or query parameters".into());
    }
    Ok(endpoint)
}
fn valid_resource(uri: &str) -> bool {
    uri.len() <= 512
        && uri.contains(':')
        && !uri.chars().any(|ch| ch.is_control() || ch.is_whitespace())
}

impl Source {
    pub(crate) fn identity(&self) -> String {
        digest(&json!({"name":self.name,"connection":self.connection}))
    }
    pub(crate) fn destination(&self) -> &str {
        match &self.connection {
            Connection::Http { endpoint } => endpoint,
            Connection::Stdio { executable, .. } => executable,
        }
    }
    pub(crate) fn validate(&self) -> Result<(), String> {
        clean(&self.name, 60)?;
        match &self.connection {
            Connection::Http { endpoint: input } => {
                endpoint(input)?;
            }
            Connection::Stdio { executable, args } => {
                let executable = Path::new(executable);
                if !executable.is_absolute()
                    || !executable
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
                    || executable.as_os_str().len() > 260
                    || args.len() > 12
                    || args
                        .iter()
                        .any(|arg| arg.len() > 240 || arg.chars().any(char::is_control))
                {
                    return Err("Choose the full path to a trusted installed .exe and enter arguments on separate lines".into());
                }
            }
        }
        if let Some(resource) = &self.resource {
            clean(&resource.name, 100)?;
            if !valid_resource(&resource.uri) {
                return Err("Invalid MCP resource URI".into());
            }
        }
        Ok(())
    }
}

/// Secrets for one server, read from Windows Credential Manager just before
/// connecting: a bearer token for HTTP, environment variables for a program.
#[derive(Default)]
pub(crate) struct Auth {
    pub bearer: Option<String>,
    pub env: Vec<(String, String)>,
}
impl Drop for Auth {
    fn drop(&mut self) {
        if let Some(token) = self.bearer.as_mut() {
            token.clear();
        }
        for (_, value) in &mut self.env {
            value.clear();
        }
    }
}

struct Process {
    tx: mpsc::Sender<Vec<u8>>,
    rx: mpsc::Receiver<Result<Value, String>>,
    _child: Owned,
}

impl Process {
    fn spawn(executable: &str, args: &[String], env: &[(String, String)]) -> Result<Self, String> {
        let executable =
            std::fs::canonicalize(executable).map_err(|_| "MCP server executable was not found")?;
        // Pass arguments directly. There is no shell, command expansion, or inherited API-token environment.
        let mut command = Command::new(&executable);
        command
            .args(args)
            .env_clear()
            .stdin(Pipe::piped())
            .stdout(Pipe::piped())
            .stderr(Pipe::null());
        if let Some(parent) = executable.parent() {
            command.current_dir(parent);
        }
        for name in [
            "SystemRoot",
            "WINDIR",
            "TEMP",
            "TMP",
            "USERPROFILE",
            "APPDATA",
            "LOCALAPPDATA",
            "PATH",
        ] {
            if let Some(value) = std::env::var_os(name) {
                command.env(name, value);
            }
        }
        for (name, value) in env {
            command.env(name, value);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        let mut owned = Owned::new(command.spawn().map_err(|_| "Cannot start the MCP server")?)
            .map_err(|_| "Cannot guarantee MCP server cleanup")?;
        let mut stdin = owned.child.stdin.take().ok_or("Cannot open MCP input")?;
        let stdout = owned.child.stdout.take().ok_or("Cannot open MCP output")?;
        let (tx, mut written) = mpsc::channel::<Vec<u8>>(2);
        let (read, rx) = mpsc::channel(4);
        tauri::async_runtime::spawn_blocking(move || {
            while let Some(frame) = written.blocking_recv() {
                if stdin.write_all(&frame).is_err() || stdin.flush().is_err() {
                    return;
                }
            }
        });
        tauri::async_runtime::spawn_blocking(move || {
            let mut reader = BufReader::new(stdout);
            loop {
                match read_frame(&mut reader) {
                    Ok(Some(frame)) => {
                        if read.blocking_send(Ok(frame)).is_err() {
                            return;
                        }
                    }
                    Ok(None) => return,
                    Err(error) => {
                        let _ = read.blocking_send(Err(error));
                        return;
                    }
                }
            }
        });
        Ok(Self {
            tx,
            rx,
            _child: owned,
        })
    }

    async fn send(&mut self, value: &Value, id: Option<u64>) -> Result<Value, String> {
        let mut message = serde_json::to_vec(value).map_err(|_| "Cannot encode MCP message")?;
        message.push(b'\n');
        self.tx
            .send(message)
            .await
            .map_err(|_| "MCP server closed its input")?;
        let Some(id) = id else {
            return Ok(Value::Null);
        };
        for _ in 0..32 {
            let candidate = self
                .rx
                .recv()
                .await
                .ok_or("MCP server closed its output")??;
            if let Some(response) = matching_response(candidate, id)? {
                return Ok(response);
            }
        }
        Err("MCP server sent too many unrelated messages".into())
    }
}

fn read_frame(reader: &mut impl BufRead) -> Result<Option<Value>, String> {
    let mut frame = Vec::new();
    loop {
        let input = reader
            .fill_buf()
            .map_err(|_| "Cannot read the MCP server")?;
        if input.is_empty() {
            return if frame.is_empty() {
                Ok(None)
            } else {
                Err("Incomplete MCP message".into())
            };
        }
        let end = input.iter().position(|&byte| byte == b'\n');
        let length = end.map_or(input.len(), |end| end + 1);
        if frame.len() + length > MAX_WIRE {
            return Err("MCP message exceeds the size limit".into());
        }
        frame.extend_from_slice(&input[..length]);
        reader.consume(length);
        if end.is_some() {
            return serde_json::from_slice(&frame)
                .map(Some)
                .map_err(|_| "Invalid MCP JSON message".into());
        }
    }
}

struct Http<'a> {
    client: &'a Client,
    endpoint: Url,
    session: Option<HeaderValue>,
    protocol: Option<String>,
    bearer: Option<String>,
}
impl Http<'_> {
    async fn send(&mut self, value: &Value, id: Option<u64>) -> Result<Value, String> {
        let mut request = self
            .client
            .post(self.endpoint.clone())
            .header("accept", "application/json, text/event-stream")
            .json(value);
        if let Some(session) = &self.session {
            request = request.header("mcp-session-id", session);
        }
        if let Some(token) = &self.bearer {
            request = request.bearer_auth(token);
        }
        if let Some(protocol) = &self.protocol {
            request = request.header("mcp-protocol-version", protocol);
        }
        let response = request
            .send()
            .await
            .map_err(|_| "Cannot reach the MCP endpoint")?;
        if !response.status().is_success() {
            return Err(format!(
                "MCP endpoint returned HTTP {}",
                response.status().as_u16()
            ));
        }
        if self.protocol.is_none() {
            self.session = response
                .headers()
                .get("mcp-session-id")
                .filter(|id| id.len() <= 512)
                .cloned();
        }
        let Some(id) = id else {
            return Ok(Value::Null);
        };
        let sse = response
            .headers()
            .get("content-type")
            .and_then(|value| value.to_str().ok())
            .is_some_and(|content_type| content_type.starts_with("text/event-stream"));
        let mut bytes = response.bytes_stream();
        let mut buffer = Vec::new();
        let mut total = 0;
        let mut data = Vec::new();
        while let Some(chunk) = bytes.next().await {
            let chunk = chunk.map_err(|_| "MCP connection was interrupted")?;
            total += chunk.len();
            if total > MAX_WIRE {
                return Err("MCP response exceeds the size limit".into());
            }
            buffer.extend_from_slice(&chunk);
            if sse {
                let mut read = 0;
                while let Some(line_len) = buffer[read..].iter().position(|&byte| byte == b'\n') {
                    let line = &buffer[read..read + line_len];
                    read += line_len + 1;
                    let line = line.strip_suffix(b"\r").unwrap_or(line);
                    if line.is_empty() && !data.is_empty() {
                        let message = serde_json::from_slice(&data)
                            .map_err(|_| "Invalid MCP stream event")?;
                        if let Some(result) = matching_response(message, id)? {
                            return Ok(result);
                        }
                        data.clear();
                    } else if let Some(line) = line.strip_prefix(b"data:") {
                        data.extend_from_slice(line.strip_prefix(b" ").unwrap_or(line));
                        data.push(b'\n');
                    }
                }
                buffer.drain(..read);
            }
        }
        if !sse {
            let message =
                serde_json::from_slice(&buffer).map_err(|_| "Invalid MCP JSON response")?;
            if let Some(result) = matching_response(message, id)? {
                return Ok(result);
            }
        }
        Err("MCP server did not return the requested response".into())
    }
    async fn close(&self) {
        if let (Some(session), Some(protocol)) = (&self.session, &self.protocol) {
            let _ = self
                .client
                .delete(self.endpoint.clone())
                .header("mcp-session-id", session)
                .header("mcp-protocol-version", protocol)
                .timeout(Duration::from_secs(1))
                .send()
                .await;
        }
    }
}

fn matching_response(message: Value, id: u64) -> Result<Option<Value>, String> {
    if message.get("method").is_some() || message["id"].as_u64() != Some(id) {
        return Ok(None);
    }
    if message["jsonrpc"] != "2.0" || message.get("error").is_some() {
        return Err("MCP server rejected the resource request".into());
    }
    message
        .get("result")
        .cloned()
        .map(Some)
        .ok_or_else(|| "MCP response has no result".into())
}

enum Wire<'a> {
    Http(Http<'a>),
    Stdio(Process),
}
impl Wire<'_> {
    async fn send(&mut self, value: Value, id: Option<u64>) -> Result<Value, String> {
        match self {
            Self::Http(http) => http.send(&value, id).await,
            Self::Stdio(process) => process.send(&value, id).await,
        }
    }
    async fn request(&mut self, id: u64, method: &str, params: Value) -> Result<Value, String> {
        self.send(
            json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}),
            Some(id),
        )
        .await
    }
    async fn initialize(&mut self, capability: &str) -> Result<(), String> {
        let server = self
            .request(
                1,
                "initialize",
                json!({"protocolVersion":PROTOCOL,"capabilities":{},
            "clientInfo":{"name":"Buzu","version":env!("CARGO_PKG_VERSION")}}),
            )
            .await?;
        let version = server["protocolVersion"]
            .as_str()
            .ok_or("MCP server did not negotiate a protocol version")?;
        if !matches!(version, "2025-03-26" | "2025-06-18" | PROTOCOL) {
            return Err("This MCP server uses an unsupported protocol version".into());
        }
        if let Self::Http(http) = self {
            http.protocol = Some(version.into());
        }
        self.send(
            json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
            None,
        )
        .await?;
        if !server["capabilities"][capability].is_object() {
            return Err(format!("This MCP server does not provide {capability}"));
        }
        Ok(())
    }
    async fn list(&mut self, method: &str, field: &str) -> Result<Vec<Value>, String> {
        let mut all = Vec::new();
        let mut cursor = None;
        for id in 2..=5 {
            let next = self
                .request(
                    id,
                    method,
                    cursor.map_or(json!({}), |cursor| json!({"cursor":cursor})),
                )
                .await?;
            let items = next[field].as_array().ok_or("Invalid MCP catalog")?;
            all.extend(
                items
                    .iter()
                    .take(64usize.saturating_sub(all.len()))
                    .cloned(),
            );
            cursor = next["nextCursor"]
                .as_str()
                .filter(|value| !value.is_empty() && value.len() <= 512)
                .map(str::to_owned);
            if all.len() == 64 || cursor.is_none() {
                break;
            }
        }
        Ok(all)
    }
    async fn close(self) {
        if let Self::Http(http) = self {
            http.close().await;
        }
    }
}

fn transport<'a>(client: &'a Client, source: &Source, auth: &Auth) -> Result<Wire<'a>, String> {
    Ok(match &source.connection {
        Connection::Http { endpoint: input } => Wire::Http(Http {
            client,
            endpoint: endpoint(input)?,
            session: None,
            protocol: None,
            bearer: auth.bearer.clone(),
        }),
        Connection::Stdio { executable, args } => {
            Wire::Stdio(Process::spawn(executable, args, &auth.env)?)
        }
    })
}

async fn exchange(
    client: &Client,
    source: &Source,
    operation: Operation<'_>,
) -> Result<Value, String> {
    let mut wire = transport(client, source, &Auth::default())?;
    let result = tokio::time::timeout(Duration::from_secs(12), async {
        wire.initialize("resources").await?;
        match operation {
            Operation::List => wire
                .list("resources/list", "resources")
                .await
                .map(Value::Array),
            Operation::Read(uri) => wire.request(2, "resources/read", json!({"uri":uri})).await,
        }
    })
    .await
    .unwrap_or_else(|_| Err("MCP connection timed out".into()));
    wire.close().await;
    result
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ToolBinding {
    pub connection_key: String,
    pub source: String,
    pub destination: String,
    pub name: String,
    pub title: String,
    pub definition: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Tool {
    pub binding: ToolBinding,
    pub description: String,
    pub input_schema: Value,
}

fn digest(value: &Value) -> String {
    format!("{:x}", Sha256::digest(value.to_string().as_bytes()))
}
fn tool(source: &Source, entry: &Value) -> Option<Tool> {
    let name = entry["name"].as_str()?;
    if !valid_tool_name(name) || entry["execution"]["taskSupport"] == "required" {
        return None;
    }
    let schema = entry.get("inputSchema")?.as_object()?;
    let input_schema = Value::Object(schema.clone());
    if input_schema.to_string().len() > 8192 {
        return None;
    }
    let title = entry["title"]
        .as_str()
        .and_then(|title| clean(title, 100).ok())
        .unwrap_or_else(|| name.into());
    Some(Tool {
        binding: ToolBinding {
            connection_key: source.identity(),
            source: source.name.clone(),
            destination: source.destination().into(),
            name: name.into(),
            title,
            definition: digest(entry),
        },
        description: entry["description"]
            .as_str()
            .unwrap_or_default()
            .chars()
            .take(1000)
            .collect(),
        input_schema,
    })
}
pub(crate) fn valid_tool_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && name
            .bytes()
            .all(|ch| ch.is_ascii_alphanumeric() || b"_.-".contains(&ch))
}
pub(crate) async fn discover_tools(client: &Client, source: &Source) -> Result<Vec<Tool>, String> {
    discover_tools_with(client, source, &Auth::default()).await
}
pub(crate) async fn discover_tools_with(
    client: &Client,
    source: &Source,
    auth: &Auth,
) -> Result<Vec<Tool>, String> {
    let mut wire = transport(client, source, auth)?;
    let result = tokio::time::timeout(Duration::from_secs(12), async {
        wire.initialize("tools").await?;
        Ok(wire
            .list("tools/list", "tools")
            .await?
            .iter()
            .filter_map(|entry| tool(source, entry))
            .collect())
    })
    .await
    .unwrap_or_else(|_| Err("MCP discovery timed out".into()));
    wire.close().await;
    result
}
pub(crate) async fn call_tool(
    client: &Client,
    source: &Source,
    binding: &ToolBinding,
    arguments: &Value,
    dispatched: &AtomicBool,
    stop: impl std::future::Future<Output = ()>,
) -> Result<String, String> {
    call_tool_with(
        client,
        source,
        &Auth::default(),
        binding,
        arguments,
        dispatched,
        stop,
        600,
    )
    .await
}
#[allow(clippy::too_many_arguments)]
pub(crate) async fn call_tool_with(
    client: &Client,
    source: &Source,
    auth: &Auth,
    binding: &ToolBinding,
    arguments: &Value,
    dispatched: &AtomicBool,
    stop: impl std::future::Future<Output = ()>,
    limit: usize,
) -> Result<String, String> {
    let mut wire = transport(client, source, auth)?;
    tokio::pin!(stop);
    let prepared = tokio::select! {
        biased;
        _ = &mut stop => Err("Stopped before sending the tool".into()),
        result = tokio::time::timeout(Duration::from_secs(12), async {
            wire.initialize("tools").await?;
            let tools = wire.list("tools/list", "tools").await?;
            let exact = tools.iter().filter(|entry| entry["name"] == binding.name).collect::<Vec<_>>();
            if exact.len() != 1 || tool(source, exact[0]).is_none_or(|entry| entry.binding.definition != binding.definition || entry.binding.title != binding.title) {
                return Err("The tool changed. Discover its current definition and update the recipe".into());
            }
            Ok(())
        }) => result.unwrap_or_else(|_| Err("MCP preflight timed out".into())),
    };
    if let Err(error) = prepared {
        wire.close().await;
        return Err(error);
    }
    const REQUEST_ID: u64 = 10;
    let (reply, notify_stop) = tokio::select! {
        biased;
        _ = &mut stop => (Err("Buzu stopped waiting for this tool".into()), true),
        result = async {
            dispatched.store(true, Ordering::Release);
            tokio::time::timeout(Duration::from_secs(12), wire.request(REQUEST_ID, "tools/call",
                json!({"name":binding.name,"arguments":arguments}))).await
        } => match result {
            Ok(reply) => (reply, false),
            Err(_) => (Err("The tool did not reply in time".into()), true),
        },
    };
    if notify_stop && dispatched.load(Ordering::Acquire) {
        let _ = tokio::time::timeout(Duration::from_millis(350), wire.send(
            json!({"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":REQUEST_ID}}), None)).await;
    }
    wire.close().await;
    let result = reply?;
    if result["isError"].as_bool() == Some(true) {
        return Err("The integration reported an error".into());
    }
    if let Some(content) = result["content"].as_array() {
        let preview = content
            .iter()
            .filter(|item| item["type"] == "text")
            .filter_map(|item| item["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n");
        if !preview.trim().is_empty() {
            return Ok(preview.chars().take(limit).collect());
        }
    }
    if let Some(data) = result
        .get("structuredContent")
        .filter(|data| data.is_object())
    {
        return Ok(data.to_string().chars().take(limit).collect());
    }
    if !result["content"].is_array() {
        return Err("The integration returned an invalid tool result".into());
    }
    Ok("Integration completed the tool call".into())
}

enum Operation<'a> {
    List,
    Read(&'a str),
}

pub async fn discover(client: &Client, source: &Source) -> Result<Vec<Resource>, String> {
    let result = exchange(client, source, Operation::List).await?;
    Ok(result
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let uri = entry["uri"].as_str().filter(|uri| valid_resource(uri))?;
            let name = entry["title"].as_str().or_else(|| entry["name"].as_str())?;
            Some(Resource {
                uri: uri.into(),
                name: clean(name, 100).ok()?,
            })
        })
        .collect())
}

pub async fn read(client: &Client, source: &Source) -> Result<String, String> {
    let resource = source.resource.as_ref().ok_or("Choose a resource first")?;
    let result = exchange(client, source, Operation::Read(&resource.uri)).await?;
    let contents = result["contents"]
        .as_array()
        .ok_or("Invalid MCP resource contents")?;
    let mut text = String::new();
    let mut found = false;
    for content in contents {
        // Do not accept sibling resources or binary blobs.
        if content["uri"].as_str() != Some(resource.uri.as_str()) {
            continue;
        }
        if let Some(value) = content["text"].as_str() {
            if text.len() + value.len() + 1 > MAX_RESOURCE {
                return Err("Selected MCP resource exceeds 8 KB".into());
            }
            found = true;
            text.push_str(value);
            text.push('\n');
        }
    }
    if !found {
        return Err("Selected MCP resource did not return text".into());
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_addresses_and_ignores_unsolicited_requests() {
        assert!(endpoint("http://127.0.0.1:8765/mcp").is_ok());
        assert!(endpoint("https://example.com/mcp").is_ok());
        for invalid in [
            "http://example.com/mcp",
            "https://example.com/mcp?token=x",
            "https://secret@example.com",
            "file:///tmp/x",
        ] {
            assert!(endpoint(invalid).is_err());
        }
        assert!(matching_response(
            json!({"jsonrpc":"2.0","id":2,"method":"sampling/createMessage"}),
            2
        )
        .unwrap()
        .is_none());
        assert!(
            matching_response(json!({"jsonrpc":"2.0","id":3,"result":{}}), 2)
                .unwrap()
                .is_none()
        );
    }
    #[test]
    fn bounds_stdio_frames_and_preserves_one_message_per_line() {
        let mut input = BufReader::new(&b"{\"id\":1}\n{\"id\":2}\n"[..]);
        assert_eq!(read_frame(&mut input).unwrap().unwrap()["id"], 1);
        assert_eq!(read_frame(&mut input).unwrap().unwrap()["id"], 2);
        assert!(read_frame(&mut input).unwrap().is_none());
        assert!(read_frame(&mut BufReader::new(vec![b' '; MAX_WIRE + 1].as_slice())).is_err());
    }
}
