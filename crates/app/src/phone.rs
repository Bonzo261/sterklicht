//! De telefoon-app: een show afspelen zonder pc.
//!
//! De app draait dezelfde kern als de lichttafel, met een eigen beginscherm
//! (`/telefoon`) en daarna het scherm Cues van de tablet. Er zijn twee
//! verschillen met een gewone lichttafel:
//!
//! - Er gaat pas DMX naar buiten als je het licht aanzet. Vaak stuurt de pc
//!   ook nog, en twee zenders naar dezelfde nodes geeft geflikker.
//! - De show kan van de pc komen. De telefoon koppelt daar zoals een tablet
//!   (`/koppelen`, met een code) en haalt daarna `/show.json` op. Een pc met
//!   een oudere Sterklicht hoeft er dus niets nieuws voor te kunnen.

use std::io::Read;
use std::time::Duration;

use axum::extract::{Query, RawQuery, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use sterklicht_core::Sending;
use sterklicht_lang::tr;

use crate::pairing::{self, COOKIE};
use crate::show::ShowCmd;
use crate::web::{self, AppState, ClientMsg, ServerMsg};

/// Een show met foto's kan flink groot zijn.
const MAX_SHOW: u64 = 256 * 1024 * 1024;
/// Poort van de bedienpagina op de pc.
const PC_PORT: u16 = 8080;

/// De pc waar deze telefoon aan gekoppeld is.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PhoneSettings {
    /// Adres met poort, bijv. `10.0.0.5:8080`; leeg = nog niet gekoppeld.
    pub pc: String,
    /// De sleutel die de pc bij het koppelen gaf.
    pub token: String,
    /// De schoolstand: alleen de knoppen, de rest achter een pincode.
    pub school: Option<crate::school::SchoolSettings>,
}

/// Voor het beginscherm.
#[derive(Debug, Clone, Serialize)]
pub struct PhoneInfo {
    /// Gaat er nu DMX naar buiten?
    pub sending: bool,
    /// Adres van de gekoppelde pc.
    pub pc: Option<String>,
    /// De schoolstand, als die aan staat.
    pub school: Option<crate::school::SchoolInfo>,
}

pub fn info(state: &AppState) -> PhoneInfo {
    let s = state.settings().phone;
    PhoneInfo {
        sending: state.reserve().gate().get() == Sending::All,
        school: crate::school::info(state),
        pc: Some(s.pc).filter(|p| !p.is_empty() && !s.token.is_empty()),
    }
}

/// Het licht aan- of uitzetten.
pub fn set_light(state: &AppState, on: bool) -> Result<ServerMsg, String> {
    if !state.is_phone() {
        return Err(
            tr("dit kan alleen in de telefoon-app", "only the phone app can do this").into()
        );
    }
    state.reserve().gate().set(if on { Sending::All } else { Sending::Nothing });
    log::info!("Telefoon: licht sturen {}", if on { "aan" } else { "uit" });
    Ok(ServerMsg::Phone(info(state)))
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/telefoon", get(home))
        .route("/telefoon/zoeken", get(search))
        .route("/telefoon/koppelen", post(pair).get(pair_status))
        .route("/telefoon/ophalen", post(fetch))
}

/// Het beginscherm. In de schoolstand gaan de knoppen voor; met `?pincode`
/// komt het scherm dat om de pincode vraagt.
async fn home(State(state): State<AppState>, RawQuery(query): RawQuery) -> Response {
    if crate::school::locked(&state) && query.as_deref() != Some("pincode") {
        return Redirect::to("/tablet").into_response();
    }
    Html(web::PHONE_HTML).into_response()
}

/// Wat er misging, voor op het scherm.
#[derive(Debug)]
enum Problem {
    /// De pc kent deze telefoon niet (meer): opnieuw koppelen.
    NotPaired,
    Other(String),
}

impl IntoResponse for Problem {
    fn into_response(self) -> Response {
        match self {
            Problem::NotPaired => (
                StatusCode::UNAUTHORIZED,
                tr(
                    "De pc kent deze telefoon niet meer. Koppel opnieuw.",
                    "The PC no longer knows this phone. Pair again.",
                )
                .to_string(),
            ),
            Problem::Other(text) => (StatusCode::BAD_GATEWAY, text),
        }
        .into_response()
    }
}

/// Netwerkwerk buiten de webserver om, zodat die kan blijven antwoorden.
async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, Problem> + Send + 'static,
) -> Result<T, Problem> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|_| Problem::Other(tr("interne fout", "internal error").into()))?
}

/// In de schoolstand mag dit pas na de pincode.
fn open(state: &AppState) -> Result<(), Problem> {
    if crate::school::locked(state) {
        return Err(Problem::Other(crate::school::refused()));
    }
    Ok(())
}

async fn search() -> Result<Json<Vec<String>>, Problem> {
    blocking(|| crate::mdns::find(Duration::from_secs(3)).map_err(Problem::Other)).await.map(Json)
}

/// Maakt van wat iemand intikt een adres met poort.
fn clean_address(text: &str) -> Result<String, Problem> {
    let t = text.trim();
    let t = t.strip_prefix("http://").unwrap_or(t);
    let t = t.split('/').next().unwrap_or_default();
    let (host, port) = match t.split_once(':') {
        Some((h, p)) => (h, p.parse().ok()),
        None => (t, Some(PC_PORT)),
    };
    let ok =
        !host.is_empty() && host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
    match port {
        Some(p) if ok && p > 0 => Ok(format!("{host}:{p}")),
        _ => Err(Problem::Other(
            tr!("\"{t}\" is geen adres. Vul bijvoorbeeld 10.0.0.5 in." => "\"{t}\" is not an address. Enter for example 10.0.0.5."),
        )),
    }
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(5))
        .timeout_read(Duration::from_secs(30))
        // Een pc die de sleutel niet kent, stuurt een pagina door; dat is geen show.
        .redirects(0)
        .build()
}

