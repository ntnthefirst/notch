//! Waiting on a socket with a time limit. The standard library only offers
//! socket timeouts, and Windows leaves a socket in an undefined state once
//! such a timeout has fired.

use std::io;
use std::os::windows::io::AsRawSocket;
use std::time::Duration;

use windows::Win32::Networking::WinSock::{
    POLLRDNORM, POLLWRNORM, SOCKET, SOCKET_ERROR, WSAPOLL_EVENT_FLAGS, WSAPOLLFD, WSAPoll,
};

/// Waits until reading would not block: there is data, a connection to
/// accept, the end of the stream or an error to collect. `false` when the
/// time passed first.
pub fn wait_readable(socket: &impl AsRawSocket, timeout: Duration) -> io::Result<bool> {
    wait(socket, POLLRDNORM, timeout)
}

/// Waits until writing would not block, or would fail at once. `false`
/// when the time passed first.
pub fn wait_writable(socket: &impl AsRawSocket, timeout: Duration) -> io::Result<bool> {
    wait(socket, POLLWRNORM, timeout)
}

fn wait(
    socket: &impl AsRawSocket,
    events: WSAPOLL_EVENT_FLAGS,
    timeout: Duration,
) -> io::Result<bool> {
    let mut entry = WSAPOLLFD {
        fd: SOCKET(socket.as_raw_socket() as usize),
        events,
        revents: WSAPOLL_EVENT_FLAGS(0),
    };
    let millis = i32::try_from(timeout.as_millis()).unwrap_or(i32::MAX);
    // SAFETY: `entry` is one valid, writable element that outlives the call,
    // and the borrowed socket stays open for as long as the call runs.
    let ready = unsafe { WSAPoll(&mut entry, 1, millis) };
    if ready == SOCKET_ERROR {
        return Err(io::Error::last_os_error());
    }
    // A closed or failed connection also counts: the next read or write
    // reports it.
    Ok(ready > 0)
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::net::{Ipv4Addr, TcpListener, TcpStream};
    use std::time::Instant;

    use super::*;

    const SHORT: Duration = Duration::from_millis(30);
    /// For what must happen. No computer is this slow, however busy:
    /// running out only ends a test that hangs.
    const LONG: Duration = Duration::from_secs(120);

    /// A listener on the loopback address, and a connection to it.
    fn pair() -> (TcpListener, TcpStream, TcpStream) {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (served, _) = listener.accept().unwrap();
        (listener, client, served)
    }

    #[test]
    fn a_quiet_socket_is_not_readable_until_data_arrives() {
        let (_listener, mut client, served) = pair();
        let started = Instant::now();
        assert!(!wait_readable(&served, SHORT).unwrap());
        assert!(started.elapsed() >= SHORT / 2);

        client.write_all(b"x").unwrap();
        assert!(wait_readable(&served, LONG).unwrap());
    }

    #[test]
    fn a_fresh_socket_is_writable_at_once() {
        let (_listener, client, _served) = pair();
        // At once is without waiting at all.
        assert!(wait_writable(&client, Duration::ZERO).unwrap());
        assert!(wait_writable(&client, LONG).unwrap());
    }

    #[test]
    fn a_closed_connection_wakes_the_waiter() {
        let (_listener, client, served) = pair();
        drop(client);
        assert!(wait_readable(&served, LONG).unwrap());
    }

    #[test]
    fn a_listener_is_readable_when_someone_connects() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        assert!(!wait_readable(&listener, SHORT).unwrap());
        let _client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        assert!(wait_readable(&listener, LONG).unwrap());
    }

    #[test]
    fn a_zero_wait_returns_at_once() {
        let (_listener, _client, served) = pair();
        assert!(!wait_readable(&served, Duration::ZERO).unwrap());
    }
}
