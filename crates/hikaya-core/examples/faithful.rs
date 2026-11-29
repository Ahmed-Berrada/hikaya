//! Reads JSON lines `{"original": …, "cleaned": …}` on stdin and prints, for
//! each, `true` when the app would use the cleaned text and `false` when it
//! would paste the original, for `eval/cleanup/run.py --guard`.

use std::io::BufRead;

fn main() {
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else {
            std::process::exit(2)
        };
        let pair: serde_json::Value = match serde_json::from_str(&line) {
            Ok(value) => value,
            Err(_) => std::process::exit(2),
        };
        let text = |key: &str| pair[key].as_str().unwrap_or_default().to_string();
        println!(
            "{}",
            hikaya_core::faithful::is_faithful(&text("original"), &text("cleaned"))
        );
    }
}
