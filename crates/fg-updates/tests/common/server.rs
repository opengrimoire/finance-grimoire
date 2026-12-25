//! A small server that answers like GitHub, and that can misbehave on request.

use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

/// What the server does instead of its work.
#[derive(Clone, Debug)]
pub enum Answer {
    /// Another content, with the right length.
    Content(Vec<u8>),
    /// Only a status.
    Status(u16),
    /// Another address.
    Redirect(String),
    /// The right length, and the connection ends after some bytes.
    Cut(usize),
    /// The whole file, also when only the rest was asked for.
    Whole,
    /// Never the end of the file.
    Endless,
}

#[derive(Debug, Default)]
struct State {
    /// Answers by a part of the path. The first that fits counts.
    answers: BTreeMap<String, Answer>,
    /// Ends every connection from this request on, counted from zero.
    dead_from: Option<usize>,
    requests: Vec<String>,
}

/// Serves two folders of the maintainer. It ends together with the test.
pub struct Server {
    pub address: String,
    state: Arc<Mutex<State>>,
}

fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Server {
    pub fn new(page: PathBuf, published: PathBuf) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
        let port = listener.local_addr().expect("an address").port();
        let state = Arc::new(Mutex::new(State::default()));
        let shared = Arc::clone(&state);
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (page, published) = (page.clone(), published.clone());
                let state = Arc::clone(&shared);
                thread::spawn(move || {
                    // A client that goes away is a normal case here.
                    let _ = serve(stream, port, &page, &published, &state);
                });
            }
        });
        Self {
            address: format!("http://127.0.0.1:{port}/"),
            state,
        }
    }

    /// Misbehaves for every path that has this part.
    pub fn answer(&self, part: &str, answer: Answer) {
        lock(&self.state).answers.insert(part.to_owned(), answer);
    }

    /// Behaves well again, and forgets the requests.
    pub fn repair(&self) {
        *lock(&self.state) = State::default();
    }

    /// Answers some requests, and then none.
    pub fn die_after(&self, requests: usize) {
        *lock(&self.state) = State {
            dead_from: Some(requests),
            ..State::default()
        };
    }

    /// Lists the paths of all requests, with the range that they asked for.
    pub fn requests(&self) -> Vec<String> {
        lock(&self.state).requests.clone()
    }
}

fn serve(
    mut stream: TcpStream,
    port: u16,
    page: &std::path::Path,
    published: &std::path::Path,
    state: &Mutex<State>,
) -> std::io::Result<()> {
    let mut lines = BufReader::new(stream.try_clone()?).lines();
    let first = lines.next().transpose()?.unwrap_or_default();
    let path = first.split(' ').nth(1).unwrap_or_default().to_owned();
    let mut from = None;
    for line in lines {
        let line = line?.to_ascii_lowercase();
        if line.is_empty() {
            break;
        }
        if let Some(range) = line.strip_prefix("range: bytes=") {
            from = range.trim_end_matches('-').parse::<usize>().ok();
        }
    }
    let (answer, dead) = {
        let mut state = lock(state);
        let dead = state
            .dead_from
            .is_some_and(|limit| state.requests.len() >= limit);
        let range = from.map_or(String::new(), |from| format!(" from {from}"));
        state.requests.push(format!("{path}{range}"));
        let answer = state
            .answers
            .iter()
            .find(|(part, _)| path.contains(part.as_str()))
            .map(|(_, answer)| answer.clone());
        (answer, dead)
    };
    if dead {
        return Ok(());
    }
    if let Some(Answer::Status(status)) = answer {
        return write!(
            stream,
            "HTTP/1.1 {status} No\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
        );
    }
    // GitHub answers a release download with a temporary address at another host.
    let redirect = match &answer {
        Some(Answer::Redirect(target)) => Some(target.clone()),
        _ => path
            .strip_prefix("/releases/download/")
            .map(|file| format!("http://127.0.0.1:{port}/storage/{file}?key=secret")),
    };
    if let Some(target) = redirect {
        return write!(
            stream,
            "HTTP/1.1 302 Found\r\nlocation: {target}\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
        );
    }
    let plain = path.split('?').next().unwrap_or_default();
    let file = plain
        .strip_prefix("/page/")
        .map(|name| page.join(name))
        .or_else(|| {
            plain
                .strip_prefix("/storage/")
                .map(|name| published.join(name))
        });
    let content = match (&answer, file.map(fs::read)) {
        (Some(Answer::Content(content)), _) => content.clone(),
        (_, Some(Ok(content))) => content,
        _ => {
            return write!(
                stream,
                "HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
            );
        }
    };
    if matches!(answer, Some(Answer::Endless)) {
        write!(stream, "HTTP/1.1 200 OK\r\nconnection: close\r\n\r\n")?;
        loop {
            stream.write_all(&[b' '; 65536])?;
        }
    }
    let total = content.len();
    let from = from.filter(|_| !matches!(answer, Some(Answer::Whole)));
    let body = match from {
        Some(from) if from >= total => {
            return write!(
                stream,
                "HTTP/1.1 416 Range Not Satisfiable\r\ncontent-range: bytes */{total}\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
            );
        }
        Some(from) => {
            write!(
                stream,
                "HTTP/1.1 206 Partial Content\r\ncontent-range: bytes {from}-{}/{total}\r\n",
                total - 1
            )?;
            &content[from..]
        }
        None => {
            write!(stream, "HTTP/1.1 200 OK\r\n")?;
            &content[..]
        }
    };
    write!(
        stream,
        "content-length: {}\r\nconnection: close\r\n\r\n",
        body.len()
    )?;
    match answer {
        Some(Answer::Cut(after)) => stream.write_all(&body[..after.min(body.len())]),
        _ => stream.write_all(body),
    }
}
