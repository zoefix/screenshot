use serde::{Deserialize, Serialize};

/// How hard a model thinks, from little to much. What an assistant has beyond these cannot be chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Effort {
    /// Not at all.
    Off,
    Minimal,
    Low,
    Medium,
    High,
    Xhigh,
    Max,
    Ultra,
}

impl Effort {
    pub const ALL: [Self; 8] =
        [Self::Off, Self::Minimal, Self::Low, Self::Medium, Self::High, Self::Xhigh, Self::Max, Self::Ultra];

    /// All but the first. That a model need not think at all is for the assistant to say.
    pub(crate) fn steps() -> impl Iterator<Item = Self> {
        Self::ALL.into_iter().filter(|effort| *effort != Self::Off)
    }

    /// As all assistants call it that have it, except for the first: that one has more than one name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Minimal => "minimal",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Xhigh => "xhigh",
            Self::Max => "max",
            Self::Ultra => "ultra",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|effort| effort.name() == name)
    }

    /// This one if it is among them, else the next lower one, else the lowest of all.
    pub(crate) fn among(self, all: &[Self]) -> Option<Self> {
        all.iter().copied().filter(|effort| *effort <= self).max().or_else(|| all.iter().copied().min())
    }
}

#[cfg(test)]
mod tests {
    use super::Effort::{self, *};

    #[test]
    fn the_next_lower_one_or_the_lowest() {
        assert_eq!(High.among(&[Low, High, Max]), Some(High));
        assert_eq!(Xhigh.among(&[Max, Low, High]), Some(High));
        assert_eq!(Low.among(&[High, Medium]), Some(Medium));
        assert_eq!(Ultra.among(&[]), None);
        assert_eq!((Off.among(&[High, Low]), Low.among(&[Off, High])), (Some(Low), Some(Off)));
    }

    #[test]
    fn names_go_both_ways() {
        for effort in Effort::ALL {
            assert_eq!(Effort::named(effort.name()), Some(effort));
            assert_eq!(serde_json::to_value(effort).unwrap(), effort.name());
        }
        assert!(Effort::ALL.is_sorted() && Effort::named("persistent").is_none() && Effort::named("High").is_none());
        assert_eq!(Effort::steps().collect::<Vec<_>>(), Effort::ALL[1..]);
    }
}
