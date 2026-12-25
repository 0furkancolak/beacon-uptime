use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

const HANG_TIME: Duration = Duration::from_secs(60);

#[derive(Clone)]
pub enum Reply {
    Status(u16),
    /// Accepts the request at once but answers 200 only after the delay.
    DelayedOk(Duration),
    /// A complete response with a body.
    Body(u16, &'static str),
    /// Sends the client to another address.
    Redirect(String),
    /// Announces a longer body than it sends.
    CutOffBody(&'static str),
    /// Keeps the connection open without answering.
    Hang,
    /// Closes the connection in the middle of the response headers.
    CutOff,
}

#[derive(Clone)]
pub struct Request {
    pub method: String,
    pub path: String,
    /// Header lines in lower case.
    pub headers: Vec<String>,
    pub body: String,
}

/// HTTP server on a free local port whose reply can be changed while it runs.
pub struct MockServer {
    port: u16,
    reply: Arc<Mutex<Reply>>,
    requests: Arc<Mutex<Vec<Request>>>,
}

impl MockServer {
    pub fn start(first_reply: Reply) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let reply = Arc::new(Mutex::new(first_reply));
        let requests = Arc::new(Mutex::new(Vec::new()));

        let (shared_reply, shared_requests) = (Arc::clone(&reply), Arc::clone(&requests));
        thread::spawn(move || {
            for stream in listener.incoming() {
                let (reply, requests) = (Arc::clone(&shared_reply), Arc::clone(&shared_requests));
                thread::spawn(move || serve(stream.unwrap(), &reply, &requests));
            }
        });
        Self { port, reply, requests }
    }

    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    pub fn set_reply(&self, reply: Reply) {
        *self.reply.lock().unwrap() = reply;
    }

    pub fn requests(&self) -> Vec<Request> {
        self.requests.lock().unwrap().clone()
    }

    pub fn request_count(&self) -> usize {
        self.requests.lock().unwrap().len()
    }
}

/// Address of a port that was free a moment ago, so connections to it are refused.
pub fn unused_url() -> String {
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    format!("http://127.0.0.1:{port}")
}

fn serve(mut stream: TcpStream, reply: &Mutex<Reply>, requests: &Mutex<Vec<Request>>) {
    let request = read_request(&stream);
    let reply = reply.lock().unwrap().clone();
    requests.lock().unwrap().push(request);
    // The client may already be gone, for example when a test stops the program.
    let _ = match reply {
        Reply::Status(status) => write_response(&mut stream, status, "", 0),
        Reply::Body(status, body) => write_response(&mut stream, status, body, body.len()),
        Reply::Redirect(location) => {
            let head = format!("HTTP/1.1 302 Found\r\nLocation: {location}\r\nContent-Length: 0\r\n");
            stream.write_all(format!("{head}Connection: close\r\n\r\n").as_bytes())
        }
        Reply::CutOffBody(body) => write_response(&mut stream, 200, body, body.len() + 100),
        Reply::DelayedOk(delay) => {
            thread::sleep(delay);
            write_response(&mut stream, 200, "", 0)
        }
        Reply::Hang => {
            thread::sleep(HANG_TIME);
            Ok(())
        }
        Reply::CutOff => stream.write_all(b"HTTP/1.1 200 OK\r\nContent-"),
    };
}

fn write_response(
    stream: &mut TcpStream,
    status: u16,
    body: &str,
    announced_length: usize,
) -> io::Result<()> {
    let head =
        format!("HTTP/1.1 {status} Mock\r\nLocation: /elsewhere\r\nContent-Length: {announced_length}\r\n");
    stream.write_all(format!("{head}Connection: close\r\n\r\n{body}").as_bytes())
}

fn read_request(stream: &TcpStream) -> Request {
    let mut reader = BufReader::new(stream);
    let mut request_line = String::new();
    reader.read_line(&mut request_line).unwrap();
    let mut words = request_line.split(' ').map(String::from);
    let method = words.next().unwrap_or_default();
    let path = words.next().unwrap_or_default();

    let headers = read_headers(&mut reader);
    let mut body = vec![0; content_length(&headers)];
    reader.read_exact(&mut body).unwrap();
    Request { method, path, headers, body: String::from_utf8(body).unwrap() }
}

fn read_headers(reader: &mut impl BufRead) -> Vec<String> {
    let lines = reader.lines().map(|line| line.unwrap().to_ascii_lowercase());
    lines.take_while(|line| !line.is_empty()).collect()
}

fn content_length(headers: &[String]) -> usize {
    let value = headers.iter().find_map(|header| header.strip_prefix("content-length:"));
    value.map_or(0, |value| value.trim().parse().unwrap())
}
