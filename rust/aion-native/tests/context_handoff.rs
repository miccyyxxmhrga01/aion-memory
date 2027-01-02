use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

use aion_core::{
    automatic,
    lens::{Filter, Index, Scope},
    Vault,
};
use serde_json::{json, Value};

// Start a fresh server for each operation so the only shared state is the vault.
fn call(root: &Path, assistant: &str, tool: &str, arguments: Value) -> Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_aion-native"))
        .arg("--mcp")
        .env("OBSIDIAN_VAULT_PATH", root)
        .env("AION_ASSISTANT", assistant)
        .env("LOCALAPPDATA", root)
        .env("USERPROFILE", root)
        .env("HOME", root)
        .current_dir(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    for request in [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{
            "protocolVersion":"2024-11-05","capabilities":{},
            "clientInfo":{"name":assistant,"version":"1"}
        }}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized","params":{}}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{
            "name":tool,"arguments":arguments
        }}),
    ] {
        writeln!(input, "{request}").unwrap();
    }
    drop(input);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{assistant} {tool}: {output:?}");
    let frames: Vec<Value> = serde_json::Deserializer::from_slice(&output.stdout)
        .into_iter()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(frames.len(), 2);
    assert_eq!(
        frames[0]["result"]["serverInfo"]["name"],
        "aion-memory-rust"
    );
    assert_eq!(frames[1]["id"], 2);
    let result = &frames[1]["result"];
    assert_ne!(result["isError"], true, "{assistant} {tool}: {result}");
    serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap()
}

// The consumer only gets the exported text. Ambiguous instructions fail this check.
fn handoff_field<'a>(pack: &'a str, label: &str) -> &'a str {
    let mut matches = pack.lines().filter_map(|line| line.strip_prefix(label));
    let field = matches.next().expect("missing handoff field").trim();
    assert!(matches.next().is_none(), "multiple values for {label}");
    field
}

#[test]
fn native_handoff_preserves_evidence_and_isolates_project_context() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::create_dir(root.join("Memories")).unwrap();
    fs::create_dir(root.join("Sessions")).unwrap();
    fs::write(root.join("Memory Index.md"), "# Shared memory\n").unwrap();
    let vault = Vault::detect(root.to_owned(), None).unwrap();
    automatic::set_enabled(&vault, true).unwrap();

    let capture = |assistant, memory| {
        let saved = call(root, assistant, "capture_memory", json!({"memory":memory}));
        assert_eq!(saved["status"], "created", "{saved}");
        let path = saved["path"].as_str().unwrap();
        assert_eq!(
            vault.read_memory(path).unwrap().assistant.as_deref(),
            Some(assistant)
        );
        path.to_owned()
    };
    let other = capture(
        "Claude",
        json!({
            "category":"decision","project":"Boreal","title":"Boreal print queue",
            "fact":"Use the satellite print queue for field maps."
        }),
    );
    let retired = capture(
        "Antigravity",
        json!({
            "category":"decision","project":"Atlas","title":"Retired print workflow",
            "fact":"Upload print jobs to the legacy service."
        }),
    );
    let path = root.join(&retired);
    let original = fs::read_to_string(&path).unwrap();
    let body = original.strip_prefix("---\n").unwrap();
    fs::write(path, format!("---\nstatus: superseded\n{body}")).unwrap();

    let current = capture(
        "Codex",
        json!({
            "category":"milestone","project":"Atlas","title":"Atlas print review",
            "fact":"The print prototype passed the first local test.",
            "decision":"Keep processing offline.","next_step":"Verify print margins.",
            "links":[other,retired],"outputs":{"checks":["Local fixture passed"]}
        }),
    );
    let assert_clean = |text: &str| {
        for forbidden in ["Boreal", "satellite", "Retired", "legacy service"] {
            assert!(
                !text.contains(forbidden),
                "unexpected {forbidden} in {text}"
            );
        }
    };
    for assistant in ["Codex", "Claude", "Antigravity", "ChatGPT", "Gemini"] {
        let search = |query: &str| {
            call(
                root,
                assistant,
                "search_memories",
                json!({"project":"Atlas","query":query}),
            )
        };
        let hits = search("print");
        assert_eq!(hits.as_array().unwrap().len(), 1, "{hits}");
        assert_eq!(hits[0]["path"], current);
        assert_clean(&hits.to_string());
        for term in ["Boreal", "Retired"] {
            assert_eq!(search(term), json!([]));
        }
        let answer = call(
            root,
            assistant,
            "ask_aion",
            json!({"query":"offline","project":"Atlas","mode":"keyword"}),
        );
        assert_clean(&answer.to_string());
        let citation = &answer["sources"][0];
        assert_eq!(citation["path"], current);
        let line = citation["line"].as_u64().unwrap() as usize;
        let note = call(
            root,
            assistant,
            "read_memory",
            json!({"path":hits[0]["path"]}),
        );
        assert_eq!(note["assistant"], "Codex");
        assert_eq!(note["project"], "Atlas");
        let source = note["markdown"]
            .as_str()
            .unwrap()
            .lines()
            .nth(line - 1)
            .unwrap();
        assert!(source.contains("Keep processing offline."));
        let content = note["content"].as_str().unwrap();
        // Opening the original document still shows its evidence links.
        assert!(content.contains("Boreal print queue"));
        assert!(content.contains("Retired print workflow"));
        assert_eq!(
            handoff_field(content, "**Next step**"),
            "Verify print margins."
        );
    }

    let index = Index::load(&vault);
    let preview = |project: &str| {
        index
            .preview(&Filter {
                scope: Scope::Project(project.into()),
                ..Filter::default()
            })
            .unwrap()
    };
    let pack = preview("Atlas");
    assert_clean(&pack);
    assert!(pack.contains(&current));
    assert_eq!(
        handoff_field(&pack, "**Next step**"),
        "Verify print margins."
    );
    assert_eq!(
        handoff_field(&pack, "**Decisions**"),
        "Keep processing offline."
    );
    let reverse = preview("Boreal");
    assert!(reverse.contains("satellite"));
    assert!(!reverse.contains("Atlas"));
}
