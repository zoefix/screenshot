//! How long a model thinks before it answers.

/// From the quickest to the most thorough one. No model knows all of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Effort {
    Off,
    /// For models that can only be told whether to think.
    On,
    Minimal,
    Low,
    Medium,
    High,
    Xhigh,
    Max,
}

impl Effort {
    /// The word that all services use for it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Off => "none",
            Self::On => "on",
            Self::Minimal => "minimal",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Xhigh => "xhigh",
            Self::Max => "max",
        }
    }

    /// The effort that a service calls like this.
    pub fn named(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "none" | "off" | "disabled" => Some(Self::Off),
            "on" | "enabled" => Some(Self::On),
            "minimal" => Some(Self::Minimal),
            "low" => Some(Self::Low),
            "medium" => Some(Self::Medium),
            "high" => Some(Self::High),
            "xhigh" => Some(Self::Xhigh),
            "max" | "ultra" => Some(Self::Max),
            _ => None,
        }
    }

    /// What to ask for if the user leaves it to the app. A little thought keeps the numbers and the length right, and more
    /// of it only makes the user wait.
    pub(crate) fn quick(known: &[Self]) -> Option<Self> {
        [Self::Low, Self::Minimal, Self::Off]
            .into_iter()
            .find(|effort| known.contains(effort))
            .or(known.first().copied())
    }

    /// The closest one that a model knows, because every other one would be refused.
    pub(crate) fn nearest(self, known: &[Self]) -> Option<Self> {
        if known.contains(&self) {
            return Some(self);
        }
        let is_wanted = self != Self::Off;
        let distance = |effort: &Self| ((*effort != Self::Off) != is_wanted, (*effort as i32 - self as i32).abs());
        known.iter().copied().min_by_key(distance)
    }

    /// In order, each of them once.
    pub(crate) fn sorted(mut efforts: Vec<Self>) -> Vec<Self> {
        efforts.sort_unstable();
        efforts.dedup();
        efforts
    }
}

#[cfg(test)]
mod tests {
    use super::Effort::{High, Low, Max, Medium, Minimal, Off, On, Xhigh};
    use super::*;

    #[test]
    fn every_name_leads_back() {
        for effort in [Off, On, Minimal, Low, Medium, High, Xhigh, Max] {
            assert_eq!(Effort::named(effort.name()), Some(effort));
        }
        assert_eq!((Effort::named("OFF"), Effort::named("ultra"), Effort::named("")), (Some(Off), Some(Max), None));
    }

    #[test]
    fn a_model_gets_what_it_knows() {
        assert_eq!(Medium.nearest(&[Low, High, Max]), Some(Low));
        assert_eq!(Xhigh.nearest(&[Off, Low, High]), Some(High));
        assert_eq!(Max.nearest(&[Off, On]), Some(On));
        assert_eq!(Minimal.nearest(&[Off, Low]), Some(Low));
        assert_eq!((Off.nearest(&[Low, High]), Off.nearest(&[Off, Low])), (Some(Low), Some(Off)));
        assert_eq!(Low.nearest(&[]), None);
    }

    #[test]
    fn nobody_waits_longer_than_needed() {
        assert_eq!(Effort::quick(&[Off, Low, High, Max]), Some(Low));
        assert_eq!(Effort::quick(&[Off, On]), Some(Off));
        assert_eq!(Effort::quick(&[Minimal, High]), Some(Minimal));
        assert_eq!((Effort::quick(&[High]), Effort::quick(&[])), (Some(High), None));
    }
}
