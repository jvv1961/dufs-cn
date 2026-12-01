#![allow(clippy::too_many_arguments)]

use crate::auth::{www_authenticate, AccessControl, AccessPaths, AccessPerm, EntryAccess};
use crate::error::DufsErrorCode;
use crate::http_utils::{body_full, IncomingStream, LengthLimitedStream};
use crate::noscript::{detect_noscript, generate_noscript_html};
use crate::user_manager::UserManager;
use crate::utils::{
    decode_uri, encode_uri, get_file_name, glob, join_within, parse_range, try_get_file_name,
    unix_now,
};
use crate::Args;

use anyhow::{anyhow, Result};
use async_deflate_zip::{CompressionLevel, EntryOptions, ZipWriter};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use bytes::Bytes;
use chrono::{LocalResult, TimeZone, Utc};
use futures_util::{pin_mut, TryStreamExt};
use headers::{
    AcceptRanges, AccessControlAllowCredentials, AccessControlAllowOrigin, CacheControl,
    ContentLength, ContentType, ETag, HeaderMap, HeaderMapExt, IfMatch, IfModifiedSince,
    IfNoneMatch, IfRange, IfUnmodifiedSince, LastModified, Range,
};
use http_body_util::{combinators::BoxBody, BodyExt, Limited, StreamBody};
use hyper::body::Frame;
use hyper::{
    body::Incoming,
    header::{
        HeaderValue, AUTHORIZATION, CONNECTION, CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_RANGE,
        CONTENT_TYPE, COOKIE, LOCATION, RANGE, SET_COOKIE,
    },
    Method, StatusCode, Uri,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::borrow::Cow;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::fs::Metadata;
use std::io::SeekFrom;
use std::net::SocketAddr;
use std::path::{Component, Path, PathBuf, MAIN_SEPARATOR};
use std::sync::atomic::{self, AtomicBool};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::SystemTime;
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWrite};
use tokio::sync::{Mutex, RwLock};
use tokio::{fs, io};

use tokio_util::io::{ReaderStream, StreamReader};
use uuid::Uuid;
use walkdir::{DirEntry, WalkDir};
use xml::escape::escape_str_pcdata;

pub type Request = hyper::Request<Incoming>;
pub type Response = hyper::Response<BoxBody<Bytes, anyhow::Error>>;

const INDEX_HTML: &str = include_str!("../assets/index.html");
const INDEX_CSS: &str = include_str!("../assets/index.css");
const INDEX_JS: &str = include_str!("../assets/index.js");
const LOGIN_HTML: &str = include_str!("../assets/login.html");
const ADMIN_HTML: &str = include_str!("../assets/admin.html");
const FAVICON_ICO: &[u8] = include_bytes!("../assets/favicon.ico");
const LOGO_PNG: &[u8] = include_bytes!("../assets/logo.png");

// Static assets are served as immutable. Include their content in the URL so a
// deployment never leaves browsers running the previous UI from cache.
const fn fingerprint_part(mut hash: u64, bytes: &[u8]) -> u64 {
    let mut index = 0;
    while index < bytes.len() {
        hash ^= bytes[index] as u64;
        hash = hash.wrapping_mul(0x100000001b3);
        index += 1;
    }
    hash
}

const fn assets_fingerprint() -> u64 {
    let mut hash = 0xcbf29ce484222325;
    hash = fingerprint_part(hash, INDEX_HTML.as_bytes());
    hash = fingerprint_part(hash, INDEX_CSS.as_bytes());
    hash = fingerprint_part(hash, INDEX_JS.as_bytes());
    hash = fingerprint_part(hash, LOGIN_HTML.as_bytes());
    fingerprint_part(hash, ADMIN_HTML.as_bytes())
}

const ASSETS_FINGERPRINT: u64 = assets_fingerprint();
const INDEX_NAME: &str = "index.html";
const BUF_SIZE: usize = 65536;
const EDITABLE_TEXT_MAX_SIZE: u64 = 4194304; // 4M
const RESUMABLE_UPLOAD_MIN_SIZE: u64 = 20971520; // 20M
const HEALTH_CHECK_PATH: &str = "__dufs__/health";
const LOGIN_PATH: &str = "__dufs_login__";
const SITE_LOGO_PATH: &str = "__dufs_site_logo__";
const ADMIN_PATH: &str = "__dufs_admin__";
const ADMIN_USERS_PATH: &str = "__dufs_admin__/users";
const SESSION_COOKIE: &str = "dufs_session";
const LOGIN_BODY_LIMIT: usize = 16 * 1024;
const LOGIN_FAILURE_LIMIT: u32 = 5;
const LOGIN_FAILURE_WINDOW: u64 = 60;
pub const MAX_SUBPATHS_COUNT: u64 = 1000;

pub struct Server {
    args: Args,
    assets_prefix: String,
    html: Cow<'static, str>,
    single_file_req_paths: Vec<String>,
    running: Arc<AtomicBool>,
    login_attempts: StdMutex<HashMap<String, (u32, u64)>>,
    auth: RwLock<AccessControl>,
    user_manager: Option<UserManager>,
    role_store: Option<crate::ownership::RoleStore>,
    owner_store: Option<crate::ownership::OwnerStore>,
    user_mutation_lock: Mutex<()>,
}

impl Server {
    pub fn init(args: Args, running: Arc<AtomicBool>) -> Result<Self> {
        let assets_prefix = format!(
            "__dufs_v{}_{:016x}__/",
            env!("CARGO_PKG_VERSION"),
            ASSETS_FINGERPRINT
        );
        let single_file_req_paths = if args.path_is_file {
            vec![
                args.uri_prefix.to_string(),
                args.uri_prefix
                    .strip_suffix('/')
                    .unwrap_or(&args.uri_prefix)
                    .to_string(),
                encode_uri(&format!(
                    "{}{}",
                    args.uri_prefix,
                    get_file_name(&args.serve_path)
                )),
            ]
        } else {
            vec![]
        };
        let html = match args.assets.as_ref() {
            Some(path) => Cow::Owned(std::fs::read_to_string(path.join("index.html"))?),
            None => Cow::Borrowed(INDEX_HTML),
        };
        let user_manager = UserManager::new(&args);
        let (role_store, owner_store) = match args.config_path.as_ref().and_then(|p| p.parent()) {
            Some(dir) => {
                let roles = crate::ownership::RoleStore::new(dir.join("dufs-roles.json"))
                    .map_err(|err| log::warn!("无法加载角色配置: {err}"))
                    .ok();
                let owners = crate::ownership::OwnerStore::new(dir.join("dufs-owners.json"))
                    .map_err(|err| log::warn!("无法加载所有者配置: {err}"))
                    .ok();
                (roles, owners)
            }
            None => (None, None),
        };
        let auth = RwLock::new({
            let mut auth = args.auth.clone();
            // Share links are anonymous and permanent, so their signing key
            // must survive restarts: persist a random key next to the YAML
            // config, or derive a stable one from the CLI credentials.
            match args.config_path.as_ref().and_then(|p| p.parent()) {
                Some(dir) => match load_or_create_share_secret(&dir.join("dufs-share.key")) {
                    Ok(secret) => auth.set_share_secret(secret),
                    Err(err) => log::warn!("无法加载分享链接签名密钥，本次运行期间的链接重启后失效: {err}"),
                },
                None => {
                    let mut hasher = Sha256::new();
                    hasher.update(b"dufs-anon-share-key");
                    let mut records = auth.user_records();
                    records.sort();
                    for (user, pass) in records {
                        hasher.update(format!("{user}:{pass}").as_bytes());
                    }
                    auth.set_share_secret(hasher.finalize().into());
                }
            }
            auth
        });
        Ok(Self {
            args,
            running,
            single_file_req_paths,
            assets_prefix,
            html,
            login_attempts: StdMutex::new(HashMap::new()),
            auth,
            user_manager,
            role_store,
            owner_store,
            user_mutation_lock: Mutex::new(()),
        })
    }

    pub async fn call(
        self: Arc<Self>,
        req: Request,
        addr: Option<SocketAddr>,
    ) -> Result<Response, hyper::Error> {
        let uri = req.uri().clone();
        let assets_prefix = &self.assets_prefix;
        let enable_cors = self.args.enable_cors;
        let mut http_log_data = self.args.http_logger.data(&req);
        if let Some(addr) = addr {
            http_log_data.insert("remote_addr".to_string(), addr.ip().to_string());
        }

        let mut res = match self.clone().handle(req, addr).await {
            Ok(res) => {
                http_log_data.insert("status".to_string(), res.status().as_u16().to_string());
                if !uri.path().starts_with(assets_prefix) {
                    self.args.http_logger.log(&http_log_data, None);
                }
                res
            }
            Err(err) => {
                let mut res = Response::default();
                let status = StatusCode::INTERNAL_SERVER_ERROR;
                *res.status_mut() = status;
                http_log_data.insert("status".to_string(), status.as_u16().to_string());
                self.args
                    .http_logger
                    .log(&http_log_data, Some(err.to_string()));
                res
            }
        };

        if enable_cors {
            add_cors(&mut res);
        }
        Ok(res)
    }

