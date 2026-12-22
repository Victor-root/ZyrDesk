//! The networks this computer is on, and how its owner had Windows class
//! them.
//!
//! Windows asks, of each network it meets, whether the computers there
//! may see this one: private at home, public in a hotel or a café, and
//! public as long as nobody answered. That answer is the only thing on
//! this computer that tells a network of its owner's from one merely
//! passed through: the addresses look the same on both.

use std::fmt;
use std::io;
use std::net::IpAddr;

/// How Windows classes a network.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// Anybody's, or not classed yet.
    Public,
    /// The owner's, who said so.
    Private,
    /// A company's, recognised by its own server.
    Company,
}

/// One network this computer is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Network {
    /// What Windows calls it, as its owner reads it in the settings.
    pub name: String,
    pub class: Class,
    /// The card it is reached by, by the number Windows gives it.
    pub(crate) card: u128,
}

impl fmt::Display for Network {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let class = match self.class {
            Class::Public => "public",
            Class::Private => "private",
            Class::Company => "a company's",
        };
        write!(f, "{}: {class}", self.name)
    }
}

/// The networks this computer is on, as they stood when read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Networks(Vec<Network>);

impl Networks {
    /// Asks Windows. It answers in a few milliseconds, through a service
    /// of its own that can be slow to start: never on a thread somebody
    /// waits for.
    #[cfg(windows)]
    pub fn read() -> io::Result<Self> {
        mechanism::read().map(Self)
    }

    #[cfg(not(windows))]
    pub fn read() -> io::Result<Self> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "this is not Windows: no network is classed here",
        ))
    }

    pub fn iter(&self) -> impl Iterator<Item = &Network> {
        self.0.iter()
    }

    /// Whether the way to that address is by a network its owner calls
    /// private. No, whenever nothing says so.
    pub fn private_towards(&self, address: IpAddr) -> bool {
        self.private_by(card_towards(address))
    }

    fn private_by(&self, card: Option<u128>) -> bool {
        // A card can carry two networks at once: one that is anybody's is
        // enough for whoever is on it to be anybody.
        let mut there = self
            .0
            .iter()
            .filter(|network| Some(network.card) == card)
            .peekable();
        there.peek().is_some() && there.all(|network| network.class != Class::Public)
    }
}

#[cfg(windows)]
fn card_towards(address: IpAddr) -> Option<u128> {
    let id = crate::leaving::card_towards(address)?.InterfaceGuid;
    Some(windows::core::GUID::from_values(id.data1, id.data2, id.data3, id.data4).to_u128())
}

#[cfg(not(windows))]
fn card_towards(_address: IpAddr) -> Option<u128> {
    None
}

#[cfg(windows)]
mod mechanism {
    use std::io;

    use windows::Win32::Networking::NetworkListManager::{
        INetworkConnection, INetworkListManager, NLM_NETWORK_CATEGORY_DOMAIN_AUTHENTICATED,
        NLM_NETWORK_CATEGORY_PRIVATE, NetworkListManager,
    };
    use windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
    };

    use super::{Class, Network};

    /// COM on this thread, for as long as this is held.
    struct Com(bool);

    impl Com {
        fn up() -> Self {
            // SAFETY: balanced below, on this same thread, when it worked;
            // a thread that already has COM another way keeps it.
            Self(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok())
        }
    }

    impl Drop for Com {
        fn drop(&mut self) {
            if self.0 {
                // SAFETY: balances the call that made this.
                unsafe { CoUninitialize() };
            }
        }
    }

    pub fn read() -> io::Result<Vec<Network>> {
        let _com = Com::up();
        // SAFETY: COM is up on this thread, and this is Windows' own
        // object under its own interface.
        let connections = unsafe {
            let manager: INetworkListManager =
                CoCreateInstance(&NetworkListManager, None, CLSCTX_ALL)?;
            manager.GetNetworkConnections()?
        };
        let mut networks = Vec::new();
        loop {
            let mut next = [None];
            // SAFETY: one slot of ours; the end of the list leaves it empty.
            unsafe { connections.Next(&mut next, None) }?;
            let [Some(connection)] = next else {
                return Ok(networks);
            };
            networks.push(told(&connection)?);
        }
    }

    fn told(connection: &INetworkConnection) -> windows::core::Result<Network> {
        // SAFETY: plain questions to live objects.
        unsafe {
            let network = connection.GetNetwork()?;
            let class = match network.GetCategory()? {
                NLM_NETWORK_CATEGORY_PRIVATE => Class::Private,
                NLM_NETWORK_CATEGORY_DOMAIN_AUTHENTICATED => Class::Company,
                _ => Class::Public,
            };
            Ok(Network {
                name: network.GetName()?.to_string(),
                class,
                card: connection.GetAdapterId()?.to_u128(),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn network(card: u128, class: Class) -> Network {
        Network {
            name: format!("Network {card}"),
            class,
            card,
        }
    }

    #[test]
    fn only_a_network_its_owner_calls_private_is_private() {
        let networks = Networks(vec![
            network(1, Class::Private),
            network(2, Class::Public),
            network(3, Class::Company),
        ]);
        assert!(networks.private_by(Some(1)));
        assert!(!networks.private_by(Some(2)));
        assert!(networks.private_by(Some(3)));
        // A card Windows knows no network on, and an address no card
        // leads to.
        assert!(!networks.private_by(Some(4)));
        assert!(!networks.private_by(None));
        assert!(!Networks::default().private_by(Some(1)));
    }

    #[test]
    fn a_card_on_two_networks_is_as_open_as_the_more_open_one() {
        let networks = Networks(vec![network(1, Class::Private), network(1, Class::Public)]);
        assert!(!networks.private_by(Some(1)));
    }

    #[cfg(windows)]
    #[test]
    fn windows_says_how_it_classes_the_networks_of_this_computer() {
        let networks = Networks::read().expect("Windows classes its networks");
        for network in networks.iter() {
            assert_ne!(network.card, 0, "{network}");
        }
        // This computer itself is on no network at all.
        assert!(!networks.private_towards(IpAddr::from([127, 0, 0, 1])));
    }
}
