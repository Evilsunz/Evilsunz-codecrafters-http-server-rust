use std::{env, fs, io::{prelude::*}, net::{TcpListener, TcpStream}, thread};
use std::collections::HashMap;
use std::fmt::format;
use std::fs::File;
use flate2::Compression;
use flate2::write::{GzEncoder, ZlibEncoder};

const USER_AGENT: &str = "User-Agent";
const OK_EMPTY: &str = "HTTP/1.1 200 OK\r\nContent-Length:0\r\n\r\n";
const OK_EMPTY_CONNECTION_CLOSE: &str = "HTTP/1.1 200 OK\r\n\r\nConnection: close\r\n\r\n";
const ALL_CONNECTION_CLOSE: &str = "Connection: close";
const CONNECTION_CLOSE: &str = "Connection";
const CONNECTION_CLOSE_VALUE: &str = "close";
const CREATED_EMPTY: &str = "HTTP/1.1 201 Created\r\n\r\n";
const NOT_FOUND_EMPTY: &str = "HTTP/1.1 404 Not Found\r\n\r\n";
const OK: &str = "HTTP/1.1 200 OK";
const POST: &str = "POST";
const GET: &str = "GET";
const TEXT_PLAIN: &str = "Content-Type: text/plain";
const OCTET_STREAM: &str = "Content-Type: application/octet-stream";
const CONTENT_LENGTH_NAME: &str = "Content-Length: ";
const CONTENT_ENCODING_GZIP: &str = "Content-Encoding: gzip";
const ACCEPT_ENCODING: &str = "Accept-Encoding";
const GZIP: &str = "gzip";

#[derive(Debug)]
struct Request {
    method: String,
    path: String,
    version: String,
    headers: HashMap<String, String>,
    body: String,
}

fn parse_request(buf: &[u8; 1024]) -> Request {
    let request_str = String::from_utf8_lossy(&buf[..]);

    let mut lines: Vec<String> = request_str.lines().map(|line| line.to_string()).collect();
    // let request_line = lines.first().unwrap().to_string();
    let first_line = lines.first().unwrap().clone();
    let status_line = first_line.split_whitespace().collect::<Vec<&str>>();
    lines.remove(0);

    // get body
    let mut collect = false;
    let mut headers_state = true;
    let mut body = String::from("");
    let mut headers: Vec<&str> = vec!();
    for line in &lines {
        if collect {
            body.push_str(line);
        }
        if line.is_empty() {
            collect = true;
            headers_state = false;
        } else if headers_state {
            headers.push(&*line);
        }
    }
    body = body.trim_matches(char::from(0)).to_string();

    Request{
        method: status_line[0].to_string(),
        path: status_line[1].to_string(),
        version:status_line[2].to_string(),
        headers: headers.iter().map(|header| {
            let parts: Vec<&str> = header.split(": ").collect();
            if parts.len() >= 2 {
                (parts[0].to_string(), parts[1].to_string())
            } else {
                (parts[0].to_string(), "".to_string())
            }
        }).collect(),
        body,
    }
}

fn process_root(stream: &mut TcpStream, request: &Request) {
    if (request.headers.get(CONNECTION_CLOSE).is_some() && request.headers.get(CONNECTION_CLOSE).unwrap().eq(CONNECTION_CLOSE_VALUE)) {
        stream.write_all(OK_EMPTY_CONNECTION_CLOSE.as_bytes()).unwrap();
        stream.flush().unwrap();
    } else {
        stream.write_all(OK_EMPTY.as_bytes()).unwrap();
        stream.flush().unwrap();
    }
}

fn process_404(stream: &mut TcpStream, request: &Request) {
    stream.write_all(NOT_FOUND_EMPTY.as_bytes()).unwrap();
    stream.flush().unwrap();
}

fn process_echo(stream: &mut TcpStream, request: &Request) {
    let contents = request.path.split_at(6).1;
        let length = contents.len();
        let mut response = String::from("");
        if (request.headers.get(ACCEPT_ENCODING).is_some() && request.headers.get(ACCEPT_ENCODING).unwrap().contains(GZIP)) {
            let mut e = GzEncoder::new(Vec::new(), Compression::default());
            e.write_all(contents.as_bytes()).unwrap();
            let compressed_bytes = e.finish().unwrap();
            let slice: &[u8] = &compressed_bytes;
            let compressed_lenght = slice.len();
            response = format!("{OK}\r\n{TEXT_PLAIN}\r\n{CONTENT_ENCODING_GZIP}\r\n{CONTENT_LENGTH_NAME}{compressed_lenght}\r\n\r\n");
            stream.write_all(response.as_bytes()).unwrap();
            stream.write_all(slice).unwrap();
            stream.flush().unwrap();
        } else {
            response = String::from("");
            if (request.headers.get(CONNECTION_CLOSE).is_some() && request.headers.get(CONNECTION_CLOSE).unwrap().eq(CONNECTION_CLOSE_VALUE)) {
                response = format!("{OK}\r\n{TEXT_PLAIN}\r\n{ALL_CONNECTION_CLOSE}\r\n{CONTENT_LENGTH_NAME}{length}\r\n\r\n{contents}");
            } else {
                response = format!("{OK}\r\n{TEXT_PLAIN}\r\n{CONTENT_LENGTH_NAME}{length}\r\n\r\n{contents}");
            }
            stream.write(response.as_bytes()).unwrap();
            stream.flush().unwrap();
        }
}

