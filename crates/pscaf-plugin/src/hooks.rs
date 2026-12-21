//! JSON-RPC 2.0 over stdio hook client.
//!
//! The host spawns the hook command declared in the plugin manifest, sends
//! `hello`, waits for the plugin identity, sends the `ready`
//! notification, and can then invoke capabilities one at a time. Every
//! request is bounded by the manifest's `timeoutMs`.

use std::fmt;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use pscaf_manifest::HookSpec;
use pscaf_plugin_sdk::{
    notification, parse_response, request, HelloParams, HelloResult, HostInfo, InvokeParams,
    InvokeResult, PROTOCOL_VERSION,
};
use serde_json::Value;

/// A hook startup or protocol failure.
#[derive(Debug)]
pub struct HookError(String);

impl HookError {
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl fmt::Display for HookError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for HookError {}

impl From<std::io::Error> for HookError {
    fn from(error: std::io::Error) -> Self {
        Self(error.to_string())
    }
}

impl From<serde_json::Error> for HookError {
    fn from(error: serde_json::Error) -> Self {
        Self(error.to_string())
    }
}

/// Split a hook command into program and arguments, honouring quotes.
pub fn split_command(command: &str) -> Result<Vec<String>, HookError> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut started = false;
    let mut chars = command.chars();
    while let Some(c) = chars.next() {
        match quote {
            Some(q) => {
                if c == q {
                    quote = None;
                } else if c == '\\' && q == '"' {
                    if let Some(next) = chars.next() {
                        current.push(next);
                    }
                } else {
                    current.push(c);
                }
            }
            None => {
                if c == '\'' || c == '"' {
                    quote = Some(c);
                    started = true;
                } else if c.is_whitespace() {
                    if started || !current.is_empty() {
                        args.push(std::mem::take(&mut current));
                        started = false;
                    }
                } else {
                    current.push(c);
                    started = true;
                }
            }
        }
    }
    if quote.is_some() {
        return Err(HookError::new("unterminated quote in hook command"));
    }
    if started || !current.is_empty() {
        args.push(current);
    }
    if args.is_empty() {
        return Err(HookError::new("hook command is empty"));
    }
    Ok(args)
}

#[derive(Debug)]
struct HookProcess {
    child: Child,
    stdin: Option<ChildStdin>,
    receiver: Receiver<Value>,
    timeout: Duration,
    next_id: u64,
}

impl HookProcess {
    fn spawn(command: &str, cwd: &Path, timeout: Duration) -> Result<Self, HookError> {
        let parts = split_command(command)?;
        let (program, args) = parts
            .split_first()
            .ok_or_else(|| HookError::new("hook command is empty"))?;
        let mut child = Command::new(program)
            .args(args)
            .current_dir(cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|error| HookError::new(format!("cannot start hook '{command}': {error}")))?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| HookError::new("hook has no stdin"))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| HookError::new("hook has no stdout"))?;
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines() {
                let Ok(line) = line else {
                    break;
                };
                let line = line.trim();
                if line.is_empty() {
                    continue;
                }
                match serde_json::from_str::<Value>(line) {
                    Ok(value) => {
                        if sender.send(value).is_err() {
                            break;
                        }
                    }
                    Err(error) => {
                        let _ = sender.send(serde_json::json!({
                            "jsonrpc": "2.0",
                            "id": null,
                            "error": { "code": -32700, "message": format!("invalid JSON from hook: {error}") }
                        }));
                        break;
                    }
                }
            }
        });
        Ok(Self {
            child,
            stdin: Some(stdin),
            receiver,
            timeout,
            next_id: 1,
        })
    }

    fn send(&mut self, message: &Value) -> Result<(), HookError> {
        let stdin = self
            .stdin
            .as_mut()
            .ok_or_else(|| HookError::new("hook stdin is closed"))?;
        let text = serde_json::to_string(message)?;
        writeln!(stdin, "{text}")?;
        stdin.flush()?;
        Ok(())
    }

    fn notify(&mut self, method: &str, params: Value) -> Result<(), HookError> {
        self.send(&notification(method, params))
    }

    fn request(&mut self, method: &str, params: Value) -> Result<Value, HookError> {
        let id = self.next_id;
        self.next_id += 1;
        self.send(&request(id, method, params))?;
        let deadline = Instant::now() + self.timeout;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(self.timeout_error(method));
            }
            let message = self
                .receiver
                .recv_timeout(remaining)
                .map_err(|_| self.timeout_error(method))?;
            match parse_response(&message, id) {
                None => continue,
                Some(Ok(result)) => return Ok(result),
                Some(Err(error)) => {
                    return Err(HookError::new(format!(
                        "hook error for '{method}': {} ({})",
                        error.message, error.code
                    )))
                }
            }
        }
    }

    fn timeout_error(&self, method: &str) -> HookError {
        HookError::new(format!(
            "hook did not answer '{method}' within {} ms",
            self.timeout.as_millis()
        ))
    }
}