    pub async fn handle(
        self: Arc<Self>,
        req: Request,
        addr: Option<SocketAddr>,
    ) -> Result<Response> {
        let mut res = Response::default();

        let req_path = req.uri().path();
        let headers = req.headers();
        let method = req.method().clone();

        let relative_path = match self.resolve_path(req_path) {
            Some(v) => v,
            None => {
                DufsErrorCode::InvalidPath.respond(&mut res);
                return Ok(res);
            }
        };

        if (method == Method::GET || method == Method::HEAD)
            && self
                .handle_internal(&relative_path, method == Method::HEAD, headers, &mut res)
                .await?
        {
            return Ok(res);
        }

        if relative_path == LOGIN_PATH && method == Method::POST {
            self.handle_login(req, addr, &mut res).await?;
            return Ok(res);
        }

        let user_agent = headers
            .get("user-agent")
            .and_then(|v| v.to_str().ok())
            .map(|v| v.to_lowercase())
            .unwrap_or_default();

        let is_microsoft_webdav = user_agent.starts_with("microsoft-webdav-miniredir/");

        if is_microsoft_webdav {
            // microsoft webdav requires this.
            res.headers_mut()
                .insert(CONNECTION, HeaderValue::from_static("close"));
        }

        let authorization = headers.get(AUTHORIZATION);
        let request_target = req.uri().to_string();

        let query = req.uri().query().unwrap_or_default();
        let mut query_params: HashMap<String, String> = form_urlencoded::parse(query.as_bytes())
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();

        let (mut user, mut access_paths, via_token, stale) = self
            .auth
            .read()
            .await
            .guard(
                &relative_path,
                &method,
                &request_target,
                authorization,
                query_params.get("token"),
                is_microsoft_webdav,
                &self.args.serve_path,
            )
            .await;

        // Explicit Authorization headers keep their original WebDAV semantics.
        // Otherwise a valid browser cookie upgrades anonymous read access.
        if authorization.is_none() {
            if let Some(token) = self.session_token(headers) {
                if let Some((session_user, session_access)) = self
                    .auth
                    .read()
                    .await
                    .guard_session(token, &relative_path, &method, &self.args.serve_path)
                    .await
                {
                    user = Some(session_user);
                    access_paths = session_access;
                }
            }
        }

        let (user, access_paths) = match (user, access_paths) {
            (None, None) => {
                self.auth_reject(&mut res, stale).await?;
                // Browser requests must receive an actionable 401 instead of a
                // native authentication challenge. Explicit Authorization
                // headers retain their original WebDAV behaviour.
                let is_browser_check = method.as_str() == "CHECKAUTH"
                    && headers
                        .get("x-requested-with")
                        .and_then(|value| value.to_str().ok())
                        .is_some_and(|value| value.eq_ignore_ascii_case("XMLHttpRequest"));
                if authorization.is_none()
                    && (is_browser_check || self.session_token(headers).is_some())
                {
                    res.headers_mut().remove(hyper::header::WWW_AUTHENTICATE);
                }
                return Ok(res);
            }
            (Some(_), None) => {
                DufsErrorCode::Forbidden.respond(&mut res);
                return Ok(res);
            }
            (x, Some(y)) => (x, y),
        };

        // 普通用户可上传/新建，但删除、移动、覆盖仅限自己的内容；分享令牌
        // 不代表登录会话，不享有任何所有权。
        let session_admin = match user.as_deref() {
            Some(name) if !via_token => self.is_admin_user(name).await,
            _ => false,
        };

        if detect_noscript(&user_agent) {
            query_params.insert("noscript".to_string(), String::new());
        }

        if method.as_str() == "CHECKAUTH" {
            match user.clone() {
                Some(user) => {
                    *res.body_mut() = body_full(user);
                }
                None => {
                    if has_query_flag(&query_params, "login") || !access_paths.perm().readwrite() {
                        self.auth_reject(&mut res, false).await?
                    } else {
                        *res.body_mut() = body_full("");
                    }
                }
            }
            let is_browser_check = headers
                .get("x-requested-with")
                .and_then(|value| value.to_str().ok())
                .is_some_and(|value| value.eq_ignore_ascii_case("XMLHttpRequest"));
            if authorization.is_none() && is_browser_check {
                res.headers_mut().remove(hyper::header::WWW_AUTHENTICATE);
            }
            return Ok(res);
        } else if method.as_str() == "LOGOUT" {
            self.auth_reject(&mut res, false).await?;
            return Ok(res);
        }

        let head_only = method == Method::HEAD || method == Method::OPTIONS;

        if relative_path == ADMIN_PATH && (method == Method::GET || method == Method::HEAD) {
            let is_admin = match user.as_deref() {
                Some(name) if !via_token => self.is_admin_user(name).await,
                _ => false,
            };
            if user.is_none() || via_token {
                let next = urlencoding::encode(&request_target);
                let location = format!("{}{}?next={next}", self.args.uri_prefix, LOGIN_PATH);
                *res.status_mut() = StatusCode::SEE_OTHER;
                res.headers_mut()
                    .insert(LOCATION, HeaderValue::from_str(&location)?);
                res.headers_mut()
                    .insert("cache-control", HeaderValue::from_static("no-store"));
                return Ok(res);
            }
            if !is_admin {
                // 普通用户登录后访问用户管理：回到文件首页
                *res.status_mut() = StatusCode::SEE_OTHER;
                res.headers_mut().insert(
                    LOCATION,
                    HeaderValue::from_str(self.args.uri_prefix.as_str())?,
                );
                res.headers_mut()
                    .insert("cache-control", HeaderValue::from_static("no-store"));
                return Ok(res);
            }
            let output = self.render_html(ADMIN_HTML);
            *res.status_mut() = StatusCode::OK;
            res.headers_mut().insert(
                CONTENT_TYPE,
                HeaderValue::from_static("text/html; charset=utf-8"),
            );
            res.headers_mut()
                .insert("cache-control", HeaderValue::from_static("no-store"));
            res.headers_mut()
                .typed_insert(ContentLength(output.len() as u64));
            if method != Method::HEAD {
                *res.body_mut() = body_full(output);
            }
            return Ok(res);
        }

        if relative_path == ADMIN_USERS_PATH
            || relative_path.starts_with(&format!("{ADMIN_USERS_PATH}/"))
        {
            if user.is_none() || via_token {
                *res.status_mut() = StatusCode::UNAUTHORIZED;
                *res.body_mut() = body_full(r#"{"error":"需要管理员登录"}"#);
                return Ok(res);
            }
            {
                let is_admin = self.is_admin_user(user.as_deref().unwrap_or_default()).await;
                if !is_admin {
                    *res.status_mut() = StatusCode::FORBIDDEN;
                    res.headers_mut().insert(
                        CONTENT_TYPE,
                        HeaderValue::from_static("application/json; charset=utf-8"),
                    );
                    *res.body_mut() = body_full(r#"{"error":"需要管理员权限"}"#);
                    return Ok(res);
                }
            }
            self.handle_admin_users(
                req,
                &relative_path,
                user.as_deref().unwrap_or_default(),
                &method,
                &mut res,
            )
            .await?;
            return Ok(res);
        }

        if has_query_flag(&query_params, "tokengen") {
            // A share token must not be able to mint another token, otherwise a
            // short-lived link could be renewed forever regardless of expiry.
            if via_token {
                self.auth_reject(&mut res, false).await?;
                return Ok(res);
            }
            self.handle_tokengen(&relative_path, user, head_only, &mut res)
                .await?;
            return Ok(res);
        }

        if self.args.path_is_file {
            if self
                .single_file_req_paths
                .iter()
                .any(|v| v.as_str() == req_path)
            {
                self.handle_send_file(&self.args.serve_path, headers, head_only, &mut res)
                    .await?;
            } else {
                self.handle_not_found(&query_params, head_only, &mut res)
                    .await?;
            }
            return Ok(res);
        }
        let path = match self.join_path(&relative_path) {
            Some(v) => v,
            None => {
                DufsErrorCode::Forbidden.respond(&mut res);
                return Ok(res);
            }
        };

        let path = path.as_path();

        let (is_miss, is_dir, is_file, size) = match fs::metadata(path).await.ok() {
            Some(meta) => (false, meta.is_dir(), meta.is_file(), meta.len()),
            None => (true, false, false, 0),
        };

        let allow_upload = self.args.allow_upload;
        let allow_delete = self.args.allow_delete;
        let allow_search = self.args.allow_search;
        let allow_archive = self.args.allow_archive;
        let render_index = self.args.render_index;
        let render_spa = self.args.render_spa;
        let render_try_index = self.args.render_try_index;

        if self.guard_root_contained(path).await {
            self.handle_not_found(&query_params, head_only, &mut res)
                .await?;
            return Ok(res);
        }

        match method {
            Method::GET | Method::HEAD => {
                if is_dir {
                    if render_try_index {
                        if allow_archive && has_query_flag(&query_params, "zip") {
                            if !allow_archive {
                                self.handle_not_found(&query_params, head_only, &mut res)
                                    .await?;
                                return Ok(res);
                            }
                            self.handle_zip_dir(path, head_only, access_paths, &mut res)
                                .await?;
                        } else if allow_search && query_params.contains_key("q") {
                            self.handle_search_dir(
                                path,
                                &query_params,
                                head_only,
                                user,
                                via_token,
                                access_paths,
                                &mut res,
                            )
                            .await?;
                        } else {
                            self.handle_render_index(
                                path,
                                &query_params,
                                headers,
                                head_only,
                                user,
                                via_token,
                                access_paths,
                                &mut res,
                            )
                            .await?;
                        }
                    } else if render_index || render_spa {
                        self.handle_render_index(
                            path,
                            &query_params,
                            headers,
                            head_only,
                            user,
                            via_token,
                            access_paths,
                            &mut res,
                        )
                        .await?;
                    } else if has_query_flag(&query_params, "zip") {
                        if !allow_archive {
                            DufsErrorCode::ArchiveDisabled.respond(&mut res);
                            return Ok(res);
                        }
                        self.handle_zip_dir(path, head_only, access_paths, &mut res)
                            .await?;
                    } else if allow_search && query_params.contains_key("q") {
                        self.handle_search_dir(
                            path,
                            &query_params,
                            head_only,
                            user,
                            via_token,
                            access_paths,
                            &mut res,
                        )
                        .await?;
                    } else {
                        self.handle_ls_dir(
                            path,
                            true,
                            &query_params,
                            head_only,
                            user,
                            via_token,
                            access_paths,
                            &mut res,
                        )
                        .await?;
                    }
                } else if is_file {
                    if has_query_flag(&query_params, "json") {
                        self.handle_file_json(path, head_only, &access_paths, &mut res)
                            .await?;
                    } else if has_query_flag(&query_params, "edit") {
                        self.handle_edit_file(
                            path,
                            DataKind::Edit,
                            head_only,
                            user,
                            via_token,
                            &access_paths,
                            &mut res,
                        )
                        .await?;
                    } else if has_query_flag(&query_params, "view") {
                        self.handle_edit_file(
                            path,
                            DataKind::View,
                            head_only,
                            user,
                            via_token,
                            &access_paths,
                            &mut res,
                        )
                        .await?;
                    } else if has_query_flag(&query_params, "hash") {
                        if self.args.allow_hash {
                            self.handle_hash_file(path, head_only, &mut res).await?;
                        } else {
                            DufsErrorCode::HashDisabled.respond(&mut res);
                        }
                    } else {
                        self.handle_send_file(path, headers, head_only, &mut res)
                            .await?;
                    }
                } else if render_spa {
                    self.handle_render_spa(path, &query_params, headers, head_only, &mut res)
                        .await?;
                } else if allow_upload && req_path.ends_with('/') {
                    self.handle_ls_dir(
                        path,
                        false,
                        &query_params,
                        head_only,
                        user,
                        via_token,
                        access_paths,
                        &mut res,
                    )
                    .await?;
                } else {
                    self.handle_not_found(&query_params, head_only, &mut res)
                        .await?;
                }
            }
            Method::OPTIONS => {
                set_webdav_headers(&mut res);
            }
            Method::PUT => {
                if is_dir {
                    DufsErrorCode::IsADirectory.respond(&mut res);
                } else if !allow_upload {
                    DufsErrorCode::UploadDisabled.respond(&mut res);
                } else if !allow_delete && size > 0 {
                    DufsErrorCode::DeleteDisabled.respond(&mut res);
                } else if !is_miss && !session_admin && !self.owns_path(&user, path, false).await {
                    respond_ownership_denied(&mut res);
                } else {
                    self.handle_upload(path, None, size, req, &mut res).await?;
                    if res.status().is_success() {
                        self.record_owner(&user, path, false).await;
                    }
                }
            }
            Method::PATCH => {
                if is_miss {
                    status_not_found(&mut res);
                } else if !allow_upload {
                    DufsErrorCode::UploadDisabled.respond(&mut res);
                } else {
                    let offset = match parse_upload_offset(headers, size) {
                        Ok(v) => v,
                        Err(err) => {
                            DufsErrorCode::InvalidUploadOffset
                                .respond_with(&mut res, &err.to_string());
                            return Ok(res);
                        }
                    };
                    match offset {
                        Some(offset) => {
                            if offset < size && !allow_delete {
                                DufsErrorCode::DeleteDisabled.respond(&mut res);
                                return Ok(res);
                            }
                            if !session_admin && !self.owns_path(&user, path, false).await {
                                respond_ownership_denied(&mut res);
                                return Ok(res);
                            }
                            self.handle_upload(path, Some(offset), size, req, &mut res)
                                .await?;
                            if res.status().is_success() {
                                self.record_owner(&user, path, false).await;
                            }
                        }
                        None => {
                            DufsErrorCode::MissingUploadOffset.respond(&mut res);
                        }
                    }
                }
            }
            Method::DELETE => {
                if !allow_delete {
                    DufsErrorCode::DeleteDisabled.respond(&mut res);
                } else if !is_miss {
                    if is_dir && Self::has_restricted_descendant(&access_paths) {
                        DufsErrorCode::ReadonlyDescendant.respond(&mut res);
                    } else if !session_admin && !self.owns_path(&user, path, is_dir).await {
                        respond_ownership_denied(&mut res);
                    } else {
                        self.handle_delete(path, is_dir, &mut res).await?;
                        if res.status().is_success() {
                            self.remove_owner(path, is_dir).await;
                        }
                    }
                } else {
                    status_not_found(&mut res);
                }
            }
            method => match method.as_str() {
                "PROPFIND" => {
                    if is_dir {
                        let access_paths =
                            if access_paths.perm().indexonly() && authorization.is_none() {
                                // see https://github.com/sigoden/dufs/issues/229
                                AccessPaths::new(AccessPerm::ReadOnly)
                            } else {
                                access_paths
                            };
                        self.handle_propfind_dir(path, headers, access_paths, &mut res)
                            .await?;
                    } else if is_file {
                        self.handle_propfind_file(path, &mut res).await?;
                    } else {
                        status_not_found(&mut res);
                    }
                }
                "PROPPATCH" => {
                    if is_file {
                        self.handle_proppatch(req_path, &mut res).await?;
                    } else {
                        status_not_found(&mut res);
                    }
                }
                "MKCOL" => {
                    if !allow_upload {
                        DufsErrorCode::UploadDisabled.respond(&mut res);
                    } else if !is_miss {
                        DufsErrorCode::AlreadyExists.respond(&mut res);
                    } else {
                        self.handle_mkcol(path, &mut res).await?;
                        if res.status().is_success() {
                            self.record_owner(&user, path, true).await;
                        }
                    }
                }
                "COPY" => {
                    if !allow_upload {
                        DufsErrorCode::UploadDisabled.respond(&mut res);
                    } else if is_miss {
                        status_not_found(&mut res);
                    } else {
                        self.handle_copy(path, &req, &mut res).await?
                    }
                }
                "MOVE" => {
                    if !allow_upload {
                        DufsErrorCode::UploadDisabled.respond(&mut res);
                    } else if !allow_delete {
                        DufsErrorCode::DeleteDisabled.respond(&mut res);
                    } else if is_miss {
                        status_not_found(&mut res);
                    } else if is_dir && Self::has_restricted_descendant(&access_paths) {
                        DufsErrorCode::ReadonlyDescendant.respond(&mut res);
                    } else if !session_admin && !self.owns_path(&user, path, is_dir).await {
                        respond_ownership_denied(&mut res);
                    } else {
                        let dest_before = self.extract_dest(&req, &mut res).await;
                        if let Some(dest) = dest_before {
                            self.handle_move(path, &req, &mut res).await?;
                            if res.status().is_success() {
                                self.transfer_owner(path, &dest, is_dir).await;
                            }
                        }
                    }
                }
                "LOCK" => {
                    // Fake lock
                    if is_file {
                        let has_auth = authorization.is_some();
                        self.handle_lock(req_path, has_auth, &mut res).await?;
                    } else {
                        status_not_found(&mut res);
                    }
                }
                "UNLOCK" => {
                    // Fake unlock
                    if is_miss {
                        status_not_found(&mut res);
                    }
                }
                _ => {
                    DufsErrorCode::MethodNotAllowed.respond(&mut res);
                }
            },
        }
        Ok(res)
    }

    async fn handle_upload(
        &self,
        path: &Path,
        upload_offset: Option<u64>,
        size: u64,
        req: Request,
        res: &mut Response,
    ) -> Result<()> {
        ensure_path_parent(path).await?;
        // Creating a file must not truncate a file that appeared after the
        // request was routed. OpenOptions performs the existence check and
        // creation atomically, including during concurrent uploads.
        let create_only = upload_offset.is_none()
            && req
                .headers()
                .get(hyper::header::IF_NONE_MATCH)
                .and_then(|value| value.to_str().ok())
                .is_some_and(|value| value.trim() == "*");
        let (mut file, status) = match upload_offset {
            None if create_only => {
                let file = match fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(path)
                    .await
                {
                    Ok(file) => file,
                    Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {
                        DufsErrorCode::PreconditionFailed
                            .respond_with(res, "同名文件已存在，未覆盖原文件");
                        return Ok(());
                    }
                    Err(err) => return Err(err.into()),
                };
                (file, StatusCode::CREATED)
            }
            None => (fs::File::create(path).await?, StatusCode::CREATED),
            Some(offset) if offset == size => (
                fs::OpenOptions::new().append(true).open(path).await?,
                StatusCode::NO_CONTENT,
            ),
            Some(offset) => {
                let mut file = fs::OpenOptions::new().write(true).open(path).await?;
                file.seek(SeekFrom::Start(offset)).await?;
                (file, StatusCode::NO_CONTENT)
            }
        };
        let stream = IncomingStream::new(req.into_body());

        let body_with_io_error = stream.map_err(io::Error::other);
        let body_reader = StreamReader::new(body_with_io_error);

        pin_mut!(body_reader);

        let ret = io::copy(&mut body_reader, &mut file).await;
        let size = fs::metadata(path)
            .await
            .map(|v| v.len())
            .unwrap_or_default();
        if ret.is_err() {
            if upload_offset.is_none() && size < RESUMABLE_UPLOAD_MIN_SIZE {
                let _ = tokio::fs::remove_file(&path).await;
            }
            ret?;
        }

        *res.status_mut() = status;

        Ok(())
    }

    /// Normalized ownership key for `path`: leading `/`, trailing `/` for
    /// directories, relative to the served root.
    fn owner_key(&self, path: &Path, is_dir: bool) -> Option<String> {
        let rel = normalize_path(path.strip_prefix(&self.args.serve_path).ok()?);
        let key = format!("/{rel}");
        Some(if is_dir && !key.ends_with('/') {
            format!("{key}/")
        } else {
            key
        })
    }

    /// Whether the session user owns `path`. Admins are checked by the caller
    /// and bypass this; without an owner store (no YAML config) every managed
    /// account is an admin, so ownership cannot be violated.
    async fn owns_path(&self, user: &Option<String>, path: &Path, is_dir: bool) -> bool {
        let Some(store) = self.owner_store.as_ref() else {
            return true;
        };
        let Some(user) = user.as_deref() else {
            return false;
        };
        let Some(key) = self.owner_key(path, is_dir) else {
            return false;
        };
        store.owner_of(&key).as_deref() == Some(user)
    }

    async fn record_owner(&self, user: &Option<String>, path: &Path, is_dir: bool) {
        let (Some(store), Some(user)) = (self.owner_store.as_ref(), user.as_deref()) else {
            return;
        };
        if let Some(key) = self.owner_key(path, is_dir) {
            if let Err(err) = store.set_owner(&key, user) {
                log::error!("Failed to record owner for {key}: {err}");
            }
        }
    }

    async fn remove_owner(&self, path: &Path, is_dir: bool) {
        if let (Some(store), Some(key)) = (self.owner_store.as_ref(), self.owner_key(path, is_dir))
        {
            if let Err(err) = store.remove(&key) {
                log::error!("Failed to remove owner for {key}: {err}");
            }
        }
    }

    async fn transfer_owner(&self, from: &Path, to: &Path, is_dir: bool) {
        if let (Some(store), Some(old_key), Some(new_key)) = (
            self.owner_store.as_ref(),
            self.owner_key(from, is_dir),
            self.owner_key(to, is_dir),
        ) {
            if let Err(err) = store.transfer(&old_key, &new_key) {
                log::error!("Failed to transfer owner from {old_key} to {new_key}: {err}");
            }
        }
    }

    /// Whether a recursive write on the guarded path would also affect a path
    /// with a stricter rule.
    ///
    /// Recursive operations must be rejected then: `remove_dir_all` and
    /// `rename` act on the whole subtree, so they would remove or relocate a
    /// child that a direct request to that child is not allowed to touch.
    fn has_restricted_descendant(access_paths: &AccessPaths) -> bool {
        access_paths.has_stricter_descendant(AccessPerm::ReadWrite)
    }

    async fn handle_delete(&self, path: &Path, is_dir: bool, res: &mut Response) -> Result<()> {
        match is_dir {
            true => fs::remove_dir_all(path).await?,
            false => fs::remove_file(path).await?,
        }

        status_no_content(res);
        Ok(())
    }

    async fn handle_ls_dir(
        &self,
        path: &Path,
        exist: bool,
        query_params: &HashMap<String, String>,
        head_only: bool,
        user: Option<String>,
        via_token: bool,
        access_paths: AccessPaths,
        res: &mut Response,
    ) -> Result<()> {
        let mut paths = vec![];
        if !head_only && exist {
            paths = match self.list_dir(path, path, &access_paths).await {
                Ok(paths) => paths,
                Err(_) => {
                    DufsErrorCode::InternalError.respond(res);
                    return Ok(());
                }
            }
        };
        self.send_index(
            path,
            paths,
            exist,
            query_params,
            head_only,
            user,
            via_token,
            access_paths,
            res,
        )
        .await
    }

    async fn handle_search_dir(
        &self,
        path: &Path,
        query_params: &HashMap<String, String>,
        head_only: bool,
        user: Option<String>,
        via_token: bool,
        access_paths: AccessPaths,
        res: &mut Response,
    ) -> Result<()> {
        let mut paths: Vec<PathItem> = vec![];
        let search = query_params
            .get("q")
            .ok_or_else(|| anyhow!("invalid q"))?
            .to_lowercase();
        if search.is_empty() {
            return self
                .handle_ls_dir(path, true, query_params, head_only, user, via_token, access_paths, res)
                .await;
        }

        if !head_only {
            let path_buf = path.to_path_buf();
            let hidden = Arc::new(self.args.hidden.to_vec());
            let search = search.clone();
            let prefix = self.relative_parts(path);

            let search_paths = tokio::spawn(collect_dir_entries(
                access_paths.clone(),
                self.running.clone(),
                path_buf,
                hidden,
                self.args.allow_symlink,
                self.args.serve_path.clone(),
                move |x| get_file_name(x.path()).to_lowercase().contains(&search),
            ))
            .await?;

            for search_path in search_paths.into_iter() {
                if let Ok(Some(mut item)) = self.to_pathitem(search_path, path.to_path_buf()).await
                {
                    let access = access_paths
                        .entry_access(&item.name, &prefix, Some(&self.args.serve_path))
                        .await;
                    self.set_item_access(&mut item, access);
                    paths.push(item);
                }
            }
        }
        self.send_index(
            path,
            paths,
            true,
            query_params,
            head_only,
            user,
            via_token,
            access_paths,
            res,
        )
        .await
    }

    async fn handle_zip_dir(
        &self,
        path: &Path,
        head_only: bool,
        access_paths: AccessPaths,
        res: &mut Response,
    ) -> Result<()> {
        let (mut writer, reader) = tokio::io::duplex(BUF_SIZE);
        let filename = try_get_file_name(path)?;
        set_content_disposition(res, false, &format!("{filename}.zip"))?;
        res.headers_mut()
            .insert("content-type", HeaderValue::from_static("application/zip"));
        if head_only {
            return Ok(());
        }
        let path = path.to_owned();
        let hidden = self.args.hidden.clone();
        let running = self.running.clone();
        let compression = self.args.compress.to_compression();
        let follow_symlinks = self.args.allow_symlink;
        let serve_path = self.args.serve_path.clone();
        tokio::spawn(async move {
            if let Err(e) = zip_dir(
                &mut writer,
                &path,
                access_paths,
                &hidden,
                compression,
                follow_symlinks,
                serve_path,
                running,
            )
            .await
            {
                error!("Failed to zip {}, {e}", path.display());
            }
        });
        let reader_stream = ReaderStream::with_capacity(reader, BUF_SIZE);
        let stream_body = StreamBody::new(
            reader_stream
                .map_ok(Frame::data)
                .map_err(|err| anyhow!("{err}")),
        );
        let boxed_body = stream_body.boxed();
        *res.body_mut() = boxed_body;
        Ok(())
    }

    async fn handle_render_index(
        &self,
        path: &Path,
        query_params: &HashMap<String, String>,
        headers: &HeaderMap<HeaderValue>,
        head_only: bool,
        user: Option<String>,
        via_token: bool,
        access_paths: AccessPaths,
        res: &mut Response,
    ) -> Result<()> {
        let index_path = path.join(INDEX_NAME);
        if fs::metadata(&index_path)
            .await
            .ok()
            .map(|v| v.is_file())
            .unwrap_or_default()
        {
            self.handle_send_file(&index_path, headers, head_only, res)
                .await?;
        } else if self.args.render_try_index {
            self.handle_ls_dir(path, true, query_params, head_only, user, via_token, access_paths, res)
                .await?;
        } else {
            self.handle_not_found(query_params, head_only, res).await?;
        }
        Ok(())
    }

    async fn handle_file_json(
        &self,
        path: &Path,
        head_only: bool,
        access_paths: &AccessPaths,
        res: &mut Response,
    ) -> Result<()> {
        let mut pathitem = match self.to_pathitem(path, &self.args.serve_path).await? {
            Some(v) => v,
            None => {
                status_not_found(res);
                return Ok(());
            }
        };
        self.set_item_access(
            &mut pathitem,
            EntryAccess {
                perm: access_paths.perm(),
                restricted: false,
            },
        );
        let output = serde_json::to_string_pretty(&pathitem)?;
        res.headers_mut()
            .typed_insert(ContentType::from(mime_guess::mime::APPLICATION_JSON));
        res.headers_mut()
            .typed_insert(ContentLength(output.len() as u64));
        if head_only {
            return Ok(());
        }
        *res.body_mut() = body_full(output);
        Ok(())
    }

    async fn handle_render_spa(
        &self,
        path: &Path,
        query_params: &HashMap<String, String>,
        headers: &HeaderMap<HeaderValue>,
        head_only: bool,
        res: &mut Response,
    ) -> Result<()> {
        if path.extension().is_none() {
            let path = self.args.serve_path.join(INDEX_NAME);
            self.handle_send_file(&path, headers, head_only, res)
                .await?;
        } else {
            self.handle_not_found(query_params, head_only, res).await?;
        }
        Ok(())
    }

    async fn handle_not_found(
        &self,
        query_params: &HashMap<String, String>,
        head_only: bool,
        res: &mut Response,
    ) -> Result<()> {
        if let Some(error_page) = &self.args.error_page {
            if !has_query_flag(query_params, "noscript") {
                self.handle_send_error_page(error_page, head_only, res)
                    .await?;
                *res.status_mut() = StatusCode::NOT_FOUND;
                return Ok(());
            }
        }
        status_not_found(res);
        Ok(())
    }

    async fn handle_send_error_page(
        &self,
        path: &Path,
        head_only: bool,
        res: &mut Response,
    ) -> Result<()> {
        let html = fs::read_to_string(path).await?;
        let output = self.render_html(&html);
        res.headers_mut()
            .typed_insert(ContentType::from(mime_guess::mime::TEXT_HTML_UTF_8));
        res.headers_mut()
            .typed_insert(ContentLength(output.len() as u64));
        res.headers_mut()
            .typed_insert(CacheControl::new().with_no_cache());
        res.headers_mut().insert(
            "x-content-type-options",
            HeaderValue::from_static("nosniff"),
        );
        if head_only {
            return Ok(());
        }
        *res.body_mut() = body_full(output);
        Ok(())
    }

    /// Site logo with the `@assets/` shorthand resolved to the fingerprinted
    /// built-in assets URL.
    fn resolved_site_logo(&self) -> Option<String> {
        self.args.site_logo.as_deref().map(|logo| {
            logo.replace(
                "@assets/",
                &format!("{}{}", self.args.uri_prefix, self.assets_prefix),
            )
        })
    }

    fn render_html(&self, html: &str) -> String {
        let site_name = self
            .args
            .site_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let brand = match site_name {
            Some(name) => escape_str_pcdata(name).to_string(),
            None => "dufs<span class=\"brand-dot\">.</span>".to_string(),
        };
        let title_name = site_name
            .map(|name| escape_str_pcdata(name).to_string())
            .unwrap_or_else(|| "Dufs".to_string());
        let default_icon = "<svg viewBox=\"0 0 16 16\"><path d=\"M1 3.5A1.5 1.5 0 0 1 2.5 2h3.379a1.5 1.5 0 0 1 1.06.44l.708.707a1.5 1.5 0 0 0 1.06.44H13.5A1.5 1.5 0 0 1 15 5.085v6.415a1.5 1.5 0 0 1-1.5 1.5h-11A1.5 1.5 0 0 1 1 11.5v-8z\"/></svg>";
        let site_logo = self.resolved_site_logo();
        let brand_icon = match &site_logo {
            Some(logo) => format!(
                "<img src=\"{}\" alt=\"\" style=\"width:100%;height:100%;object-fit:contain\">",
                escape_str_pcdata(logo)
            ),
            None => default_icon.to_string(),
        };
        let favicon = match &site_logo {
            Some(logo) => format!("<link rel=\"icon\" href=\"{}\">", escape_str_pcdata(logo)),
            None => "<link rel=\"icon\" type=\"image/x-icon\" href=\"__ASSETS_PREFIX__favicon.ico\">"
                .to_string(),
        };
        html.replace("__FAVICON_LINK__", &favicon)
            .replace("__SITE_BRAND__", &brand)
            .replace("__SITE_NAME__", &title_name)
            .replace("__BRAND_ICON__", &brand_icon)
            .replace(
                "__ASSETS_PREFIX__",
                &format!("{}{}", self.args.uri_prefix, self.assets_prefix),
            )
            .replace("__PATH_PREFIX__", &self.args.uri_prefix)
    }

    async fn handle_internal(
        &self,
        req_path: &str,
        head_only: bool,
        headers: &HeaderMap<HeaderValue>,
        res: &mut Response,
    ) -> Result<bool> {
        if req_path == LOGIN_PATH {
            let output = self.render_html(LOGIN_HTML);
            *res.status_mut() = StatusCode::OK;
            res.headers_mut().insert(
                CONTENT_TYPE,
                HeaderValue::from_static("text/html; charset=utf-8"),
            );
            res.headers_mut()
                .insert("cache-control", HeaderValue::from_static("no-store"));
            res.headers_mut().insert(
                "x-content-type-options",
                HeaderValue::from_static("nosniff"),
            );
            res.headers_mut()
                .typed_insert(ContentLength(output.len() as u64));
            if !head_only {
                *res.body_mut() = body_full(output);
            }
            return Ok(true);
        }
        // Built-in site logo: serve `<config_dir>/logo.(png|jpg|jpeg|svg|webp)` so the
        // logo can be customized without rebuilding or shipping it in the repo.
        if req_path == SITE_LOGO_PATH {
            if let Some(dir) = self.args.config_path.as_ref().and_then(|p| p.parent()) {
                for name in ["logo.png", "logo.jpg", "logo.jpeg", "logo.svg", "logo.webp"] {
                    let path = dir.join(name);
                    if path.is_file() {
                        self.handle_send_file(&path, headers, head_only, res)
                            .await?;
                        res.headers_mut().insert(
                            "cache-control",
                            HeaderValue::from_static("public, max-age=300"),
                        );
                        return Ok(true);
                    }
                }
            }
            status_not_found(res);
            return Ok(true);
        }
        let legacy_assets_prefix = format!("__dufs_v{}__/", env!("CARGO_PKG_VERSION"));
        if let Some(name) = req_path
            .strip_prefix(&self.assets_prefix)
            .or_else(|| req_path.strip_prefix(&legacy_assets_prefix))
        {
            match self.args.assets.as_ref() {
                Some(assets_path) => {
                    let path = match join_within(assets_path, name) {
                        Some(path) => path,
                        None => {
                            status_not_found(res);
                            return Ok(true);
                        }
                    };
                    if path.exists() {
                        self.handle_send_file(&path, headers, head_only, res)
                            .await?;
                    } else {
                        status_not_found(res);
                        return Ok(true);
                    }
                }
                None => match name {
                    "index.js" => {
                        res.headers_mut().insert(
                            "content-type",
                            HeaderValue::from_static("application/javascript; charset=UTF-8"),
                        );
                        res.headers_mut()
                            .typed_insert(ContentLength(INDEX_JS.len() as u64));
                        if !head_only {
                            *res.body_mut() = body_full(INDEX_JS);
                        }
                    }
                    "index.css" => {
                        res.headers_mut().insert(
                            "content-type",
                            HeaderValue::from_static("text/css; charset=UTF-8"),
                        );
                        res.headers_mut()
                            .typed_insert(ContentLength(INDEX_CSS.len() as u64));
                        if !head_only {
                            *res.body_mut() = body_full(INDEX_CSS);
                        }
                    }
                    "favicon.ico" => {
                        res.headers_mut()
                            .insert("content-type", HeaderValue::from_static("image/x-icon"));
                        res.headers_mut()
                            .typed_insert(ContentLength(FAVICON_ICO.len() as u64));
                        if !head_only {
                            *res.body_mut() = body_full(FAVICON_ICO);
                        }
                    }
                    "logo.png" => {
                        res.headers_mut()
                            .insert("content-type", HeaderValue::from_static("image/png"));
                        res.headers_mut()
                            .typed_insert(ContentLength(LOGO_PNG.len() as u64));
                        if !head_only {
                            *res.body_mut() = body_full(LOGO_PNG);
                        }
                    }
                    _ => {
                        status_not_found(res);
                    }
                },
            }
            res.headers_mut().insert(
                "cache-control",
                HeaderValue::from_static("public, max-age=31536000, immutable"),
            );
            res.headers_mut().insert(
                "x-content-type-options",
                HeaderValue::from_static("nosniff"),
            );
            Ok(true)
        } else if req_path == HEALTH_CHECK_PATH {
            res.headers_mut()
                .typed_insert(ContentType::from(mime_guess::mime::APPLICATION_JSON));
            let body = r#"{"status":"OK"}"#;
            res.headers_mut()
                .typed_insert(ContentLength(body.len() as u64));
            if !head_only {
                *res.body_mut() = body_full(body);
            }
            Ok(true)
        } else {
            Ok(false)
        }
    }

    async fn handle_send_file(
        &self,
        path: &Path,
        headers: &HeaderMap<HeaderValue>,
        head_only: bool,
        res: &mut Response,
    ) -> Result<()> {
        let (file, meta) = tokio::join!(fs::File::open(path), fs::metadata(path),);
        let (mut file, meta) = (file?, meta?);
        let size = meta.len();
        let mut use_range = true;
        if let Some((etag, last_modified)) = extract_cache_headers(&meta) {
            if let Some(if_unmodified_since) = headers.typed_get::<IfUnmodifiedSince>() {
                if !if_unmodified_since.precondition_passes(last_modified.into()) {
                    DufsErrorCode::PreconditionFailed.respond(res);
                    return Ok(());
                }
            }
            if let Some(if_match) = headers.typed_get::<IfMatch>() {
                if !if_match.precondition_passes(&etag) {
                    DufsErrorCode::PreconditionFailed.respond(res);
                    return Ok(());
                }
            }
            if let Some(if_modified_since) = headers.typed_get::<IfModifiedSince>() {
                if !if_modified_since.is_modified(last_modified.into()) {
                    *res.status_mut() = StatusCode::NOT_MODIFIED;
                    return Ok(());
                }
            }
            if let Some(if_none_match) = headers.typed_get::<IfNoneMatch>() {
                if !if_none_match.precondition_passes(&etag) {
                    *res.status_mut() = StatusCode::NOT_MODIFIED;
                    return Ok(());
                }
            }

            res.headers_mut()
                .typed_insert(CacheControl::new().with_no_cache());
            res.headers_mut().typed_insert(last_modified);
            res.headers_mut().typed_insert(etag.clone());

            if headers.typed_get::<Range>().is_some() {
                use_range = headers
                    .typed_get::<IfRange>()
                    .map(|if_range| !if_range.is_modified(Some(&etag), Some(&last_modified)))
                    // Always be fresh if there is no validators
                    .unwrap_or(true);
            } else {
                use_range = false;
            }
        }

        let ranges = if use_range {
            headers.get(RANGE).map(|range| {
                range
                    .to_str()
                    .ok()
                    .and_then(|range| parse_range(range, size))
            })
        } else {
            None
        };

        res.headers_mut().insert(
            CONTENT_TYPE,
            HeaderValue::from_str(&get_content_type(path).await?)?,
        );

        let filename = try_get_file_name(path)?;
        set_content_disposition(res, true, filename)?;

        res.headers_mut().typed_insert(AcceptRanges::bytes());

        if let Some(ranges) = ranges {
            if let Some(ranges) = ranges {
                if ranges.len() == 1 {
                    let (start, end) = ranges[0];
                    file.seek(SeekFrom::Start(start)).await?;
                    let range_size = end - start + 1;
                    *res.status_mut() = StatusCode::PARTIAL_CONTENT;
                    let content_range = format!("bytes {start}-{end}/{size}");
                    res.headers_mut()
                        .insert(CONTENT_RANGE, content_range.parse()?);
                    res.headers_mut()
                        .insert(CONTENT_LENGTH, format!("{range_size}").parse()?);
                    if head_only {
                        return Ok(());
                    }

                    let stream_body = StreamBody::new(
                        LengthLimitedStream::new(file, range_size as usize)
                            .map_ok(Frame::data)
                            .map_err(|err| anyhow!("{err}")),
                    );
                    let boxed_body = stream_body.boxed();
                    *res.body_mut() = boxed_body;
                } else {
                    *res.status_mut() = StatusCode::PARTIAL_CONTENT;
                    let boundary = Uuid::new_v4();
                    let content_type = get_content_type(path).await?;
                    let footer = format!("--{boundary}--\r\n");

                    // Compute the exact length up front, so a HEAD request (and
                    // the Content-Length header) never has to read the file.
                    let mut content_length = footer.len();
                    for (start, end) in &ranges {
                        let range_size = end - start + 1;
                        let part_header = format!(
                            "--{boundary}\r\nContent-Type: {content_type}\r\nContent-Range: bytes {start}-{end}/{size}\r\n\r\n",
                        );
                        content_length = content_length
                            .saturating_add(part_header.len())
                            .saturating_add(usize::try_from(range_size).unwrap_or(usize::MAX))
                            .saturating_add(2);
                    }

                    res.headers_mut().insert(
                        CONTENT_TYPE,
                        format!("multipart/byteranges; boundary={boundary}").parse()?,
                    );
                    res.headers_mut()
                        .insert(CONTENT_LENGTH, format!("{content_length}").parse()?);
                    if head_only {
                        return Ok(());
                    }

                    // Stream the parts instead of materializing the whole body
                    // in memory.
                    let stream = async_stream::try_stream! {
                        let mut buffer = vec![0; BUF_SIZE];
                        for (start, end) in ranges {
                            file.seek(SeekFrom::Start(start)).await?;
                            let part_header = format!(
                                "--{boundary}\r\nContent-Type: {content_type}\r\nContent-Range: bytes {start}-{end}/{size}\r\n\r\n",
                            );
                            yield Bytes::from(part_header);
                            let mut remaining = end - start + 1;
                            while remaining > 0 {
                                let want = remaining.min(BUF_SIZE as u64) as usize;
                                file.read_exact(&mut buffer[..want]).await?;
                                yield Bytes::copy_from_slice(&buffer[..want]);
                                remaining -= want as u64;
                            }
                            yield Bytes::from_static(b"\r\n");
                        }
                        yield Bytes::from(footer);
                    };
                    let stream_body = StreamBody::new(
                        stream
                            .map_ok(Frame::data)
                            .map_err(|err: io::Error| anyhow::Error::new(err)),
                    );
                    *res.body_mut() = stream_body.boxed();
                }
            } else {
                *res.status_mut() = StatusCode::RANGE_NOT_SATISFIABLE;
                res.headers_mut()
                    .insert(CONTENT_RANGE, format!("bytes */{size}").parse()?);
            }
        } else {
            res.headers_mut()
                .insert(CONTENT_LENGTH, format!("{size}").parse()?);
            if head_only {
                return Ok(());
            }

            let reader_stream = ReaderStream::with_capacity(file, BUF_SIZE);
            let stream_body = StreamBody::new(
                reader_stream
                    .map_ok(Frame::data)
                    .map_err(|err| anyhow!("{err}")),
            );
            let boxed_body = stream_body.boxed();
            *res.body_mut() = boxed_body;
        }
        Ok(())
    }

    async fn handle_edit_file(
        &self,
        path: &Path,
        kind: DataKind,
        head_only: bool,
        user: Option<String>,
        via_token: bool,
        access_paths: &AccessPaths,
        res: &mut Response,
    ) -> Result<()> {
        let (file, meta) = tokio::join!(fs::File::open(path), fs::metadata(path),);
        let (file, meta) = (file?, meta?);
        let href = format!(
            "/{}",
            normalize_path(path.strip_prefix(&self.args.serve_path)?)
        );
        let mut buffer: Vec<u8> = vec![];
        file.take(1024).read_to_end(&mut buffer).await?;
        let editable =
            meta.len() <= EDITABLE_TEXT_MAX_SIZE && content_inspector::inspect(&buffer).is_text();
        let readwrite = access_paths.perm().readwrite();
        let admin = match user.as_deref() {
            Some(name) if !via_token => self.is_admin_user(name).await,
            _ => false,
        };
        let data = EditData {
            href,
            kind,
            uri_prefix: self.args.uri_prefix.clone(),
            allow_upload: self.args.allow_upload && readwrite,
            allow_delete: self.args.allow_delete && readwrite,
            auth: self.auth.read().await.has_users(),
            user,
            editable,
            admin,
            site_name: self.args.site_name.clone(),
            site_logo: self.resolved_site_logo(),
        };
        res.headers_mut()
            .typed_insert(ContentType::from(mime_guess::mime::TEXT_HTML_UTF_8));
        let index_data = STANDARD.encode(serde_json::to_string(&data)?);
        let output = self
            .render_html(&self.html)
            .replace("__INDEX_DATA__", &index_data);
        res.headers_mut()
            .typed_insert(ContentLength(output.len() as u64));
        res.headers_mut()
            .typed_insert(CacheControl::new().with_no_cache());
        if head_only {
            return Ok(());
        }
        *res.body_mut() = body_full(output);
        Ok(())
    }

    async fn handle_hash_file(
        &self,
        path: &Path,
        head_only: bool,
        res: &mut Response,
    ) -> Result<()> {
        let output = sha256_file(path).await?;
        res.headers_mut()
            .typed_insert(ContentType::from(mime_guess::mime::TEXT_HTML_UTF_8));
        res.headers_mut()
            .typed_insert(ContentLength(output.len() as u64));
        if !head_only {
            *res.body_mut() = body_full(output);
        }
        Ok(())
    }

    async fn handle_tokengen(
        &self,
        relative_path: &str,
        user: Option<String>,
        head_only: bool,
        res: &mut Response,
    ) -> Result<()> {
        // Only signed-in users may mint share links, but the link itself is
        // anonymous: it embeds no username and grants read-only access.
        if user.is_none() {
            self.auth_reject(res, false).await?;
            return Ok(());
        }
        let output = self
            .auth
            .read()
            .await
            .generate_anonymous_download_token(relative_path)?;
        res.headers_mut()
            .typed_insert(ContentType::from(mime_guess::mime::TEXT_PLAIN_UTF_8));
        res.headers_mut()
            .typed_insert(ContentLength(output.len() as u64));
        if !head_only {
            *res.body_mut() = body_full(output);
        }
        Ok(())
    }

    async fn handle_propfind_dir(
        &self,
        path: &Path,
        headers: &HeaderMap<HeaderValue>,
        access_paths: AccessPaths,
        res: &mut Response,
    ) -> Result<()> {
        let depth: u32 = match headers.get("depth") {
            Some(v) => match v.to_str().ok().and_then(|v| v.parse().ok()) {
                Some(0) => 0,
                Some(1) => 1,
                _ => {
                    DufsErrorCode::InvalidDepth.respond(res);
                    return Ok(());
                }
            },
            None => 1,
        };
        let mut paths = match self.to_pathitem(path, &self.args.serve_path).await? {
            Some(v) => vec![v],
            None => vec![],
        };
        if depth == 1 {
            match self
                .list_dir(path, &self.args.serve_path, &access_paths)
                .await
            {
                Ok(child) => paths.extend(child),
                Err(_) => {
                    DufsErrorCode::InternalError.respond(res);
                    return Ok(());
                }
            }
        }
        let output = paths
            .iter()
            .map(|v| v.to_dav_xml(self.args.uri_prefix.as_str()))
            .fold(String::new(), |mut acc, v| {
                acc.push_str(&v);
                acc
            });
        res_multistatus(res, &output);
        Ok(())
    }

    async fn handle_propfind_file(&self, path: &Path, res: &mut Response) -> Result<()> {
        if let Some(pathitem) = self.to_pathitem(path, &self.args.serve_path).await? {
            res_multistatus(res, &pathitem.to_dav_xml(self.args.uri_prefix.as_str()));
        } else {
            status_not_found(res);
        }
        Ok(())
    }

    async fn handle_mkcol(&self, path: &Path, res: &mut Response) -> Result<()> {
        fs::create_dir_all(path).await?;
        *res.status_mut() = StatusCode::CREATED;
        Ok(())
    }

    async fn handle_copy(&self, path: &Path, req: &Request, res: &mut Response) -> Result<()> {
        let dest = match self.extract_dest(req, res).await {
            Some(dest) => dest,
            None => {
                return Ok(());
            }
        };

        let meta = fs::symlink_metadata(path).await?;
        if meta.is_dir() {
            DufsErrorCode::IsADirectory.respond(res);
            return Ok(());
        }

        if self.guard_root_contained(&dest).await {
            DufsErrorCode::InvalidDestination.respond(res);
            return Ok(());
        }

        ensure_path_parent(&dest).await?;

        let overwrite = req
            .headers()
            .get("overwrite")
            .map(|v| v.as_bytes() != b"F")
            .unwrap_or(true);
        if fs::symlink_metadata(&dest).await.is_ok() {
            if !overwrite {
                DufsErrorCode::DestinationExists.respond(res);
                return Ok(());
            }
            if !self.args.allow_delete {
                DufsErrorCode::DeleteDisabled.respond(res);
                return Ok(());
            }
        }

        fs::copy(path, &dest).await?;

        status_no_content(res);
        Ok(())
    }

    async fn handle_move(&self, path: &Path, req: &Request, res: &mut Response) -> Result<()> {
        let dest = match self.extract_dest(req, res).await {
            Some(dest) => dest,
            None => {
                return Ok(());
            }
        };

        if self.guard_root_contained(&dest).await {
            DufsErrorCode::InvalidDestination.respond(res);
            return Ok(());
        }

        ensure_path_parent(&dest).await?;

        fs::rename(path, &dest).await?;

        status_no_content(res);
        Ok(())
    }

    async fn handle_lock(&self, req_path: &str, auth: bool, res: &mut Response) -> Result<()> {
        let token = if auth {
            format!("opaquelocktoken:{}", Uuid::new_v4())
        } else {
            Utc::now().timestamp().to_string()
        };

        res.headers_mut().insert(
            "content-type",
            HeaderValue::from_static("application/xml; charset=utf-8"),
        );
        res.headers_mut()
            .insert("lock-token", format!("<{token}>").parse()?);

        *res.body_mut() = body_full(format!(
            r#"<?xml version="1.0" encoding="utf-8"?>
<D:prop xmlns:D="DAV:"><D:lockdiscovery><D:activelock>
<D:locktoken><D:href>{token}</D:href></D:locktoken>
<D:lockroot><D:href>{req_path}</D:href></D:lockroot>
</D:activelock></D:lockdiscovery></D:prop>"#
        ));
        Ok(())
    }

    async fn handle_proppatch(&self, req_path: &str, res: &mut Response) -> Result<()> {
        let output = format!(
            r#"<D:response>
<D:href>{req_path}</D:href>
<D:propstat>
<D:prop>
</D:prop>
<D:status>HTTP/1.1 403 Forbidden</D:status>
</D:propstat>
</D:response>"#
        );
        res_multistatus(res, &output);
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    async fn send_index(
        &self,
        path: &Path,
        mut paths: Vec<PathItem>,
        exist: bool,
        query_params: &HashMap<String, String>,
        head_only: bool,
        user: Option<String>,
        via_token: bool,
        access_paths: AccessPaths,
        res: &mut Response,
    ) -> Result<()> {
        if let Some(sort) = query_params.get("sort") {
            if sort == "name" {
                paths.sort_by(|v1, v2| v1.sort_by_name(v2))
            } else if sort == "mtime" {
                paths.sort_by(|v1, v2| v1.sort_by_mtime(v2))
            } else if sort == "size" {
                paths.sort_by(|v1, v2| v1.sort_by_size(v2))
            }
            if query_params
                .get("order")
                .map(|v| v == "desc")
                .unwrap_or_default()
            {
                paths.reverse();
                // keep directories grouped on top, in reverse order within the group
                paths.sort_by_key(|v| !v.path_type.is_dir());
            }
        } else {
            paths.sort_by(|v1, v2| v1.sort_by_name(v2))
        }
        if has_query_flag(query_params, "simple") {
            let output = paths
                .into_iter()
                .map(|v| {
                    let displayname = escape_str_pcdata(&v.name);
                    if v.is_dir() {
                        format!("{}/\n", displayname)
                    } else {
                        format!("{}\n", displayname)
                    }
                })
                .collect::<Vec<String>>()
                .join("");
            res.headers_mut()
                .typed_insert(ContentType::from(mime_guess::mime::TEXT_HTML_UTF_8));
            res.headers_mut()
                .typed_insert(ContentLength(output.len() as u64));
            *res.body_mut() = body_full(output);
            if head_only {
                return Ok(());
            }
            return Ok(());
        }
        let href = format!(
            "/{}",
            normalize_path(path.strip_prefix(&self.args.serve_path)?)
        );
        let readwrite = access_paths.perm().readwrite();
        let admin = match user.as_deref() {
            // 分享链接令牌不代表登录会话，不能据此展示管理员入口
            Some(name) if !via_token => self.is_admin_user(name).await,
            _ => false,
        };
        let data = IndexData {
            kind: DataKind::Index,
            href,
            uri_prefix: self.args.uri_prefix.clone(),
            allow_upload: self.args.allow_upload && readwrite,
            allow_delete: self.args.allow_delete && readwrite,
            allow_search: self.args.allow_search,
            allow_archive: self.args.allow_archive,
            dir_exists: exist,
            auth: self.auth.read().await.has_users(),
            user,
            admin,
            site_name: self.args.site_name.clone(),
            site_logo: self.resolved_site_logo(),
            paths,
        };
        let output = if has_query_flag(query_params, "json") {
            res.headers_mut()
                .typed_insert(ContentType::from(mime_guess::mime::APPLICATION_JSON));
            serde_json::to_string_pretty(&data)?
        } else if has_query_flag(query_params, "noscript") {
            res.headers_mut()
                .typed_insert(ContentType::from(mime_guess::mime::TEXT_HTML_UTF_8));
            generate_noscript_html(&data)?
        } else {
            res.headers_mut()
                .typed_insert(ContentType::from(mime_guess::mime::TEXT_HTML_UTF_8));

            let index_data = STANDARD.encode(serde_json::to_string(&data)?);
            self.render_html(&self.html)
                .replace("__INDEX_DATA__", &index_data)
        };
        res.headers_mut()
            .typed_insert(ContentLength(output.len() as u64));
        res.headers_mut()
            .typed_insert(CacheControl::new().with_no_cache());
        res.headers_mut().insert(
            "x-content-type-options",
            HeaderValue::from_static("nosniff"),
        );
        if head_only {
            return Ok(());
        }
        *res.body_mut() = body_full(output);
        Ok(())
    }

    /// Effective role: the explicit entry from the role store wins; users
    /// without an entry fall back to the auth-rule heuristic (root read-write
    /// means admin) so existing configs keep working before any role change.
    async fn effective_role(&self, username: &str) -> String {
        if let Some(store) = &self.role_store {
            if let Some(role) = store.role_of(username) {
                return role;
            }
        }
        self.auth
            .read()
            .await
            .user_role(username)
            .unwrap_or(crate::ownership::ROLE_USER)
            .to_string()
    }

    async fn is_admin_user(&self, username: &str) -> bool {
        self.effective_role(username).await == crate::ownership::ROLE_ADMIN
    }

    async fn admin_count_effective(&self) -> usize {
        let auth = self.auth.read().await;
        let mut count = 0;
        for (name, _) in auth.user_records() {
            let role = self
                .role_store
                .as_ref()
                .and_then(|store| store.role_of(&name))
                .unwrap_or_else(|| auth.user_role(&name).unwrap_or(crate::ownership::ROLE_USER).to_string());
            if role == crate::ownership::ROLE_ADMIN {
                count += 1;
            }
        }
        count
    }

    async fn handle_admin_users(
        &self,
        req: Request,
        path: &str,
        current_user: &str,
        method: &Method,
        res: &mut Response,
    ) -> Result<()> {
        res.headers_mut()
            .insert("cache-control", HeaderValue::from_static("no-store"));
        let Some(manager) = self.user_manager.as_ref() else {
            return admin_json(
                res,
                StatusCode::SERVICE_UNAVAILABLE,
                serde_json::json!({"error": "用户管理需要服务端 YAML 配置文件"}),
            );
        };
        let suffix = path.strip_prefix(ADMIN_USERS_PATH).unwrap_or_default();

        if suffix.is_empty() && method == Method::GET {
            let records = self.auth.read().await.user_records();
            let mut users = Vec::with_capacity(records.len());
            for (username, _) in records {
                users.push(serde_json::json!({
                    "username": username,
                    "role": self.effective_role(&username).await,
                    "current": username == current_user,
                }));
            }
            let anonymous = match self.auth.read().await.anonymous_access() {
                Some(_) => serde_json::json!({"enabled": true, "perm": "ro"}),
                None => serde_json::json!({"enabled": false, "perm": "ro"}),
            };
            return admin_json(
                res,
                StatusCode::OK,
                serde_json::json!({"users": users, "anonymous": anonymous}),
            );
        }

        if suffix.is_empty() && method == Method::POST {
            let input: Option<AdminUserInput> = read_admin_json(req, res).await?;
            let Some(input) = input else { return Ok(()) };
            let username = input.username.unwrap_or_default();
            let password = input.password.unwrap_or_default();
            let role = input.role.unwrap_or_else(|| "user".to_string());
            if role != crate::ownership::ROLE_ADMIN && role != crate::ownership::ROLE_USER {
                return admin_json(
                    res,
                    StatusCode::BAD_REQUEST,
                    serde_json::json!({"error": "无效的角色"}),
                );
            }
            let Some(role_store) = self.role_store.as_ref() else {
                return admin_json(
                    res,
                    StatusCode::SERVICE_UNAVAILABLE,
                    serde_json::json!({"error": "用户管理需要服务端 YAML 配置文件"}),
                );
            };
            let _guard = self.user_mutation_lock.lock().await;
            let current = self.auth.read().await.clone();
            match manager.add_user(&current, &username, &password) {
                Ok(updated) => {
                    self.replace_auth(&current, updated).await;
                    if let Err(err) = role_store.set(&username, &role) {
                        log::error!("Failed to persist role for '{username}': {err}");
                    }
                    log::info!(
                        "Administrator '{current_user}' created user '{username}' with role '{role}'"
                    );
                    return admin_json(
                        res,
                        StatusCode::CREATED,
                        serde_json::json!({"username": username, "role": role}),
                    );
                }
                Err(err) => return admin_user_error(res, err),
            }
        }

        if suffix == "/anonymous" && method == Method::PUT {
            let input: Option<AnonymousInput> = read_admin_json(req, res).await?;
            let Some(input) = input else { return Ok(()) };
            let enabled = input.enabled.unwrap_or(false);
            let _guard = self.user_mutation_lock.lock().await;
            match manager.set_anonymous(enabled) {
                Ok(updated) => {
                    let current = self.auth.read().await.clone();
                    self.replace_auth(&current, updated).await;
                    log::info!(
                        "Administrator '{current_user}' set anonymous access: enabled={enabled}"
                    );
                    return admin_json(
                        res,
                        StatusCode::OK,
                        serde_json::json!({"anonymous": {"enabled": enabled, "perm": "ro"}}),
                    );
                }
                Err(err) => return admin_user_error(res, err),
            }
        }

        let username = suffix.strip_prefix('/').unwrap_or_default();
        if username.is_empty() || username.contains('/') {
            return admin_json(
                res,
                StatusCode::NOT_FOUND,
                serde_json::json!({"error": "接口不存在"}),
            );
        }
        let username = decode_uri(username)
            .ok_or_else(|| anyhow!("Invalid username"))?
            .into_owned();

        if method == Method::PUT {
            let input: Option<AdminUserInput> = read_admin_json(req, res).await?;
            let Some(input) = input else { return Ok(()) };
            let password = input.password.unwrap_or_default();
            let role = input.role;
            if password.is_empty() && role.is_none() {
                return admin_json(
                    res,
                    StatusCode::BAD_REQUEST,
                    serde_json::json!({"error": "没有需要修改的内容"}),
                );
            }
            let _guard = self.user_mutation_lock.lock().await;
            let mut reauth = false;
            if let Some(role) = role.as_deref() {
                if role != crate::ownership::ROLE_ADMIN && role != crate::ownership::ROLE_USER {
                    return admin_json(
                        res,
                        StatusCode::BAD_REQUEST,
                        serde_json::json!({"error": "无效的角色"}),
                    );
                }
                if role != crate::ownership::ROLE_ADMIN && username == current_user {
                    return admin_json(
                        res,
                        StatusCode::BAD_REQUEST,
                        serde_json::json!({"error": "不能降级当前登录账号"}),
                    );
                }
                if !self
                    .auth
                    .read()
                    .await
                    .user_records()
                    .iter()
                    .any(|(name, _)| name == &username)
                {
                    return admin_json(
                        res,
                        StatusCode::NOT_FOUND,
                        serde_json::json!({"error": "用户不存在"}),
                    );
                }
                if self.effective_role(&username).await == crate::ownership::ROLE_ADMIN
                    && role == crate::ownership::ROLE_USER
                    && self.admin_count_effective().await <= 1
                {
                    return admin_json(
                        res,
                        StatusCode::BAD_REQUEST,
                        serde_json::json!({"error": "至少需要保留一个管理员账号"}),
                    );
                }
                let Some(role_store) = self.role_store.as_ref() else {
                    return admin_json(
                        res,
                        StatusCode::SERVICE_UNAVAILABLE,
                        serde_json::json!({"error": "用户管理需要服务端 YAML 配置文件"}),
                    );
                };
                match role_store.set(&username, role) {
                    Ok(()) => {
                        log::info!(
                            "Administrator '{current_user}' changed role of '{username}' to '{role}'"
                        );
                    }
                    Err(err) => return admin_user_error(res, err),
                }
            }
            if !password.is_empty() {
                let current = self.auth.read().await.clone();
                match manager.reset_password(&current, &username, &password) {
                    Ok(updated) => {
                        self.replace_auth(&current, updated).await;
                        log::info!("Administrator '{current_user}' reset password for '{username}'");
                        reauth = username == current_user;
                    }
                    Err(err) => return admin_user_error(res, err),
                }
            }
            return admin_json(
                res,
                StatusCode::OK,
                serde_json::json!({"username": username, "reauth": reauth}),
            );
        }

        if method == Method::DELETE {
            if username == current_user {
                return admin_json(
                    res,
                    StatusCode::BAD_REQUEST,
                    serde_json::json!({"error": "不能删除当前登录账号"}),
                );
            }
            if self.effective_role(&username).await == crate::ownership::ROLE_ADMIN
                && self.admin_count_effective().await <= 1
            {
                return admin_json(
                    res,
                    StatusCode::BAD_REQUEST,
                    serde_json::json!({"error": "至少需要保留一个管理员账号"}),
                );
            }
            let _guard = self.user_mutation_lock.lock().await;
            let current = self.auth.read().await.clone();
            match manager.delete_user(&current, &username) {
                Ok(updated) => {
                    self.replace_auth(&current, updated).await;
                    if let Some(role_store) = self.role_store.as_ref() {
                        let _ = role_store.remove(&username);
                    }
                    log::info!("Administrator '{current_user}' deleted user '{username}'");
                    return admin_json(
                        res,
                        StatusCode::OK,
                        serde_json::json!({"deleted": username}),
                    );
                }
                Err(err) => return admin_user_error(res, err),
            }
        }

        admin_json(
            res,
            StatusCode::METHOD_NOT_ALLOWED,
            serde_json::json!({"error": "不支持的请求方式"}),
        )
    }

    /// Replace the live access rules after a user mutation, carrying over the
    /// share-signing key so existing anonymous download links stay valid.
    async fn replace_auth(&self, current: &AccessControl, mut updated: AccessControl) {
        updated.set_share_secret(current.share_secret());
        *self.auth.write().await = updated;
    }

    fn session_token<'a>(&self, headers: &'a HeaderMap<HeaderValue>) -> Option<&'a str> {
        let cookies = headers.get(COOKIE)?.to_str().ok()?;
        cookies.split(';').find_map(|cookie| {
            let (name, value) = cookie.trim().split_once('=')?;
            (name == SESSION_COOKIE && !value.is_empty()).then_some(value)
        })
    }

    fn session_cookie(&self, value: &str, max_age: u64) -> Result<HeaderValue> {
        let mut cookie = format!(
            "{SESSION_COOKIE}={value}; Path={}; Max-Age={max_age}; HttpOnly; SameSite=Strict",
            self.args.uri_prefix
        );
        if self.args.tls_cert.is_some() {
            cookie.push_str("; Secure");
        }
        Ok(HeaderValue::from_str(&cookie)?)
    }

    fn login_rate_key(&self, addr: Option<SocketAddr>, username: &str) -> String {
        let ip = addr
            .map(|value| value.ip().to_string())
            .unwrap_or_else(|| "unknown".to_string());
        format!("{ip}:{username}")
    }

    fn login_blocked(&self, key: &str) -> bool {
        let now = unix_now().as_secs();
        let attempts = self.login_attempts.lock().unwrap();
        attempts.get(key).is_some_and(|(count, started)| {
            *count >= LOGIN_FAILURE_LIMIT && now.saturating_sub(*started) < LOGIN_FAILURE_WINDOW
        })
    }

    fn record_login_failure(&self, key: String) {
        let now = unix_now().as_secs();
        let mut attempts = self.login_attempts.lock().unwrap();
        if attempts.len() >= 1024 {
            attempts.retain(|_, (_, started)| now.saturating_sub(*started) < LOGIN_FAILURE_WINDOW);
            if attempts.len() >= 1024 {
                attempts.clear();
            }
        }
        let entry = attempts.entry(key).or_insert((0, now));
        if now.saturating_sub(entry.1) >= LOGIN_FAILURE_WINDOW {
            *entry = (1, now);
        } else {
            entry.0 = entry.0.saturating_add(1);
        }
    }

    fn clear_login_failures(&self, key: &str) {
        self.login_attempts.lock().unwrap().remove(key);
    }

    async fn handle_login(
        &self,
        req: Request,
        addr: Option<SocketAddr>,
        res: &mut Response,
    ) -> Result<()> {
        res.headers_mut()
            .insert("cache-control", HeaderValue::from_static("no-store"));
        res.headers_mut().insert(
            "x-content-type-options",
            HeaderValue::from_static("nosniff"),
        );

        if req.uri().query().is_some_and(|query| {
            form_urlencoded::parse(query.as_bytes()).any(|(key, _)| key == "logout")
        }) {
            res.headers_mut()
                .insert(SET_COOKIE, self.session_cookie("", 0)?);
            *res.status_mut() = StatusCode::OK;
            *res.body_mut() = body_full(r#"{"status":"logged_out"}"#);
            return Ok(());
        }

        if !self.auth.read().await.has_users() {
            *res.status_mut() = StatusCode::NOT_FOUND;
            return Ok(());
        }
        if req
            .headers()
            .get(CONTENT_LENGTH)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse::<usize>().ok())
            .is_some_and(|length| length > LOGIN_BODY_LIMIT)
        {
            *res.status_mut() = StatusCode::PAYLOAD_TOO_LARGE;
            return Ok(());
        }
        let body = match Limited::new(req.into_body(), LOGIN_BODY_LIMIT)
            .collect()
            .await
        {
            Ok(body) => body.to_bytes(),
            Err(_) => {
                *res.status_mut() = StatusCode::PAYLOAD_TOO_LARGE;
                return Ok(());
            }
        };
        let params: HashMap<String, String> = form_urlencoded::parse(&body)
            .map(|(key, value)| (key.into_owned(), value.into_owned()))
            .collect();
        let username = params.get("username").map(String::as_str).unwrap_or("");
        let password = params.get("password").map(String::as_str).unwrap_or("");
        if username.is_empty()
            || username.len() > 256
            || password.is_empty()
            || password.len() > 1024
        {
            *res.status_mut() = StatusCode::BAD_REQUEST;
            return Ok(());
        }

        let rate_key = self.login_rate_key(addr, username);
        if self.login_blocked(&rate_key) {
            *res.status_mut() = StatusCode::TOO_MANY_REQUESTS;
            res.headers_mut()
                .insert("retry-after", HeaderValue::from_static("60"));
            return Ok(());
        }
        if !self.auth.read().await.verify_login(username, password) {
            self.record_login_failure(rate_key);
            *res.status_mut() = StatusCode::UNAUTHORIZED;
            *res.body_mut() = body_full(r#"{"error":"invalid_credentials"}"#);
            return Ok(());
        }

        self.clear_login_failures(&rate_key);
        let token = self.auth.read().await.create_session(username)?;
        res.headers_mut()
            .insert(SET_COOKIE, self.session_cookie(&token, 259200)?);
        *res.status_mut() = StatusCode::OK;
        res.headers_mut().insert(
            CONTENT_TYPE,
            HeaderValue::from_static("application/json; charset=utf-8"),
        );
        *res.body_mut() = body_full(serde_json::json!({"user": username}).to_string());
        Ok(())
    }

    async fn auth_reject(&self, res: &mut Response, stale: bool) -> Result<()> {
        set_webdav_headers(res);

        let use_hashed_password = self.auth.read().await.has_hashed_password();
        www_authenticate(res, stale, use_hashed_password)?;
        *res.status_mut() = StatusCode::UNAUTHORIZED;
        Ok(())
    }

    async fn guard_root_contained(&self, path: &Path) -> bool {
        if self.args.allow_symlink {
            return false;
        }
        let mut check_path = path.to_path_buf();
        while fs::symlink_metadata(&check_path).await.is_err() {
            match check_path.parent() {
                Some(parent) => check_path = parent.to_path_buf(),
                None => return true,
            }
        }
        !self.is_root_contained(check_path.as_path()).await
    }

    async fn is_root_contained(&self, path: &Path) -> bool {
        fs::canonicalize(path)
            .await
            .ok()
            .map(|v| v.starts_with(&self.args.serve_path))
            .unwrap_or_default()
    }

    async fn extract_dest(&self, req: &Request, res: &mut Response) -> Option<PathBuf> {
        let headers = req.headers();
        let dest_path = match self
            .extract_destination_header(headers)
            .and_then(|dest| self.resolve_path(&dest))
        {
            Some(dest) => dest,
            None => {
                DufsErrorCode::InvalidDestination.respond(res);
                return None;
            }
        };

        let authorization = headers.get(AUTHORIZATION);
        let request_target = req.uri().to_string();
        let mut guard = self
            .auth
            .read()
            .await
            .guard(
                &dest_path,
                req.method(),
                &request_target,
                authorization,
                None,
                false,
                &self.args.serve_path,
            )
            .await;
        if authorization.is_none() {
            if let Some(token) = self.session_token(headers) {
                if let Some((session_user, session_access)) = self
                    .auth
                    .read()
                    .await
                    .guard_session(token, &dest_path, req.method(), &self.args.serve_path)
                    .await
                {
                    guard = (Some(session_user), session_access, false, false);
                }
            }
        }

        match guard {
            (_, Some(_), _, _) => {}
            _ => {
                DufsErrorCode::Forbidden.respond(res);
                return None;
            }
        };

        let dest = match self.join_path(&dest_path) {
            Some(dest) => dest,
            None => {
                DufsErrorCode::InvalidDestination.respond(res);
                return None;
            }
        };

        Some(dest)
    }

    fn extract_destination_header(&self, headers: &HeaderMap<HeaderValue>) -> Option<String> {
        let dest = headers.get("Destination")?.to_str().ok()?;
        let uri: Uri = dest.parse().ok()?;
        Some(uri.path().to_string())
    }

    fn resolve_path(&self, path: &str) -> Option<String> {
        let path = decode_uri(path)?;
        let path = path.trim_matches('/');
        let mut parts = vec![];
        for comp in Path::new(path).components() {
            if let Component::Normal(v) = comp {
                let v = v.to_string_lossy();
                if cfg!(windows) {
                    let chars: Vec<char> = v.chars().collect();
                    if chars.len() == 2 && chars[1] == ':' && chars[0].is_ascii_alphabetic() {
                        return None;
                    }
                }
                parts.push(v);
            } else {
                return None;
            }
        }
        let new_path = parts.join("/");
        let path_prefix = self.args.path_prefix.as_str();
        if path_prefix.is_empty() {
            return Some(new_path);
        }
        if new_path == path_prefix {
            return Some(String::new());
        }
        new_path
            .strip_prefix(&format!("{path_prefix}/"))
            .map(|v| v.trim_matches('/').to_string())
    }

    fn join_path(&self, path: &str) -> Option<PathBuf> {
        if path.is_empty() {
            return Some(self.args.serve_path.clone());
        }
        let path = if cfg!(windows) {
            path.replace('/', "\\")
        } else {
            path.to_string()
        };
        join_within(&self.args.serve_path, &path)
    }

    /// Path components of `path` relative to the served root, used to resolve
    /// auth rules and filesystem aliases of configured names.
    fn relative_parts<'a>(&self, path: &'a Path) -> Vec<&'a str> {
        path.strip_prefix(&self.args.serve_path)
            .unwrap_or(Path::new(""))
            .components()
            .filter_map(|component| match component {
                Component::Normal(name) => name.to_str(),
                _ => None,
            })
            .collect()
    }

