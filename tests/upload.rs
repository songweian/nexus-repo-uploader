use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

#[test]
fn uploads_repo_and_skips_checksums() {
    let repo = tempfile_dir("repo");
    write_file(&repo, "org/demo/app/1.0/app-1.0.pom", "<project/>");
    write_file(&repo, "org/demo/app/1.0/app-1.0.jar", "jar-bytes");
    write_file(&repo, "org/demo/app/1.0/app-1.0.jar.sha1", "abc");
    write_file(&repo, "org/demo/app/1.0/_remote.repositories", "central=");

    let server = TestServer::start();
    let output = Command::new(env!("CARGO_BIN_EXE_nexus-repo-uploader"))
        .args([
            "--local-repository",
            repo.to_str().unwrap(),
            "--repository-url",
            &server.base_url,
            "--username",
            "admin",
            "--password",
            "secret",
            "--threads",
            "2",
            "--retries",
            "0",
        ])
        .output()
        .expect("run uploader");

    assert!(
        output.status.success(),
        "stdout={}\nstderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    let bodies = server.bodies.lock().unwrap();
    assert_eq!(
        bodies.get("/repository/maven-releases/org/demo/app/1.0/app-1.0.pom"),
        Some(&"<project/>".to_string())
    );
    assert_eq!(
        bodies.get("/repository/maven-releases/org/demo/app/1.0/app-1.0.jar"),
        Some(&"jar-bytes".to_string())
    );
    assert!(!bodies.contains_key("/repository/maven-releases/org/demo/app/1.0/app-1.0.jar.sha1"));
}

#[test]
fn init_writes_sample_config() {
    let dir = tempfile_dir("init");
    let output = Command::new(env!("CARGO_BIN_EXE_nexus-repo-uploader"))
        .current_dir(&dir)
        .arg("init")
        .output()
        .expect("run init");
    assert!(output.status.success());
    let content = fs::read_to_string(dir.join("nexus-repo-uploader.toml")).unwrap();
    assert!(content.contains("repository_url"));
}

fn tempfile_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "nexus-repo-uploader-{name}-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_file(root: &PathBuf, relative: &str, content: &str) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

struct TestServer {
    base_url: String,
    bodies: Arc<Mutex<HashMap<String, String>>>,
}

impl TestServer {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let bodies = Arc::new(Mutex::new(HashMap::new()));
        let existing = Arc::new(Mutex::new(HashMap::<String, bool>::new()));
        let bodies_clone = Arc::clone(&bodies);
        let existing_clone = Arc::clone(&existing);
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let bodies = Arc::clone(&bodies_clone);
                let existing = Arc::clone(&existing_clone);
                thread::spawn(move || handle_client(stream, bodies, existing));
            }
        });
        thread::sleep(Duration::from_millis(20));
        Self {
            base_url: format!("http://{addr}/repository/maven-releases"),
            bodies,
        }
    }
}

fn handle_client(
    mut stream: std::net::TcpStream,
    bodies: Arc<Mutex<HashMap<String, String>>>,
    existing: Arc<Mutex<HashMap<String, bool>>>,
) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let mut buf = Vec::new();
    let mut tmp = [0u8; 1024];
    loop {
        match stream.read(&mut tmp) {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&tmp[..n]);
                if buf.windows(4).any(|w| w == b"\r\n\r\n") {
                    break;
                }
            }
            Err(_) => return,
        }
    }
    let header_end = buf.windows(4).position(|w| w == b"\r\n\r\n").unwrap_or(buf.len());
    let header_text = String::from_utf8_lossy(&buf[..header_end]).to_string();
    let mut lines = header_text.lines();
    let request_line = lines.next().unwrap_or("");
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("").to_string();
    let mut content_length = 0usize;
    for line in lines {
        let lower = line.to_ascii_lowercase();
        if let Some(value) = lower.strip_prefix("content-length:") {
            content_length = value.trim().parse().unwrap_or(0);
        }
    }
    let mut body = buf[header_end + 4..].to_vec();
    while body.len() < content_length {
        match stream.read(&mut tmp) {
            Ok(0) => break,
            Ok(n) => body.extend_from_slice(&tmp[..n]),
            Err(_) => break,
        }
    }

    if method == "GET" {
        let found = existing.lock().unwrap().get(&path).copied().unwrap_or(false);
        let (status, payload) = if found {
            ("200 OK", "found")
        } else {
            ("404 Not Found", "missing")
        };
        let response = format!(
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",
            payload.len()
        );
        let _ = stream.write_all(response.as_bytes());
        return;
    }

    if method == "PUT" {
        bodies
            .lock()
            .unwrap()
            .insert(path.clone(), String::from_utf8_lossy(&body).to_string());
        existing.lock().unwrap().insert(path, true);
        let payload = "created";
        let response = format!(
            "HTTP/1.1 201 Created\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",
            payload.len()
        );
        let _ = stream.write_all(response.as_bytes());
    }
}
