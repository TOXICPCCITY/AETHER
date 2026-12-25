//! A tiny, dependency-free HTTP/1.1 server.
//!
//! AETHER only needs routing, JSON, static files and byte-range audio
//! streaming, so this is a focused implementation of exactly that: thread per
//! connection, keep-alive, `Range` support for seeking, ETag/304 for covers.

use std::io::{BufWriter, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use crate::json::{self, Json};
use crate::util;

pub struct Request {
    pub method: String,
    pub path: String,
    pub query: Vec<(String, String)>,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Request {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    pub fn query_param(&self, name: &str) -> Option<&str> {
        self.query
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    pub fn body_json(&self) -> Option<Json> {
        if self.body.is_empty() {
            return None;
        }
        let text = String::from_utf8_lossy(&self.body);
        json::parse(&text).ok()
    }
}

pub enum Body {
    Empty,
    Bytes(Vec<u8>),
    /// Serve `len` bytes of `path` starting at `start`.
    File {
        path: PathBuf,
        start: u64,
        len: u64,
    },
}

pub struct Response {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Body,
}

impl Response {
    pub fn new(status: u16, body: Body) -> Response {
        Response {
            status,
            headers: Vec::new(),
            body,
        }
    }

    pub fn header(mut self, k: &str, v: &str) -> Response {
        self.headers.push((k.to_string(), v.to_string()));
        self
    }

    pub fn empty(status: u16) -> Response {
        Response::new(status, Body::Empty)
    }

    pub fn json(value: &Json) -> Response {
        Response::new(
            200,
            Body::Bytes(value.to_string().into_bytes()),
        )
        .header("content-type", "application/json; charset=utf-8")
    }

    pub fn text(status: u16, text: &str) -> Response {
        Response::new(status, Body::Bytes(text.as_bytes().to_vec()))
            .header("content-type", "text/plain; charset=utf-8")
    }

    pub fn bytes(content_type: &str, bytes: Vec<u8>) -> Response {
        Response::new(200, Body::Bytes(bytes)).header("content-type", content_type)
    }

    pub fn not_found() -> Response {
        Response::text(404, "not found")
    }

    pub fn bad_request(msg: &str) -> Response {
        Response::text(400, msg)
    }

    /// Full-file response with content type guessed from the path.
    pub fn file(path: &std::path::Path) -> Response {
        match std::fs::metadata(path) {
            Ok(meta) => {
                let total = meta.len();
                Response::new(
                    200,
                    Body::File {
                        path: path.to_path_buf(),
                        start: 0,
                        len: total,
                    },
                )
                .header("content-type", util::content_type_for_path(path))
                .header("accept-ranges", "bytes")
            }
            Err(_) => Response::not_found(),
        }
    }

    /// Resolve a Range header against a file, returning 206/200/416.
    pub fn audio_file(path: &std::path::Path, range: Option<&str>) -> Response {
        let meta = match std::fs::metadata(path) {
            Ok(m) => m,
            Err(_) => return Response::not_found(),
        };
        let total = meta.len();
        let ct = util::content_type_for_path(path);
        if let Some(r) = range {
            let r = r.trim();
            let spec = r.strip_prefix("bytes=").unwrap_or(r);
            // Only single ranges are needed by `<audio>` elements.
            let part = spec.split(',').next().unwrap_or("").trim();
            let (start, end) = match part.split_once('-') {
                Some((s, e)) => (s.trim().to_string(), e.trim().to_string()),
                None => return Response::bad_request("malformed range"),
            };
            let (start, end) = if start.is_empty() {
                // suffix range: last N bytes
                let n: u64 = end.parse().unwrap_or(0);
                if n == 0 || total == 0 {
                    return Response::new(416, Body::Empty)
                        .header("content-range", &format!("bytes */{}", total));
                }
                let n = n.min(total);
                (total - n, total - 1)
            } else {
                let start: u64 = start.parse().unwrap_or(0);
                let end: u64 = if end.is_empty() {
                    total.saturating_sub(1)
                } else {
                    end.parse().unwrap_or(total.saturating_sub(1))
                };
                (start, end.min(total.saturating_sub(1)))
            };
            if total == 0 || start > end || start >= total {
                return Response::new(416, Body::Empty)
                    .header("content-range", &format!("bytes */{}", total));
            }
            let len = end - start + 1;
            return Response::new(
                206,
                Body::File {
                    path: path.to_path_buf(),
                    start,
                    len,
                },
            )
            .header("content-type", ct)
            .header("accept-ranges", "bytes")
            .header("content-range", &format!("bytes {}-{}/{}", start, end, total));
        }
        Response::new(
            200,
            Body::File {
                path: path.to_path_buf(),
                start: 0,
                len: total,
            },
        )
        .header("content-type", ct)
        .header("accept-ranges", "bytes")
    }
}

pub fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        206 => "Partial Content",
        301 => "Moved Permanently",
        302 => "Found",
        304 => "Not Modified",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        416 => "Range Not Satisfiable",
        431 => "Request Header Fields Too Large",
        500 => "Internal Server Error",
        503 => "Service Unavailable",
        _ => "OK",
    }
}

type Handler = Arc<dyn Fn(&Request) -> Response + Send + Sync + 'static>;

pub fn serve<F>(addr: &str, handler: F) -> std::io::Result<()>
where
    F: Fn(&Request) -> Response + Send + Sync + 'static,
{
    let listener = TcpListener::bind(addr)?;
    let handler: Handler = Arc::new(handler);
    for incoming in listener.incoming() {
        match incoming {
            Ok(stream) => {
                let h = Arc::clone(&handler);
                std::thread::spawn(move || {
                    let _ = stream.set_nodelay(true);
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(60)));
                    handle_connection(stream, h);
                });
            }
            Err(_) => continue,
        }
    }
    Ok(())
}