    fn set_item_access(&self, item: &mut PathItem, access: EntryAccess) {
        let readwrite = access.perm.readwrite();
        let restricted = item.is_dir() && access.restricted;
        item.allow_upload = self.args.allow_upload && readwrite;
        item.allow_delete = self.args.allow_delete && readwrite && !restricted;
        item.readonly_descendant = restricted;
    }

    async fn list_dir(
        &self,
        entry_path: &Path,
        base_path: &Path,
        access_paths: &AccessPaths,
    ) -> Result<Vec<PathItem>> {
        let mut paths: Vec<PathItem> = vec![];
        let prefix = self.relative_parts(entry_path);
        if access_paths.perm().indexonly() {
            for name in access_paths.child_names() {
                let entry_path = entry_path.join(name);
                self.add_pathitem(&mut paths, base_path, &entry_path, access_paths, &prefix)
                    .await;
            }
        } else {
            let mut rd = fs::read_dir(entry_path).await?;
            while let Ok(Some(entry)) = rd.next_entry().await {
                let entry_path = entry.path();
                self.add_pathitem(&mut paths, base_path, &entry_path, access_paths, &prefix)
                    .await;
            }
        }
        Ok(paths)
    }

    async fn add_pathitem(
        &self,
        paths: &mut Vec<PathItem>,
        base_path: &Path,
        entry_path: &Path,
        access_paths: &AccessPaths,
        prefix: &[&str],
    ) {
        let base_name = get_file_name(entry_path);
        if let Ok(Some(mut item)) = self.to_pathitem(entry_path, base_path).await {
            if is_hidden(&self.args.hidden, base_name, item.is_dir()) {
                return;
            }
            let access = access_paths
                .entry_access(base_name, prefix, Some(&self.args.serve_path))
                .await;
            self.set_item_access(&mut item, access);
            if let Some(store) = self.owner_store.as_ref() {
                if let Some(key) = self.owner_key(entry_path, item.is_dir()) {
                    item.owner = store.owner_of(&key);
                }
            }
            paths.push(item);
        }
    }