fn call(req: Result<ureq::Response, ureq::Error>) -> Result<ureq::Response, Problem> {
    match req {
        Ok(r) if r.status() < 300 => Ok(r),
        Ok(_) | Err(ureq::Error::Status(401, _)) => Err(Problem::NotPaired),
        // De pc legt zelf uit wat er is, bijv. dat tablet-toegang uit staat.
        Err(ureq::Error::Status(403 | 429, r)) => {
            Err(Problem::Other(r.into_string().unwrap_or_default()))
        }
        Err(ureq::Error::Status(code, _)) => Err(Problem::Other(
            tr!("De pc geeft een fout ({code})." => "The PC returns an error ({code})."),
        )),
        Err(ureq::Error::Transport(e)) => {
            log::info!("Pc niet bereikt: {e}");
            Err(Problem::Other(
                tr(
                    "De pc antwoordt niet. Zit de telefoon op hetzelfde netwerk, en staat op de pc Beheer › Tablet aan?",
                    "The PC does not answer. Is the phone on the same network, and is Settings › Control › Tablet on at the PC?",
                )
                .into(),
            ))
        }
    }
}

#[derive(Deserialize)]
struct PairAsk {
    address: String,
    #[serde(default)]
    name: String,
}

/// Wat de pc terugstuurt, en wat het scherm toont.
#[derive(Debug, Serialize, Deserialize)]
struct Asked {
    id: String,
    code: String,
    /// Het adres zoals het gebruikt is.
    #[serde(default)]
    address: String,
}

async fn pair(
    State(state): State<AppState>,
    Json(ask): Json<PairAsk>,
) -> Result<Json<Asked>, Problem> {
    open(&state)?;
    let address = clean_address(&ask.address)?;
    blocking(move || {
        let body = serde_json::json!({ "name": ask.name }).to_string();
        let r = call(
            agent()
                .post(&format!("http://{address}/koppelen"))
                .set("Content-Type", "application/json")
                .send_string(&body),
        )?;
        let mut asked: Asked = read_json(r)?;
        asked.address = address;
        Ok(Json(asked))
    })
    .await
}

fn read_json<T: serde::de::DeserializeOwned>(r: ureq::Response) -> Result<T, Problem> {
    r.into_string().ok().and_then(|t| serde_json::from_str(&t).ok()).ok_or_else(|| {
        Problem::Other(
            tr(
                "Op dat adres draait geen Sterklicht.",
                "Sterklicht is not running at that address.",
            )
            .into(),
        )
    })
}

#[derive(Deserialize)]
struct Poll {
    address: String,
    id: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct PairState {
    state: String,
}

/// Is de telefoon al goedgekeurd? Zo ja, dan bewaren we de sleutel.
async fn pair_status(
    State(state): State<AppState>,
    Query(q): Query<Poll>,
) -> Result<Json<PairState>, Problem> {
    let address = clean_address(&q.address)?;
    blocking(move || {
        let url = format!("http://{address}/koppelen/status");
        let r = call(agent().get(&url).query("id", &q.id).call())?;
        let token = r.header("set-cookie").and_then(pairing::token_from_cookie).map(str::to_string);
        let now: PairState = read_json(r)?;
        if let Some(token) = token.filter(|_| now.state == "approved") {
            web::save_settings(&state, |s| {
                s.phone.pc = address;
                s.phone.token = token;
            })
            .map_err(Problem::Other)?;
            let _ = state.sender().send(web::to_json(&ServerMsg::Phone(info(&state))));
        }
        Ok(Json(now))
    })
    .await
}

#[derive(Debug, Serialize)]
struct Fetched {
    name: String,
}

/// Haalt de show die nu open is op de pc, en opent hem hier.
async fn fetch(State(state): State<AppState>) -> Result<Json<Fetched>, Problem> {
    open(&state)?;
    blocking(move || {
        let link = state.settings().phone;
        if link.pc.is_empty() || link.token.is_empty() {
            return Err(Problem::NotPaired);
        }
        let r = call(
            agent()
                .get(&format!("http://{}/show.json", link.pc))
                .set("Cookie", &format!("{COOKIE}={}", link.token))
                .call(),
        );
        if matches!(r, Err(Problem::NotPaired)) {
            let _ = web::save_settings(&state, |s| s.phone.token.clear());
            let _ = state.sender().send(web::to_json(&ServerMsg::Phone(info(&state))));
        }
        let mut text = String::new();
        r?.into_reader().take(MAX_SHOW).read_to_string(&mut text).map_err(|e| {
            Problem::Other(
                tr!("De show kwam niet goed over ({e})." => "The show did not come through ({e})."),
            )
        })?;
        let msgs =
            web::apply(&state, ClientMsg::Show { cmd: Box::new(ShowCmd::OpenShow { text }) })
                .map_err(Problem::Other)?;
        for m in &msgs {
            let _ = state.sender().send(web::to_json(m));
        }
        let name = state.show_control().lock().show.name.clone();
        log::info!("Show van de pc opgehaald: {name}");
        Ok(Json(Fetched { name }))
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adres_opschonen() {
        let ok = |t: &str| clean_address(t).unwrap();
        assert_eq!(ok(" 10.0.0.5 "), "10.0.0.5:8080");
        assert_eq!(ok("http://sterklicht.local:8090/tablet"), "sterklicht.local:8090");
        for bad in ["", "10.0.0.5:x", "10.0.0.5:0", "a b", "u@10.0.0.5", "a?b"] {
            assert!(clean_address(bad).is_err(), "{bad}");
        }
    }
}
