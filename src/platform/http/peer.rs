//! Which server a request really reached.
//!
//! The name in an address is looked up twice: by `leads_inside` before
//! anything is sent, and again by WinHTTP when it connects. A name can be
//! made to answer differently the second time, so the first look cannot be
//! the one that counts. The check that counts is made here, on the address
//! at the other end of the connection itself, which WinHTTP gives once the
//! head of the answer is in (`WINHTTP_OPTION_CONNECTION_INFO`). A request
//! that ended up at an address that is not allowed is dropped then, before
//! a byte of the answer is read or handed on.
//!
//! The request itself has gone out by that time. Over TLS that takes a
//! server that proved, with a valid certificate, to be the one the address
//! names. A device on the user's network that a name merely points at
//! cannot do that, so all it is sent is the start of a handshake.
//! Connecting to an address picked beforehand would rule out even that,
//! but WinHTTP has no documented way to do so and still check the
//! certificate against the name.
//!
//! Through a proxy the connection is to the proxy, and it is the proxy
//! that looks the name up: there is no address to check here. WinHTTP does
//! not say whether it used a proxy, but it reports each name it is about
//! to look up, and for a request through a proxy that is the name or the
//! address of the proxy and never that of the server. Only such another
//! name lets a request go unchecked; when WinHTTP reports nothing, the
//! connection is checked.

use std::ffi::c_void;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::Mutex;

use windows::Win32::Networking::WinHttp::{
    WINHTTP_CALLBACK_STATUS_RESOLVING_NAME, WINHTTP_CONNECTION_INFO,
    WINHTTP_OPTION_CONNECTION_INFO, WinHttpQueryOption, WinHttpSendRequest,
    WinHttpSetStatusCallback,
};
use windows::Win32::Networking::WinSock::{
    AF_INET, AF_INET6, SOCKADDR_IN, SOCKADDR_IN6, SOCKADDR_STORAGE,
};

use super::handle::{Handle, reason};
use crate::net::{FetchError, is_public};
use crate::platform::protect::wipe;

/// Most of a server name that is read from WinHTTP, in UTF-16 units. A
/// name on the internet has at most 253.
const NAME_MAX_UNITS: usize = 256;

/// Which addresses a request may end up at.
#[derive(Clone, Copy, Debug)]
pub(super) enum Peers {
    /// Servers on the public internet. The only rule outside tests.
    Public,
    /// This computer as well. The tests have a listener on 127.0.0.1 stand
    /// in for a server.
    #[cfg(test)]
    Loopback,
}

impl Peers {
    fn allows(self, address: IpAddr) -> bool {
        match self {
            Self::Public => is_public(address),
            #[cfg(test)]
            Self::Loopback => is_public(address) || address.to_canonical().is_loopback(),
        }
    }
}

/// The name WinHTTP last said it was about to look up for one request.
#[derive(Default)]
struct Lookups(Mutex<Option<String>>);

/// A request that keeps track of where its connection goes.
pub(super) struct Watched {
    // The order matters: fields are dropped from the top, and the request
    // has to be closed before what its callback writes to is freed.
    request: Handle,
    lookups: Box<Lookups>,
}

impl Watched {
    pub(super) fn new(request: Handle) -> Self {
        // SAFETY: the request is open, and the callback is a function that
        // exists for as long as the program runs. It is only told about
        // names that are looked up.
        //
        // The result is not needed: if WinHTTP refuses, no name is ever
        // noted, and every connection counts as a direct one and is
        // checked.
        unsafe {
            WinHttpSetStatusCallback(
                request.0,
                Some(note_lookup),
                WINHTTP_CALLBACK_STATUS_RESOLVING_NAME,
                0,
            )
        };
        Self {
            request,
            lookups: Box::default(),
        }
    }

    pub(super) const fn handle(&self) -> &Handle {
        &self.request
    }

