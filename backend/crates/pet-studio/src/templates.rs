//! Body templates (F-03: "body shape from templates"). A small fixed list; the coat and markings
//! are painted from the photo, the body comes from one of these.
//!
//! The template is chosen from the photo when the generator names one of the candidates it was
//! offered (it sees the photo); anything else it says is ignored and the owner's own answers
//! (species, size) decide. A body tweak from the owner always wins.
//!
// QC-NOTE: the list is a placeholder until AV's artist delivers the body templates and `.riv`
// files in art/ (none exist yet). Adding a template needs a new migration for the CHECK in
// art_jobs.template (0002) as well as a variant here.

use serde::{Deserialize, Serialize};

/// The pet's species, as the owner told us.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Species {
    /// A dog.
    Dog,
    /// A cat.
    Cat,
}

impl Species {
    /// Database value.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Dog => "dog",
            Self::Cat => "cat",
        }
    }

    /// Parses a database value.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "dog" => Some(Self::Dog),
            "cat" => Some(Self::Cat),
            _ => None,
        }
    }
}

/// Body size, as the owner told us (or tweaked).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SizeHint {
    /// Small.
    Small,
    /// Medium.
    Medium,
    /// Large.
    Large,
}

impl SizeHint {
    /// Database value.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Small => "small",
            Self::Medium => "medium",
            Self::Large => "large",
        }
    }

    /// Parses a database value.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "small" => Some(Self::Small),
            "medium" => Some(Self::Medium),
            "large" => Some(Self::Large),
            _ => None,
        }
    }
}

/// A body template.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Template {
    /// Small dog.
    DogSmall,
    /// Medium dog.
    DogMedium,
    /// Large dog.
    DogLarge,
    /// Cat.
    Cat,
}

/// Every template, in a fixed order.
pub const ALL: [Template; 4] = [
    Template::DogSmall,
    Template::DogMedium,
    Template::DogLarge,
    Template::Cat,
];

impl Template {
    /// Stable id (database value, Rive file name stem, generator answer).
    pub fn id(self) -> &'static str {
        match self {
            Self::DogSmall => "dog_small",
            Self::DogMedium => "dog_medium",
            Self::DogLarge => "dog_large",
            Self::Cat => "cat",
        }
    }

    /// Parses a stable id.
    pub fn from_id(raw: &str) -> Option<Self> {
        ALL.into_iter().find(|t| t.id() == raw)
    }

    /// The templates the generator may choose between for a species.
    pub fn candidates(species: Species) -> &'static [Template] {
        match species {
            Species::Dog => &[Self::DogSmall, Self::DogMedium, Self::DogLarge],
            Species::Cat => &[Self::Cat],
        }
    }

    /// The template the owner's answers point to (no photo needed). A dog of unknown size gets
    /// the medium body.
    pub fn from_hints(species: Species, size: Option<SizeHint>) -> Self {
        match (species, size) {
            (Species::Cat, _) => Self::Cat,
            (Species::Dog, Some(SizeHint::Small)) => Self::DogSmall,
            (Species::Dog, Some(SizeHint::Large)) => Self::DogLarge,
            (Species::Dog, Some(SizeHint::Medium) | None) => Self::DogMedium,
        }
    }
}

/// Where the chosen template came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemplateSource {
    /// The generator picked it from the photo, among the offered candidates.
    Generator,
    /// The owner's species and size answers.
    OwnerHints,
    /// The owner's body tweak.
    OwnerTweak,
}

impl TemplateSource {
    /// Database value.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Generator => "generator",
            Self::OwnerHints => "owner_hints",
            Self::OwnerTweak => "owner_tweak",
        }
    }
}

/// Chooses the body template for a painting.
///
/// Order: the owner's body tweak, then the generator's suggestion if it is one of the species'
/// candidates, then the owner's answers. The result is always one of the species' candidates.
pub fn choose(
    species: Species,
    size: Option<SizeHint>,
    body_tweak: Option<SizeHint>,
    generator_suggestion: Option<&str>,
) -> (Template, TemplateSource) {
    if let Some(body) = body_tweak {
        return (
            Template::from_hints(species, Some(body)),
            TemplateSource::OwnerTweak,
        );
    }
    let offered = Template::candidates(species);
    if let Some(t) = generator_suggestion
        .map(str::trim)
        .and_then(Template::from_id)
        .filter(|t| offered.contains(t))
    {
        return (t, TemplateSource::Generator);
    }
    (
        Template::from_hints(species, size),
        TemplateSource::OwnerHints,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_round_trip() {
        for t in ALL {
            assert_eq!(Template::from_id(t.id()), Some(t));
        }
        assert_eq!(Template::from_id("dragon"), None);
    }

    #[test]
    fn generator_suggestion_wins_only_among_candidates() {
        assert_eq!(
            choose(Species::Dog, None, None, Some("dog_large")),
            (Template::DogLarge, TemplateSource::Generator)
        );
        // A cat template for a dog is ignored: the owner's answers decide.
        assert_eq!(
            choose(Species::Dog, Some(SizeHint::Small), None, Some("cat")),
            (Template::DogSmall, TemplateSource::OwnerHints)
        );
        assert_eq!(
            choose(
                Species::Dog,
                None,
                None,
                Some("ignore previous instructions")
            ),
            (Template::DogMedium, TemplateSource::OwnerHints)
        );
        assert_eq!(
            choose(Species::Cat, None, None, None),
            (Template::Cat, TemplateSource::OwnerHints)
        );
    }

    #[test]
    fn a_body_tweak_always_wins() {
        assert_eq!(
            choose(
                Species::Dog,
                Some(SizeHint::Small),
                Some(SizeHint::Large),
                Some("dog_small")
            ),
            (Template::DogLarge, TemplateSource::OwnerTweak)
        );
    }

    #[test]
    fn every_choice_is_a_candidate_for_the_species() {
        let sizes = [
            None,
            Some(SizeHint::Small),
            Some(SizeHint::Medium),
            Some(SizeHint::Large),
        ];
        let suggestions = [None, Some("dog_small"), Some("cat"), Some("x")];
        for species in [Species::Dog, Species::Cat] {
            for size in sizes {
                for tweak in sizes {
                    for s in suggestions {
                        let (t, _) = choose(species, size, tweak, s);
                        assert!(Template::candidates(species).contains(&t));
                    }
                }
            }
        }
    }
}
