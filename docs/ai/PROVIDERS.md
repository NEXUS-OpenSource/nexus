# AI providers

All providers share one request path (`ai::complete_at` for agents, `lab::infer::run` for streaming in Model Lab). A kind differs only in its wire format, authentication and model listing, which are defined in `lab::KINDS` (shown in the UI) and `ai::authed`. Adding an OpenAI-compatible provider means adding one table entry and a test.

| Kind | Wire | Auth | Models listed from | Streaming in NEXUS | Tests | Live-verified |
| --- | --- | --- | --- | --- | --- | --- |
| Anthropic | Messages API `/v1/messages` | `x-api-key` + `anthropic-version` | `/v1/models` | Yes | Mock server: headers, body, usage, errors | No (no key here) |
| OpenAI and compatible (OpenAI, LM Studio, vLLM) | `/chat/completions` | Bearer | `/models` | Yes | Mock server | No for OpenAI; LM Studio not run here |
| xAI Grok | `/v1/chat/completions` per xAI's OpenAPI spec | Bearer | `/v1/models` | Yes (OpenAI stream format) | Mock server: path, Bearer key, usage, errors, key rotation | No |
| Google Gemini | Google's OpenAI-compatible endpoint `…/v1beta/openai/chat/completions` | Bearer (Gemini API key) | `…/openai/models`; the `models/` prefix is removed | Yes | Mock server: path, key, prefix handling, errors | No |
| Ollama | Ollama API `/api/chat` | none / Bearer | `/api/tags` + `/api/show` | Yes | Mock server and earlier live runs | Yes, earlier sessions (local) |
| llama.cpp server | `/v1/chat/completions` | none | `/v1/models` + `/props` | Yes | Mock server | No |

## Honest capability statement

NEXUS uses these APIs for text: streaming text in Model Lab, and JSON-in-text replies for agents. It does **not** send tool definitions, images, or structured-output modes to any provider yet, even where the provider supports them, and the UI says so (`KindInfo.capabilities`). Consumer subscriptions (ChatGPT Plus, X Premium, Gemini app) do not include API access; each remote kind needs an API key from the provider's developer console.

## Agent runs and connections

A run pins provider id, model, endpoint kind and URL, and remote consent at creation (`agents/binding.rs`, migration 12). Every model attempt re-checks the live connection; any change stops the run without retrying, and only `agent_rebind` (logged) moves it. Keys are read from the OS store per request and are never stored with the run.

## Not done

- Native Gemini `generateContent` and the OpenAI Responses API are not used; both providers are reached through their documented Chat Completions-style endpoints.
- No per-model capability discovery (context size, vision) for remote providers; Model Lab shows what each endpoint lists.
- Token budgeting and context compaction in the agent engine are not implemented; prompts are capped by fixed sizes.