impl Drop for HookProcess {
    fn drop(&mut self) {
        self.stdin.take();
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// A started, handshaken hook.
#[derive(Debug)]
pub struct HookClient {
    process: HookProcess,
    plugin_id: String,
    capabilities: Vec<String>,
}

impl HookClient {
    /// Spawn the hook and perform the `hello`/`ready` handshake.
    pub fn start(spec: &HookSpec, root: &Path) -> Result<Self, HookError> {
        if spec.transport != "stdio-jsonrpc" {
            return Err(HookError::new(format!(
                "unsupported hook transport '{}' (expected stdio-jsonrpc)",
                spec.transport
            )));
        }
        let timeout = Duration::from_millis(spec.timeout_ms.max(1));
        let mut process = HookProcess::spawn(&spec.command, root, timeout)?;
        let hello = HelloParams {
            protocol: PROTOCOL_VERSION.to_string(),
            host: HostInfo {
                name: "pscaf".to_string(),
                version: env!("CARGO_PKG_VERSION").to_string(),
            },
            project_root: Some(root.display().to_string()),
        };
        let result = process.request("hello", serde_json::to_value(hello)?)?;
        let hello: HelloResult = serde_json::from_value(result)
            .map_err(|error| HookError::new(format!("invalid hello result: {error}")))?;
        if hello.protocol != PROTOCOL_VERSION {
            return Err(HookError::new(format!(
                "hook protocol '{}' is not supported (expected {PROTOCOL_VERSION})",
                hello.protocol
            )));
        }
        process.notify("ready", serde_json::json!({ "protocol": PROTOCOL_VERSION }))?;
        Ok(Self {
            process,
            plugin_id: hello.plugin_id,
            capabilities: hello.capabilities,
        })
    }

    /// The plugin identity reported during the handshake.
    pub fn plugin_id(&self) -> &str {
        &self.plugin_id
    }

    /// Capabilities the plugin reported.
    pub fn capabilities(&self) -> &[String] {
        &self.capabilities
    }

    /// Invoke one capability.
    pub fn invoke(
        &mut self,
        capability: &str,
        version: &str,
        input: Value,
    ) -> Result<Value, HookError> {
        let params = InvokeParams {
            capability: capability.to_string(),
            version: version.to_string(),
            input,
        };
        let result = self
            .process
            .request("invoke", serde_json::to_value(params)?)?;
        let result: InvokeResult = serde_json::from_value(result)
            .map_err(|error| HookError::new(format!("invalid invoke result: {error}")))?;
        if !result.ok {
            return Err(HookError::new(format!(
                "capability '{capability}' reported failure"
            )));
        }
        Ok(result.output)
    }

    /// Ask the hook to shut down and reap it.
    pub fn shutdown(mut self) -> Result<(), HookError> {
        let _ = self.process.request("shutdown", Value::Null);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Temp(std::path::PathBuf);

    impl Temp {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "pscaf-hook-test-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn write_hook(dir: &Path, body: &str) -> std::path::PathBuf {
        let path = dir.join("hook.sh");
        std::fs::write(&path, body).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        path
    }

    fn spec(command: &Path, timeout_ms: u64) -> HookSpec {
        HookSpec {
            transport: "stdio-jsonrpc".to_string(),
            command: command.display().to_string(),
            protocol: PROTOCOL_VERSION.to_string(),
            timeout_ms,
        }
    }

    const HOOK: &str = r#"#!/bin/sh
read line
printf '%s\n' '{"jsonrpc":"2.0","id":1,"result":{"protocol":"1.0","pluginId":"dev.pscaf.test","capabilities":["doctor"]}}'
read line
printf '%s\n' '{"jsonrpc":"2.0","id":2,"result":{"ok":true,"output":{"echo":"hi"}}}'
read line
printf '%s\n' '{"jsonrpc":"2.0","id":3,"result":{}}'
"#;

    #[test]
    fn splits_commands_with_quotes() {
        assert_eq!(split_command("a b").unwrap(), vec!["a", "b"]);
        assert_eq!(
            split_command("'/tmp/my script' --flag").unwrap(),
            vec!["/tmp/my script", "--flag"]
        );
        assert!(split_command("'unterminated").is_err());
    }

    #[test]
    fn handshakes_and_invokes() {
        let temp = Temp::new();
        let hook = write_hook(temp.path(), HOOK);
        let mut client = HookClient::start(&spec(&hook, 5000), temp.path()).unwrap();
        assert_eq!(client.plugin_id(), "dev.pscaf.test");
        assert_eq!(client.capabilities(), ["doctor".to_string()]);
        let output = client
            .invoke("doctor", "1.0", serde_json::json!({ "path": "." }))
            .unwrap();
        assert_eq!(output["echo"], "hi");
        client.shutdown().unwrap();
    }

    #[test]
    fn times_out_when_the_hook_never_answers() {
        let temp = Temp::new();
        let hook = write_hook(temp.path(), "#!/bin/sh\nread line\nexec sleep 5\n");
        let error = HookClient::start(&spec(&hook, 50), temp.path()).unwrap_err();
        assert!(error.to_string().contains("did not answer"), "{error}");
    }
}
