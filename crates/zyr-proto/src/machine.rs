//! What this computer is called, and where it answers.
//!
//! The name a person recognises their machine by is the one Windows
//! shows everywhere else: in the network neighbourhood, in the system
//! settings, on another computer's screen. Inventing our own would mean
//! the same machine answering to two names.

use std::fmt;
use std::net::{IpAddr, Ipv4Addr};

/// One place this computer answers at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    /// Name Windows gives the card, which is the name its owner reads in
    /// the system settings: « Ethernet », « Wi-Fi », or whatever a
    /// virtual adapter calls itself.
    pub interface: String,
    pub address: Ipv4Addr,
    /// What tells this card's network apart from the rest of the world.
    pub netmask: Ipv4Addr,
    /// The one address every computer of that network answers to at
    /// once, when the card has one.
    pub broadcast: Option<Ipv4Addr>,
}

impl Address {
    /// Every address of this card's network, this one left out.
    ///
    /// Empty for a network too wide to go through one by one: a card on a
    /// sixteen-bit network holds sixty-five thousand addresses, and
    /// knocking on all of them would be a nuisance rather than a search.
    pub fn neighbourhood(&self, most: u32) -> Vec<Ipv4Addr> {
        let mask = u32::from(self.netmask);
        let mine = u32::from(self.address);
        // Zero would mean the whole Internet, and a full mask a network
        // of one: neither is a neighbourhood.
        let held = (!mask).checked_add(1).unwrap_or(0);
        if held < 3 || held > most {
            return Vec::new();
        }
        let network = mine & mask;
        // The first address names the network and the last is the
        // broadcast: neither belongs to a computer.
        (1..held - 1)
            .map(|step| Ipv4Addr::from(network + step))
            .filter(|address| *address != self.address)
            .collect()
    }
}

/// Whether that address belongs to a network of this computer's owner, as
/// far as an address can say.
///
/// One nobody can hold on the Internet, those of a home, of an office and
/// of the private networks people build across it, a VPN's among them; or
/// one of a network a card of this computer is on, for the VPNs that use
/// public numbers of their own. Anything else came from the Internet,
/// through a port somebody opened on their box.
pub fn is_on_a_network_of_ours(from: IpAddr, cards: &[Address]) -> bool {
    let from = match from.to_canonical() {
        IpAddr::V4(from) => from,
        IpAddr::V6(from) => {
            return from.is_loopback() || from.is_unique_local() || from.is_unicast_link_local();
        }
    };
    // 100.64.0.0/10, which Tailscale and others hand out.
    let shared = u32::from(from) >> 22 == u32::from(Ipv4Addr::new(100, 64, 0, 0)) >> 22;
    from.is_private()
        || from.is_link_local()
        || from.is_loopback()
        || shared
        || cards.iter().any(|card| {
            let mask = u32::from(card.netmask);
            mask != 0 && u32::from(card.address) & mask == u32::from(from) & mask
        })
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({})", self.address, self.interface)
    }
}

/// Every address this computer answers at, card by card.
///
/// Written into the journal because a machine announcing itself on a
/// virtual adapter while the other one is on the real card looks, from
/// both sides, exactly like a machine that is switched off. Named cards
/// are what tells those two apart without anyone running anything.
///
/// Loopback is left out, being of no use to anybody else, and so is
/// version six: the tunnel is opened on version four.
pub fn addresses() -> Vec<Address> {
    let Ok(interfaces) = if_addrs::get_if_addrs() else {
        return Vec::new();
    };
    let mut answering: Vec<Address> = interfaces
        .into_iter()
        .filter(|interface| !interface.is_loopback())
        .filter_map(|interface| match interface.addr {
            if_addrs::IfAddr::V4(addr) => Some(Address {
                interface: interface.name,
                address: addr.ip,
                netmask: addr.netmask,
                broadcast: addr.broadcast,
            }),
            if_addrs::IfAddr::V6(_) => None,
        })
        .collect();
    // Settled order: the same computer read twice must give the same
    // list, or two journals taken minutes apart cannot be compared.
    answering.sort_by(|a, b| {
        a.address
            .cmp(&b.address)
            .then(a.interface.cmp(&b.interface))
    });
    answering
}

/// The IPv6 addresses of this computer that the whole Internet routes.
///
/// Apart from the IPv4 ones above because they serve another purpose:
/// nothing is announced or called on them, they are only worth naming
/// to a far computer, since two of them reach each other without any
/// box to go through. Link-local and unique-local addresses are left
/// out, as are the ones that only stand for an IPv4 address.
pub fn global_ipv6_addresses() -> Vec<std::net::Ipv6Addr> {
    let Ok(interfaces) = if_addrs::get_if_addrs() else {
        return Vec::new();
    };
    let mut answering: Vec<std::net::Ipv6Addr> = interfaces
        .into_iter()
        .filter(|interface| !interface.is_loopback())
        .filter_map(|interface| match interface.addr {
            if_addrs::IfAddr::V6(addr) => Some(addr.ip),
            if_addrs::IfAddr::V4(_) => None,
        })
        .filter(|ip| {
            !ip.is_unspecified()
                && !ip.is_loopback()
                && !ip.is_multicast()
                && !ip.is_unicast_link_local()
                && !ip.is_unique_local()
                && ip.to_ipv4_mapped().is_none()
        })
        .collect();
    answering.sort();
    answering.dedup();
    answering
}

