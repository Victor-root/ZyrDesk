//! The service's control channel.
//!
//! The service owns what has to outlive the programs driving it: the
//! identity of this computer, the engine, and every end of tunnel. The
//! interface and the command line own nothing. They ask over this
//! channel, and what they asked for stays up once they are closed.
//!
//! That is what lets a session survive its window being shut, and what
//! lets the interface find the session again when it comes back.
//!
//! The engines talk to the service over a channel of their own, the
//! local link, made for one session and closed with it. It lives in
//! `zyr-link`, apart from this conversation, so that nothing said here
//! ever reaches an engine.

pub mod client;
pub mod message;
pub mod pipe;

pub use client::{ControlError, Service};
pub use message::{
    Account, Answer, Attach, Contact, Device, Holdup, Knock, Lent, Malformed, OfAccount, PROTOCOL,
    Past, Peer, Reached, Registering, Request, Session, Stage, Standing, Updating, Watching, WayId,
};
pub use pipe::{CHANNEL, Door};
/// Whether a computer of the account takes sessions: the word its
/// messages carry, named here with them so that whoever reads one needs
/// nothing more than this brick.
pub use zyr_broker::rest::Access;
