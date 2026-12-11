// SPDX-License-Identifier: Apache-2.0
//! Asking the sellers: JLCPCB's public part search (the one its own web page uses, asked slowly, one
//! question every few seconds), DigiKey's Product Information API and Mouser's Search API, each of
//! the two with the user's own key. Every answer is kept on disk
//! (`~/.cache/sourcecraft/<seller>/`), so a part is looked up once a day at most.

use crate::json::Json;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

const SEARCH_URL: &str = "https://jlcpcb.com/api/overseas-pcb-order/v1/shoppingCart/smtGood/selectSmtComponentList/v2";
/// Seconds kept between two questions to JLCPCB's search, whoever asked.
const INTERVAL: f64 = 3.0;

fn cache_dir(seller: &str) -> PathBuf {
    let home = std::env::var("HOME").or_else(|_| std::env::var("LOCALAPPDATA")).unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".cache").join("sourcecraft").join(seller)
}

fn hash(text: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.bytes() {
        h = (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// Keep `seconds` between two questions to a seller, whoever asked the one before (another session
/// of the same user too: the time of the last question is a file in the seller's folder).
fn keep_distance(dir: &std::path::Path, seconds: f64, asked: &str) {
    let stamp = dir.join("last-request");
    if let Some(age) = std::fs::metadata(&stamp).and_then(|m| m.modified()).ok().and_then(|t| SystemTime::now().duration_since(t).ok()) {
        let wait = seconds - age.as_secs_f64();
        if wait > 0.0 {
            std::thread::sleep(Duration::from_secs_f64(wait));
        }
    }
    let _ = std::fs::write(&stamp, asked);
}

/// A key of the user's own: from the environment, or on macOS from a keychain item.
fn secret(env: &str, service: &str, account: &str) -> Option<String> {
    std::env::var(env).ok().filter(|v| !v.is_empty()).or_else(|| {
        if !cfg!(target_os = "macos") {
            return None;
        }
        let o = Command::new("security").args(["find-generic-password", "-s", service, "-a", account, "-w"]).output().ok()?;
        o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string()).filter(|v| !v.is_empty())
    })
}

/// Ask JLCPCB's part search, or the answer kept from an earlier question. The second value says
/// whether the maker was asked now.
pub fn jlcpcb_search(keyword: &str, cache_days: f64) -> Result<(Json, bool), String> {
    let dir = cache_dir("jlcpcb");
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let file = dir.join(format!("{}.json", hash(keyword)));
    let fresh = |f: &PathBuf, max: Duration| std::fs::metadata(f).and_then(|m| m.modified()).ok().and_then(|t| SystemTime::now().duration_since(t).ok()).map(|age| age < max).unwrap_or(false);
    if fresh(&file, Duration::from_secs_f64(cache_days * 86400.0)) {
        if let Ok(j) = std::fs::read_to_string(&file).map_err(|e| e.to_string()).and_then(|t| Json::parse(&t)) {
            return Ok((j, false));
        }
    }
    keep_distance(&dir, INTERVAL, keyword);
    let body = Json::obj(vec![("keyword", keyword.into()), ("currentPage", 1usize.into()), ("pageSize", 25usize.into())]).write();
    let out = Command::new("curl")
        .args(["-s", "-m", "40", "-X", "POST", SEARCH_URL, "-H", "Content-Type: application/json", "-H", "Accept: application/json"])
        .args(["-A", concat!("sourcecraft/", env!("CARGO_PKG_VERSION"), " (part lookup, one request every few seconds)"), "-d", &body])
        .output()
        .map_err(|e| format!("curl: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let j = Json::parse(&text).map_err(|_| "the maker's part search did not answer as expected: stop and try later".to_string())?;
    if j.get("code").and_then(|c| c.as_f64()) != Some(200.0) {
        return Err(format!("the maker's part search refused: {}", j.get("message").and_then(|m| m.as_str()).unwrap_or("no reason given")));
    }
    let _ = std::fs::write(&file, &text);
    Ok((j, true))
}

/// The DigiKey token, kept while it is good.
static TOKEN: Mutex<Option<(String, Instant)>> = Mutex::new(None);

/// Client id and secret of the user's DigiKey API application: from the environment
/// (DIGIKEY_CLIENT_ID, DIGIKEY_CLIENT_SECRET), or on macOS from the keychain items
/// `digikey-api` with accounts `client_id` and `client_secret`.
fn credentials() -> Option<(String, String)> {
    Some((secret("DIGIKEY_CLIENT_ID", "digikey-api", "client_id")?, secret("DIGIKEY_CLIENT_SECRET", "digikey-api", "client_secret")?))
}

/// Is there a key to ask DigiKey with?
pub fn digikey_ready() -> bool {
    credentials().is_some()
}

fn base() -> &'static str {
    if std::env::var("DIGIKEY_SANDBOX").is_ok() {
        "https://sandbox-api.digikey.com"
    } else {
        "https://api.digikey.com"
    }
}

/// Run curl with its options given on standard input, so that keys never show in a process list.
fn curl(config: &str) -> Result<(u16, String), String> {
    let mut child = Command::new("curl").args(["-s", "-m", "30", "-w", "\n%{http_code}", "-K", "-"]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().map_err(|e| format!("curl: {e}"))?;
    child.stdin.take().ok_or("curl: no input")?.write_all(config.as_bytes()).map_err(|e| e.to_string())?;
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let (body, code) = text.rsplit_once('\n').unwrap_or((&text, "0"));
    Ok((code.trim().parse().unwrap_or(0), body.to_string()))
}

fn token() -> Result<Option<String>, String> {
    let Some((id, secret)) = credentials() else { return Ok(None) };
    let mut held = TOKEN.lock().map_err(|e| e.to_string())?;
    if let Some((t, since)) = held.as_ref() {
        if since.elapsed() < Duration::from_secs(480) {
            return Ok(Some(t.clone()));
        }
    }
    let cfg = format!("url = \"{}/v1/oauth2/token\"\nrequest = \"POST\"\ndata = \"grant_type=client_credentials&client_id={id}&client_secret={secret}\"\n", base());
    let (code, body) = curl(&cfg)?;
    let t = Json::parse(&body).ok().and_then(|j| j.get("access_token").and_then(|t| t.as_str()).map(String::from));
    match t {
        Some(t) if code == 200 => {
            *held = Some((t.clone(), Instant::now()));
            Ok(Some(t))
        }
        _ => Err(format!("DigiKey did not give a token (HTTP {code}): check the client id and secret")),
    }
}

/// The headers every DigiKey request carries, as lines of a curl configuration.
fn digikey_headers(token: &str, id: &str) -> String {
    let site = std::env::var("DIGIKEY_SITE").unwrap_or_else(|_| "US".into());
    let currency = std::env::var("DIGIKEY_CURRENCY").unwrap_or_else(|_| "USD".into());
    format!("header = \"Authorization: Bearer {token}\"\nheader = \"X-DIGIKEY-Client-Id: {id}\"\nheader = \"X-DIGIKEY-Locale-Site: {site}\"\nheader = \"X-DIGIKEY-Locale-Language: en\"\nheader = \"X-DIGIKEY-Locale-Currency: {currency}\"\nheader = \"Accept: application/json\"\n")
}

/// Is every packaging of the product sold by another through DigiKey's marketplace?
fn marketplace_only(p: &Json) -> bool {
    let vars = p.get("ProductVariations").map(|v| v.as_arr()).unwrap_or(&[]);
    !vars.is_empty() && vars.iter().all(|v| v.get("MarketPlace").and_then(|m| m.as_bool()).unwrap_or(false))
}

/// The products of a word search that carry exactly the number asked for (the maker's, or
/// DigiKey's own for one of its packagings), each maker's once. Those DigiKey sells itself go
/// before those of its marketplace, which are left out when there is one of DigiKey's own.
pub fn exact_products(answer: &Json, code: &str) -> Vec<Json> {
    let mut out: Vec<Json> = Vec::new();
    let s = |v: Option<&Json>| v.and_then(|x| x.as_str()).unwrap_or("").to_string();
    for list in ["ExactMatches", "Products"] {
        for p in answer.get(list).map(|l| l.as_arr()).unwrap_or(&[]) {
            let own = s(p.get("ManufacturerProductNumber")).eq_ignore_ascii_case(code);
            let packaging = p.get("ProductVariations").map(|v| v.as_arr()).unwrap_or(&[]).iter().any(|v| s(v.get("DigiKeyProductNumber")).eq_ignore_ascii_case(code));
            let maker = s(p.path(&["Manufacturer", "Name"]));
            if (own || packaging) && !out.iter().any(|o| s(o.path(&["Manufacturer", "Name"])) == maker) {
                out.push(p.clone());
            }
        }
    }
    if out.iter().any(|p| !marketplace_only(p)) {
        out.retain(|p| !marketplace_only(p));
    }
    out
}

/// One product by DigiKey or manufacturer part number, from disk when asked before. The answer
/// holds `Product` when DigiKey has one product of the number, `Products` when several makers
/// have a part of that number (the caller picks by maker), and nothing when it has none. DigiKey's
/// look-up by number refuses a number several makers share: the word search is asked then.
pub fn digikey_product(code: &str, cache_days: f64) -> Result<Option<(Json, bool)>, String> {
    let dir = cache_dir("digikey");
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let file = dir.join(format!("{}.json", hash(code)));
    let fresh = std::fs::metadata(&file).and_then(|m| m.modified()).ok().and_then(|t| SystemTime::now().duration_since(t).ok()).map(|age| age.as_secs_f64() < cache_days * 86400.0).unwrap_or(false);
    if fresh {
        if let Ok(j) = std::fs::read_to_string(&file).map_err(|e| e.to_string()).and_then(|t| Json::parse(&t)) {
            // A "not found" is asked again: it costs little, and the part may have come since.
            if j.get("Product").is_some() || j.get("Products").is_some() {
                return Ok(Some((j, false)));
            }
        }
    }
    let Some(token) = token()? else { return Ok(None) };
    let (id, _) = credentials().ok_or("DigiKey key missing")?;
    let escaped: String = code.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    let cfg = format!("url = \"{}/products/v4/search/{escaped}/productdetails\"\n{}", base(), digikey_headers(&token, &id));
    std::thread::sleep(Duration::from_millis(400));
    let (status, body) = curl(&cfg)?;
    let j = match status {
        200 => Json::parse(&body)?,
        404 => {
            // Not one product of that number: none, or several makers' (which the look-up by
            // number does not tell apart). The word search lists them.
            let ask = Json::obj(vec![("Keywords", code.into()), ("Limit", 10.0.into()), ("Offset", 0.0.into())]).write().replace('\\', "\\\\").replace('"', "\\\"");
            let cfg = format!("url = \"{}/products/v4/search/keyword\"\nrequest = \"POST\"\nheader = \"Content-Type: application/json\"\ndata = \"{ask}\"\n{}", base(), digikey_headers(&token, &id));
            std::thread::sleep(Duration::from_millis(400));
            let (status, body) = curl(&cfg)?;
            if status != 200 {
                return Err(format!("DigiKey's search answered HTTP {status}"));
            }
            let mut found = exact_products(&Json::parse(&body)?, code);
            match found.len() {
                0 => Json::obj(vec![]),
                1 => Json::obj(vec![("Product", found.remove(0))]),
                _ => Json::obj(vec![("Products", Json::Arr(found))]),
            }
        }
        other => return Err(format!("DigiKey answered HTTP {other}")),
    };
    let _ = std::fs::write(&file, j.write());
    Ok(Some((j, true)))
}

/// What DigiKey offers in a product's place: its substitutes (`ProductSubstitutes`, each with its
/// type, maker, number and stock). Asked with the application's own key.
pub fn digikey_substitutes(dk_code: &str) -> Result<Vec<Json>, String> {
    let Some(token) = token()? else { return Err("no DigiKey key here".into()) };
    let (id, _) = credentials().ok_or("DigiKey key missing")?;
    let cfg = format!("url = \"{}/products/v4/search/{}/substitutions\"\n{}", base(), escape(dk_code), digikey_headers(&token, &id));
    std::thread::sleep(Duration::from_millis(400));
    let (status, body) = curl(&cfg)?;
    match status {
        200 => Ok(Json::parse(&body)?.get("ProductSubstitutes").map(|l| l.as_arr().to_vec()).unwrap_or_default()),
        404 => Ok(vec![]),
        other => Err(format!("DigiKey answered HTTP {other}")),
    }
}

/// DigiKey's word and parameter search (`/products/v4/search/keyword`) with the question as DigiKey
/// takes it, kept on disk for `cache_days`: the same question is asked once a day at most.
pub fn digikey_search(ask: &Json, cache_days: f64) -> Result<Json, String> {
    let dir = cache_dir("digikey");
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let body = ask.write();
    let file = dir.join(format!("search-{}.json", hash(&body)));
    let fresh = std::fs::metadata(&file).and_then(|m| m.modified()).ok().and_then(|t| SystemTime::now().duration_since(t).ok()).map(|age| age.as_secs_f64() < cache_days * 86400.0).unwrap_or(false);
    if fresh {
        if let Ok(j) = std::fs::read_to_string(&file).map_err(|e| e.to_string()).and_then(|t| Json::parse(&t)) {
            return Ok(j);
        }
    }
    let Some(token) = token()? else { return Err("no DigiKey key here".into()) };
    let (id, _) = credentials().ok_or("DigiKey key missing")?;
    let quoted = body.replace('\\', "\\\\").replace('"', "\\\"");
    let cfg = format!("url = \"{}/products/v4/search/keyword\"\nrequest = \"POST\"\nheader = \"Content-Type: application/json\"\ndata = \"{quoted}\"\n{}", base(), digikey_headers(&token, &id));
    std::thread::sleep(Duration::from_millis(400));
    let (status, answer) = curl(&cfg)?;
    if status != 200 {
        return Err(format!("DigiKey's search answered HTTP {status}"));
    }
    let j = Json::parse(&answer)?;
    let _ = std::fs::write(&file, j.write());
    Ok(j)
}

/// The currency DigiKey is asked to price in.
pub fn digikey_currency() -> String {
    std::env::var("DIGIKEY_CURRENCY").unwrap_or_else(|_| "USD".into())
}

fn escape(code: &str) -> String {
    code.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// DigiKey's notices of change (PCN) are given only to a person signed in (OAuth with the user's
/// own consent, once): the token that keeps the consent is kept in a file of the user's own,
/// readable by the user only.
fn user_file() -> PathBuf {
    let home = std::env::var("HOME").or_else(|_| std::env::var("APPDATA")).unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".config").join("sourcecraft").join("digikey-user.json")
}

/// The address DigiKey sends the browser back to after the sign-in: the one set in the user's
/// DigiKey application (DIGIKEY_REDIRECT_URI, else https://localhost).
pub fn redirect_uri() -> String {
    std::env::var("DIGIKEY_REDIRECT_URI").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| "https://localhost".into())
}

/// The page to open to let SourceCraft read DigiKey's notices of change.
pub fn digikey_sign_in_url() -> Result<String, String> {
    let (id, _) = credentials().ok_or("no DigiKey key here: set the application's client id and secret first")?;
    Ok(format!("{}/v1/oauth2/authorize?response_type=code&client_id={id}&redirect_uri={}", base(), escape(&redirect_uri())))
}

fn keep_user_token(body: &str) -> Result<String, String> {
    let j = Json::parse(body).map_err(|_| "DigiKey's answer was not understood".to_string())?;
    let access = j.get("access_token").and_then(|t| t.as_str()).ok_or_else(|| format!("DigiKey refused: {}", j.get("error_description").or(j.get("ErrorMessage")).and_then(|t| t.as_str()).unwrap_or("no reason given")))?;
    let refresh = j.get("refresh_token").and_then(|t| t.as_str()).ok_or("DigiKey gave no token to keep")?;
    let f = user_file();
    if let Some(d) = f.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let keep = Json::obj(vec![("refresh_token", refresh.into()), ("at", crate::time::now_iso().into())]).write();
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    o.open(&f).and_then(|mut w| w.write_all(keep.as_bytes())).map_err(|e| format!("{}: {e}", f.display()))?;
    *USER_TOKEN.lock().map_err(|e| e.to_string())? = Some((access.to_string(), Instant::now()));
    Ok(access.to_string())
}

/// Take the code DigiKey gave back (the whole address the browser was sent to, or the code alone).
pub fn digikey_sign_in(answer: &str) -> Result<(), String> {
    let (id, secret) = credentials().ok_or("no DigiKey key here")?;
    let code = answer.split(['?', '&']).find_map(|p| p.strip_prefix("code=")).unwrap_or(answer).trim().to_string();
    let cfg = format!("url = \"{}/v1/oauth2/token\"\nrequest = \"POST\"\ndata = \"grant_type=authorization_code&code={}&client_id={id}&client_secret={secret}&redirect_uri={}\"\n", base(), escape(&code), escape(&redirect_uri()));
    let (_, body) = curl(&cfg)?;
    keep_user_token(&body).map(|_| ())
}

static USER_TOKEN: Mutex<Option<(String, Instant)>> = Mutex::new(None);

/// Is the user signed in to DigiKey for its notices of change?
pub fn digikey_signed_in() -> bool {
    user_file().exists()
}

/// The signed-in user's token: renewed from the kept one (which DigiKey replaces each time).
fn user_token() -> Result<Option<String>, String> {
    if let Some((t, since)) = USER_TOKEN.lock().map_err(|e| e.to_string())?.as_ref() {
        if since.elapsed() < Duration::from_secs(480) {
            return Ok(Some(t.clone()));
        }
    }
    let Ok(kept) = std::fs::read_to_string(user_file()) else { return Ok(None) };
    let refresh = Json::parse(&kept).ok().and_then(|j| j.get("refresh_token").and_then(|t| t.as_str()).map(String::from)).ok_or("the kept DigiKey sign-in is not readable: sourcecraft seller digikey sign-in")?;
    let (id, secret) = credentials().ok_or("no DigiKey key here")?;
    let cfg = format!("url = \"{}/v1/oauth2/token\"\nrequest = \"POST\"\ndata = \"grant_type=refresh_token&refresh_token={}&client_id={id}&client_secret={secret}\"\n", base(), escape(&refresh));
    let (_, body) = curl(&cfg)?;
    keep_user_token(&body).map(Some).map_err(|e| format!("{e}: sign in again (sourcecraft seller digikey sign-in)"))
}

/// DigiKey's notices of change for one of its products: each with its day, type, words and
/// link. None when the user has not signed in. Asked once a week at most.
pub fn digikey_pcns(dk_code: &str) -> Result<Option<Vec<Json>>, String> {
    let dir = cache_dir("digikey-pcn");
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let file = dir.join(format!("{}.json", hash(dk_code)));
    let fresh = std::fs::metadata(&file).and_then(|m| m.modified()).ok().and_then(|t| SystemTime::now().duration_since(t).ok()).map(|age| age.as_secs_f64() < 7.0 * 86400.0).unwrap_or(false);
    if fresh {
        if let Ok(j) = std::fs::read_to_string(&file).map_err(|e| e.to_string()).and_then(|t| Json::parse(&t)) {
            return Ok(Some(j.as_arr().to_vec()));
        }
    }
    let Some(token) = user_token()? else { return Ok(None) };
    let (id, _) = credentials().ok_or("DigiKey key missing")?;
    let cfg = format!("url = \"{}/ChangeNotifications/v3/Products/{}\"\n{}", base(), escape(dk_code), digikey_headers(&token, &id));
    std::thread::sleep(Duration::from_millis(400));
    let (status, body) = curl(&cfg)?;
    let list = match status {
        200 => Json::parse(&body)?.get("ProductChangeNotifications").map(|l| l.as_arr().to_vec()).unwrap_or_default(),
        404 => vec![],
        other => return Err(format!("DigiKey's notices of change answered HTTP {other}")),
    };
    let _ = std::fs::write(&file, Json::Arr(list.clone()).write());
    Ok(Some(list))
}


const MOUSER_URL: &str = "https://api.mouser.com/api/v1/search/partnumber";
/// Seconds kept between two questions to Mouser: its interface takes thirty a minute.
const MOUSER_INTERVAL: f64 = 2.1;
/// What Mouser said when it would take no more questions (a thousand a day): not asked again by
/// this command.
static MOUSER_FULL: Mutex<Option<String>> = Mutex::new(None);

/// The key of the user's Mouser Search API: from the environment (MOUSER_API_KEY), or on macOS
/// from the keychain item `mouser-api` with the account `api_key`.
fn mouser_key() -> Option<String> {
    secret("MOUSER_API_KEY", "mouser-api", "api_key")
}

/// Is there a key to ask Mouser with?
pub fn mouser_ready() -> bool {
    mouser_key().is_some()
}

/// What Mouser has under a number, its own or a maker's, from disk when asked before: the answer
/// of its search by part number, whose `SearchResults.Parts` lists every product whose number
/// begins so (the caller picks the exact one). None when there is no key.
pub fn mouser_search(number: &str, cache_days: f64) -> Result<Option<(Json, bool)>, String> {
    let dir = cache_dir("mouser");
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let file = dir.join(format!("{}.json", hash(number)));
    let fresh = std::fs::metadata(&file).and_then(|m| m.modified()).ok().and_then(|t| SystemTime::now().duration_since(t).ok()).map(|age| age.as_secs_f64() < cache_days * 86400.0).unwrap_or(false);
    if fresh {
        if let Ok(j) = std::fs::read_to_string(&file).map_err(|e| e.to_string()).and_then(|t| Json::parse(&t)) {
            return Ok(Some((j, false)));
        }
    }
    let Some(key) = mouser_key() else { return Ok(None) };
    if let Some(said) = MOUSER_FULL.lock().map_err(|e| e.to_string())?.clone() {
        return Err(said);
    }
    keep_distance(&dir, MOUSER_INTERVAL, number);
    let ask = Json::obj(vec![("SearchByPartRequest", Json::obj(vec![("mouserPartNumber", number.into()), ("partSearchOptions", "Exact".into())]))]).write().replace('\\', "\\\\").replace('"', "\\\"");
    let cfg = format!("url = \"{MOUSER_URL}?apiKey={key}\"\nrequest = \"POST\"\nheader = \"Content-Type: application/json\"\nheader = \"Accept: application/json\"\ndata = \"{ask}\"\n");
    let (status, body) = curl(&cfg)?;
    let j = Json::parse(&body).map_err(|_| format!("Mouser did not answer as expected (HTTP {status}): stop and try later"))?;
    if let Some(e) = j.get("Errors").map(|e| e.as_arr()).unwrap_or(&[]).first() {
        let s = |k: &str| e.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
        let (code, message, about) = (s("Code"), s("Message"), s("PropertyName"));
        if about.eq_ignore_ascii_case("API Key") {
            return Err(format!("Mouser refused the key ({message}): check MOUSER_API_KEY or the keychain item mouser-api"));
        }
        let said = format!("Mouser refused: {}", if message.is_empty() { code.clone() } else { message.clone() });
        let all = format!("{code} {message}").to_lowercase();
        if status == 429 || ["toomany", "too many", "maximum", "exceed", "limit"].iter().any(|w| all.contains(w)) {
            *MOUSER_FULL.lock().map_err(|e| e.to_string())? = Some(format!("{said} (thirty questions a minute, a thousand a day)"));
        }
        return Err(said);
    }
    if status != 200 {
        return Err(format!("Mouser answered HTTP {status}"));
    }
    let _ = std::fs::write(&file, j.write());
    Ok(Some((j, true)))
}