    async fn to_pathitem<P: AsRef<Path>>(&self, path: P, base_path: P) -> Result<Option<PathItem>> {
        let path = path.as_ref();
        let (meta, meta2) = tokio::join!(fs::metadata(&path), fs::symlink_metadata(&path));
        let (meta, meta2) = (meta?, meta2?);
        let is_symlink = meta2.is_symlink();
        if !self.args.allow_symlink && is_symlink && !self.is_root_contained(path).await {
            return Ok(None);
        }
        let is_dir = meta.is_dir();
        let path_type = match (is_symlink, is_dir) {
            (true, true) => PathType::SymlinkDir,
            (false, true) => PathType::Dir,
            (true, false) => PathType::SymlinkFile,
            (false, false) => PathType::File,
        };
        let mtime = match meta.modified().ok().or_else(|| meta.created().ok()) {
            Some(v) => to_timestamp(&v),
            None => 0,
        };
        let size = match path_type {
            PathType::Dir | PathType::SymlinkDir => {
                let mut count = 0;
                let mut entries = tokio::fs::read_dir(&path).await?;
                while let Some(entry) = entries.next_entry().await? {
                    let entry_path = entry.path();
                    let base_name = get_file_name(&entry_path);
                    let is_dir = entry
                        .file_type()
                        .await
                        .map(|v| v.is_dir())
                        .unwrap_or_default();
                    if is_hidden(&self.args.hidden, base_name, is_dir) {
                        continue;
                    }
                    count += 1;
                    if count >= MAX_SUBPATHS_COUNT {
                        break;
                    }
                }
                count
            }
            PathType::File | PathType::SymlinkFile => meta.len(),
        };
        let rel_path = path.strip_prefix(base_path)?;
        let name = normalize_path(rel_path);
        Ok(Some(PathItem {
            path_type,
            name,
            mtime,
            size,
            allow_upload: false,
            allow_delete: false,
            readonly_descendant: false,
            owner: None,
        }))
    }
}

