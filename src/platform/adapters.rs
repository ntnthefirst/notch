//! The network adapters of this PC and their IPv4 addresses.

use std::net::Ipv4Addr;

use windows::Win32::Foundation::{
    ERROR_BUFFER_OVERFLOW, ERROR_NO_DATA, ERROR_SUCCESS, WIN32_ERROR,
};
use windows::Win32::NetworkManagement::IpHelper::{
    GAA_FLAG_INCLUDE_GATEWAYS, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER,
    GAA_FLAG_SKIP_MULTICAST, GetAdaptersAddresses, IF_TYPE_ETHERNET_CSMACD, IF_TYPE_IEEE80211,
    IP_ADAPTER_ADDRESSES_LH,
};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::Networking::WinSock::{AF_INET, SOCKADDR_IN, SOCKET_ADDRESS};
use windows::core::Result;

use crate::phone::address::{Adapter, Kind};

/// Size of the first buffer, which Microsoft recommends so that one call is
/// usually enough.
const FIRST_BUFFER_BYTES: u32 = 15 * 1024;
/// The list can grow between asking its size and fetching it.
const ATTEMPTS: usize = 3;

/// Lists the adapters with their IPv4 addresses. Reads local state only;
/// nothing is sent on any network.
pub fn list() -> Result<Vec<Adapter>> {
    let flags = GAA_FLAG_INCLUDE_GATEWAYS
        | GAA_FLAG_SKIP_ANYCAST
        | GAA_FLAG_SKIP_MULTICAST
        | GAA_FLAG_SKIP_DNS_SERVER;
    let mut size = FIRST_BUFFER_BYTES;
    for _ in 0..ATTEMPTS {
        // Eight-byte elements give the buffer the alignment the structures
        // in it need.
        let mut buffer = vec![0_u64; (size as usize).div_ceil(8)];
        let first = buffer.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
        // SAFETY: `first` points to `size` writable bytes, correctly
        // aligned, that outlive the call. `size` is valid for writes.
        let code = unsafe {
            GetAdaptersAddresses(u32::from(AF_INET.0), flags, None, Some(first), &mut size)
        };
        match WIN32_ERROR(code) {
            ERROR_SUCCESS => {
                // SAFETY: on success the buffer holds a linked list that
                // starts at `first`. Every pointer in it leads into the
                // buffer, which is alive and unchanged until this returns.
                return Ok(unsafe { read_list(first) });
            }
            // `size` now holds what is needed; try again with that.
            ERROR_BUFFER_OVERFLOW => {}
            ERROR_NO_DATA => return Ok(Vec::new()),
            other => return Err(other.into()),
        }
    }
    Err(ERROR_BUFFER_OVERFLOW.into())
}

/// Copies what the choice of address needs out of the list Windows filled.
///
/// # Safety
///
/// `first` must be null or point to a list that `GetAdaptersAddresses`
/// filled, in a buffer that stays alive and unchanged during the call.
unsafe fn read_list(first: *const IP_ADAPTER_ADDRESSES_LH) -> Vec<Adapter> {
    let mut adapters = Vec::new();
    let mut current = first;
    // SAFETY: per the contract, each non-null `Next` points to a valid
    // entry of the same list.
    while let Some(entry) = unsafe { current.as_ref() } {
        let mut addresses = Vec::new();
        let mut unicast = entry.FirstUnicastAddress;
        // SAFETY: the unicast addresses form a list inside the same buffer.
        while let Some(item) = unsafe { unicast.as_ref() } {
            // SAFETY: the socket address was filled by Windows.
            addresses.extend(unsafe { ipv4(&item.Address) });
            unicast = item.Next;
        }
        // SAFETY: the gateways form a list inside the same buffer.
        let gateway = unsafe { entry.FirstGatewayAddress.as_ref() };
        adapters.push(Adapter {
            kind: match entry.IfType {
                IF_TYPE_IEEE80211 => Kind::Wifi,
                IF_TYPE_ETHERNET_CSMACD => Kind::Ethernet,
                _ => Kind::Other,
            },
            up: entry.OperStatus == IfOperStatusUp,
            has_gateway: gateway.is_some(),
            addresses,
        });
        current = entry.Next;
    }
    adapters
}

/// The IPv4 address in a socket address, if that is what it holds.
///
/// # Safety
///
/// `address` must be null inside or point to a socket address that is at
/// least as long as it says.
unsafe fn ipv4(address: &SOCKET_ADDRESS) -> Option<Ipv4Addr> {
    let length = usize::try_from(address.iSockaddrLength).unwrap_or(0);
    if length < size_of::<SOCKADDR_IN>() {
        return None;
    }
    // SAFETY: the pointer is null or valid for the stated length, which
    // covers an IPv4 socket address. Windows aligns what it allocates.
    let socket = unsafe { address.lpSockaddr.cast::<SOCKADDR_IN>().as_ref() }?;
    if socket.sin_family != AF_INET {
        return None;
    }
    // SAFETY: every variant of this union is plain bytes of the same size.
    // The address is stored in network order, first octet first.
    let octets = unsafe { socket.sin_addr.S_un.S_addr }.to_ne_bytes();
    Some(Ipv4Addr::from(octets))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listing_the_adapters_of_this_pc_works() {
        let adapters = list().unwrap();
        // Every PC has at least the loopback adapter.
        assert!(!adapters.is_empty());
        let loopback = Ipv4Addr::LOCALHOST;
        assert!(
            adapters
                .iter()
                .any(|adapter| adapter.addresses.contains(&loopback))
        );
    }

    #[test]
    fn a_missing_or_foreign_socket_address_is_no_ipv4_address() {
        let empty = SOCKET_ADDRESS::default();
        // SAFETY: a null pointer is allowed.
        assert_eq!(unsafe { ipv4(&empty) }, None);

        let mut socket = SOCKADDR_IN {
            sin_family: AF_INET,
            ..Default::default()
        };
        socket.sin_addr.S_un.S_addr = u32::from_ne_bytes([192, 168, 1, 20]);
        let mut address = SOCKET_ADDRESS {
            lpSockaddr: std::ptr::from_mut(&mut socket).cast(),
            iSockaddrLength: size_of::<SOCKADDR_IN>() as i32,
        };
        // SAFETY: the pointer and length describe `socket`, which is alive.
        let found = unsafe { ipv4(&address) };
        assert_eq!(found, Some(Ipv4Addr::new(192, 168, 1, 20)));

        // Too short to hold an address.
        address.iSockaddrLength = 4;
        // SAFETY: as above; the short length is what is being tested.
        assert_eq!(unsafe { ipv4(&address) }, None);
    }
}
