//! How the pet is drawn and where it lives on screen. Nothing here describes its health (rule 1).

use crate::error::ModelError;

crate::named_enum! {
    /// The pet's species, as the person told us.
    pub enum Species {
        /// A dog.
        Dog => "dog",
        /// A cat.
        Cat => "cat",
    }
}

crate::named_enum! {
    /// Treats the pet can be given (F-13). All of them simply make it happy.
    pub enum Treat {
        /// A biscuit.
        Biscuit => "biscuit",
        /// Curd rice.
        CurdRice => "curd_rice",
    }
}

crate::named_enum! {
    /// Where on screen a behaviour happens. The shell turns this into pixels.
    pub enum Place {
        /// Where the pet already is.
        Here => "here",
        /// Its favourite spot (F-06).
        HomeSpot => "home_spot",
        /// By its bowl, next to the favourite spot (F-13).
        Bowl => "bowl",
        /// Up close to the person, when called (F-05).
        Person => "person",
        /// Moving about the screen.
        Roam => "roam",
        /// Somewhere unexpected (F-18).
        Somewhere => "somewhere",
        /// The edge of the screen, for the comic huff's walk-off (F-15).
        Edge => "edge",
    }
}

/// A spot on screen in thousandths of the width and height, so it survives rotation and a new
/// device (F-06). Always inside the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ScreenSpot {
    x: u16,
    y: u16,
}

impl ScreenSpot {
    /// Builds a spot, keeping both values between 0 and 1000.
    pub const fn new(x: u16, y: u16) -> Self {
        const fn cap(v: u16) -> u16 {
            if v > 1_000 { 1_000 } else { v }
        }
        Self {
            x: cap(x),
            y: cap(y),
        }
    }

    /// Thousandths of the screen width from the left.
    pub const fn x(self) -> u16 {
        self.x
    }

    /// Thousandths of the screen height from the top.
    pub const fn y(self) -> u16 {
        self.y
    }
}

/// A body template id such as `dog_medium`. It becomes part of an asset path in the shells, so
/// only lower-case letters, digits and underscores are accepted.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TemplateId(String);

impl TemplateId {
    /// Checks and wraps a template id.
    pub fn new(id: impl Into<String>) -> Result<Self, ModelError> {
        let id = id.into();
        let ok = (1..=40).contains(&id.len())
            && id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
        if ok {
            Ok(Self(id))
        } else {
            Err(ModelError::BadTemplateId)
        }
    }

    /// The body used until a painting has chosen one.
    pub fn default_for(species: Species) -> Self {
        Self(
            match species {
                Species::Dog => "dog_medium",
                Species::Cat => "cat",
            }
            .to_owned(),
        )
    }

    /// The id as a string.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
