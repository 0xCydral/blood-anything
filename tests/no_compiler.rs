//! Without a Blood compiler nothing may look like a pass.

use std::process::Command;

fn run(blood: &str, args: &[&str]) -> (Option<i32>, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_blood-anything")).args(args).env("BLOOD", blood).output().unwrap();
    (out.status.code(), String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr))
}

#[test]
fn commands_that_need_a_compiler_stop_with_code_3() {
    // The second one exists and runs, but is no Blood compiler.
    for blood in ["/no/such/blood", env!("CARGO_BIN_EXE_blood-anything")] {
        for command in ["build", "gate", "doctor", "selftest"] {
            let (code, text) = run(blood, &["-C", "examples/isqrt", command]);
            assert_eq!(code, Some(3), "{command}: {text}");
            assert!(text.contains("nothing was checked") && !text.contains("PASS"), "{command}: {text}");
            let (code, json) = run(blood, &["-C", "examples/isqrt", command, "--json"]);
            assert_eq!(code, Some(3));
            assert!(json.contains("\"verdict\":\"no_compiler\"") && json.contains("\"schema\":1"), "{command}: {json}");
        }
    }
}

#[test]
fn mistyped_commands_are_refused() {
    for args in [&["gate", "--sed", "1"][..], &["diff", "--seed", "1"], &["fuzz", "--count"], &["gat"], &["init", "x"]] {
        assert_eq!(run("", args).0, Some(2), "{args:?}");
    }
}
