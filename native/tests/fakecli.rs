//! Test double for claude, codex and agy. Tests copy it to those names on PATH.
//! It reads its script from FAKE_DIR/<name>.json and logs every call.
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::{env, fs, path::PathBuf, time::Duration};

fn main() {
    let args: Vec<String> = env::args().collect();
    let name = PathBuf::from(&args[0])
        .file_stem()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    if args.iter().any(|a| a == "--version") {
        println!("{name} 0.0-fake");
        return;
    }
    let dir = PathBuf::from(env::var_os("FAKE_DIR").expect("FAKE_DIR"));
    let mut prompt = String::new();
    std::io::stdin().read_to_string(&mut prompt).unwrap();
    let log = dir.join("calls.jsonl");
    let index = fs::read_to_string(&log)
        .unwrap_or_default()
        .lines()
        .filter(|l| serde_json::from_str::<Value>(l).unwrap()["host"] == name.as_str())
        .count();
    let call = json!({"host":name,"args":&args[1..],"prompt":prompt,"nested":env::var_os("LOCAL_RESUME_ACTIVE").is_some()});
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log)
        .unwrap();
    writeln!(file, "{call}").unwrap();

    let script: Value = fs::read_to_string(dir.join(format!("{name}.json")))
        .map(|t| serde_json::from_str(&t).unwrap())
        .unwrap_or_default();
    let step = &script[index];
    for (path, text) in step["writes"].as_object().into_iter().flatten() {
        fs::write(path, text.as_str().unwrap()).unwrap();
    }
    if step["stage"] == true {
        assert!(std::process::Command::new("git")
            .args(["add", "-A"])
            .status()
            .unwrap()
            .success());
    }
    let session = step["session"].as_str().unwrap_or("sess-1");
    if let Some(ms) = step["sleep"].as_u64() {
        std::thread::sleep(Duration::from_millis(ms));
        fs::write(dir.join("woke"), "").unwrap();
    }
    let reply = step["reply"].as_str().unwrap_or("All done.");
    let error = step["error"].as_str();
    let events = match name.as_str() {
        "claude" => vec![
            json!({"type":"system","subtype":"init","session_id":session}),
            json!({"type":"assistant","session_id":session,"message":{"content":[{"type":"text","text":reply}]}}),
            json!({"type":"result","subtype":"success","is_error":error.is_some(),"result":error.unwrap_or(reply),"session_id":session,"usage":{"input_tokens":10,"output_tokens":5}}),
        ],
        "codex" => vec![
            json!({"type":"thread.started","thread_id":session}),
            match error {
                Some(e) => json!({"type":"turn.failed","error":{"message":e}}),
                None => {
                    json!({"type":"item.completed","item":{"type":"agent_message","text":reply}})
                }
            },
            match error {
                Some(_) => json!({"type":"noise"}),
                None => {
                    json!({"type":"turn.completed","usage":{"input_tokens":20,"output_tokens":2}})
                }
            },
        ],
        _ => vec![
            json!({"event":"init","init":{"conversation_id":session}}),
            json!({"event":"step_update","step_update":{"step_index":0,"step_type":"agent_response","text_delta":reply}}),
            json!({"event":"result","result":{"conversation_id":session,"status":if error.is_some(){"ERROR"}else{"SUCCESS"},"error":error,"response":reply,"usage":{"total_tokens":7}}}),
        ],
    };
    for event in events {
        println!("{event}");
    }
    std::process::exit(step["code"].as_i64().unwrap_or(0) as i32);
}
