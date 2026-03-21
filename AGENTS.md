# Rustrbot Development Guide

Rustrbot is a Rust-based chatbot framework implementing the OneBot v11 protocol with WebSocket support and LLM integrations.

## Build, Test, and Run Commands

```bash
# Build
cargo build                 # Debug build
cargo build --release       # Release build
cargo run                   # Run application
cargo check                 # Fast compile check

# Testing
cargo test                              # All tests
cargo test --package runbot             # Tests in specific package
cargo test test_cut_plain_text_exact_match  # Single test by name
cargo test --package runbot test_cut_plain_text_exact_match  # Single test in package
cargo test -- --nocapture               # Tests with output

# Linting and Formatting
cargo fmt                   # Format code
cargo fmt -- --check        # Check formatting
cargo clippy                # Run linter
cargo clippy -- -D warnings # Linter with warnings as errors

# Documentation
cargo doc --open            # Generate and open docs
```

## Project Structure

```
Rustrbot/
├── Cargo.toml              # Main crate configuration
├── src/
│   ├── main.rs             # Application entry point
│   ├── lib.rs              # Library exports
│   ├── error.rs            # Custom error types
│   ├── bot/                # Bot logic and handlers
│   ├── config/             # Configuration loading
│   ├── db/                 # Database operations (SQLite)
│   ├── llm/                # LLM provider integrations
│   └── tools/              # Tool system and MCP support
├── packages/runbot/        # Workspace: OneBot v11 protocol library
├── config/                 # Configuration files (TOML/JSON)
├── data/                   # Database and persistent storage
└── migrations/             # Database migrations
```

## Code Style Guidelines

### Imports

Order imports in groups separated by blank lines:
1. Standard library (`use std::...`)
2. External crates (`use anyhow::...`, `use tokio::...`)
3. Local crate modules (`use crate::...`)
4. Parent/sibling modules (`use super::...`)

```rust
use std::collections::HashMap;
use std::sync::Arc;

use anyhow::{Context, Result};
use async_trait::async_trait;
use tokio::sync::RwLock;
use tracing::info;

use crate::error::RustrbotError;
use super::schema::ToolSchema;
```

### Naming Conventions

- **Types/Structs/Enums**: PascalCase (`MessageHandler`, `ToolManager`)
- **Functions/Methods**: snake_case (`handle_message`, `get_tool`)
- **Constants**: SCREAMING_SNAKE_CASE (`MAX_RETRIES`, `DEFAULT_TIMEOUT`)
- **Module names**: snake_case (`message_parser`, `tool_manager`)
- **Type parameters**: single letter or short PascalCase (`T`, `K`, `V`)

### Types and Error Handling

```rust
use thiserror::Error;

#[derive(Error, Debug)]
pub enum RustrbotError {
    #[error("配置错误: {0}")]
    Config(String),
    #[error("数据库错误: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("HTTP 请求错误: {0}")]
    Http(#[from] reqwest::Error),
}

pub type Result<T> = std::result::Result<T, RustrbotError>;
```

- Use `thiserror` for library error types
- Use `anyhow::Result` for application code
- Use `?` operator for error propagation
- Use `.context()` from anyhow to add context to errors

### Async Patterns

- Use `tokio` as the async runtime
- Use `#[tokio::main]` for main function
- Use `#[async_trait]` for async traits
- Use `Arc<RwLock<T>>` for shared mutable state across threads

```rust
pub struct ToolManager {
    tools: Arc<RwLock<HashMap<String, RegisteredTool>>>,
    mcp_config_path: PathBuf,
}
```

### Serde Configuration

```rust
#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct BaseConfig {
    pub bot: BotConfig,
    #[serde(default)]
    pub messages_cache: MessagesCacheConfig,
}

impl Default for BaseConfig {
    fn default() -> Self {
        Self {
            bot: BotConfig::default(),
            messages_cache: MessagesCacheConfig::default(),
        }
    }
}
```

### Testing

- Place tests in the same file with `#[cfg(test)]` module at the bottom
- Test names: `test_<function>_<scenario>`

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cut_plain_text_exact_match() {
        let mut lopper = CommandLopper::new(vec!["runbot"]);
        assert!(lopper.cut_plain_text("runbot"));
    }
}
```

## Configuration Files

- **TOML**: For most configuration (`config/base.toml`, `settings.toml`)
- **JSON**: For MCP configuration (`config/tools/mcp.json`)

## Workspace Structure

- Main crate: `Rustrbot` (chatbot application)
- `packages/runbot/runbot`: OneBot v11 protocol library
- `packages/runbot/runbot-codegen`: Procedural macros for runbot

## Commit Guidelines

- Use conventional commits: `feat:`, `fix:`, `refactor:`, `docs:`, `test:`
- Run `cargo fmt` and `cargo clippy` before committing
- Ensure all tests pass: `cargo test`
