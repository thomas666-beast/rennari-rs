use rennari::Client;
use serde_json::json;
use crate::config::AppError;

pub async fn register(client: &Client) {
    client.on_fn("pong", |payload| {
        println!("pong: {}", payload["got"]["n"]);
    }).await;

    client.on_fn("reply", |payload| {
        println!("reply: {payload}");
    }).await;

    // Add your incoming application handlers here:
    // client.on_fn("your_event", |payload| { println!("{payload}"); }).await;
}

pub async fn connected(client: &Client) -> Result<(), AppError> {
    println!("Connected");
    // Working examples: replace these with your application behavior.
    client.emit("ping", json!({"n": 1})).await?;
    client.emit("whoami", json!({})).await?;
    // Optional room example, after enabling its handler on the server:
    // client.emit("join_room", json!({"room": "lobby"})).await?;
    Ok(())
}