fn handle_connection(mut stream: TcpStream, handler: Handler) {
    let mut buf: Vec<u8> = Vec::with_capacity(8192);
    loop {
        // Read until the end of the header block.
        let header_end = loop {
            if let Some(pos) = find_header_end(&buf) {
                break pos;
            }
            if buf.len() > 64 * 1024 {
                let _ = write_simple(&mut stream, 431, &[]);
                return;
            }
            let mut tmp = [0u8; 8192];
            match stream.read(&mut tmp) {
                Ok(0) => return,
                Ok(n) => buf.extend_from_slice(&tmp[..n]),
                Err(_) => return,
            }
        };

        let head = String::from_utf8_lossy(&buf[..header_end]).into_owned();
        let mut lines = head.split("\r\n");
        let request_line = match lines.next() {
            Some(l) if !l.is_empty() => l.to_string(),
            _ => return,
        };
        let mut parts = request_line.split_whitespace();
        let method = parts.next().unwrap_or("").to_ascii_uppercase();
        let raw_target = parts.next().unwrap_or("/");
        if method.is_empty() || raw_target.is_empty() {
            return;
        }
        let (raw_path, raw_query) = match raw_target.split_once('?') {
            Some((p, q)) => (p, q),
            None => (raw_target, ""),
        };
        let path = util::percent_decode(raw_path);
        let query = util::parse_query(raw_query);

        let mut headers = Vec::new();
        for line in lines {
            if line.is_empty() {
                continue;
            }
            if let Some((k, v)) = line.split_once(':') {
                headers.push((k.trim().to_string(), v.trim().to_string()));
            }
        }

        let content_length: usize = headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("content-length"))
            .and_then(|(_, v)| v.parse().ok())
            .unwrap_or(0);

        let body_start = header_end + 4;
        let mut consumed = body_start;
        let body = if content_length > 0 {
            let need = body_start + content_length;
            while buf.len() < need {
                if buf.len() > 8 * 1024 * 1024 {
                    return;
                }
                let mut tmp = [0u8; 8192];
                match stream.read(&mut tmp) {
                    Ok(0) => break,
                    Ok(n) => buf.extend_from_slice(&tmp[..n]),
                    Err(_) => return,
                }
            }
            let end = need.min(buf.len());
            let body = buf[body_start..end].to_vec();
            consumed = end;
            body
        } else {
            Vec::new()
        };

        buf.drain(..consumed.min(buf.len()));

        let keep_alive = {
            let conn = headers
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case("connection"))
                .map(|(_, v)| v.to_ascii_lowercase())
                .unwrap_or_default();
            if conn.contains("close") {
                false
            } else {
                true
            }
        };

        let request = Request {
            method: method.clone(),
            path,
            query,
            headers,
            body,
        };
        let response = handler(&request);
        let head_only = method == "HEAD";
        if write_response(&mut stream, &request, response, head_only).is_err() {
            return;
        }
        if !keep_alive {
            return;
        }
    }
}

fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n")
}

fn write_simple(stream: &mut TcpStream, status: u16, body: &[u8]) -> std::io::Result<()> {
    let head = format!(
        "HTTP/1.1 {} {}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
        status,
        reason(status),
        body.len()
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()
}

fn write_response(
    stream: &mut TcpStream,
    request: &Request,
    response: Response,
    head_only: bool,
) -> std::io::Result<()> {
    let mut out = BufWriter::new(stream);
    let len = match &response.body {
        Body::Empty => 0u64,
        Body::Bytes(b) => b.len() as u64,
        Body::File { len, .. } => *len,
    };
    write!(
        out,
        "HTTP/1.1 {} {}\r\ncontent-length: {}\r\n",
        response.status,
        reason(response.status),
        len
    )?;
    for (k, v) in &response.headers {
        write!(out, "{}: {}\r\n", k, v)?;
    }
    write!(out, "\r\n")?;
    if !head_only {
        match response.body {
            Body::Empty => {}
            Body::Bytes(b) => {
                out.write_all(&b)?;
            }
            Body::File {
                path,
                start,
                len,
                ..
            } => {
                out.flush()?;
                copy_range(&path, start, len, &mut out)?;
            }
        }
    }
    out.flush()?;
    let _ = request;
    Ok(())
}

fn copy_range<W: Write>(path: &std::path::Path, start: u64, len: u64, out: &mut W) -> std::io::Result<()> {
    use std::io::Seek;
    let mut file = std::fs::File::open(path)?;
    file.seek(std::io::SeekFrom::Start(start))?;
    let mut remaining = len;
    let mut buf = vec![0u8; 64 * 1024];
    while remaining > 0 {
        let want = remaining.min(buf.len() as u64) as usize;
        let n = file.read(&mut buf[..want])?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n])?;
        remaining -= n as u64;
    }
    Ok(())
}
