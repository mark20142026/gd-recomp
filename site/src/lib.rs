//! gd.lomira.top: Mark's private site. Without the password nothing but the question for it is ever sent. Also passes the game's own
//! requests on to its servers, which browsers may not call themselves. Nothing is stored or logged: sign-ins carry a password hash.
use hmac::{Hmac, Mac};
use worker::*;

const DAYS: u64 = 180; const COOKIE: &str = "gd";
const ASK: &str = r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta name="robots" content="noindex"><title>Private</title><style>
html{background:#111;color:#fff;font:17px/1.4 system-ui,sans-serif}body{margin:0;min-height:100dvh;display:grid;place-items:center}form{width:min(320px,86vw);display:grid;gap:12px}label{font-weight:600}
input,button{font:inherit;padding:13px;border:2px solid #fff;border-radius:0;background:#111;color:#fff;box-sizing:border-box;width:100%}button{background:#fff;color:#111;font-weight:600;cursor:pointer}:focus-visible{outline:3px solid #fff;outline-offset:3px}p{margin:0}</style></head>
<body><form method="post" action="/enter"><label for="p">Password</label><input id="p" name="password" type="password" autocomplete="current-password" required autofocus><button>Open</button><p role="alert">MESSAGE</p></form></body></html>"#;

fn sign(key: &str, text: &str) -> Vec<u8> { let mut m = Hmac::<sha2::Sha256>::new_from_slice(key.as_bytes()).unwrap(); m.update(text.as_bytes()); m.finalize().into_bytes().to_vec() }
fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }
/// Takes the same time whatever is wrong.
fn same(a: &[u8], b: &[u8]) -> bool { a.len() == b.len() && a.iter().zip(b).fold(0, |d, (x, y)| d | (x ^ y)) == 0 }
fn ticket(password: &str, until: u64) -> String { format!("{until}.{}", hex(&sign(password, &format!("ticket {until}")))) }
fn admitted(r: &Request, password: &str, now: u64) -> bool {
    let c = r.headers().get("cookie").ok().flatten().unwrap_or_default(); let Some(t) = c.split(';').find_map(|p| p.trim().strip_prefix("gd=").map(String::from)) else { return false };
    let Some(until) = t.split_once('.').and_then(|(u, _)| u.parse::<u64>().ok()) else { return false }; until > now && same(ticket(password, until).as_bytes(), t.as_bytes())
}
fn question(message: &str, status: u16) -> Result<Response> { let mut r = Response::from_html(ASK.replace("MESSAGE", message))?.with_status(status); let h = r.headers_mut(); for (k, v) in [("cache-control", "no-store"), ("x-frame-options", "DENY"), ("referrer-policy", "no-referrer"), ("content-security-policy", "default-src 'none'; style-src 'unsafe-inline'; form-action 'self'")] { h.set(k, v)? } Ok(r) }
fn form(body: &str, name: &str) -> String { url::form_urlencoded::parse(body.as_bytes()).find(|(k, _)| k == name).map(|(_, v)| v.into_owned()).unwrap_or_default() }

async fn enter(mut r: Request, env: &Env, password: &str, now: u64) -> Result<Response> {
    let who = r.headers().get("cf-connecting-ip")?.unwrap_or_default();
    if let Ok(l) = env.rate_limiter("TRIES") { if !l.limit(who).await?.success { return question("Too many tries. Wait a minute.", 429) } }
    let given = form(&r.text().await?, "password"); if !same(&sign("compare", &given), &sign("compare", password)) { return question("That is not it.", 401) }
    let h = Headers::new(); h.set("location", "/")?; h.set("cache-control", "no-store")?; h.set("set-cookie", &format!("{COOKIE}={}; Path=/; Max-Age={}; HttpOnly; Secure; SameSite=Strict", ticket(password, now + DAYS * 86400), DAYS * 86400))?;
    Ok(Response::empty()?.with_status(303).with_headers(h))
}

// ---- the game's requests ----
const GAME: &[&str] = &["www.boomlings.com", "robtopgames.org", "www.robtopgames.org", "robtopgames.net", "www.robtopgames.net", "robtopgames.com", "www.robtopgames.com"];
const FILES: &[&str] = &["geometrydashfiles.b-cdn.net", "geometrydashcontent.b-cdn.net", "newgrounds.com", "www.newgrounds.com"];
async fn relay(mut r: Request, u: &Url) -> Result<Response> {
    let Some(t) = u.query_pairs().find(|(k, _)| k == "u").and_then(|(_, v)| Url::parse(&v).ok()) else { return Response::error("no address", 400) };
    let host = t.host_str().unwrap_or(""); let post = r.method() == Method::Post; let game = GAME.contains(&host); let files = FILES.contains(&host) || host.ends_with(".ngfiles.com");
    if !matches!(t.scheme(), "https" | "http") || t.username() != "" || t.port().is_some() || !(game && (!post || t.path().ends_with(".php")) || files && !post) { return Response::error("not one of the game's servers", 403) }
    let h = Headers::new(); h.set("user-agent", "")?; h.set("accept", "*/*")?; let mut i = RequestInit::new(); // as the game's own program does it
    if post { let b = r.bytes().await?; if b.len() > 32 << 20 { return Response::error("too large", 413) } h.set("content-type", "application/x-www-form-urlencoded")?; i.with_method(Method::Post).with_body(Some(js_sys::Uint8Array::from(&b[..]).into())); } i.with_headers(h);
    let mut a = Fetch::Request(Request::new_with_init(t.as_str(), &i)?).send().await?; let h = Headers::new(); h.set("cache-control", if files { "private, max-age=86400" } else { "no-store" })?; h.set("content-type", "application/octet-stream")?; h.set("cross-origin-resource-policy", "same-origin")?;
    let s = a.status_code(); Ok(Response::from_bytes(a.bytes().await?)?.with_status(s).with_headers(h))
}

/// Big files lie there packed already (name.br).
const PACKED: &[&str] = &["/gd.wasm", "/image.bin", "/rebase.bin", "/files.txt", "/gd.js"];
async fn file(r: Request, u: &Url, env: &Env) -> Result<Response> {
    let p = if u.path() == "/" { "/index.html" } else { u.path() }; let packed = PACKED.contains(&p); let mut to = u.clone(); to.set_path(p); if packed { to.set_path(&format!("{p}.br")); } to.set_query(None);
    let h = Headers::new(); if let Some(t) = r.headers().get("if-none-match")? { h.set("if-none-match", &t)? } let mut i = RequestInit::new(); i.with_headers(h); let a = env.assets("ASSETS")?.fetch(to.as_str(), Some(i)).await?;
    let h = a.headers().clone(); let found = matches!(a.status_code(), 200 | 304);
    if packed { h.set("content-encoding", "br")?; h.set("content-type", if p.ends_with(".wasm") { "application/wasm" } else if p.ends_with(".js") { "text/javascript" } else { "application/octet-stream" })?; h.delete("content-length")? }
    h.set("cache-control", if found && (u.query().is_some_and(|q| q.starts_with("v=")) || p.starts_with("/Resources/")) { "private, max-age=31536000, immutable" } else { "private, no-cache" })?;
    for (k, v) in [("cross-origin-opener-policy", "same-origin"), ("cross-origin-embedder-policy", "require-corp"), ("cross-origin-resource-policy", "same-origin"), ("x-robots-tag", "noindex"), ("x-content-type-options", "nosniff"), ("referrer-policy", "no-referrer")] { h.set(k, v)? }
    let a = a.with_headers(h); Ok(if packed { a.with_encode_body(EncodeBody::Manual) } else { a })
}

#[event(fetch)]
async fn fetch(r: Request, env: Env, _: Context) -> Result<Response> {
    let Ok(password) = env.secret("PASSWORD").map(|s| s.to_string()) else { return Response::error("The password is not set up yet.", 503) }; if password.chars().count() < 8 { return Response::error("The password is too short.", 503) }
    let (u, now) = (r.url()?, Date::now().as_millis() / 1000);
    if u.path() == "/enter" && r.method() == Method::Post { return enter(r, &env, &password, now).await }
    if !admitted(&r, &password, now) { return if matches!(u.path(), "/" | "/index.html") { question("", 200) } else { Response::error("Password needed", 401) } }
    if u.path() == "/relay" { return relay(r, &u).await.or_else(|_| Response::error("the game's server did not answer", 502)) }
    if r.method() != Method::Get && r.method() != Method::Head { return Response::error("no", 405) }
    file(r, &u, &env).await
}