#[derive(Debug, Serialize, PartialEq)]
pub enum DataKind {
    Index,
    Edit,
    View,
}

#[derive(Debug, Deserialize)]
struct AdminUserInput {
    username: Option<String>,
    password: Option<String>,
    role: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AnonymousInput {
    enabled: Option<bool>,
    // 保留字段以兼容旧前端请求体，后端固定匿名只读
    #[allow(dead_code)]
    perm: Option<String>,
}

async fn read_admin_json<T: for<'de> Deserialize<'de>>(
    req: Request,
    res: &mut Response,
) -> Result<Option<T>> {
    if req
        .headers()
        .get(CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<usize>().ok())
        .is_some_and(|length| length > LOGIN_BODY_LIMIT)
    {
        *res.status_mut() = StatusCode::PAYLOAD_TOO_LARGE;
        return Ok(None);
    }
    let body = match Limited::new(req.into_body(), LOGIN_BODY_LIMIT)
        .collect()
        .await
    {
        Ok(body) => body.to_bytes(),
        Err(_) => {
            *res.status_mut() = StatusCode::PAYLOAD_TOO_LARGE;
            return Ok(None);
        }
    };
    match serde_json::from_slice(&body) {
        Ok(value) => Ok(Some(value)),
        Err(_) => {
            admin_json(
                res,
                StatusCode::BAD_REQUEST,
                serde_json::json!({"error": "请求数据格式不正确"}),
            )?;
            Ok(None)
        }
    }
}

/// 403 response for normal users touching items they do not own.
fn respond_ownership_denied(res: &mut Response) {
    *res.status_mut() = StatusCode::FORBIDDEN;
    *res.body_mut() = body_full("只能删除、移动或覆盖自己上传/新建的内容".to_string());
}

fn admin_json(res: &mut Response, status: StatusCode, value: serde_json::Value) -> Result<()> {
    *res.status_mut() = status;
    res.headers_mut().insert(
        CONTENT_TYPE,
        HeaderValue::from_static("application/json; charset=utf-8"),
    );
    res.headers_mut()
        .insert("cache-control", HeaderValue::from_static("no-store"));
    *res.body_mut() = body_full(serde_json::to_string(&value)?);
    Ok(())
}

fn admin_user_error(res: &mut Response, err: anyhow::Error) -> Result<()> {
    let message = err.to_string();
    let status = if message.contains("已存在") {
        StatusCode::CONFLICT
    } else if message.contains("不存在") {
        StatusCode::NOT_FOUND
    } else if message.contains("无法读取") || message.contains("配置文件") {
        StatusCode::INTERNAL_SERVER_ERROR
    } else {
        StatusCode::BAD_REQUEST
    };
    admin_json(res, status, serde_json::json!({"error": message}))
}

#[derive(Debug, Serialize)]
pub struct IndexData {
    pub href: String,
    pub kind: DataKind,
    pub uri_prefix: String,
    pub allow_upload: bool,
    pub allow_delete: bool,
    pub allow_search: bool,
    pub allow_archive: bool,
    pub dir_exists: bool,
    pub auth: bool,
    pub user: Option<String>,
    pub admin: bool,
    pub site_name: Option<String>,
    pub site_logo: Option<String>,
    pub paths: Vec<PathItem>,
}

#[derive(Debug, Serialize, Eq, PartialEq, Ord, PartialOrd)]
pub struct PathItem {
    pub path_type: PathType,
    pub name: String,
    pub mtime: u64,
    pub size: u64,
    pub allow_upload: bool,
    pub allow_delete: bool,
    pub readonly_descendant: bool,
    /// Owner recorded when the item was uploaded/created through the UI.
    /// `None` means unknown (pre-existing or created outside the UI).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
}

impl PathItem {
    pub fn is_dir(&self) -> bool {
        self.path_type == PathType::Dir || self.path_type == PathType::SymlinkDir
    }

