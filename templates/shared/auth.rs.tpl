use rennari::{AuthInfo, Options, Serializer};
use serde_json::{Value, json};
use subtle::ConstantTimeEq;

pub fn options(token_app: String, serializer: Serializer) -> Options {
    Options { serializer, ..Options::default() }.auth(move |auth: &AuthInfo| {
        // AuthInfo headers are lower-case names from the HTTP request.
        let provided = auth.headers.get("x-rennari-app-token")?;
        if !bool::from(provided.as_bytes().ct_eq(token_app.as_bytes())) {
            return None;
        }

        // USER AUTHENTICATION GOES HERE.
        // Validate a user session or auth.headers.get("authorization").
        // Return None on failure, or Some(user_identity) on success.
        // TOKEN_APP is application access, not a user identity.
        authenticate_user(auth)
    })
}

fn authenticate_user(_auth: &AuthInfo) -> Option<Value> {
    // DEMONSTRATION ONLY: replace with your application's user authentication.
    Some(json!({"id": "demo-user", "user_id": 1, "name": "demo"}))
}