/// Name of this computer, as its owner knows it.
///
/// Falls back to something readable rather than failing: a nameless
/// machine in a list would be worse than an approximate one.
pub fn name() -> String {
    readable(raw_name())
}

#[cfg(windows)]
fn raw_name() -> Option<String> {
    std::env::var("COMPUTERNAME").ok()
}

#[cfg(not(windows))]
fn raw_name() -> Option<String> {
    std::env::var("HOSTNAME")
        .ok()
        .or_else(|| std::fs::read_to_string("/etc/hostname").ok())
}

/// Keeps only what makes a name, and gives one when there is none.
fn readable(found: Option<String>) -> String {
    let cleaned = found.unwrap_or_default().trim().to_string();
    if cleaned.is_empty() {
        "This computer".to_string()
    } else {
        cleaned
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_machine_always_has_a_name_to_show() {
        assert!(!name().is_empty());
    }

    #[test]
    fn a_network_of_ours_is_told_from_the_internet() {
        let card = |address: &str, netmask: &str| Address {
            interface: "Ethernet".to_string(),
            address: address.parse().unwrap(),
            netmask: netmask.parse().unwrap(),
            broadcast: None,
        };
        // A VPN that numbers its computers as it pleases, and one that
        // gives this computer an address and no network.
        let cards = [
            card("25.10.20.30", "255.0.0.0"),
            card("203.0.113.9", "255.255.255.255"),
        ];
        let ours = |from: &str| is_on_a_network_of_ours(from.parse().unwrap(), &cards);
        for near in [
            "192.168.1.20",
            "10.8.0.2",
            "172.20.0.4",
            "169.254.3.4",
            "100.101.102.103",
            "25.200.1.2",
            "::ffff:192.168.1.20",
            "fe80::1",
            "fd00::1",
        ] {
            assert!(ours(near), "{near}");
        }
        for far in [
            "203.0.113.10",
            "8.8.8.8",
            "100.128.0.1",
            "172.32.0.1",
            "::ffff:8.8.8.8",
            "2001:db8::1",
        ] {
            assert!(!ours(far), "{far}");
        }
        // A card with no mask is a network of nobody, not of everybody.
        let unmasked = [card("10.0.0.5", "0.0.0.0")];
        assert!(!is_on_a_network_of_ours(
            "8.8.8.8".parse().unwrap(),
            &unmasked
        ));
    }

    #[test]
    fn every_address_shown_is_one_another_computer_could_use() {
        let answering = addresses();
        for address in &answering {
            assert!(!address.interface.is_empty(), "{address}");
            assert!(!address.address.is_loopback(), "{address}");
            // What goes into the journal reads at a glance: the
            // address, then the card in brackets.
            let line = address.to_string();
            assert!(line.starts_with(&address.address.to_string()), "{line}");
            assert!(line.contains(&address.interface), "{line}");
        }
        assert!(
            answering
                .windows(2)
                .all(|two| two[0].address <= two[1].address),
            "{answering:?}"
        );
    }

    #[test]
    fn a_neighbourhood_holds_every_address_but_this_one() {
        let card = Address {
            interface: "Ethernet".to_string(),
            address: "192.168.1.20".parse().unwrap(),
            netmask: "255.255.255.0".parse().unwrap(),
            broadcast: Some("192.168.1.255".parse().unwrap()),
        };
        let around = card.neighbourhood(256);
        // 254 possible machines, minus our own.
        assert_eq!(around.len(), 253);
        assert_eq!(around[0], "192.168.1.1".parse::<Ipv4Addr>().unwrap());
        assert_eq!(
            *around.last().unwrap(),
            "192.168.1.254".parse::<Ipv4Addr>().unwrap()
        );
        assert!(!around.contains(&card.address));
        // Neither the network address nor the broadcast one: nobody
        // answers there, and knocking on those two doors is no use.
        assert!(!around.contains(&"192.168.1.0".parse().unwrap()));
        assert!(!around.contains(&"192.168.1.255".parse().unwrap()));
    }

    #[test]
    fn a_network_too_wide_is_left_alone() {
        // Knocking on sixty-five thousand doors every thirty seconds
        // would be a nuisance, not a search.
        let wide = Address {
            interface: "Ethernet".to_string(),
            address: "10.0.0.5".parse().unwrap(),
            netmask: "255.255.0.0".parse().unwrap(),
            broadcast: None,
        };
        assert!(wide.neighbourhood(256).is_empty());

        // And a mask that leaves room for nobody either.
        let alone = Address {
            interface: "Tunnel".to_string(),
            address: "10.1.1.1".parse().unwrap(),
            netmask: "255.255.255.255".parse().unwrap(),
            broadcast: None,
        };
        assert!(alone.neighbourhood(256).is_empty());
    }

    #[test]
    fn nothing_readable_still_gives_something_to_display() {
        assert_eq!(readable(None), "This computer");
        assert_eq!(readable(Some("   ".to_string())), "This computer");
        assert_eq!(readable(Some("  PC-BUREAU\n".to_string())), "PC-BUREAU");
    }
}
