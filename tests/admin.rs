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
        .body(r#"{"username":"ops","password":"initial-password","role":"admin"}"#)
        .send()?;
    assert_eq!(resp.status(), 201);

    // 角色与匿名配置会随用户列表一起返回
    let resp = client
        .get(format!("{base}__dufs_admin__/users"))
        .header("cookie", &admin_cookie)
        .send()?;
    let body: serde_json::Value = serde_json::from_str(&resp.text()?)?;
    assert_eq!(body["anonymous"]["enabled"], true);
    assert_eq!(body["anonymous"]["perm"], "ro");
    let ops = body["users"]
        .as_array()
        .unwrap()
        .iter()
        .find(|u| u["username"] == "ops")
        .unwrap()
        .clone();
    assert_eq!(ops["role"], "admin");

    // 新建普通用户：只读、无权访问用户管理
    let resp = client
        .post(format!("{base}__dufs_admin__/users"))
        .header("cookie", &admin_cookie)
        .header("content-type", "application/json")
        .body(r#"{"username":"viewer","password":"viewer-password","role":"user"}"#)
        .send()?;
    assert_eq!(resp.status(), 201);
    let resp = login(&client, &base, "viewer", "viewer-password")?;
    let viewer_cookie = cookie(&resp)?;
    let resp = client
        .get(format!("{base}__dufs_admin__/users"))
        .header("cookie", &viewer_cookie)
        .send()?;
    assert_eq!(resp.status(), 403);
    let no_redirect = Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()?;
    let resp = no_redirect
        .get(format!("{base}__dufs_admin__"))
        .header("cookie", &viewer_cookie)
        .send()?;
    assert_eq!(resp.status(), 303);

    // 普通用户可下载、可上传新建文件
    let resp = client
        .get(format!("{base}config.yaml"))
        .header("cookie", &viewer_cookie)
        .send()?;
    assert_eq!(resp.status(), 200);
    let resp = client
        .put(format!("{base}viewer.txt"))
        .header("cookie", &viewer_cookie)
        .body("mine")
        .send()?;
    assert_eq!(resp.status(), 201);

    // 普通用户可删除/覆盖自己上传的内容
    let resp = client
        .put(format!("{base}viewer.txt"))
        .header("cookie", &viewer_cookie)
        .body("mine2")
        .send()?;
    assert_eq!(resp.status(), 201);

    // 管理员上传的文件不属于普通用户：覆盖与删除均被拒绝
    let resp = client
        .put(format!("{base}admin-owned.txt"))
        .header("cookie", &admin_cookie)
        .body("admin file")
        .send()?;
    assert_eq!(resp.status(), 201);
    let resp = client
        .put(format!("{base}admin-owned.txt"))
        .header("cookie", &viewer_cookie)
        .body("hijack")
        .send()?;
    assert_eq!(resp.status(), 403);
    let resp = client
        .delete(format!("{base}admin-owned.txt"))
        .header("cookie", &viewer_cookie)
        .send()?;
    assert_eq!(resp.status(), 403);

    // 删除自己的文件成功
    let resp = client
        .delete(format!("{base}viewer.txt"))
        .header("cookie", &viewer_cookie)
        .send()?;
    assert_eq!(resp.status(), 204);

    // 调整角色：viewer 提升为管理员后可访问用户管理
    let resp = client
        .put(format!("{base}__dufs_admin__/users/viewer"))
        .header("cookie", &admin_cookie)
        .header("content-type", "application/json")
        .body(r#"{"role":"admin"}"#)
        .send()?;
    assert_eq!(resp.status(), 200);
    let resp = client
        .get(format!("{base}__dufs_admin__/users"))
        .header("cookie", &viewer_cookie)
        .send()?;
    assert_eq!(resp.status(), 200);

    // 降级回普通用户；不允许降级当前登录账号
    let resp = client
        .put(format!("{base}__dufs_admin__/users/admin"))
        .header("cookie", &admin_cookie)
        .header("content-type", "application/json")
        .body(r#"{"role":"user"}"#)
        .send()?;
    assert_eq!(resp.status(), 400);
    let resp = client
        .put(format!("{base}__dufs_admin__/users/viewer"))
        .header("cookie", &admin_cookie)
        .header("content-type", "application/json")
        .body(r#"{"role":"user"}"#)
        .send()?;
    assert_eq!(resp.status(), 200);
    let resp = client
        .delete(format!("{base}__dufs_admin__/users/viewer"))
        .header("cookie", &admin_cookie)
        .send()?;
    assert_eq!(resp.status(), 200);

    // 匿名访问：先关闭，再开启为只读
    let resp = client
        .put(format!("{base}__dufs_admin__/users/anonymous"))
        .header("cookie", &admin_cookie)
        .header("content-type", "application/json")
        .body(r#"{"enabled":false}"#)
        .send()?;
    assert_eq!(resp.status(), 200);
    let resp = client.get(format!("{base}")).send()?;
    assert_eq!(resp.status(), 401);
    let resp = client
        .put(format!("{base}__dufs_admin__/users/anonymous"))
        .header("cookie", &admin_cookie)
        .header("content-type", "application/json")
        .body(r#"{"enabled":true,"perm":"ro"}"#)
        .send()?;
    assert_eq!(resp.status(), 200);
    let resp = client.get(format!("{base}config.yaml")).send()?;
    assert_eq!(resp.status(), 200);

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
