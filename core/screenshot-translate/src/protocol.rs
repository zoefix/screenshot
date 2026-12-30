/// The language in which a service is spoken to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Protocol {
    /// Chat Completions of OpenAI, which nearly every service understands.
    Chat,
    /// Responses, the newer one of OpenAI. Some of its models speak nothing else.
    Responses,
    /// Messages of Anthropic, which many other services understand as well.
    Messages,
    /// Interactions of Google.
    Interactions,
}

impl Protocol {
    /// What a request for a translation goes to, behind the address of the interface.
    pub(crate) fn path(self) -> &'static str {
        match self {
            Self::Chat => "/chat/completions",
            Self::Responses => "/responses",
            Self::Messages => "/messages",
            Self::Interactions => "/interactions",
        }
    }
}
