//! Smoke test: loads `.env`, calls Venice `/chat/completions`, prints the reply.
//!
//! Run with: `cargo run -p venice --example chat`

use venice::{ChatMessage, VeniceClient};

fn main() {
    // Load the gitignored .env (VENICE_API_KEY). No-op if the file is missing.
    match dotenvy::dotenv() {
        Ok(path) => println!("loaded env from {}", path.display()),
        Err(e) => println!("no .env loaded ({e}); relying on process environment"),
    }

    let client = match VeniceClient::from_env() {
        Ok(client) => client,
        Err(e) => {
            eprintln!("failed to init client: {e}");
            std::process::exit(1);
        }
    };
    println!("model: {}", client.model());

    let messages = vec![
        ChatMessage::system("You are a helpful assistant. Answer in one short sentence."),
        ChatMessage::user("Say hello and confirm the Venice AI connection works."),
    ];

    match client.chat(&messages) {
        Ok(response) => {
            let text = response
                .choices
                .first()
                .and_then(|c| c.message.as_ref())
                .and_then(|m| m.content.clone())
                .unwrap_or_default();
            println!("assistant: {text}");
            if let Some(usage) = response.usage {
                println!(
                    "usage: prompt={} completion={} total={}",
                    usage.prompt_tokens.unwrap_or(0),
                    usage.completion_tokens.unwrap_or(0),
                    usage.total_tokens.unwrap_or(0)
                );
            }
            println!("OK - Venice AI setup verified.");
        }
        Err(e) => {
            eprintln!("request failed: {e}");
            std::process::exit(1);
        }
    }
}
