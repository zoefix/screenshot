/// The format in which a service is spoken to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Provider {
    /// OpenAI, and every service that is compatible with it: Gemini, Qwen, DeepSeek, Ollama, LM Studio and others.
    OpenAi,
    Anthropic,
    Gemini,
}

impl Provider {
    /// The address of the company that the format comes from.
    pub fn default_endpoint(self) -> &'static str {
        match self {
            Self::OpenAi => "https://api.openai.com/v1",
            Self::Anthropic => "https://api.anthropic.com",
            Self::Gemini => "https://generativelanguage.googleapis.com",
        }
    }
}
