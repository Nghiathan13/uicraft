//! **MCP Streamable HTTP Transport** thuần Rust (**0 dependency mới**, dùng `std::net::TcpListener`).
//!
//! Giúp giữ ngân sách `uicraft-agent` ở đúng `3/3` runtime deps (`serde`, `serde_json`,
//! `uicraft-behaviors`) nhưng vẫn cho phép gắn MCP client trực tiếp vào một ứng dụng GUI đang chạy
//! qua HTTP (`POST /mcp` JSON-RPC 2.0 + `GET /health` + tùy chọn `Authorization: Bearer <token>`).

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};

use crate::AgentTarget;
use crate::mcp::McpSession;

/// Cấu hình cho máy chủ MCP Streamable HTTP cục bộ.
#[derive(Debug, Clone)]
pub struct McpHttpConfig {
    /// Địa chỉ lắng nghe (mặc định `127.0.0.1:0` — chỉ loopback an toàn).
    pub bind_addr: String,
    /// Nếu đặt `Some(token)`, mọi yêu cầu `POST /mcp` bắt buộc gửi header
    /// `Authorization: Bearer <token>`, nếu sai trả `401 Unauthorized`.
    pub auth_token: Option<String>,
    /// Giới hạn tối đa kích thước body HTTP (mặc định 4 MiB).
    pub max_body_bytes: usize,
}

impl Default for McpHttpConfig {
    fn default() -> Self {
        Self {
            bind_addr: "127.0.0.1:0".to_string(),
            auth_token: None,
            max_body_bytes: 4 * 1024 * 1024,
        }
    }
}

impl McpHttpConfig {
    pub fn new(bind_addr: impl Into<String>) -> Self {
        Self {
            bind_addr: bind_addr.into(),
            ..Self::default()
        }
    }

    pub fn with_auth_token(mut self, token: impl Into<String>) -> Self {
        self.auth_token = Some(token.into());
        self
    }

    pub fn with_max_body_bytes(mut self, max_bytes: usize) -> Self {
        self.max_body_bytes = max_bytes;
        self
    }
}

/// Máy chủ MCP Streamable HTTP nội bộ (`POST /mcp`, `GET /health`).
pub struct McpHttpServer {
    listener: TcpListener,
    local_addr: SocketAddr,
    config: McpHttpConfig,
    session: McpSession,
}

impl McpHttpServer {
    pub fn bind(config: McpHttpConfig) -> io::Result<Self> {
        let listener = TcpListener::bind(&config.bind_addr)?;
        let local_addr = listener.local_addr()?;
        Ok(Self {
            listener,
            local_addr,
            config,
            session: McpSession::new(),
        })
    }

    pub fn local_addr(&self) -> SocketAddr {
        self.local_addr
    }

    pub fn set_nonblocking(&self, nonblocking: bool) -> io::Result<()> {
        self.listener.set_nonblocking(nonblocking)
    }

    pub fn session(&self) -> &McpSession {
        &self.session
    }

    /// Chờ và phục vụ đúng 1 kết nối HTTP (blocking trừ khi đã bật `set_nonblocking(true)`).
    pub fn serve_one<T: AgentTarget>(&mut self, target: &mut T) -> io::Result<()> {
        let (stream, _) = self.listener.accept()?;
        self.handle_connection(stream, target)
    }

    /// Thăm dò không chặn (non-blocking) 1 kết nối đang chờ — phù hợp để gọi trong UI loop.
    /// Trả về `Ok(true)` nếu vừa phục vụ 1 yêu cầu, `Ok(false)` nếu chưa có kết nối nào.
    pub fn poll_once<T: AgentTarget>(&mut self, target: &mut T) -> io::Result<bool> {
        self.listener.set_nonblocking(true)?;
        match self.listener.accept() {
            Ok((stream, _)) => {
                let _ = stream.set_nonblocking(false);
                self.handle_connection(stream, target)?;
                Ok(true)
            }
            Err(err) if err.kind() == io::ErrorKind::WouldBlock => Ok(false),
            Err(err) => Err(err),
        }
    }

    fn handle_connection<T: AgentTarget>(
        &mut self,
        mut stream: TcpStream,
        target: &mut T,
    ) -> io::Result<()> {
        let mut reader = BufReader::new(stream.try_clone()?);
        let mut request_line = String::new();
        if reader.read_line(&mut request_line)? == 0 {
            return Ok(());
        }

        let mut parts = request_line.split_whitespace();
        let method = parts.next().unwrap_or("");
        let path = parts.next().unwrap_or("/");
        let path_only = path.split('?').next().unwrap_or("/");

        let mut content_length: usize = 0;
        let mut authorization: Option<String> = None;

        loop {
            let mut header_line = String::new();
            let n = reader.read_line(&mut header_line)?;
            if n == 0 || header_line == "\r\n" || header_line == "\n" {
                break;
            }
            if let Some((name, val)) = header_line.split_once(':') {
                let key = name.trim().to_ascii_lowercase();
                let value = val.trim();
                if key == "content-length" {
                    content_length = value.parse().unwrap_or(0);
                } else if key == "authorization" {
                    authorization = Some(value.to_string());
                }
            }
        }

        if content_length > self.config.max_body_bytes {
            return write_http_response(
                &mut stream,
                413,
                "Payload Too Large",
                "application/json",
                br#"{"error":"payload too large"}"#,
            );
        }

        let mut body = vec![0u8; content_length];
        if content_length > 0 {
            reader.read_exact(&mut body)?;
        }

        match (method, path_only) {
            ("GET", "/health") => write_http_response(
                &mut stream,
                200,
                "OK",
                "application/json",
                br#"{"status":"ok","transport":"mcp-streamable-http"}"#,
            ),
            ("OPTIONS", "/mcp") => {
                write!(
                    stream,
                    "HTTP/1.1 204 No Content\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Headers: Content-Type, Authorization\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                )?;
                stream.flush()
            }
            ("POST", "/mcp") => {
                if let Some(expected) = &self.config.auth_token {
                    let expected_header = format!("Bearer {expected}");
                    if authorization.as_deref() != Some(expected_header.as_str()) {
                        return write_http_response(
                            &mut stream,
                            401,
                            "Unauthorized",
                            "application/json",
                            br#"{"error":"unauthorized"}"#,
                        );
                    }
                }

                let Ok(body_str) = std::str::from_utf8(&body) else {
                    return write_http_response(
                        &mut stream,
                        400,
                        "Bad Request",
                        "application/json",
                        br#"{"error":"invalid utf-8 body"}"#,
                    );
                };

                match self.session.handle_json_rpc_line(target, body_str) {
                    Some(reply) => write_http_response(
                        &mut stream,
                        200,
                        "OK",
                        "application/json",
                        reply.as_bytes(),
                    ),
                    None => {
                        write_http_response(&mut stream, 202, "Accepted", "application/json", b"")
                    }
                }
            }
            (_, "/mcp") => write_http_response(
                &mut stream,
                405,
                "Method Not Allowed",
                "application/json",
                br#"{"error":"method not allowed"}"#,
            ),
            _ => write_http_response(
                &mut stream,
                404,
                "Not Found",
                "application/json",
                br#"{"error":"not found"}"#,
            ),
        }
    }
}

fn write_http_response(
    stream: &mut TcpStream,
    status: u16,
    reason: &str,
    content_type: &str,
    body: &[u8],
) -> io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    if !body.is_empty() {
        stream.write_all(body)?;
    }
    stream.flush()
}
