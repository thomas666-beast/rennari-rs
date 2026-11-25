use rennari::Server;
use serde_json::json;

pub fn register(server: Server) -> Server {
    server
        .on_connect(|ctx, identity| {
            println!("connected: {} (connection={})", identity["name"], ctx.conn_id());
        })
        .on_disconnect(|ctx, identity| {
            println!("disconnected: {} (connection={})", identity["name"], ctx.conn_id());
        })
        .on_error(|ctx, kind, _detail| {
            eprintln!("protocol error: {kind} (connection={})", ctx.conn_id());
        })
        .on_async("ping", |ctx, payload| async move {
            ctx.send_to_self("pong", &json!({"got": payload})).await;
            None // No extra automatic reply.
        })
        .on_async("whoami", |ctx, _payload| async move {
            let identity = ctx.identity().await;
            Some(json!({"user_id": identity["user_id"], "name": identity["name"]}))
        })

    // Add your own handlers to the chain above:
    // .on_async("your_event", |ctx, payload| async move {
    //     // Validate payload and authorize the authenticated user.
    //     Some(json!({"ok": true})) // Automatic 'reply' event.
    // })
    //
    // Room example (application policy, not configuration):
    // .on_async("join_room", |ctx, payload| async move {
    //     let Some(room) = payload.get("room").and_then(|v| v.as_str()) else {
    //         return Some(json!({"error": "room required"}));
    //     };
    //     if room.is_empty() || room.len() > 64 || !room.bytes().all(|b|
    //         b.is_ascii_alphanumeric() || b"_-".contains(&b)) {
    //         return Some(json!({"error": "invalid room"}));
    //     }
    //     // Authorize the user's room access BEFORE joining.
    //     ctx.join(room).await;
    //     Some(json!({"joined": room}))
    // })
}