    pub fn to_dav_xml(&self, prefix: &str) -> String {
        let mtime = match Utc.timestamp_millis_opt(self.mtime as i64) {
            LocalResult::Single(v) => format!("{}", v.format("%a, %d %b %Y %H:%M:%S GMT")),
            _ => String::new(),
        };
        let mut href = encode_uri(&format!("{}{}", prefix, self.name));
        if self.is_dir() && !href.ends_with('/') {
            href.push('/');
        }
        let displayname = escape_str_pcdata(self.base_name());
        match self.path_type {
            PathType::Dir | PathType::SymlinkDir => format!(
                r#"<D:response>
<D:href>{href}</D:href>
<D:propstat>
<D:prop>
<D:displayname>{displayname}</D:displayname>
<D:getlastmodified>{mtime}</D:getlastmodified>
<D:resourcetype><D:collection/></D:resourcetype>
</D:prop>
<D:status>HTTP/1.1 200 OK</D:status>
</D:propstat>
</D:response>"#
            ),
            PathType::File | PathType::SymlinkFile => format!(
                r#"<D:response>
<D:href>{href}</D:href>
<D:propstat>
<D:prop>
<D:displayname>{displayname}</D:displayname>
<D:getcontentlength>{}</D:getcontentlength>
<D:getlastmodified>{mtime}</D:getlastmodified>
<D:resourcetype></D:resourcetype>
</D:prop>
<D:status>HTTP/1.1 200 OK</D:status>
</D:propstat>
</D:response>"#,
                self.size
            ),
        }
    }

