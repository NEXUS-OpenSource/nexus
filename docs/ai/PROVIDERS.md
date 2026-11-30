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

NEXUS uses these APIs for streaming text in Model Lab, JSON replies for agents, and tool calling for the Research agent (all kinds except Ollama). It does **not** send images or structured-output modes, and the UI says so (`KindInfo.capabilities`). Consumer subscriptions (ChatGPT Plus, X Premium, Gemini app) do not include API access; each remote kind needs an API key from the provider's developer console.

## Agent runs and connections

A run pins provider id, model, endpoint kind and URL, and remote consent at creation (`agents/binding.rs`, migration 12). Every model attempt re-checks the live connection; any change stops the run without retrying, and only `agent_rebind` (logged) moves it. Keys are read from the OS store per request and are never stored with the run.

## Tool calling

Implemented for the **Research** agent on every kind except Ollama (`toolcall.rs`, `agents/tools.rs`).

- **Normalised types** (`ToolSpec`, `ToolCall`, `ToolResult`, `Turn`) are translated to and from two wire formats: OpenAI-style `tools` / `tool_calls` / `role: "tool"` (OpenAI, xAI, Gemini's compatible endpoint, llama.cpp, LM Studio) and Anthropic `tools` / `tool_use` / `tool_result`. Missing call ids are filled in; arguments that are not a JSON object become an error result, not a call.
- **Tools** are read-only and run inside NEXUS: `read_file` (line range), `list_dir`, `search` (indexed files), `find_symbol`, `git_status`. They are confined to the project, never touch `.git`, mask credential-looking text, reject unknown tools and unexpected arguments, and cap each result at 8 KB. Writing and running commands stay with the Developer and Testing steps and their approval gates.
- **Limits per Research step:** 6 rounds, 16 calls, 64 KB of tool output, 10 minutes. Repeated identical calls get a short "already answered" result. When a limit is reached the model is asked for its answer; if it keeps calling tools, the step falls back to the plain JSON exchange.
- **Failure handling:** a provider that rejects the tool request (for example a model without tool support) falls back to plain JSON, and the fallback is logged. A changed connection or a cancel stops the run as for any request. Every call and its outcome is in the task log.
- **Tests:** wire round trips for both formats; end-to-end runs against local servers covering refusals (escape, `.git`, unknown tool, bad JSON, extra arguments), masking, the round budget, provider rejection, a connection change between rounds, cancellation during a tool request, and Anthropic `tool_use`.
- **Not done:** tools for the Architect, Developer or Review roles; streaming of tool rounds; Ollama's tool format; per-model capability discovery (NEXUS tries, then falls back).

## Not done

- Native Gemini `generateContent` and the OpenAI Responses API are not used; both providers are reached through their documented Chat Completions-style endpoints.
- No per-model capability discovery (context size, vision) for remote providers; Model Lab shows what each endpoint lists.
- Token budgeting and context compaction in the agent engine are not implemented; prompts are capped by fixed sizes.