    /// Sends the request with these header lines and this body.
    pub(super) fn send(&self, headers: &str, body: &[u8]) -> Result<(), FetchError> {
        let length = u32::try_from(body.len()).map_err(|_| FetchError::TooLarge)?;
        let mut units: Vec<u16> = Vec::with_capacity(headers.len());
        units.extend(headers.encode_utf16());
        let optional = (length > 0).then_some(body.as_ptr().cast::<c_void>());
        // WinHTTP reads what it is given, also when that is empty.
        let lines = (!units.is_empty()).then_some(units.as_slice());
        let context = std::ptr::from_ref::<Lookups>(&self.lookups) as usize;
        // SAFETY: the request is open; the headers and the body are passed
        // with their lengths and outlive the call, which has sent them when
        // it returns. `context` is what WinHTTP hands to `note_lookup`: the
        // address of `lookups`, which stays where it is and outlives the
        // request.
        let sent =
            unsafe { WinHttpSendRequest(self.request.0, lines, optional, length, length, context) };
        // They can hold a password.
        wipe(&mut units);
        sent.map_err(|error| reason(&error))
    }

    /// Whether the answer that is coming in is from a server this request
    /// may talk to. To be asked once the head of the answer was received
    /// and before anything of it is read.
    pub(super) fn reached(&self, host: &str, peers: Peers) -> bool {
        let looked_up = self.lookups.0.lock().ok().and_then(|name| name.clone());
        if is_proxy(looked_up.as_deref(), host) {
            return true;
        }
        // An address that cannot be read is not one to trust.
        peer(&self.request).is_some_and(|address| peers.allows(address))
    }
}

impl Drop for Watched {
    fn drop(&mut self) {
        // SAFETY: the request is still open here; without a callback
        // WinHTTP has nothing left to call while it closes the request.
        unsafe { WinHttpSetStatusCallback(self.request.0, None, 0, 0) };
    }
}

/// Whether the name WinHTTP looked up shows that the connection is to a
/// proxy and not to `host` itself. No name, or an empty one, shows nothing:
/// the connection then counts as a direct one, which is checked.
fn is_proxy(looked_up: Option<&str>, host: &str) -> bool {
    let bare = |name: &str| {
        let name = name.trim_start_matches('[').trim_end_matches(']');
        name.strip_suffix('.').unwrap_or(name).to_ascii_lowercase()
    };
    looked_up.is_some_and(|name| !name.is_empty() && bare(name) != bare(host))
}

/// The address at the other end of the connection the answer came over.
fn peer(request: &Handle) -> Option<IpAddr> {
    let mut size = size_of::<WINHTTP_CONNECTION_INFO>() as u32;
    let mut info = WINHTTP_CONNECTION_INFO {
        cbSize: size,
        ..Default::default()
    };
    // SAFETY: the request is open and the head of its answer was received;
    // the call writes one structure of `size` bytes into `info`.
    unsafe {
        WinHttpQueryOption(
            request.0,
            WINHTTP_OPTION_CONNECTION_INFO,
            Some((&raw mut info).cast()),
            &mut size,
        )
    }
    .ok()?;
    let remote = info.RemoteAddress;
    address_of(&remote)
}

fn address_of(storage: &SOCKADDR_STORAGE) -> Option<IpAddr> {
    let at = std::ptr::from_ref(storage);
    if storage.ss_family == AF_INET {
        // SAFETY: the storage is large enough and aligned for every kind
        // of socket address, and its family says which kind it holds.
        let v4 = unsafe { &*at.cast::<SOCKADDR_IN>() };
        // SAFETY: the address is four bytes whichever way they are read.
        let octets = unsafe { v4.sin_addr.S_un.S_addr }.to_ne_bytes();
        Some(IpAddr::V4(Ipv4Addr::from(octets)))
    } else if storage.ss_family == AF_INET6 {
        // SAFETY: as above.
        let v6 = unsafe { &*at.cast::<SOCKADDR_IN6>() };
        // SAFETY: the address is sixteen bytes whichever way they are read.
        let octets = unsafe { v6.sin6_addr.u.Byte };
        Some(IpAddr::V6(Ipv6Addr::from(octets)))
    } else {
        None
    }
}

/// Notes the name WinHTTP is about to look up. WinHTTP calls this while
/// the request is being sent, on the thread that sends it.
unsafe extern "system" fn note_lookup(
    _request: *mut c_void,
    context: usize,
    status: u32,
    information: *mut c_void,
    length: u32,
) {
    if status != WINHTTP_CALLBACK_STATUS_RESOLVING_NAME || context == 0 || information.is_null() {
        return;
    }
    // SAFETY: for this status `information` is the name, in UTF-16 with a
    // closing null.
    let name = unsafe { name_at(information.cast::<u16>(), length) };
    // SAFETY: `context` is the address `Watched::send` passed along: that
    // of the `Lookups` of the request that reports, which is freed only
    // after that request was closed.
    let lookups = unsafe { &*(context as *const Lookups) };
    if let Ok(mut last) = lookups.0.lock() {
        *last = Some(name);
    }
}

