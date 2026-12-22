//! Offline accounts from the outside: by default offline mode lets `horizon-launcher play` and
//! the MCP server's play start with an offline name and no account that owns Minecraft: Java
//! Edition, and `account offline NAME` creates offline accounts without a Microsoft sign-in.
//! Turning offline mode off brings the owner gate back.
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const REFUSED: &str = "Sign in with a Microsoft account that owns Minecraft: Java Edition to play.";

/// Fresh homes with one installed (not prepared) version and an offline name from an older
/// launcher, as a player who played offline before the gate has. No `settings.json`: offline
/// mode is on by default.
fn home(name: &str) -> PathBuf {
    let root =
        std::env::temp_dir().join(format!("horizon-owner-gate-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let version = root.join("launcher/versions/v2026.10.27.01");
    std::fs::create_dir_all(&version).unwrap();
    std::fs::write(version.join(".installed"), "").unwrap();
    std::fs::write(
        root.join("launcher/accounts.json"),
        r#"{"accounts":[],"selected":null,"offline":["Builder_1"],"offline_selected":"Builder_1"}"#,
    )
    .unwrap();
    root
}

fn empty_home(name: &str) -> PathBuf {
    let root =
        std::env::temp_dir().join(format!("horizon-owner-gate-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let version = root.join("launcher/versions/v2026.10.27.01");
    std::fs::create_dir_all(&version).unwrap();
    std::fs::write(version.join(".installed"), "").unwrap();
    root
}

fn launcher(root: &Path, args: &[&str]) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_horizon-launcher"));
    cmd.args(args)
        .env("HORIZON_HOME", root.join("game"))
        .env("HORIZON_LAUNCHER_HOME", root.join("launcher"))
        .env("XDG_DATA_HOME", root.join("data"))
        .env("XDG_CONFIG_HOME", root.join("config"))
        .env("HORIZON_LAUNCHER_NO_SELF_UPDATE", "1")
        .env("HORIZON_NO_AUDIO", "1")
        .env("HORIZON_TELEMETRY_URL", "off")
        // Memory only: the test never reads the player's keychain.
        .env("HORIZON_NO_KEYCHAIN", "1")
        .env("HORIZON_MSA_CLIENT_ID", "test-client");
    cmd
}

fn text(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr)
}

#[test]
fn the_cli_plays_offline_without_an_owner() {
    let root = home("cli");
    let out = launcher(&root, &["play"]).output().unwrap();
    let said = text(&out);
    // No sign-in refusal: the owner gate is open. The only thing left to stop it is the
    // unprepared version, which the test never prepares.
    assert!(!said.contains(REFUSED), "{said}");
    assert!(said.contains("not prepared"), "{said}");
    // The offline name is still there.
    let accounts = std::fs::read_to_string(root.join("launcher/accounts.json")).unwrap();
    assert!(accounts.contains("Builder_1"), "{accounts}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn offline_mode_off_restores_the_owner_gate() {
    let root = home("gate");
    std::fs::write(
        root.join("launcher/settings.json"),
        r#"{"offline_mode":false}"#,
    )
    .unwrap();
    let out = launcher(&root, &["play"]).output().unwrap();
    let said = text(&out);
    assert!(!out.status.success(), "{said}");
    assert!(said.contains(REFUSED), "{said}");
    assert!(said.contains("horizon-launcher account sign-in"), "{said}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn prepare_download_explains_the_sign_in_requirement() {
    let root = home("prepare-download");
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../research-lock.json"),
        root.join("launcher/versions/v2026.10.27.01/research-lock.json"),
    )
    .unwrap();
    let out = launcher(
        &root,
        &["prepare", "--download", "--version", "v2026.10.27.01"],
    )
    .current_dir(&root)
    .env("HOME", &root)
    .env("HORIZON_LAUNCHER_TRASH", root.join("trash"))
    .env("HORIZON_LAUNCHER_CLIPBOARD", root.join("clipboard"))
    .env("HORIZON_LAUNCHER_DESKTOP", root.join("desktop"))
    .output()
    .unwrap();
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
    assert!(out.stdout.is_empty(), "{}", text(&out));
    assert_eq!(
        String::from_utf8_lossy(&out.stderr).trim(),
        "error: Sign in with a Microsoft account that owns Minecraft: Java Edition to download 26.4.1 from Mojang."
    );
    assert!(!root.join("launcher/minecraft").exists());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_mcp_server_plays_offline_without_an_owner() {
    let root = home("mcp");
    let mut child = launcher(&root, &["mcp"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let requests = [
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"play","arguments":{}}}"#,
    ];
    let mut stdin = child.stdin.take().unwrap();
    for r in requests {
        writeln!(stdin, "{r}").unwrap();
    }
    drop(stdin);
    let out = child.wait_with_output().unwrap();
    let reply = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|l| serde_json::from_str::<serde_json::Value>(l).unwrap())
        .find(|v| v["id"] == 2)
        .expect("a reply to play");
    assert_eq!(reply["result"]["isError"], true, "{reply}");
    let said = reply["result"]["content"][0]["text"].as_str().unwrap();
    assert!(!said.contains(REFUSED), "{said}");
    assert!(said.contains("not prepared"), "{said}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn offline_accounts_are_created_from_the_cli_and_play_without_sign_in() {
    let root = empty_home("create");
    // No Microsoft account at all: creating an offline name succeeds and selects it.
    let out = launcher(&root, &["account", "offline", "Builder_7"])
        .output()
        .unwrap();
    let said = text(&out);
    assert!(out.status.success(), "{said}");
    assert!(said.contains("Builder_7"), "{said}");
    let accounts = std::fs::read_to_string(root.join("launcher/accounts.json")).unwrap();
    assert!(accounts.contains("\"Builder_7\""), "{accounts}");
    assert!(
        accounts.contains("\"offline_selected\": \"Builder_7\""),
        "{accounts}"
    );
    // The list shows it as an offline account, and `play` passes the gate with it.
    let list = launcher(&root, &["account", "list", "--json"])
        .output()
        .unwrap();
    assert!(list.status.success(), "{}", text(&list));
    let listed: serde_json::Value = serde_json::from_slice(&list.stdout).unwrap();
    assert_eq!(listed["offline"][0]["name"], "Builder_7");
    assert_eq!(listed["offline"][0]["selected"], true);
    assert_eq!(listed["offline_mode"], true);
    let play = launcher(&root, &["play"]).output().unwrap();
    let said = text(&play);
    assert!(!said.contains(REFUSED), "{said}");
    assert!(said.contains("not prepared"), "{said}");
    // A second name is kept beside the first and can be selected by name; a third is refused
    // when it isn't a valid offline name and nothing is saved.
    let out = launcher(&root, &["account", "offline", "Second_2"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", text(&out));
    let accounts = std::fs::read_to_string(root.join("launcher/accounts.json")).unwrap();
    assert!(
        accounts.contains("Builder_7") && accounts.contains("Second_2"),
        "{accounts}"
    );
    let out = launcher(&root, &["account", "offline", "no spaces"])
        .output()
        .unwrap();
    assert!(!out.status.success(), "{}", text(&out));
    let out = launcher(&root, &["account", "select", "Builder_7"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", text(&out));
    let list = launcher(&root, &["account", "list", "--json"])
        .output()
        .unwrap();
    let listed: serde_json::Value = serde_json::from_slice(&list.stdout).unwrap();
    assert_eq!(listed["offline"][0]["selected"], true);
    assert_eq!(listed["offline"][1]["selected"], false);
    // Forgetting removes it; the other name stays.
    let out = launcher(&root, &["account", "forget-offline", "Second_2"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", text(&out));
    let list = launcher(&root, &["account", "list", "--json"])
        .output()
        .unwrap();
    let listed: serde_json::Value = serde_json::from_slice(&list.stdout).unwrap();
    assert_eq!(listed["offline"].as_array().unwrap().len(), 1);
    assert_eq!(listed["offline"][0]["name"], "Builder_7");
    // `play --account NAME` accepts an offline name too.
    let play = launcher(&root, &["play", "--account", "Builder_7"])
        .output()
        .unwrap();
    let said = text(&play);
    assert!(!said.contains(REFUSED), "{said}");
    assert!(said.contains("not prepared"), "{said}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_offline_mode_setting_round_trips() {
    let root = empty_home("settings");
    let out = launcher(&root, &["settings", "--json"]).output().unwrap();
    assert!(out.status.success(), "{}", text(&out));
    let settings: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(settings["offline_mode"], true);
    let out = launcher(&root, &["settings", "offline-mode", "off"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", text(&out));
    let out = launcher(&root, &["settings", "--json"]).output().unwrap();
    let settings: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(settings["offline_mode"], false);
    let out = launcher(&root, &["settings", "offline-mode", "on"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", text(&out));
    let out = launcher(&root, &["settings", "--json"]).output().unwrap();
    let settings: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(settings["offline_mode"], true);
    let _ = std::fs::remove_dir_all(&root);
}
