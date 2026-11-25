use rennari::{DEFAULT_MAX_BYTES, Frame, Serializer, decode, encode};
use serde_json::json;
use std::io::Write;
use std::process::{Command, Stdio};

// Requires the supplied Perl implementation and its dependencies.
// RENNARI_PERL_LIB is a test-only module search path, not an auth credential.
#[test]
#[ignore = "requires a local Perl Rennari installation"]
fn rust_to_perl_to_rust() {
    let perl_lib = std::env::var("RENNARI_PERL_LIB")
        .expect("set RENNARI_PERL_LIB to the Perl distribution's lib directory");
    let script = r#"
        use strict;
        use warnings;
        use Mojo::Rennari::Protocol qw(encode_frame decode_frame);
        binmode STDIN;
        binmode STDOUT;
        my $serializer = shift @ARGV;
        local $/;
        my $bytes = <STDIN>;
        my $f = decode_frame($bytes, serializer => $serializer)
            or die "Perl rejected Rust frame\n";
        print encode_frame($f->{e}, $f->{d}, $serializer,
            $f->{id}, $f->{o}, $f->{n});
    "#;
    for (serializer, name) in [(Serializer::Json, "json"), (Serializer::Msgpack, "msgpack")] {
        let frame = Frame::new("chat", json!({"text":"hello", "items":[1,2], "empty":null}))
            .with_id(7)
            .with_offset(3)
            .with_namespace("/chat");
        let mut child = Command::new("perl")
            .arg(format!("-I{perl_lib}"))
            .args(["-e", script, name])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(&encode(&frame, serializer).unwrap())
            .unwrap();
        let result = child.wait_with_output().unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(
            decode(&result.stdout, serializer, DEFAULT_MAX_BYTES).unwrap(),
            frame
        );
    }
}
