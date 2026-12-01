use crate::{
    server::{IndexData, PathItem, PathType, MAX_SUBPATHS_COUNT},
    utils::encode_uri,
};

use anyhow::Result;
use chrono::{DateTime, Utc};
use xml::escape::escape_str_pcdata;

pub fn detect_noscript(user_agent: &str) -> bool {
    [
        "lynx/", "w3m/", "links ", "elinks/", "curl/", "wget/", "httpie/", "aria2/",
    ]
    .iter()
    .any(|v| user_agent.starts_with(v))
}

pub fn generate_noscript_html(data: &IndexData) -> Result<String> {
    let mut html = String::new();

    let site_name = data
        .site_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Dufs");
    let title = if data.href == "/" {
        escape_str_pcdata(site_name).to_string()
    } else {
        format!(
            "{} - {}",
            escape_str_pcdata(site_name),
            escape_str_pcdata(&data.href)
        )
    };

    html.push_str("<!doctype html>\n<html lang=\"zh-CN\">\n");
    html.push_str("<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
    html.push_str(&format!("<title>{title}</title>\n"));
    html.push_str(
        r#"<style>
  * { box-sizing: border-box; }
  body { margin: 0; color: #202b3c; background: #f5f7fb; font: 14px/1.6 "Segoe UI", "PingFang SC", "Microsoft YaHei", sans-serif; }
  main { max-width: 1100px; margin: 32px auto; padding: 0 24px; }
  h1 { margin: 0 0 20px; font-size: 26px; overflow-wrap: anywhere; }
  table { width: 100%; border-collapse: collapse; border: 1px solid #e1e7f0; border-radius: 12px; background: #fff; }
  td, th { padding: 12px 16px; border-bottom: 1px solid #edf1f6; text-align: left; }
  th { color: #5f6f84; background: #f8fafc; font-size: 12px; font-weight: 500; }
  td:nth-child(3), th:nth-child(3) { text-align: right; white-space: nowrap; }
  td:nth-child(2) { color: #5f6f84; font-variant-numeric: tabular-nums; }
  a { color: #2759cc; text-decoration: none; overflow-wrap: anywhere; }
  a:hover { text-decoration: underline; }
  .empty { padding: 40px 20px; color: #5f6f84; text-align: center; background: #fff; }
  @media (max-width: 600px) {
    main { margin: 20px auto; padding: 0 14px; }
    h1 { font-size: 22px; }
    thead { display: none; }
    table, tbody { display: block; }
    tr { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 3px 12px; padding: 13px 14px; border-bottom: 1px solid #edf1f6; }
    td { display: block; padding: 0; border: 0; }
    td:first-child { grid-column: 1 / -1; font-weight: 550; }
    td:nth-child(2) { grid-column: 1; font-size: 12px; }
    td:nth-child(3) { grid-column: 2; grid-row: 2; font-size: 12px; }
  }
</style>
"#,
    );
    html.push_str("</head>\n<body>\n<main>\n");
    html.push_str(&format!("<h1>{title}</h1>\n"));
    html.push_str("<table>\n<thead><tr><th>名称</th><th>修改时间（UTC）</th><th>大小</th></tr></thead>\n  <tbody>\n");
    html.push_str(&format!("    {}\n", render_parent()));

    for path in &data.paths {
        html.push_str(&format!("    {}\n", render_path_item(path)));
    }

    html.push_str("  </tbody>\n</table>\n");
    if data.paths.is_empty() {
        let note = if data.dir_exists {
            "空文件夹"
        } else {
            "目录不存在或已被删除，请返回上级目录"
        };
        html.push_str(&format!("<p class=\"empty\">{note}</p>\n"));
    }
    html.push_str("</main>\n</body>\n</html>\n");

    Ok(html)
}

fn render_parent() -> String {
    let value = "../";
    format!("<tr><td><a href=\"{value}?noscript\">{value}</a></td><td></td><td></td></tr>")
}

fn render_path_item(path: &PathItem) -> String {
    let mut href = encode_uri(&path.name);
    let mut name = escape_str_pcdata(&path.name).to_string();
    if path.path_type.is_dir() {
        href.push_str("/?noscript");
        name.push('/');
    };
    let mtime = format_mtime(path.mtime).unwrap_or_default();
    let size = format_size(path.size, path.path_type);

    format!("<tr><td><a href=\"{href}\">{name}</a></td><td>{mtime}</td><td>{size}</td></tr>")
}

fn format_mtime(mtime: u64) -> Option<String> {
    let datetime = DateTime::<Utc>::from_timestamp_millis(mtime as _)?;
    Some(datetime.format("%Y-%m-%d %H:%M UTC").to_string())
}

fn format_size(size: u64, path_type: PathType) -> String {
    if path_type.is_dir() {
        let unit = "项";
        let num = match size >= MAX_SUBPATHS_COUNT {
            true => format!(">{}", MAX_SUBPATHS_COUNT - 1),
            false => size.to_string(),
        };
        format!("{num} {unit}")
    } else {
        if size == 0 {
            return "0 B".to_string();
        }
        const UNITS: [&str; 7] = ["B", "KB", "MB", "GB", "TB", "PB", "EB"];
        let i = ((size as f64).log2() / 10.0).floor() as usize;
        let i = i.min(UNITS.len() - 1);
        let size = size as f64 / 1024.0f64.powi(i as i32);
        format!("{:.2} {}", size, UNITS[i])
    }
}
