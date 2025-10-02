use std::{env, fs, io::{BufReader, prelude::*}, net::{TcpListener, TcpStream}, thread};
use std::collections::HashMap;

const USER_AGENT: &str = "User-Agent";
const OK_EMPTY: &str = "HTTP/1.1 200 OK\r\n\r\n";
const OK: &str = "HTTP/1.1 200 OK";
const NOT_FOUND: &str = "HTTP/1.1 404 Not Found\r\n\r\n";

#[derive(Debug)]
struct Request<'a> {
    method: &'a str,
    path: &'a str,
    version: &'a str,
    headers: HashMap<&'a str,  &'a str>,
    body: &'a str,
}

fn parse_request<'a>(request: &'a Vec<String>) -> Request<'a> {
    let mut iter = request.iter();
    let status_line = iter.next().unwrap().split_whitespace().collect::<Vec<&str>>();
    Request{
        method: status_line[0],
        path: status_line[1],
        version:status_line[2],
        headers: iter.map(|header| {
            let parts: Vec<&str> = header.split(": ").collect();
            if parts.len() >= 2 {
                (parts[0], parts[1])
            } else {
                (parts[0], "")
            }
        }).collect(),
        body: "",
    }
}

fn process_root(mut stream : TcpStream,request: &Request) {
    stream.write_all(OK_EMPTY.as_bytes()).unwrap();
}

fn process_404(mut stream : TcpStream,request: &Request) {
    stream.write_all(NOT_FOUND.as_bytes()).unwrap();
}

fn process_echo(mut stream : TcpStream,request: &Request) {
    let contents = request.path.split_at(6).1;
    let length = contents.len();

    let response = format!("{OK}\r\nContent-Type: text/plain\r\nContent-Length: {length}\r\n\r\n{contents}");
    stream.write_all(response.as_bytes()).unwrap();
}

fn process_user_agent(mut stream : TcpStream,request: &Request) {
    let contents = request.headers.get(USER_AGENT).unwrap();
    let length = contents.len();

    let response = format!("{OK}\r\nContent-Type: text/plain\r\nContent-Length: {length}\r\n\r\n{contents}");
    stream.write_all(response.as_bytes()).unwrap();
}

fn process_files(mut stream : TcpStream,request: &Request) {
    let mut iter = env::args().into_iter();
    iter.next();
    let mut dir = String::from("");
    if let Some(dirFlag) = iter.next() {
        dir = iter.next().unwrap();
    }
    let file = request.path.split_at(7).1;
    println!("dir: {:?}", dir);
    println!("file: {:?}", file);

    let contents = match fs::read_to_string(format!("{}/{}",dir,file)) {
        Ok(line) => {line}
        Err(_) => String::from({ "404" })
    } ;
    if contents == "404" {
        stream.write_all(NOT_FOUND.as_bytes()).unwrap();
        return
    }
    let length = contents.len();
    let response = format!("{OK}\r\nContent-Type: application/octet-stream\r\nContent-Length: {length}\r\n\r\n{contents}");
    stream.write_all(response.as_bytes()).unwrap();
}

fn handle_connection(stream: TcpStream) {
    let buf_reader = BufReader::new(&stream);
    let http_request: Vec<_> = buf_reader
        .lines()
        .map(|result| result.unwrap())
        .take_while(|line| !line.is_empty())
        .collect();

    let req = parse_request(&http_request);
    println!("{req:#?}");
    if req.path == "/" {
        process_root(stream, &req);
    } else if req.path.starts_with("/echo") {
        process_echo(stream, &req);
    } else if req.path.starts_with("/user-agent") {
        process_user_agent(stream, &req);
    } else if req.path.starts_with("/files") {
        process_files(stream, &req);
    } else {
        process_404(stream, &req);
    }
}

fn main() {
    let listener = TcpListener::bind("127.0.0.1:4221").unwrap();
    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                thread::spawn(|| {
                    handle_connection(stream);
                });
            }
            Err(e) => {
                println!("error: {}", e);
            }
        }
    }
}