fn process_user_agent(stream: &mut TcpStream, request: &Request) {
    let contents = request.headers.get(USER_AGENT).unwrap();
    let length = contents.len();

    let mut response = String::from("");
    if (request.headers.get(CONNECTION_CLOSE).is_some() && request.headers.get(CONNECTION_CLOSE).unwrap().eq(CONNECTION_CLOSE_VALUE)) {
        response = format!("{OK}\r\n{TEXT_PLAIN}\r\n{ALL_CONNECTION_CLOSE}\r\n{CONTENT_LENGTH_NAME}{length}\r\n\r\n{contents}");
    } else {
        response = format!("{OK}\r\n{TEXT_PLAIN}\r\n{CONTENT_LENGTH_NAME}{length}\r\n\r\n{contents}");
    }

    stream.write_all(response.as_bytes()).unwrap();
    stream.flush().unwrap();
}

fn process_files_get(stream: &mut TcpStream, request: &Request) {
    let mut args = env::args().skip(1);
    let dir = args.nth(1).unwrap_or_default();
    let file_path = request.path.strip_prefix("/files/").unwrap_or("");
    println!("dir: {:?}", dir);
    println!("file: {:?}", file_path);

    let contents = match fs::read_to_string(format!("{}/{}", dir, file_path)) {
        Ok(contents) => contents,
        Err(_) => {
            stream.write_all(NOT_FOUND_EMPTY.as_bytes()).unwrap();
            return;
        }
    };
    let length = contents.len();
    let response = format!("{OK}\r\n{OCTET_STREAM}\r\n{CONTENT_LENGTH_NAME}{length}\r\n\r\n{contents}");
    stream.write_all(response.as_bytes()).unwrap();
    stream.flush().unwrap();
}

fn process_files_post(stream: &mut TcpStream, request: &Request) {
    println!("{request:#?}");
    let mut iter = env::args().into_iter();
    iter.next();
    let mut dir = String::from("");
    if let Some(dirFlag) = iter.next() {
        dir = iter.next().unwrap();
    }
    let file = request.path.strip_prefix("/files/").unwrap_or("");
    println!("dir: {:?}", dir);
    println!("file: {:?}", file);
    let mut file = File::create(format!("{}/{}",dir,file)).unwrap();
    file.write_all(request.body.as_bytes()).unwrap();
    let response = format!("{CREATED_EMPTY}");
    stream.write_all(response.as_bytes()).unwrap();
    stream.flush().unwrap();
}

fn handle_stream(mut stream: TcpStream) {
    loop {
        let mut buf = [0; 1024];
        let bytes_read = match stream.read(&mut buf) {
            Ok(s) => s,
            Err(_) => break,
        };
        let req = parse_request(&buf);

        println!("{req:#?}");
        if req.path == "/" {
            process_root(&mut stream, &req);
        } else if req.path.starts_with("/echo") {
            process_echo(&mut stream, &req);
        } else if req.path.starts_with("/user-agent") {
            process_user_agent(&mut stream, &req);
        } else if req.method == GET && req.path.starts_with("/files") {
            process_files_get(&mut stream, &req);
        } else if req.method == POST && req.path.starts_with("/files") {
            process_files_post(&mut stream, &req);
        } else {
            process_404(&mut stream, &req);
        }

        // stream.write_all(&response.build()).unwrap();
        // stream.flush().unwrap();
        
        if let Some(connection) = req.headers.get("Connection") {
            if connection.eq_ignore_ascii_case("close") {
                break;
            }
        }
    }
}

// fn handle_connection(mut stream: TcpStream) {
//     let req = parse_request(&mut stream);
//
//     println!("{req:#?}");
//     if req.path == "/" {
//         process_root(&mut stream, &req);
//     } else if req.path.starts_with("/echo") {
//         process_echo(&mut stream, &req);
//     } else if req.path.starts_with("/user-agent") {
//         process_user_agent(&mut stream, &req);
//     } else if req.method == GET && req.path.starts_with("/files") {
//         process_files_get(&mut stream, &req);
//     } else if req.method == POST && req.path.starts_with("/files") {
//         process_files_post(&mut stream, &req);
//     } else {
//         process_404(&mut stream, &req);
//     }
// }

fn main() {
    let listener = TcpListener::bind("127.0.0.1:4221").unwrap();
    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                thread::spawn(move || {
                   handle_stream(stream.try_clone().unwrap());
                });
            }
            Err(e) => {
                println!("error: {}", e);
            }
        }
    }
}
