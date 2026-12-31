# Travel Agent

Constraint-based itinerary planner over built-in POI data (Muscat, Dubai, Paris, Tokyo). Reserves a daily food/transport allowance, then greedily fills morning/afternoon/evening slots by interest match + rating − cost, respecting budget, 10h/day, and no repeats.

Std-only Rust (edition 2021), no external crates, no network, no API keys.
Deterministic offline mock-AI logic: the agent roles are rule-based
stand-ins behind the same interfaces a real LLM backend would use.

## Run

```sh
export PATH="$HOME/.cargo/bin:$PATH"
cargo run -- --city muscat --days 3 --budget 300 --interests history,food,nature
cargo run -- --city=tokyo --days=2 --budget=250 --interests=food,tech
cargo test
```

## Design

Static POI catalogue (tags/cost/hours/rating/best slot); `score()` = 3·interest-matches + rating − cost/50; greedy slot filling under budget/hour constraints; clear errors for unknown cities / budgets below the reserve.

## Plugging in a real LLM later

Keep the pipeline/roles and data types; replace the deterministic core:
swap the planner/scorer/rule functions for calls to a chat-completions
endpoint (prompt = role instructions + the same structured input, parse
JSON back into the same structs), add an HTTP client crate (e.g. `ureq`)
and read the API key from an environment variable. The CLI, rendering,
and tests around parsing/scoring stay unchanged; add a `--mock` flag to
keep the offline behaviour for tests and demos.

## License

AGPL-3.0-only. See [../LICENSE](../LICENSE).

## UI

Agent Console (Raylight design, same for all 20 tools): `cargo run --bin ui -- 7878`, then open http://127.0.0.1:7878 — see [UI.md](UI.md).
