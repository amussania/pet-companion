//! The tweak step's fixed choices (F-03): what the owner can say is off about a painting.
//!
//! Every value is one of a fixed list, never free text, so nothing the owner types reaches the
//! generator's prompt, the database or an artist. The same shape is used for adjustments kept
//! without a repaint and for the changes a repaint must make.
//!
// QC-NOTE: the choice lists are builder placeholders for AV and the artist to confirm against the
// body templates and Rive colour parameters when they exist (docs/OPEN_QUESTIONS.md 2026-12-22).

use crate::templates::SizeHint;
use serde::{Deserialize, Serialize};

/// Coat colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CoatColour {
    /// Black.
    Black,
    /// White.
    White,
    /// Brown.
    Brown,
    /// Golden.
    Golden,
    /// Cream.
    Cream,
    /// Grey.
    Grey,
    /// Ginger.
    Ginger,
    /// Tan.
    Tan,
    /// Black and white.
    BlackAndWhite,
    /// Three colours.
    Tricolour,
    /// Brindle.
    Brindle,
}

/// Eye colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EyeColour {
    /// Brown.
    Brown,
    /// Amber.
    Amber,
    /// Hazel.
    Hazel,
    /// Green.
    Green,
    /// Blue.
    Blue,
    /// One eye a different colour from the other.
    TwoColours,
}

/// Markings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Markings {
    /// A plain coat.
    Plain,
    /// White on the chest.
    WhiteChest,
    /// White paws.
    WhitePaws,
    /// A darker face.
    FaceMask,
    /// Spots.
    Spots,
    /// Patches.
    Patches,
    /// Stripes.
    Stripes,
    /// More markings than the painting shows.
    MoreMarkings,
    /// Fewer markings than the painting shows.
    FewerMarkings,
}

/// Ear shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ears {
    /// Standing up.
    Upright,
    /// Floppy.
    Floppy,
    /// Folded halfway.
    HalfFolded,
    /// One up and one down.
    OneUpOneDown,
}

/// What the owner wants changed. Every field is optional; unknown fields are refused.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tweaks {
    /// Coat colour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coat_colour: Option<CoatColour>,
    /// Eye colour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eye_colour: Option<EyeColour>,
    /// Markings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub markings: Option<Markings>,
    /// Ears.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ears: Option<Ears>,
    /// Body size (changes the body template).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<SizeHint>,
}

impl Tweaks {
    /// Whether nothing is set.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Fixed English phrases describing the changes, for the generator's prompt. Built only from
    /// the enum values above, never from anything the owner typed.
    pub fn prompt_phrases(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if let Some(c) = self.coat_colour {
            out.push(match c {
                CoatColour::Black => "the coat is black",
                CoatColour::White => "the coat is white",
                CoatColour::Brown => "the coat is brown",
                CoatColour::Golden => "the coat is golden",
                CoatColour::Cream => "the coat is cream",
                CoatColour::Grey => "the coat is grey",
                CoatColour::Ginger => "the coat is ginger",
                CoatColour::Tan => "the coat is tan",
                CoatColour::BlackAndWhite => "the coat is black and white",
                CoatColour::Tricolour => "the coat has three colours",
                CoatColour::Brindle => "the coat is brindle",
            });
        }
        if let Some(e) = self.eye_colour {
            out.push(match e {
                EyeColour::Brown => "the eyes are brown",
                EyeColour::Amber => "the eyes are amber",
                EyeColour::Hazel => "the eyes are hazel",
                EyeColour::Green => "the eyes are green",
                EyeColour::Blue => "the eyes are blue",
                EyeColour::TwoColours => "the two eyes are different colours, as in the photo",
            });
        }
        if let Some(m) = self.markings {
            out.push(match m {
                Markings::Plain => "the coat has no markings",
                Markings::WhiteChest => "there is a white patch on the chest",
                Markings::WhitePaws => "the paws are white",
                Markings::FaceMask => "the face is darker, like a mask",
                Markings::Spots => "the coat has spots",
                Markings::Patches => "the coat has patches",
                Markings::Stripes => "the coat has stripes",
                Markings::MoreMarkings => "show more of the markings seen in the photo",
                Markings::FewerMarkings => "show fewer markings, as in the photo",
            });
        }
        if let Some(e) = self.ears {
            out.push(match e {
                Ears::Upright => "the ears stand upright",
                Ears::Floppy => "the ears are floppy",
                Ears::HalfFolded => "the ears are folded halfway",
                Ears::OneUpOneDown => "one ear stands up and the other folds down",
            });
        }
        if let Some(b) = self.body {
            out.push(match b {
                SizeHint::Small => "the body is small",
                SizeHint::Medium => "the body is medium sized",
                SizeHint::Large => "the body is large",
            });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tweaks_round_trip_and_refuse_free_text() {
        let t: Tweaks =
            serde_json::from_str(r#"{"coat_colour":"golden","ears":"one_up_one_down"}"#)
                .expect("valid");
        assert_eq!(t.coat_colour, Some(CoatColour::Golden));
        assert_eq!(t.prompt_phrases().len(), 2);
        assert!(serde_json::from_str::<Tweaks>(r#"{"coat_colour":"make it purple"}"#).is_err());
        assert!(serde_json::from_str::<Tweaks>(r#"{"note":"anything"}"#).is_err());
        assert!(Tweaks::default().is_empty());
        assert_eq!(
            serde_json::to_string(&Tweaks::default()).expect("json"),
            "{}"
        );
    }
}
