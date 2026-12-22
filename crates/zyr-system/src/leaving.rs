//! What the packets for an address leave this computer through.
//!
//! Windows keeps a table saying which card each address is reached by,
//! and knows of each card whether it is a real one. The two together tell
//! a cable from a VPN laid over it, which no measure of the road does.

use std::net::IpAddr;

use windows_sys::Win32::NetworkManagement::IpHelper::{
    GetBestInterfaceEx, GetIfEntry2, MIB_IF_ROW2,
};
use windows_sys::Win32::Networking::WinSock::{
    AF_INET, AF_INET6, SOCKADDR, SOCKADDR_IN, SOCKADDR_IN6,
};
use zyr_proto::net::Leaving;

/// The bit by which a card says it is a piece of hardware, the first of
/// its flags.
const HARDWARE: u8 = 1;

/// What the packets for that address leave this computer through: a real
/// card when Windows would not say.
pub fn leaving(to: IpAddr) -> Leaving {
    card_towards(to).map_or(Leaving::default(), |card| {
        crate::counted::Kind::of_type(card.Type)
            .leaving(card.InterfaceAndOperStatusFlags._bitfield & HARDWARE != 0)
    })
}

/// The card the routing table sends packets for that address through, as
/// Windows describes it.
pub(crate) fn card_towards(to: IpAddr) -> Option<MIB_IF_ROW2> {
    let mut index = 0u32;
    let asked = match to {
        IpAddr::V4(address) => {
            let mut to = SOCKADDR_IN {
                sin_family: AF_INET,
                ..SOCKADDR_IN::default()
            };
            to.sin_addr.S_un.S_addr = u32::from_ne_bytes(address.octets());
            // SAFETY: an address of ours, of the size its family needs,
            // and a slot of ours for the answer.
            unsafe { GetBestInterfaceEx((&raw const to).cast::<SOCKADDR>(), &mut index) }
        }
        IpAddr::V6(address) => {
            let mut to = SOCKADDR_IN6 {
                sin6_family: AF_INET6,
                ..SOCKADDR_IN6::default()
            };
            to.sin6_addr.u.Byte = address.octets();
            // SAFETY: as above.
            unsafe { GetBestInterfaceEx((&raw const to).cast::<SOCKADDR>(), &mut index) }
        }
    };
    if asked != 0 {
        return None;
    }
    let mut row = MIB_IF_ROW2 {
        InterfaceIndex: index,
        ..MIB_IF_ROW2::default()
    };
    // SAFETY: a row of ours, whose index says which card is meant.
    (unsafe { GetIfEntry2(&mut row) } == 0).then_some(row)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_computer_itself_is_reached_through_no_vpn() {
        assert_eq!(leaving(IpAddr::from([127, 0, 0, 1])), Leaving::Card);
    }
}
