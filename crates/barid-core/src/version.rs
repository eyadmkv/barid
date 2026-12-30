//! Protocol version negotiation.
//!
//! `HELLO` and `HELLO_ACK` carry a version and a minimum version. The rule in
//! `protocol-specification.md` §5.1 is:
//!
//! ```text
//! effective = min(sender.version, receiver.version)
//! proceed  iff effective >= max(sender.minVersion, receiver.minVersion)
//! ```
//!
//! The wire value is a single integer (`"version":1`), not a `major.minor` pair.
//! `versioning-and-compatibility.md` writes versions as `CTP/1.0`; this crate
//! treats that as a display name for wire version 1, because §5.1's `min()` only
//! makes sense over a single ordered number. See the README.

use core::fmt;

use crate::error::{Error, Result};

/// A protocol version, as it appears on the wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version(u16);

impl Version {
    /// The smallest version number the protocol treats as valid.
    ///
    /// Version 0 is rejected rather than negotiated: nothing has ever been
    /// specified as version 0, and a peer sending it is either broken or probing.
    pub const MIN_VALID: Version = Version(1);

    /// Builds a version from its wire number.
    ///
    /// Zero is accepted here and rejected by [`VersionRange::new`], because a
    /// `Version` is also used as a plain comparable value in error reports.
    #[must_use]
    pub const fn new(value: u16) -> Self {
        Version(value)
    }

    /// The wire number.
    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }

    /// Reads a version from a JSON number, rejecting values that do not fit.
    pub fn from_wire(value: u64) -> Result<Self> {
        let narrowed = u16::try_from(value).map_err(|_| Error::OutOfRange {
            what: "protocol version",
        })?;
        if narrowed == 0 {
            return Err(Error::OutOfRange {
                what: "protocol version 0",
            });
        }
        Ok(Version(narrowed))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// The version range one peer advertises: the version it speaks and the lowest
/// version it still accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VersionRange {
    /// The highest version this peer speaks.
    pub version: Version,
    /// The lowest version this peer accepts.
    pub min_version: Version,
}

impl VersionRange {
    /// Builds a range, rejecting a floor above the ceiling and version 0.
    pub fn new(version: Version, min_version: Version) -> Result<Self> {
        if version < Version::MIN_VALID || min_version < Version::MIN_VALID {
            return Err(Error::OutOfRange {
                what: "protocol version 0",
            });
        }
        if min_version > version {
            return Err(Error::InvalidVersionRange {
                version,
                min_version,
            });
        }
        Ok(VersionRange {
            version,
            min_version,
        })
    }

    /// Builds a range that accepts exactly one version.
    pub fn exactly(version: Version) -> Result<Self> {
        VersionRange::new(version, version)
    }
}

/// The outcome of a negotiation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Negotiated {
    /// The version both peers will speak for the rest of the connection.
    pub version: Version,
    /// Which side's ceiling decided the version.
    pub ceiling: Ceiling,
}

/// Which peer's advertised version limited the agreed version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ceiling {
    /// This side speaks the older version, so the peer must come down to it.
    Local,
    /// The peer speaks the older version, so this side must come down to it.
    Peer,
    /// Both sides speak the same version.
    Equal,
}

/// Negotiates the version two peers will speak.
///
/// Returns the lower of the two versions if it is at least the higher of the two
/// minimums, and otherwise [`Error::NoVersionOverlap`].
pub fn negotiate(local: VersionRange, peer: VersionRange) -> Result<Negotiated> {
    let effective = if local.version <= peer.version {
        local.version
    } else {
        peer.version
    };
    let floor = if local.min_version >= peer.min_version {
        local.min_version
    } else {
        peer.min_version
    };
    if effective < floor {
        return Err(Error::NoVersionOverlap {
            local: local.version,
            local_min: local.min_version,
            peer: peer.version,
            peer_min: peer.min_version,
        });
    }
    let ceiling = match local.version.cmp(&peer.version) {
        core::cmp::Ordering::Less => Ceiling::Local,
        core::cmp::Ordering::Greater => Ceiling::Peer,
        core::cmp::Ordering::Equal => Ceiling::Equal,
    };
    Ok(Negotiated {
        version: effective,
        ceiling,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn range(version: u16, min: u16) -> VersionRange {
        VersionRange::new(Version::new(version), Version::new(min)).expect("valid range")
    }

    #[test]
    fn older_local_peer_wins_the_ceiling() {
        let out = negotiate(range(1, 1), range(2, 1)).expect("overlap");
        assert_eq!(out.version, Version::new(1));
        assert_eq!(out.ceiling, Ceiling::Local);
    }

    #[test]
    fn newer_peer_comes_down_to_us() {
        let out = negotiate(range(2, 1), range(1, 1)).expect("overlap");
        assert_eq!(out.version, Version::new(1));
        assert_eq!(out.ceiling, Ceiling::Peer);
    }

    #[test]
    fn equal_versions_agree() {
        let out = negotiate(range(1, 1), range(1, 1)).expect("overlap");
        assert_eq!(out.version, Version::new(1));
        assert_eq!(out.ceiling, Ceiling::Equal);
    }

    #[test]
    fn a_peer_that_only_speaks_the_future_is_refused() {
        let err = negotiate(range(1, 1), range(2, 2)).expect_err("no overlap");
        match err {
            Error::NoVersionOverlap { .. } => {}
            other => panic!("wrong error: {other:?}"),
        }
        assert_eq!(err.protocol_code(), 5001);
    }

    #[test]
    fn we_can_refuse_a_peer_that_is_too_old() {
        let err = negotiate(range(3, 2), range(1, 1)).expect_err("no overlap");
        assert_eq!(err.protocol_code(), 5001);
    }

    #[test]
    fn a_floor_above_the_ceiling_is_not_an_overlap() {
        // Local speaks 1..=3, peer speaks 1..=2 but will not go below 2.
        let out = negotiate(range(3, 1), range(2, 2)).expect("2 is inside both");
        assert_eq!(out.version, Version::new(2));
        // Local only accepts 3 and up, peer only speaks up to 2.
        let err = negotiate(range(3, 3), range(2, 1)).expect_err("no overlap");
        assert_eq!(err.protocol_code(), 5001);
    }

    #[test]
    fn a_floor_above_its_own_version_is_rejected() {
        let err = VersionRange::new(Version::new(1), Version::new(2)).expect_err("invalid");
        assert!(matches!(err, Error::InvalidVersionRange { .. }));
    }

    #[test]
    fn version_zero_is_rejected_on_the_wire_and_in_a_range() {
        assert!(Version::from_wire(0).is_err());
        assert!(Version::from_wire(u64::from(u16::MAX) + 1).is_err());
        assert_eq!(Version::from_wire(7).expect("valid").get(), 7);
        assert!(VersionRange::new(Version::new(0), Version::new(0)).is_err());
    }

    #[test]
    fn negotiation_is_symmetric() {
        let a = range(2, 1);
        let b = range(3, 2);
        let forward = negotiate(a, b).expect("overlap");
        let backward = negotiate(b, a).expect("overlap");
        assert_eq!(forward.version, backward.version);
        assert_ne!(forward.ceiling, backward.ceiling);
    }
}
