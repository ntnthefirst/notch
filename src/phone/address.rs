//! Which of the PC's addresses goes into the link: one a phone on the same
//! network can reach.

use std::net::Ipv4Addr;

/// What kind of network an adapter connects to, least preferred first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// Tunnels, virtual switches and everything else.
    Other,
    Ethernet,
    /// A phone is on Wi-Fi, so the PC's Wi-Fi is the surest way to it.
    Wifi,
}

/// A network adapter, as far as the choice needs to know it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Adapter {
    pub kind: Kind,
    /// Whether the adapter is connected right now.
    pub up: bool,
    /// Whether it has a default gateway. Adapters of virtual machines and
    /// the like usually have none.
    pub has_gateway: bool,
    pub addresses: Vec<Ipv4Addr>,
}

/// Picks the address to share on, or `None` when the PC is on no local
/// network. Only private addresses qualify: sharing must never listen on
/// an address the whole internet can reach.
pub fn choose(adapters: &[Adapter]) -> Option<Ipv4Addr> {
    let mut best: Option<((bool, Kind), Ipv4Addr)> = None;
    for adapter in adapters.iter().filter(|adapter| adapter.up) {
        let Some(address) = adapter
            .addresses
            .iter()
            .find(|address| address.is_private())
        else {
            continue;
        };
        let rank = (adapter.has_gateway, adapter.kind);
        // On a tie the earlier adapter stays: Windows lists them in its own
        // order of preference.
        if best.is_none_or(|(best_rank, _)| rank > best_rank) {
            best = Some((rank, *address));
        }
    }
    best.map(|(_, address)| address)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn adapter(kind: Kind, has_gateway: bool, addresses: &[[u8; 4]]) -> Adapter {
        Adapter {
            kind,
            up: true,
            has_gateway,
            addresses: addresses
                .iter()
                .map(|octets| Ipv4Addr::from(*octets))
                .collect(),
        }
    }

    fn ip(a: u8, b: u8, c: u8, d: u8) -> Option<Ipv4Addr> {
        Some(Ipv4Addr::new(a, b, c, d))
    }

    #[test]
    fn a_pc_without_adapters_has_no_address() {
        assert_eq!(choose(&[]), None);
    }

    #[test]
    fn the_wifi_address_is_chosen() {
        let adapters = [adapter(Kind::Wifi, true, &[[192, 168, 1, 23]])];
        assert_eq!(choose(&adapters), ip(192, 168, 1, 23));
    }

    #[test]
    fn wifi_wins_over_ethernet_and_both_over_the_rest() {
        let other = adapter(Kind::Other, true, &[[10, 8, 0, 2]]);
        let ethernet = adapter(Kind::Ethernet, true, &[[192, 168, 1, 10]]);
        let wifi = adapter(Kind::Wifi, true, &[[192, 168, 1, 11]]);
        let all = [other.clone(), ethernet.clone(), wifi];
        assert_eq!(choose(&all), ip(192, 168, 1, 11));
        assert_eq!(choose(&[other.clone(), ethernet]), ip(192, 168, 1, 10));
        assert_eq!(choose(&[other]), ip(10, 8, 0, 2));
    }

    #[test]
    fn adapters_of_virtual_machines_lose_to_the_real_network() {
        // Virtual switches look like Ethernet but lead nowhere.
        let adapters = [
            adapter(Kind::Ethernet, false, &[[192, 168, 56, 1]]),
            adapter(Kind::Ethernet, false, &[[172, 28, 64, 1]]),
            adapter(Kind::Wifi, true, &[[192, 168, 178, 20]]),
        ];
        assert_eq!(choose(&adapters), ip(192, 168, 178, 20));
        // Even Ethernet with a gateway beats Wi-Fi without one.
        let adapters = [
            adapter(Kind::Wifi, false, &[[192, 168, 137, 1]]),
            adapter(Kind::Ethernet, true, &[[10, 0, 0, 5]]),
        ];
        assert_eq!(choose(&adapters), ip(10, 0, 0, 5));
    }

    #[test]
    fn a_network_without_a_gateway_still_works() {
        let adapters = [adapter(Kind::Wifi, false, &[[192, 168, 4, 2]])];
        assert_eq!(choose(&adapters), ip(192, 168, 4, 2));
    }

    #[test]
    fn disconnected_adapters_are_skipped() {
        let mut wifi = adapter(Kind::Wifi, true, &[[192, 168, 1, 11]]);
        wifi.up = false;
        let ethernet = adapter(Kind::Ethernet, true, &[[192, 168, 1, 10]]);
        assert_eq!(choose(&[wifi.clone(), ethernet]), ip(192, 168, 1, 10));
        assert_eq!(choose(&[wifi]), None);
    }

    #[test]
    fn only_private_addresses_qualify() {
        for octets in [
            [127, 0, 0, 1],
            [169, 254, 10, 20],
            [0, 0, 0, 0],
            [8, 8, 8, 8],
            [100, 64, 0, 1],
            [172, 32, 0, 1],
            [192, 169, 0, 1],
            [224, 0, 0, 251],
            [255, 255, 255, 255],
        ] {
            let adapters = [adapter(Kind::Wifi, true, &[octets])];
            assert_eq!(choose(&adapters), None, "{octets:?}");
        }
        for octets in [
            [10, 0, 0, 1],
            [172, 16, 0, 1],
            [172, 31, 255, 254],
            [192, 168, 0, 1],
        ] {
            let adapters = [adapter(Kind::Wifi, true, &[octets])];
            assert_eq!(choose(&adapters), Some(Ipv4Addr::from(octets)));
        }
    }

    #[test]
    fn the_private_address_of_an_adapter_is_found_among_others() {
        let adapters = [adapter(
            Kind::Wifi,
            true,
            &[
                [169, 254, 1, 1],
                [8, 8, 4, 4],
                [192, 168, 1, 7],
                [10, 0, 0, 7],
            ],
        )];
        assert_eq!(choose(&adapters), ip(192, 168, 1, 7));
    }

    #[test]
    fn equal_adapters_keep_the_order_windows_gave() {
        let adapters = [
            adapter(Kind::Wifi, true, &[[192, 168, 1, 2]]),
            adapter(Kind::Wifi, true, &[[192, 168, 2, 2]]),
        ];
        assert_eq!(choose(&adapters), ip(192, 168, 1, 2));
    }
}
