//! Pins the advertised catalog: exact tool names, resource URIs, and
//! resource-template URIs.
//!
//! Drives the server with raw JSON-RPC lines instead of an rmcp client, so
//! this file does not change when rmcp does. The handshake uses protocol
//! version `2024-11-05` to stand in for an older client.

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, DuplexStream, Lines, ReadHalf};

const TOOLS: &[&str] = &[
    "smctl_build",
    "smctl_flow_feature_finish",
    "smctl_flow_feature_start",
    "smctl_flow_hotfix_finish",
    "smctl_flow_hotfix_start",
    "smctl_flow_init",
    "smctl_flow_release_finish",
    "smctl_flow_release_start",
    "smctl_spec_archive",
    "smctl_spec_list",
    "smctl_spec_new",
    "smctl_spec_validate",
    "smctl_verify_discover",
    "smctl_verify_model",
    "smctl_verify_policy",
    "smctl_verify_proof",
    "smctl_verify_protocol",
    "smctl_workspace_add",
    "smctl_workspace_init",
    "smctl_workspace_remove",
    "smctl_workspace_status",
    "smctl_workspace_sync",
    "smctl_worktree_add",
    "smctl_worktree_list",
    "smctl_worktree_remove",
];

const RESOURCES: &[&str] = &[
    "smctl://flow/branches",
    "smctl://spec/list",
    "smctl://workspace/config",
    "smctl://workspace/status",
];

const TEMPLATES: &[&str] = &["smctl://spec/{name}/tasks"];

type Reader = Lines<BufReader<ReadHalf<DuplexStream>>>;

/// Read lines until the response to `id` arrives, then return its `result`.
async fn result_for(reader: &mut Reader, id: u64) -> anyhow::Result<Value> {
    let wait = async {
        while let Some(line) = reader.next_line().await? {
            let msg: Value = serde_json::from_str(&line)?;
            if msg["id"] == id {
                anyhow::ensure!(msg.get("error").is_none(), "request {id} failed: {msg}");
                return Ok(msg["result"].clone());
            }
        }
        anyhow::bail!("server closed before answering request {id}")
    };
    tokio::time::timeout(std::time::Duration::from_secs(10), wait).await?
}

/// Collect `field` from every entry of `list`, sorted.
fn sorted(list: &Value, field: &str) -> Vec<String> {
    let mut out: Vec<String> = list
        .as_array()
        .expect("catalog entry list is an array")
        .iter()
        .map(|e| e[field].as_str().expect("field is a string").to_string())
        .collect();
    out.sort();
    out
}

#[tokio::test]
async fn older_client_sees_the_exact_catalog() -> anyhow::Result<()> {
    let tmp = tempfile::tempdir()?;
    smctl_workspace::init_workspace(tmp.path(), "catalog-test")?;

    let (server_io, client_io) = tokio::io::duplex(64 * 1024);
    let server = smctl_mcp::SmctlServer::new(tmp.path().to_path_buf());
    let server_task = tokio::spawn(async move {
        let running = rmcp::ServiceExt::serve(server, server_io).await?;
        running.waiting().await?;
        anyhow::Ok(())
    });

    let (read, mut write) = tokio::io::split(client_io);
    let mut reader = BufReader::new(read).lines();

    let init = json!({
        "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": {
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": { "name": "catalog-test", "version": "0.0.0" }
        }
    });
    write.write_all(format!("{init}\n").as_bytes()).await?;
    let init = result_for(&mut reader, 1).await?;
    assert_eq!(init["serverInfo"]["name"], "smctl");
    assert_eq!(init["protocolVersion"], "2024-11-05");

    let ready = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
    write.write_all(format!("{ready}\n").as_bytes()).await?;

    for (id, method, list, field, expected) in [
        (2, "tools/list", "tools", "name", TOOLS),
        (3, "resources/list", "resources", "uri", RESOURCES),
        (
            4,
            "resources/templates/list",
            "resourceTemplates",
            "uriTemplate",
            TEMPLATES,
        ),
    ] {
        let request = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": {} });
        write.write_all(format!("{request}\n").as_bytes()).await?;
        let result = result_for(&mut reader, id).await?;
        assert_eq!(sorted(&result[list], field), expected, "{method} changed");
    }

    let call = json!({
        "jsonrpc": "2.0", "id": 5, "method": "tools/call",
        "params": { "name": "smctl_workspace_status", "arguments": {} }
    });
    write.write_all(format!("{call}\n").as_bytes()).await?;
    let result = result_for(&mut reader, 5).await?;
    assert_ne!(result["isError"], true, "tool call failed: {result}");
    assert_eq!(result["content"][0]["type"], "text");

    drop(write);
    drop(reader);
    server_task.abort();
    Ok(())
}
