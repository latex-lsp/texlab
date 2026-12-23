use std::{
    cmp::Reverse,
    fs,
    io::{self, BufRead, BufReader, Write},
    path::{Path, PathBuf},
    time::Duration,
};

use serde::{Serialize, de::DeserializeOwned};

#[cfg(unix)]
use std::os::unix::net::{UnixListener, UnixStream};

#[cfg(windows)]
use uds_windows::{UnixListener, UnixStream};

fn socket_dir() -> PathBuf {
    dirs::runtime_dir().unwrap_or(std::env::temp_dir())
}

fn socket_path() -> PathBuf {
    socket_dir().join(format!("texlab-{}.sock", std::process::id()))
}

/// Offers a request to all instances, newest first, until one accepts it.
pub fn send_request<T: Serialize>(msg: &T) -> io::Result<bool> {
    let mut sockets = fs::read_dir(socket_dir())?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("texlab-") && name.ends_with(".sock"))
        })
        .collect::<Vec<_>>();

    sockets.sort_by_key(|path| {
        Reverse(
            path.symlink_metadata()
                .and_then(|meta| meta.modified())
                .ok(),
        )
    });

    Ok(sockets
        .iter()
        .any(|path| offer_request(path, msg).unwrap_or(false)))
}

fn offer_request<T: Serialize>(path: &Path, msg: &T) -> io::Result<bool> {
    let mut conn = UnixStream::connect(path).inspect_err(|why| {
        if why.kind() == io::ErrorKind::ConnectionRefused {
            let _ = fs::remove_file(path);
        }
    })?;

    conn.set_read_timeout(Some(Duration::from_secs(1)))?;
    conn.write_all(format!("{}\n", serde_json::to_string(msg)?).as_bytes())?;
    Ok(serde_json::from_reader(conn)?)
}

pub fn spawn_server<T, F>(mut event_handler: F) -> io::Result<()>
where
    T: DeserializeOwned,
    F: FnMut(T) -> bool + Send + 'static,
{
    let socket_path = socket_path();
    let _ = fs::remove_file(&socket_path);
    let listener = UnixListener::bind(socket_path)?;

    std::thread::spawn(move || {
        for conn in listener.incoming().flatten() {
            let _ = handle_request(conn, &mut event_handler);
        }
    });

    Ok(())
}

pub fn remove_socket() {
    let _ = fs::remove_file(socket_path());
}

fn handle_request<T, F>(conn: UnixStream, event_handler: &mut F) -> io::Result<()>
where
    T: DeserializeOwned,
    F: FnMut(T) -> bool,
{
    let mut conn = BufReader::new(conn);
    let mut line = String::new();
    conn.read_line(&mut line)?;
    let msg = serde_json::from_str(&line)?;
    serde_json::to_writer(conn.into_inner(), &event_handler(msg))?;
    Ok(())
}