    pub fn base_name(&self) -> &str {
        self.name.split('/').next_back().unwrap_or_default()
    }

    pub fn sort_by_name(&self, other: &Self) -> Ordering {
        match self.path_type.cmp(&other.path_type) {
            Ordering::Equal => {
                alphanumeric_sort::compare_str(self.name.to_lowercase(), other.name.to_lowercase())
            }
            v => v,
        }
    }

    pub fn sort_by_mtime(&self, other: &Self) -> Ordering {
        match self.path_type.cmp(&other.path_type) {
            Ordering::Equal => self.mtime.cmp(&other.mtime),
            v => v,
        }
    }

    pub fn sort_by_size(&self, other: &Self) -> Ordering {
        match self.path_type.cmp(&other.path_type) {
            Ordering::Equal => self.size.cmp(&other.size),
            v => v,
        }
    }
}

#[derive(Debug, Serialize, Clone, Copy, Eq, PartialEq)]
pub enum PathType {
    Dir,
    SymlinkDir,
    File,
    SymlinkFile,
}

impl PathType {
    pub fn is_dir(&self) -> bool {
        matches!(self, Self::Dir | Self::SymlinkDir)
    }
}

impl Ord for PathType {
    fn cmp(&self, other: &Self) -> Ordering {
        let to_value = |t: &Self| -> u8 {
            if matches!(t, Self::Dir | Self::SymlinkDir) {
                0
            } else {
                1
            }
        };
        to_value(self).cmp(&to_value(other))
    }
}
impl PartialOrd for PathType {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Debug, Serialize)]
struct EditData {
    href: String,
    kind: DataKind,
    uri_prefix: String,
    allow_upload: bool,
    allow_delete: bool,
    auth: bool,
    user: Option<String>,
    editable: bool,
    admin: bool,
    site_name: Option<String>,
    site_logo: Option<String>,
}

