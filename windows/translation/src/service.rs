//! Where models that translate can be asked. The core knows all there is to know about each of them.

use screenshot_translate::{Effort, Protocol, Region, SERVICES, Service, Site, Wish};
use serde::{Deserialize, Serialize};

/// Makes a type with names for a type of the core, which has none. The names are those of the settings on all systems.
macro_rules! named {
    ($($(#[$note:meta])* $name:ident: $core:ident { $($case:ident = $text:literal),* $(,)? })*) => {$(
        $(#[$note])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub enum $name { $(#[serde(rename = $text)] $case,)* }

        impl $name {
            pub const ALL: &[Self] = &[$(Self::$case),*];

            pub fn text(self) -> &'static str {
                match self { $(Self::$case => $text,)* }
            }

            pub fn named(text: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|one| one.text() == text)
            }

            pub fn core(self) -> $core {
                match self { $(Self::$case => $core::$case,)* }
            }
        }

        impl From<$core> for $name {
            fn from(core: $core) -> Self {
                match core { $($core::$case => Self::$case,)* }
            }
        }
    )*};
}

named! {
    /// The language in which a service is spoken to.
    ModelProtocol: Protocol { Chat = "chat", Responses = "responses", Messages = "messages", Interactions = "interactions" }

    /// Where a service is run.
    ModelRegion: Region { World = "world", China = "china", UnitedStates = "us" }

    /// How long a model thinks before it answers, from the quickest to the most thorough one. No model knows all of them.
    ModelEffort: Effort {
        Off = "off", On = "on", Minimal = "minimal", Low = "low", Medium = "medium", High = "high", Xhigh = "xhigh",
        Max = "max",
    }

    /// A part of a request that not every model, service or account accepts.
    ModelWish: Wish {
        Image = "image", Form = "form", Effort = "effort", Temperature = "temperature", Limit = "limit",
        Extras = "extras", Stream = "stream",
    }
}

/// One of the services that the core knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelService(&'static Service);

impl ModelService {
    /// The one whose address comes from the user.
    pub const CUSTOM: &str = "custom";

    pub fn all() -> impl Iterator<Item = Self> {
        SERVICES.iter().map(Self)
    }

    pub fn named(id: &str) -> Option<Self> {
        Self::all().find(|service| service.id() == id)
    }

    pub fn id(self) -> &'static str {
        self.0.id
    }

    /// The same in every language. None for the one that only the user knows.
    pub fn name(self) -> Option<&'static str> {
        (!self.0.name.is_empty()).then_some(self.0.name)
    }

    /// A program on this computer.
    pub fn is_local(self) -> bool {
        self.0.is_local
    }

    /// Whether nobody gets an answer without a key.
    pub fn needs_key(self) -> bool {
        self.0.needs_key
    }

    /// In the order to offer them. More than one only if keys of one do not work in another.
    pub fn regions(self) -> Vec<ModelRegion> {
        self.0.sites.iter().map(|site| site.region.into()).collect()
    }

    /// Where the user most likely has an account. `country` is the code of theirs, such as `TW`.
    pub fn usual_region(self, country: &str) -> ModelRegion {
        let wanted = match country.to_ascii_uppercase().as_str() {
            "CN" => ModelRegion::China,
            "US" => ModelRegion::UnitedStates,
            _ => ModelRegion::World,
        };
        let regions = self.regions();
        if regions.contains(&wanted) { wanted } else { regions[0] }
    }

    /// The protocols that it understands, the usual one first.
    pub fn protocols(self, region: ModelRegion) -> Vec<ModelProtocol> {
        self.site(region).lines.iter().map(|line| line.protocol.into()).collect()
    }

    /// Its address, empty for the one that only the user knows.
    pub fn endpoint(self, region: ModelRegion, wanted: ModelProtocol) -> &'static str {
        let lines = self.site(region).lines;
        lines.iter().find(|line| line.protocol == wanted.core()).unwrap_or(&lines[0]).endpoint
    }

    /// Where people get a key. Empty if nobody needs one.
    pub fn key_page(self, region: ModelRegion) -> &'static str {
        self.site(region).key_page
    }

    fn site(self, region: ModelRegion) -> &'static Site {
        self.0.sites.iter().find(|site| site.region == region.core()).unwrap_or(&self.0.sites[0])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_service_can_be_used() {
        for service in ModelService::all() {
            assert_eq!(ModelService::named(service.id()), Some(service));
            for region in service.regions() {
                for protocol in service.protocols(region) {
                    let is_known = !service.endpoint(region, protocol).is_empty();
                    assert_eq!(is_known, service.id() != ModelService::CUSTOM, "{} {protocol:?}", service.id());
                }
            }
        }
        assert_eq!(ModelService::named("nobody"), None);
    }

    #[test]
    fn every_service_has_settings() {
        let all: Vec<_> = ModelService::all().map(ModelService::id).collect();
        let (mut known, mut wanted) = (screenshot_settings::SERVICES.to_vec(), all);
        known.sort_unstable();
        wanted.sort_unstable();
        assert_eq!(known, wanted);
    }

    #[test]
    fn knows_where_people_are() {
        let kimi = ModelService::named("kimi").unwrap();
        assert_eq!(kimi.usual_region("cn"), ModelRegion::China);
        assert_eq!(kimi.usual_region("TW"), ModelRegion::World);
        assert_eq!(ModelService::named("openai").unwrap().usual_region("CN"), ModelRegion::World);
    }

    #[test]
    fn names_are_those_of_the_settings() {
        assert_eq!(serde_json::to_string(&ModelRegion::UnitedStates).unwrap(), r#""us""#);
        for effort in ModelEffort::ALL {
            assert_eq!(ModelEffort::from(effort.core()), *effort);
            assert_eq!(ModelEffort::named(effort.text()), Some(*effort));
        }
    }
}
