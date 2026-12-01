// Offline test peer for Tessel's normal Claude resume handshake.
use std::io::{self, BufRead, Write};

fn main() {
    let args: Vec<_> = std::env::args().collect();
    assert!(
        args.windows(2)
            .any(|pair| pair == ["--resume", "12345678-1234-4234-8234-123456789abc"])
    );
    assert!(
        std::path::Path::new(&std::env::var_os("CLAUDE_CONFIG_DIR").unwrap())
            .join("projects")
            .is_dir()
    );
    let mut lines = io::stdin().lock().lines();
    let init = lines.next().unwrap().unwrap();
    assert!(init.contains("tessel-init"));
    println!(
        "{}",
        r#"{"type":"control_response","response":{"request_id":"tessel-init","subtype":"success","response":{}}}"#
    );
    io::stdout().flush().unwrap();
    for line in lines {
        if line.is_err() {
            break;
        }
    }
}
