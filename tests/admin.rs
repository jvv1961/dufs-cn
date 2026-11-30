mod fixtures;

use assert_fs::fixture::TempDir;
use fixtures::{port, tmpdir, wait_for_port, Error, Port};
use reqwest::blocking::{Client, Response};
use rstest::rstest;
use std::process::{Child, Command, Stdio};

const ADMIN_HASH: &str = "$6$gQxZwKyWn/ZmWEA2$4uV7KKMnSUnET2BtWTj/9T5.Jq3h/MdkOlnIl5hdlTxDZ4MZKmJ.kl6C.NL9xnNPqC4lVHC1vuI0E5cLpTJX81";

fn spawn_server(root: &std::path::Path, port: &Port) -> Result<Child, Error> {
    let child = Command::new(assert_cmd::cargo::cargo_bin!())
        .arg(root)
        .arg("-p")
        .arg(port.to_string())
        .arg("--config")
        .arg(root.join("config.yaml"))
        .arg("--allow-all")
        .stdout(Stdio::null())
        .spawn()?;
    wait_for_port(port);
    Ok(child)
}

fn login(client: &Client, base: &str, username: &str, password: &str) -> Result<Response, Error> {
    Ok(client
        .post(format!("{base}__dufs_login__"))
        .header("content-type", "application/x-www-form-urlencoded")
        .body(format!("username={username}&password={password}"))
        .send()?)
}

fn cookie(response: &Response) -> Result<String, Error> {
    Ok(response
        .headers()
        .get("set-cookie")
        .ok_or("missing session cookie")?
        .to_str()?
        .split(';')
        .next()
        .unwrap()
        .to_string())
}

#[rstest]
fn admin_user_lifecycle(tmpdir: TempDir, port: Port) -> Result<(), Error> {
    let config = format!(
        "port: 5000\nallow-upload: true\nallow-delete: true\nallow-search: true\nallow-archive: true\nauth:\n  - 'admin:{ADMIN_HASH}@/:rw,/readonly.txt:ro,/只读目录:ro'\n  - '@/:ro'\n"
    );
    std::fs::write(tmpdir.join("config.yaml"), config)?;
    let base = format!("http://localhost:{}/", port);
    let client = Client::new();
    let mut child = spawn_server(tmpdir.path(), &port)?;

    let resp = client.get(format!("{base}__dufs_admin__/users")).send()?;
    assert_eq!(resp.status(), 401);

    let resp = login(&client, &base, "admin", "pass")?;
    assert_eq!(resp.status(), 200);
    let admin_cookie = cookie(&resp)?;

    let resp = client
        .get(format!("{base}__dufs_admin__"))
        .header("cookie", &admin_cookie)
        .send()?;
    assert_eq!(resp.status(), 200);
    assert!(resp.text()?.contains("用户管理"));

    let resp = client
        .post(format!("{base}__dufs_admin__/users"))
        .header("cookie", &admin_cookie)
        .header("content-type", "application/json")
        .body(r#"{"username":"ops","password":"initial-password"}"#)
        .send()?;
    assert_eq!(resp.status(), 201);

    std::fs::write(tmpdir.join("readonly.txt"), "keep")?;
    let config = std::fs::read_to_string(tmpdir.join("config.yaml"))?;
    assert!(config.contains("/readonly.txt:ro"));
    assert!(config.contains("/只读目录:ro"));
    assert!(config.contains("'@/:ro'"));
    let resp = client
        .put(format!("{base}readonly.txt"))
        .header("cookie", &admin_cookie)
        .body("must not replace readonly content")
        .send()?;
    assert_eq!(resp.status(), 403);
    assert_eq!(
        std::fs::read_to_string(tmpdir.join("readonly.txt"))?,
        "keep"
    );

    let resp = login(&client, &base, "ops", "initial-password")?;
    assert_eq!(resp.status(), 200);

    let resp = client
        .put(format!("{base}__dufs_admin__/users/ops"))
        .header("cookie", &admin_cookie)
        .header("content-type", "application/json")
        .body(r#"{"password":"changed-password"}"#)
        .send()?;
    assert_eq!(resp.status(), 200);
    assert_eq!(
        login(&client, &base, "ops", "initial-password")?.status(),
        401
    );
    assert_eq!(
        login(&client, &base, "ops", "changed-password")?.status(),
        200
    );

    let persisted = std::fs::read_to_string(tmpdir.join("config.yaml"))?;
    assert!(persisted.contains("ops:$6$"));
    assert!(!persisted.contains("initial-password"));
    assert!(!persisted.contains("changed-password"));

    child.kill()?;
    child.wait()?;
    child = spawn_server(tmpdir.path(), &port)?;
    assert_eq!(
        login(&client, &base, "ops", "changed-password")?.status(),
        200
    );

    let resp = client
        .delete(format!("{base}__dufs_admin__/users/admin"))
        .header("cookie", &admin_cookie)
        .send()?;
    assert_eq!(resp.status(), 400);

    let resp = client
        .delete(format!("{base}__dufs_admin__/users/ops"))
        .header("cookie", &admin_cookie)
        .send()?;
    assert_eq!(resp.status(), 200);
    assert_eq!(
        login(&client, &base, "ops", "changed-password")?.status(),
        401
    );

    let resp = client
        .get(format!("{base}__dufs_admin__/users"))
        .header("cookie", &admin_cookie)
        .send()?;
    assert_eq!(resp.status(), 200);
    let users = resp.text()?;
    assert!(users.contains("admin"));
    assert!(!users.contains("ops"));

    child.kill()?;
    child.wait()?;
    Ok(())
}