fn to_timestamp(time: &SystemTime) -> u64 {
    time.duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn normalize_path<P: AsRef<Path>>(path: P) -> String {
    let path = path.as_ref().to_str().unwrap_or_default();
    if cfg!(windows) {
        path.replace('\\', "/")
    } else {
        path.to_string()
    }
}

async fn ensure_path_parent(path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        if fs::symlink_metadata(parent).await.is_err() {
            fs::create_dir_all(&parent).await?;
        }
    }
    Ok(())
}

fn add_cors(res: &mut Response) {
    res.headers_mut()
        .typed_insert(AccessControlAllowOrigin::ANY);
    res.headers_mut()
        .typed_insert(AccessControlAllowCredentials);
    res.headers_mut().insert(
        "Access-Control-Allow-Methods",
        HeaderValue::from_static("*"),
    );
    res.headers_mut().insert(
        "Access-Control-Allow-Headers",
        HeaderValue::from_static("Authorization,*"),
    );
    res.headers_mut().insert(
        "Access-Control-Expose-Headers",
        HeaderValue::from_static("Authorization,X-Dufs-Error-Code,*"),
    );
}

fn res_multistatus(res: &mut Response, content: &str) {
    *res.status_mut() = StatusCode::MULTI_STATUS;
    res.headers_mut().insert(
        "content-type",
        HeaderValue::from_static("application/xml; charset=utf-8"),
    );
    *res.body_mut() = body_full(format!(
        r#"<?xml version="1.0" encoding="utf-8" ?>
<D:multistatus xmlns:D="DAV:">
{content}
</D:multistatus>"#,
    ));
}

async fn zip_dir<W: AsyncWrite + Unpin>(
    writer: &mut W,
    dir: &Path,
    access_paths: AccessPaths,
    hidden: &[String],
    compression: CompressionLevel,
    follow_symlinks: bool,
    serve_path: PathBuf,
    running: Arc<AtomicBool>,
) -> Result<()> {
    let hidden = Arc::new(hidden.to_vec());
    let zip_paths = tokio::task::spawn(collect_dir_entries(
        access_paths,
        running,
        dir.to_path_buf(),
        hidden,
        follow_symlinks,
        serve_path,
        move |x| {
            // Include both files and directories. Symbolic links are already
            // resolved by `follow_links`, so `file_type` reports the target's
            // type.
            x.path().symlink_metadata().is_ok() && {
                let file_type = x.file_type();
                file_type.is_file() || file_type.is_dir()
            }
        },
    ))
    .await?;
    let mut zip = ZipWriter::new(&mut *writer).with_compression_level(compression);
    for zip_path in zip_paths.into_iter() {
        let filename = match zip_path
            .strip_prefix(dir)
            .ok()
            .and_then(|v| v.to_str())
            .map(|v| v.replace(MAIN_SEPARATOR, "/"))
        {
            Some(v) => v,
            None => continue,
        };
        // Follow symlinks so that a symlinked entry records the permissions
        // and modification time of its target.
        let meta = match tokio::fs::metadata(&zip_path).await {
            Ok(v) => v,
            Err(_) => continue,
        };
        if meta.is_dir() {
            let options = EntryOptions::from_path_following(&zip_path).await?;
            zip.add_directory(&filename, &options).await?;
        } else {
            zip.add_file(&filename, &zip_path).await?;
        }
    }
    zip.finish().await?;
    Ok(())
}

fn extract_cache_headers(meta: &Metadata) -> Option<(ETag, LastModified)> {
    let mtime = meta.modified().ok().or_else(|| meta.created().ok())?;
    let timestamp = to_timestamp(&mtime);
    let size = meta.len();
    let etag = format!(r#""{timestamp}-{size}""#).parse::<ETag>().ok()?;
    let last_modified = LastModified::from(mtime);
    Some((etag, last_modified))
}

/// Load the persisted anonymous share-signing key, creating it on first run.
/// The file holds 64 hex chars and is readable only by the owner.
fn load_or_create_share_secret(path: &Path) -> Result<[u8; 32]> {
    if let Ok(text) = std::fs::read_to_string(path) {
        let bytes = hex::decode(text.trim())?;
        return <[u8; 32]>::try_from(bytes.as_slice())
            .map_err(|_| anyhow!("分享链接签名密钥长度不正确"));
    }
    let secret = crate::auth::random_share_secret();
    std::fs::write(path, hex::encode(secret))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(secret)
}

fn status_not_found(res: &mut Response) {
    *res.status_mut() = StatusCode::NOT_FOUND;
    *res.body_mut() = body_full("未找到");
}

fn status_no_content(res: &mut Response) {
    *res.status_mut() = StatusCode::NO_CONTENT;
}

fn set_content_disposition(res: &mut Response, inline: bool, filename: &str) -> Result<()> {
    let kind = if inline { "inline" } else { "attachment" };
    let filename: String = filename
        .chars()
        .map(|ch| {
            if ch.is_ascii_control() && ch != '\t' {
                ' '
            } else {
                ch
            }
        })
        .collect();
    let value = if filename.is_ascii() {
        HeaderValue::from_str(&format!("{kind}; filename=\"{filename}\"",))?
    } else {
        HeaderValue::from_str(&format!(
            "{kind}; filename=\"{}\"; filename*=UTF-8''{}",
            filename,
            encode_uri(&filename),
        ))?
    };
    res.headers_mut().insert(CONTENT_DISPOSITION, value);
    Ok(())
}

fn is_hidden(hidden: &[String], file_name: &str, is_dir: bool) -> bool {
    hidden.iter().any(|v| {
        if is_dir {
            if let Some(x) = v.strip_suffix('/') {
                return glob(x, file_name);
            }
        }
        glob(v, file_name)
    })
}

fn set_webdav_headers(res: &mut Response) {
    res.headers_mut().insert(
        "Allow",
        HeaderValue::from_static(
            "GET,HEAD,PUT,OPTIONS,DELETE,PATCH,PROPFIND,COPY,MOVE,CHECKAUTH,LOGOUT",
        ),
    );
    res.headers_mut()
        .insert("DAV", HeaderValue::from_static("1, 2, 3"));
}

async fn get_content_type(path: &Path) -> Result<String> {
    let mut buffer: Vec<u8> = vec![];
    fs::File::open(path)
        .await?
        .take(1024)
        .read_to_end(&mut buffer)
        .await?;
    let mime = mime_guess::from_path(path).first();
    let is_text = content_inspector::inspect(&buffer).is_text();
    let content_type = if is_text {
        let mut detector = chardetng::EncodingDetector::new(chardetng::Iso2022JpDetection::Allow);
        detector.feed(&buffer, buffer.len() < 1024);
        let enc = detector.guess(None, chardetng::Utf8Detection::Allow);
        let charset = format!("; charset={}", enc.name());
        match mime {
            Some(m) => format!("{m}{charset}"),
            None => format!("text/plain{charset}"),
        }
    } else {
        match mime {
            Some(m) => m.to_string(),
            None => "application/octet-stream".into(),
        }
    };
    Ok(content_type)
}

fn parse_upload_offset(headers: &HeaderMap<HeaderValue>, size: u64) -> Result<Option<u64>> {
    let value = match headers.get("x-update-range") {
        Some(v) => v,
        None => return Ok(None),
    };
    let err = || anyhow!("Invalid X-Update-Range Header");
    let value = value.to_str().map_err(|_| err())?;
    if value == "append" {
        return Ok(Some(size));
    }
    // use the first range
    let ranges = parse_range(value, size).ok_or_else(err)?;
    let (start, _) = ranges.first().ok_or_else(err)?;
    Ok(Some(*start))
}

async fn sha256_file(path: &Path) -> Result<String> {
    let mut file = fs::File::open(path).await?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 8192];

    loop {
        let bytes_read = file.read(&mut buffer).await?;
        if bytes_read == 0 {
            break;
        }
        hasher.update(&buffer[..bytes_read]);
    }

    let result = hasher.finalize();
    Ok(hex::encode(result))
}

fn has_query_flag(query_params: &HashMap<String, String>, name: &str) -> bool {
    query_params
        .get(name)
        .map(|v| v.is_empty())
        .unwrap_or_default()
}

async fn collect_dir_entries<F>(
    access_paths: AccessPaths,
    running: Arc<AtomicBool>,
    path: PathBuf,
    hidden: Arc<Vec<String>>,
    follow_symlinks: bool,
    serve_path: PathBuf,
    include_entry: F,
) -> Vec<PathBuf>
where
    F: Fn(&DirEntry) -> bool,
{
    let mut paths: Vec<PathBuf> = vec![];
    for dir in access_paths.entry_paths(&path) {
        let mut it = WalkDir::new(&dir).follow_links(true).into_iter();
        it.next();
        while let Some(entry) = it.next() {
            if !running.load(atomic::Ordering::SeqCst) {
                break;
            }
            let entry = match entry {
                Ok(v) => v,
                Err(_) => continue,
            };
            let entry_path = entry.path();
            let base_name = get_file_name(entry_path);
            let is_dir = entry.file_type().is_dir();
            if is_hidden(&hidden, base_name, is_dir) {
                if is_dir {
                    it.skip_current_dir();
                }
                continue;
            }

            if !follow_symlinks
                && !fs::canonicalize(entry_path)
                    .await
                    .ok()
                    .map(|v| v.starts_with(&serve_path))
                    .unwrap_or_default()
            {
                // We walked outside the server's root. This could only have
                // happened if we followed a symlink, and hence we only allow it
                // if allow_symlink is enabled, otherwise we skip this entry.
                if is_dir {
                    it.skip_current_dir();
                }
                continue;
            }
            if !include_entry(&entry) {
                continue;
            }
            paths.push(entry_path.to_path_buf());
        }
    }
    paths
}
