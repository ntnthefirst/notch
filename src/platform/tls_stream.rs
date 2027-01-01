//! An encrypted connection that stays open, through the sockets of
//! Windows. Windows makes the encryption, checks the certificate against
//! its own list, and refuses anything older than TLS 1.2. There is no way
//! around any of that here, and no connection without it.

use std::sync::Arc;
use std::sync::mpsc::{SyncSender, sync_channel};

use windows::Foundation::{
    AsyncActionCompletedHandler, AsyncOperationCompletedHandler,
    AsyncOperationWithProgressCompletedHandler,
};
use windows::Networking::HostName;
use windows::Networking::Sockets::{SocketProtectionLevel, StreamSocket};
use windows::Storage::Streams::{Buffer, DataReader, DataWriter, IBuffer, InputStreamOptions};
use windows::core::{Error, HSTRING, Result};

use super::com::{Apartment, Threading};
use crate::mail::Failure;
use crate::mail::port::{Hear, Heard, Wire};
use crate::theme::mail::{CONNECT_WAIT, READ_BYTES};

/// The families of errors of Windows about certificates and encryption.
const TRUST_ERRORS: [u32; 2] = [0x800B, 0x8009];

/// A connection, usable on the thread that made it. What comes in is told
/// on a thread of Windows.
pub struct TlsStream {
    // Before the apartment: fields are dropped in this order, and the
    // socket has to go while COM is still set up on the thread.
    socket: Socket,
    hear: Arc<dyn Fn(Heard) + Send + Sync>,
    _apartment: Apartment,
}

/// The socket, which is closed when this goes. That also ends a read that
/// is still waiting.
struct Socket(StreamSocket);

impl Drop for Socket {
    fn drop(&mut self) {
        let _ = self.0.Close();
    }
}

impl TlsStream {
    /// Connects, and returns when the other side has proved who it is.
    pub fn connect(host: &str, port: u16, hear: Hear) -> std::result::Result<Self, Failure> {
        let apartment = Apartment::enter(Threading::Multi).map_err(why)?;
        let socket = Socket(StreamSocket::new().map_err(why)?);
        let reached = open(&socket.0, host, port).map_err(why)?;
        if !reached {
            return Err(Failure::Unreachable);
        }
        // Windows promises it, and a password depends on it.
        let level = socket
            .0
            .Information()
            .and_then(|info| info.ProtectionLevel());
        if level.map_err(why)?.0 < SocketProtectionLevel::Tls12.0 {
            return Err(Failure::Insecure);
        }
        Ok(Self {
            socket,
            hear: hear.into(),
            _apartment: apartment,
        })
    }

    fn start_reading(&self) -> Result<()> {
        let buffer = Buffer::Create(READ_BYTES)?;
        let input = self.socket.0.InputStream()?;
        let reading = input.ReadAsync(&buffer, READ_BYTES, InputStreamOptions::Partial)?;
        let hear = Arc::clone(&self.hear);
        let done =
            AsyncOperationWithProgressCompletedHandler::<IBuffer, u32>::new(move |reading, _| {
                let read = reading
                    .as_ref()
                    .and_then(|reading| reading.GetResults().ok());
                let bytes = read.and_then(|buffer| bytes_of(&buffer).ok());
                hear(match bytes {
                    Some(bytes) if !bytes.is_empty() => Heard::Bytes(bytes),
                    _ => Heard::Closed,
                });
                Ok(())
            });
        reading.SetCompleted(&done)
    }

    /// Whether all of it went out in time.
    fn write(&self, bytes: &[u8]) -> Result<bool> {
        let writer = DataWriter::CreateDataWriter(&self.socket.0.OutputStream()?)?;
        writer.WriteBytes(bytes)?;
        let storing = writer.StoreAsync()?;
        let sent = in_time(|done| {
            storing.SetCompleted(&AsyncOperationCompletedHandler::new(move |_, _| {
                let _ = done.send(());
                Ok(())
            }))
        })?;
        if sent {
            storing.GetResults()?;
        }
        // The stream stays with the socket.
        writer.DetachStream()?;
        Ok(sent)
    }
}

impl Wire for TlsStream {
    fn send(&mut self, bytes: &[u8]) -> std::result::Result<(), Failure> {
        let sent = self.write(bytes).map_err(why)?;
        sent.then_some(()).ok_or(Failure::Unreachable)
    }

    fn listen(&mut self) -> std::result::Result<(), Failure> {
        self.start_reading().map_err(why)
    }
}

fn open(socket: &StreamSocket, host: &str, port: u16) -> Result<bool> {
    let control = socket.Control()?;
    control.SetMinProtectionLevel(SocketProtectionLevel::Tls12)?;
    let host = HostName::CreateHostName(&HSTRING::from(host))?;
    let port = HSTRING::from(port.to_string());
    let level = SocketProtectionLevel::Tls12;
    let connecting = socket.ConnectWithProtectionLevelAsync(&host, &port, level)?;
    let ended = in_time(|done| {
        connecting.SetCompleted(&AsyncActionCompletedHandler::new(move |_, _| {
            let _ = done.send(());
            Ok(())
        }))
    })?;
    if ended {
        connecting.GetResults()?;
    } else {
        connecting.Cancel()?;
    }
    Ok(ended)
}

/// Waits for something Windows does by itself. `begin` gets the end of a
/// line to call when it is done. Returns whether that came in time.
fn in_time(begin: impl FnOnce(SyncSender<()>) -> Result<()>) -> Result<bool> {
    let (done, wait) = sync_channel(1);
    begin(done)?;
    Ok(wait.recv_timeout(CONNECT_WAIT).is_ok())
}

fn bytes_of(buffer: &IBuffer) -> Result<Vec<u8>> {
    let mut bytes = vec![0; buffer.Length()? as usize];
    DataReader::FromBuffer(buffer)?.ReadBytes(&mut bytes)?;
    Ok(bytes)
}

fn why(error: Error) -> Failure {
    let family = error.code().0 as u32 >> 16;
    if TRUST_ERRORS.contains(&family) {
        Failure::Insecure
    } else {
        Failure::Unreachable
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    use windows::core::HRESULT;

    use super::*;

    #[test]
    fn a_server_without_encryption_gets_nothing_from_us() {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        let plays = std::thread::spawn(move || {
            let (mut client, _) = server.accept().unwrap();
            let mut first = [0; 1];
            client.read_exact(&mut first).unwrap();
            client.write_all(b"* OK IMAP4rev1 ready\r\n").unwrap();
            first[0]
        });
        let stream = TlsStream::connect("127.0.0.1", port, Box::new(|_| {}));
        assert!(matches!(
            stream,
            Err(Failure::Insecure | Failure::Unreachable)
        ));
        // What it got is the start of a handshake, not of a login.
        assert_eq!(plays.join().unwrap(), 0x16);
    }

    #[test]
    fn a_certificate_windows_does_not_trust_is_no_broken_line() {
        let of = |code: u32| why(Error::from_hresult(HRESULT(code as i32)));
        // An unknown root, another name, and a server that refuses.
        assert_eq!(of(0x800B_0109), Failure::Insecure);
        assert_eq!(of(0x8009_0322), Failure::Insecure);
        assert_eq!(of(0x8007_274D), Failure::Unreachable);
    }
}
