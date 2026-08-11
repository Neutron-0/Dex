//! Static registry of supported AI providers and their known model lists.
//!
//! Pure metadata — no runtime config, no networking. The settings UI (and a
//! future real chat backend) look providers up by id. The `custom` provider is
//! fully freeform: the user supplies their own base URL and model name.

/// How a provider's REST API is shaped. Informational today — consumed by the
/// future real chat backend; the current stub reply doesn't call out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApiFormat {
    OpenAiCompat,
    Gemini,
    Anthropic,
}

/// Static metadata for one AI provider.
pub struct ProviderDef {
    /// Stable id stored in settings, e.g. "openai".
    pub id: &'static str,
    /// Human name, e.g. "OpenAI".
    pub name: &'static str,
    /// Small emoji icon.
    pub icon: &'static str,
    /// Not consumed by the UI yet — the future real chat backend routes on this.
    #[allow(dead_code)]
    pub api_format: ApiFormat,
    /// Default endpoint; empty for the custom provider (user must fill it).
    pub base_url: &'static str,
    /// Known model slugs for the dropdown. Empty = freeform model (custom).
    pub models: &'static [&'static str],
}

const OPENAI_MODELS: &[&str] = &[
    "gpt-4o-mini",
    "gpt-4o",
    "gpt-4.1-mini",
    "gpt-4.1",
    "o3-mini",
];

const GEMINI_MODELS: &[&str] = &[
    "gemini-2.5-flash",
    "gemini-2.5-flash-lite",
    "gemini-2.5-pro",
    "gemini-2.0-flash",
];

const ANTHROPIC_MODELS: &[&str] = &[
    "claude-3-5-haiku-latest",
    "claude-3-5-sonnet-latest",
    "claude-3-7-sonnet-latest",
    "claude-3-haiku",
];

const GROQ_MODELS: &[&str] = &[
    "groq/compound-mini",
    "groq/compound",
    "llama-3.3-70b-versatile",
    "llama-3.1-8b-instant",
    "gemma2-9b-it",
    "mixtral-8x7b-32768",
];

const MISTRAL_MODELS: &[&str] = &[
    "mistral-small-latest",
    "mistral-medium-latest",
    "mistral-large-latest",
    "codestral-latest",
];

const OPENROUTER_MODELS: &[&str] = &[
    "openai/gpt-4o-mini",
    "anthropic/claude-3.5-haiku",
    "google/gemini-2.5-flash",
    "meta-llama/llama-3.3-70b-instruct",
];

const OLLAMA_MODELS: &[&str] = &["llama3.2", "llama3.1", "qwen2.5", "mistral", "phi3"];

const DEEPSEEK_MODELS: &[&str] = &["deepseek-chat", "deepseek-reasoner"];

const XAI_MODELS: &[&str] = &["grok-4", "grok-3", "grok-3-mini", "grok-2-latest"];

const TOGETHER_MODELS: &[&str] = &[
    "meta-llama/Llama-3.3-70B-Instruct-Turbo",
    "deepseek-ai/DeepSeek-V3",
    "Qwen/Qwen2.5-72B-Instruct-Turbo",
];

/// All known providers, in dropdown order. `custom` is last.
pub static PROVIDERS: &[ProviderDef] = &[
    ProviderDef {
        id: "openai",
        name: "OpenAI",
        icon: "🧠",
        api_format: ApiFormat::OpenAiCompat,
        base_url: "https://api.openai.com/v1",
        models: OPENAI_MODELS,
    },
    ProviderDef {
        id: "gemini",
        name: "Google Gemini",
        icon: "✨",
        api_format: ApiFormat::Gemini,
        base_url: "https://generativelanguage.googleapis.com/v1beta",
        models: GEMINI_MODELS,
    },
    ProviderDef {
        id: "anthropic",
        name: "Anthropic Claude",
        icon: "🟠",
        api_format: ApiFormat::Anthropic,
        base_url: "https://api.anthropic.com/v1",
        models: ANTHROPIC_MODELS,
    },
    ProviderDef {
        id: "groq",
        name: "Groq",
        icon: "⚡",
        api_format: ApiFormat::OpenAiCompat,
        base_url: "https://api.groq.com/openai/v1",
        models: GROQ_MODELS,
    },
    ProviderDef {
        id: "mistral",
        name: "Mistral AI",
        icon: "🌬️",
        api_format: ApiFormat::OpenAiCompat,
        base_url: "https://api.mistral.ai/v1",
        models: MISTRAL_MODELS,
    },
    ProviderDef {
        id: "openrouter",
        name: "OpenRouter",
        icon: "🔀",
        api_format: ApiFormat::OpenAiCompat,
        base_url: "https://openrouter.ai/api/v1",
        models: OPENROUTER_MODELS,
    },
    ProviderDef {
        id: "ollama",
        name: "Ollama (local)",
        icon: "🐳",
        api_format: ApiFormat::OpenAiCompat,
        base_url: "http://localhost:11434/v1",
        models: OLLAMA_MODELS,
    },
    ProviderDef {
        id: "deepseek",
        name: "DeepSeek",
        icon: "🐋",
        api_format: ApiFormat::OpenAiCompat,
        base_url: "https://api.deepseek.com/v1",
        models: DEEPSEEK_MODELS,
    },
    ProviderDef {
        id: "xai",
        name: "xAI Grok",
        icon: "🤖",
        api_format: ApiFormat::OpenAiCompat,
        base_url: "https://api.x.ai/v1",
        models: XAI_MODELS,
    },
    ProviderDef {
        id: "together",
        name: "Together AI",
        icon: "🔗",
        api_format: ApiFormat::OpenAiCompat,
        base_url: "https://api.together.xyz/v1",
        models: TOGETHER_MODELS,
    },
    ProviderDef {
        id: "custom",
        name: "Custom",
        icon: "🔧",
        api_format: ApiFormat::OpenAiCompat,
        base_url: "",
        models: &[],
    },
];

/// All known providers, in dropdown order.
pub fn all() -> &'static [ProviderDef] {
    PROVIDERS
}

/// Look up a provider by id.
pub fn find(id: &str) -> Option<&'static ProviderDef> {
    PROVIDERS.iter().find(|p| p.id == id)
}

/// Default model slug for a provider (its first known model). Empty for custom.
pub fn default_model(id: &str) -> &'static str {
    find(id)
        .and_then(|p| p.models.first())
        .copied()
        .unwrap_or("")
}

/// "icon name" display string, e.g. "🧠 OpenAI".
pub fn display(id: &str) -> String {
    match find(id) {
        Some(p) => format!("{} {}", p.icon, p.name),
        None => format!("❔ {id}"),
    }
}

/// The custom provider takes a fully user-supplied endpoint + model name.
pub fn is_custom(id: &str) -> bool {
    id == "custom"
}

/// Providers that run locally and therefore need no API key.
pub fn is_local(id: &str) -> bool {
    id == "ollama"
}

/// Provider's default base URL ("" for custom, since the user supplies it).
pub fn base_url(id: &str) -> &'static str {
    find(id).map(|p| p.base_url).unwrap_or("")
}

/// Stale/unknown provider ids (e.g. from an older config) fall back to "openai"
/// (returns the canonical `&'static str` from the registry).
pub fn normalize(id: &str) -> &'static str {
    match find(id) {
        Some(p) => p.id,
        None => "openai",
    }
}