/// The text at `start`, up to its closing null and no further than
/// `length` units or the longest name there is.
///
/// # Safety
///
/// `start` points at UTF-16 text that ends in a null.
unsafe fn name_at(start: *const u16, length: u32) -> String {
    let mut units = Vec::new();
    for index in 0..(length as usize).min(NAME_MAX_UNITS) {
        // SAFETY: every unit before the closing null belongs to the text,
        // and the loop ends at that null.
        let unit = unsafe { start.add(index).read_unaligned() };
        if unit == 0 {
            break;
        }
        units.push(unit);
    }
    String::from_utf16_lossy(&units)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_another_name_than_the_servers_shows_a_proxy() {
        assert!(is_proxy(Some("proxy.example.net"), "api.example.com"));
        assert!(is_proxy(Some("10.0.0.8"), "api.example.com"));
        for same in ["api.example.com", "API.Example.COM", "api.example.com."] {
            assert!(!is_proxy(Some(same), "api.example.com"), "{same}");
        }
        assert!(!is_proxy(Some("2606:4700::1111"), "[2606:4700::1111]"));
        // Nothing noted says nothing, and the connection is checked.
        assert!(!is_proxy(None, "api.example.com"));
        assert!(!is_proxy(Some(""), "api.example.com"));
    }

    #[test]
    fn the_rule_outside_tests_takes_only_the_public_internet() {
        let address = |text: &str| text.parse::<IpAddr>().unwrap();
        for public in ["93.184.216.34", "2606:2800:220:1:248:1893:25c8:1946"] {
            assert!(Peers::Public.allows(address(public)), "{public}");
            assert!(Peers::Loopback.allows(address(public)), "{public}");
        }
        for loopback in ["127.0.0.1", "127.8.9.10", "::1", "::ffff:127.0.0.1"] {
            assert!(!Peers::Public.allows(address(loopback)), "{loopback}");
            assert!(Peers::Loopback.allows(address(loopback)), "{loopback}");
        }
        // The rule of the tests opens up this computer and nothing else.
        for inside in ["10.1.2.3", "192.168.0.10", "169.254.169.254", "fd00::1"] {
            assert!(!Peers::Public.allows(address(inside)), "{inside}");
            assert!(!Peers::Loopback.allows(address(inside)), "{inside}");
        }
    }

    #[test]
    fn a_socket_address_from_windows_is_read_as_an_address() {
        let mut storage = SOCKADDR_STORAGE::default();
        assert_eq!(address_of(&storage), None);

        let v4 = SOCKADDR_IN {
            sin_family: AF_INET,
            ..Default::default()
        };
        // SAFETY: the storage is large enough and aligned for an IPv4
        // socket address.
        let slot = unsafe { &mut *(&raw mut storage).cast::<SOCKADDR_IN>() };
        *slot = v4;
        slot.sin_addr.S_un.S_addr = u32::from_ne_bytes([192, 168, 1, 20]);
        assert_eq!(address_of(&storage), "192.168.1.20".parse().ok());

        let mut storage = SOCKADDR_STORAGE::default();
        // SAFETY: the storage is large enough and aligned for an IPv6
        // socket address.
        let slot = unsafe { &mut *(&raw mut storage).cast::<SOCKADDR_IN6>() };
        slot.sin6_family = AF_INET6;
        slot.sin6_addr.u.Byte = "2606:4700::1111".parse::<Ipv6Addr>().unwrap().octets();
        assert_eq!(address_of(&storage), "2606:4700::1111".parse().ok());
    }

    #[test]
    fn a_name_from_windows_is_read_up_to_its_null_and_its_length() {
        let text: Vec<u16> = "proxy.example.net\0junk".encode_utf16().collect();
        // SAFETY: the text has a null in it.
        let read = |length: u32| unsafe { name_at(text.as_ptr(), length) };
        assert_eq!(read(64), "proxy.example.net");
        assert_eq!(read(18), "proxy.example.net");
        assert_eq!(read(5), "proxy");
        assert_eq!(read(0), "");
    }
}
