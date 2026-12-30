//! The services that the user can choose. Every address is the one that the documentation of the service gives.

use crate::Protocol::{self, Chat, Interactions, Messages, Responses};

/// Where a service is run. Keys of one place do not work in another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Region {
    World,
    China,
    UnitedStates,
}

/// A way to talk to a service.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Line {
    pub protocol: Protocol,
    pub endpoint: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Site {
    pub region: Region,
    /// The usual one comes first.
    pub lines: &'static [Line],
    /// Where people get a key. Empty if nobody needs one.
    pub key_page: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Service {
    /// What the preferences call it.
    pub id: &'static str,
    /// The same in every language. Empty for the one whose address comes from the user.
    pub name: &'static str,
    pub sites: &'static [Site],
    /// A program on this computer.
    pub is_local: bool,
    /// Whether nobody gets an answer without a key. Those that people run themselves may do without.
    pub needs_key: bool,
}

const fn line(protocol: Protocol, endpoint: &'static str) -> Line {
    Line { protocol, endpoint }
}

const fn site(region: Region, lines: &'static [Line], key_page: &'static str) -> Site {
    Site { region, lines, key_page }
}

const fn cloud(id: &'static str, name: &'static str, sites: &'static [Site]) -> Service {
    Service { id, name, sites, is_local: false, needs_key: true }
}

const fn local(id: &'static str, name: &'static str, sites: &'static [Site]) -> Service {
    Service { id, name, sites, is_local: true, needs_key: false }
}

pub const SERVICES: &[Service] = &[
    cloud(
        "openai",
        "OpenAI",
        &[site(
            Region::World,
            &[line(Responses, "https://api.openai.com/v1"), line(Chat, "https://api.openai.com/v1")],
            "https://platform.openai.com/api-keys",
        )],
    ),
    cloud(
        "anthropic",
        "Anthropic",
        &[site(
            Region::World,
            &[line(Messages, "https://api.anthropic.com")],
            "https://platform.claude.com/settings/keys",
        )],
    ),
    cloud(
        "gemini",
        "Google Gemini",
        &[site(
            Region::World,
            &[
                line(Interactions, "https://generativelanguage.googleapis.com/v1beta"),
                line(Chat, "https://generativelanguage.googleapis.com/v1beta/openai"),
            ],
            "https://aistudio.google.com/apikey",
        )],
    ),
    cloud(
        "deepseek",
        "DeepSeek",
        &[site(
            Region::World,
            &[
                line(Chat, "https://api.deepseek.com/v1"),
                line(Responses, "https://api.deepseek.com/v1"),
                line(Messages, "https://api.deepseek.com/anthropic"),
            ],
            "https://platform.deepseek.com/api_keys",
        )],
    ),
    cloud(
        "kimi",
        "Kimi",
        &[
            site(
                Region::World,
                &[
                    line(Chat, "https://api.moonshot.ai/v1"),
                    line(Responses, "https://api.moonshot.ai/v1"),
                    line(Messages, "https://api.moonshot.ai/anthropic"),
                ],
                "https://platform.kimi.ai/console/api-keys",
            ),
            site(
                Region::China,
                &[
                    line(Chat, "https://api.moonshot.cn/v1"),
                    line(Responses, "https://api.moonshot.cn/v1"),
                    line(Messages, "https://api.moonshot.cn/anthropic"),
                ],
                "https://platform.kimi.com/console/api-keys",
            ),
        ],
    ),
    cloud(
        "qwen",
        "Qwen",
        &[
            site(
                Region::World,
                &[
                    line(Chat, "https://dashscope-intl.aliyuncs.com/compatible-mode/v1"),
                    line(Responses, "https://dashscope-intl.aliyuncs.com/compatible-mode/v1"),
                    line(Messages, "https://dashscope-intl.aliyuncs.com/apps/anthropic"),
                ],
                "https://modelstudio.console.alibabacloud.com/ap-southeast-1/settings/api-key",
            ),
            site(
                Region::China,
                &[
                    line(Chat, "https://dashscope.aliyuncs.com/compatible-mode/v1"),
                    line(Responses, "https://dashscope.aliyuncs.com/compatible-mode/v1"),
                    line(Messages, "https://dashscope.aliyuncs.com/apps/anthropic"),
                ],
                "https://bailian.console.aliyun.com/cn-beijing/settings/api-key",
            ),
            site(
                Region::UnitedStates,
                &[
                    line(Chat, "https://dashscope-us.aliyuncs.com/compatible-mode/v1"),
                    line(Responses, "https://dashscope-us.aliyuncs.com/compatible-mode/v1"),
                    line(Messages, "https://dashscope-us.aliyuncs.com/apps/anthropic"),
                ],
                "https://modelstudio.console.alibabacloud.com/us-east-1/model/settings/api-key",
            ),
        ],
    ),
    cloud(
        "glm",
        "GLM",
        &[
            site(
                Region::World,
                &[
                    line(Chat, "https://api.z.ai/api/paas/v4"),
                    line(Responses, "https://api.z.ai/api/v1"),
                    line(Messages, "https://api.z.ai/api/anthropic"),
                ],
                "https://z.ai/manage-apikey/apikey-list",
            ),
            site(
                Region::China,
                &[
                    line(Chat, "https://open.bigmodel.cn/api/paas/v4"),
                    line(Responses, "https://open.bigmodel.cn/api/v1"),
                    line(Messages, "https://open.bigmodel.cn/api/anthropic"),
                ],
                "https://bigmodel.cn/usercenter/proj-mgmt/apikeys",
            ),
        ],
    ),
    cloud(
        "minimax",
        "MiniMax",
        &[
            site(
                Region::World,
                &[
                    line(Chat, "https://api.minimax.io/v1"),
                    line(Responses, "https://api.minimax.io/v1"),
                    line(Messages, "https://api.minimax.io/anthropic"),
                ],
                "https://platform.minimax.io/user-center/basic-information/interface-key",
            ),
            site(
                Region::China,
                &[
                    line(Chat, "https://api.minimaxi.com/v1"),
                    line(Responses, "https://api.minimaxi.com/v1"),
                    line(Messages, "https://api.minimaxi.com/anthropic"),
                ],
                "https://platform.minimaxi.com/user-center/basic-information/interface-key",
            ),
        ],
    ),
    cloud(
        "grok",
        "Grok",
        &[site(
            Region::World,
            &[line(Responses, "https://api.grok.com/v1"), line(Chat, "https://api.grok.com/v1")],
            "https://console.x.ai",
        )],
    ),
    cloud(
        "mistral",
        "Mistral",
        &[site(
            Region::World,
            &[line(Chat, "https://api.mistral.ai/v1"), line(Responses, "https://api.mistral.ai/v1")],
            "https://console.mistral.ai/api-keys",
        )],
    ),
    cloud(
        "openrouter",
        "OpenRouter",
        &[site(
            Region::World,
            &[
                line(Chat, "https://openrouter.ai/api/v1"),
                line(Responses, "https://openrouter.ai/api/v1"),
                line(Messages, "https://openrouter.ai/api"),
            ],
            "https://openrouter.ai/settings/keys",
        )],
    ),
    Service {
        id: "custom",
        name: "",
        sites: &[site(Region::World, &[line(Chat, ""), line(Responses, ""), line(Messages, "")], "")],
        is_local: false,
        needs_key: false,
    },
    local(
        "ollama",
        "Ollama",
        &[site(
            Region::World,
            &[
                line(Chat, "http://localhost:11434/v1"),
                line(Responses, "http://localhost:11434/v1"),
                line(Messages, "http://localhost:11434"),
            ],
            "",
        )],
    ),
    local(
        "lmstudio",
        "LM Studio",
        &[site(
            Region::World,
            &[
                line(Chat, "http://localhost:1234/v1"),
                line(Responses, "http://localhost:1234/v1"),
                line(Messages, "http://localhost:1234"),
            ],
            "",
        )],
    ),
];

/// The protocol that an address is meant for, when somebody has copied it from somewhere.
pub fn protocol_of(address: &str) -> Protocol {
    let path = address.trim().trim_end_matches('/').to_ascii_lowercase();
    if path.ends_with("/responses") {
        Responses
    } else if path.contains("anthropic") || path.ends_with("/messages") {
        Messages
    } else if path.ends_with("/interactions") {
        Interactions
    } else {
        Chat
    }
}

/// The address of the same site that has a list of models: not every service offers one in every protocol.
pub(crate) fn listing(service: &str, endpoint: &str) -> Option<Line> {
    let service = SERVICES.iter().find(|known| known.id == service)?;
    let site = service.sites.iter().find(|site| site.lines.iter().any(|line| line.endpoint == endpoint))?;
    let first = |protocol| site.lines.iter().find(|line| line.protocol == protocol);
    let line = first(Interactions).or_else(|| first(Chat)).or_else(|| site.lines.first());
    line.copied().filter(|line| !line.endpoint.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::endpoint::Endpoint;
    use crate::house::House;

    #[test]
    fn every_service_can_be_reached() {
        for (index, service) in SERVICES.iter().enumerate() {
            assert!(SERVICES[..index].iter().all(|other| other.id != service.id), "{} is there twice", service.id);
            for site in service.sites {
                assert_eq!(site.key_page.starts_with("https://"), service.needs_key, "{}", service.id);
                for line in site.lines.iter().filter(|line| !line.endpoint.is_empty()) {
                    let endpoint = Endpoint::new(line.protocol, line.endpoint).unwrap();
                    assert_eq!(line.endpoint.starts_with("http://localhost:"), service.is_local, "{}", line.endpoint);
                    if !service.is_local {
                        // Whoever types the address in finds the same habits there.
                        assert_eq!(House::new("custom", &endpoint.host), House::new(service.id, ""), "{}", service.id);
                    }
                }
            }
            assert_eq!(service.name.is_empty(), service.id == "custom");
        }
    }

    #[test]
    fn an_address_tells_its_protocol() {
        for (address, protocol) in [
            ("https://api.example.com/v1", Chat),
            ("https://api.example.com/v1/chat/completions", Chat),
            ("https://api.example.com/v1/responses/", Responses),
            ("https://api.example.com/Anthropic", Messages),
            ("https://example.com/v1/messages", Messages),
            ("", Chat),
        ] {
            assert_eq!(protocol_of(address), protocol, "{address}");
        }
    }

    #[test]
    fn the_list_of_models_may_be_elsewhere() {
        let endpoint = |service, address| listing(service, address).map(|line| line.endpoint);
        assert_eq!(endpoint("kimi", "https://api.moonshot.cn/anthropic"), Some("https://api.moonshot.cn/v1"));
        assert_eq!(endpoint("anthropic", "https://api.anthropic.com"), Some("https://api.anthropic.com"));
        assert_eq!(endpoint("kimi", "https://proxy.example.com/anthropic"), None);
        assert_eq!((endpoint("custom", ""), endpoint("nobody", "https://api.moonshot.cn/v1")), (None, None));
    }
}
