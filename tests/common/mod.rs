// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

//! What the tests share: a folder of each test's own, programs written there that stand in for ssh, and an HTTP server
//! that stands in for gasho.4rtofl.org and GitHub's API.
// Each test file takes what it needs of this module.
#![allow(dead_code)]

use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;

/// Serves `routes` (a path, without its query, with the status and the body to answer) on 127.0.0.1 until the test
/// ends, and answers 404 for any other path. Returns its base URL, `http://127.0.0.1:<port>`.
pub fn http(routes: Vec<(&str, u16, Vec<u8>)>) -> String {
    http_cut(routes, "")
}

/// [`http`], whose connection ends half way through the body of the path `cut`.
pub fn http_cut(routes: Vec<(&str, u16, Vec<u8>)>, cut: &'static str) -> String {
    let routes: Vec<(String, u16, Vec<u8>)> = routes
        .into_iter()
        .map(|(path, status, body)| (path.to_owned(), status, body))
        .collect();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut head = Vec::new();
            let mut byte = [0u8; 1];
            while !head.ends_with(b"\r\n\r\n") && stream.read(&mut byte).is_ok_and(|n| n == 1) {
                head.push(byte[0]);
            }
            let head = String::from_utf8_lossy(&head);
            let target = head.split_whitespace().nth(1).unwrap_or_default();
            let path = target.split('?').next().unwrap_or_default();
            let (status, body) = routes
                .iter()
                .find(|(route, _, _)| route == path)
                .map_or((404, b"not found".to_vec()), |(_, status, body)| {
                    (*status, body.clone())
                });
            let _ = write!(
                stream,
                "HTTP/1.1 {status} Answer\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let sent = if path == cut { body.len() / 2 } else { body.len() };
            let _ = stream.write_all(&body[..sent]);
        }
    });
    base
}

/// A `.tar.gz` of the program `name`, whose bytes are `text`.
pub fn tar_gz(name: &str, text: &[u8]) -> Vec<u8> {
    let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    let mut builder = tar::Builder::new(gz);
    let mut header = tar::Header::new_gnu();
    header.set_size(text.len() as u64);
    header.set_mode(0o755);
    header.set_cksum();
    builder.append_data(&mut header, name, text).unwrap();
    builder.into_inner().unwrap().finish().unwrap()
}

/// An empty folder for one test, in the system's temporary folder.
pub fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gasho-installer-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// Writes `text` at `path` as a program: a shell script. A child writes it, never this process: a file this process
/// had open for writing stays open in a child another test forks meanwhile until that child execs, and running the
/// program then fails with ETXTBSY.
#[cfg(unix)]
pub fn program(path: &std::path::Path, text: &str) {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut child = Command::new("sh")
        .args(["-c", r#"cat > "$1" && chmod 755 "$1""#, "sh"])
        .arg(path)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(text.as_bytes()).unwrap();
    assert!(child.wait().unwrap().success(), "{} was not written", path.display());
}
