export interface ProviderPreset {
  name: string;
  label: string;
  defaultModel: string;
  defaultBaseUrl: string;
  tag?: string;
}

export const PROVIDER_PRESETS: Record<string, ProviderPreset> = {
  openrouter: {
    name: 'openrouter',
    label: 'OpenRouter',
    defaultModel: 'meta-llama/llama-3.3-70b-instruct',
    defaultBaseUrl: 'https://openrouter.ai/api/v1',
    tag: 'Multi-LLM',
  },
  nvidia: {
    name: 'nvidia',
    label: 'NVIDIA NIM',
    defaultModel: 'meta/llama-3.3-70b-instruct',
    defaultBaseUrl: 'https://integrate.api.nvidia.com/v1',
    tag: 'Accelerated',
  },
  groq: {
    name: 'groq',
    label: 'Groq LPU',
    defaultModel: 'llama-3.3-70b-versatile',
    defaultBaseUrl: 'https://api.groq.com/openai/v1',
    tag: 'Ultra Fast',
  },
  grok: {
    name: 'grok',
    label: 'xAI Grok',
    defaultModel: 'grok-2',
    defaultBaseUrl: 'https://api.x.ai/v1',
    tag: 'Primary',
  },
  gemini: {
    name: 'gemini',
    label: 'Google Gemini',
    defaultModel: 'gemini-2.0-flash',
    defaultBaseUrl: 'https://generativelanguage.googleapis.com/v1beta/openai',
  },
  deepseek: {
    name: 'deepseek',
    label: 'DeepSeek',
    defaultModel: 'deepseek-chat',
    defaultBaseUrl: 'https://api.deepseek.com/v1',
  },
  openai: {
    name: 'openai',
    label: 'OpenAI',
    defaultModel: 'gpt-4o-mini',
    defaultBaseUrl: 'https://api.openai.com/v1',
  },
  anthropic: {
    name: 'anthropic',
    label: 'Anthropic',
    defaultModel: 'claude-3-5-sonnet-20241022',
    defaultBaseUrl: 'https://api.anthropic.com/v1',
  },
  ollama: {
    name: 'ollama',
    label: 'Ollama Local',
    defaultModel: 'llama3:8b',
    defaultBaseUrl: 'http://localhost:11434/v1',
    tag: 'Offline',
  },
  custom: {
    name: 'custom',
    label: 'Custom / Proxy',
    defaultModel: '',
    defaultBaseUrl: '',
  },
};
