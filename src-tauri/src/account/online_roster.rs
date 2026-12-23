//! The account's characters (up to three per game), the club's management, the players blocked,
//! and what the running game asks about friends (engine `docs/online/IE1-SOCIAL.md`).

use super::*;
use serde::de::DeserializeOwned;

/// Which character the account calls are about: a game, and one of the account's characters of
/// that game (`?character=`; none: the server's first one, all that older servers know).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OnlineScope {
    pub game: &'static str,
    pub character: Option<String>,
}

impl OnlineScope {
    pub fn game(game: &'static str) -> Self {
        Self { game, character: None }
    }

    pub fn url(&self, base_url: &str, path: &str) -> String {
        let url = online_url_in(base_url, path, self.game);
        match &self.character {
            Some(id) => format!("{url}{}character={id}", if url.contains('?') { '&' } else { '?' }),
            None => url,
        }
    }
}

/// The character chosen for each game on the Multiplayer side.
static CHOSEN: Mutex<BTreeMap<&'static str, String>> = Mutex::new(BTreeMap::new());

/// Chooses the character of `game` for the next account calls (`None`: the server's default).
pub fn choose_online_character(game: &str, id: Option<&str>) -> Result<(), String> {
    let game = parse_online_game(game)?;
    let mut chosen = CHOSEN.lock().unwrap_or_else(|e| e.into_inner());
    match id.map(str::trim).filter(|s| !s.is_empty()) {
        Some(id) if valid_path_id(id) => {
            chosen.insert(game, id.to_string());
        }
        Some(_) => return Err(bad_id_err()),
        None => {
            chosen.remove(game);
        }
    }
    Ok(())
}

/// `game` with its chosen character.
pub fn online_scope_of(game: &'static str) -> OnlineScope {
    let character = CHOSEN.lock().unwrap_or_else(|e| e.into_inner()).get(game).cloned();
    OnlineScope { game, character }
}

fn bad_id_err() -> String {
    api_err("online.errors.badId", "Invalid online identifier")
}

fn path_id(id: &str) -> Result<&str, String> {
    let id = id.trim();
    if valid_path_id(id) { Ok(id) } else { Err(bad_id_err()) }
}

/// Sends a request and returns the body of a success; `not_found`: the error of a `404`.
fn send(
    data_dir: &Path,
    base_url: &str,
    not_found: Option<fn() -> String>,
    build: impl Fn(&Client) -> RequestBuilder,
) -> Result<Vec<u8>, String> {
    let (status, headers, bytes) = authed_send(data_dir, base_url, build)?;
    if status == StatusCode::NOT_FOUND {
        if let Some(e) = not_found {
            return Err(e());
        }
    }
    if !status.is_success() {
        let retry = headers.get(reqwest::header::RETRY_AFTER).and_then(|v| v.to_str().ok());
        return Err(map_http_error(status, retry, &String::from_utf8_lossy(&bytes)));
    }
    Ok(bytes)
}

fn read<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, String> {
    serde_json::from_slice(bytes)
        .map_err(|e| api_err_with("account.errors.badResponse", &[("detail", e.to_string())], "Unreadable online response"))
}

/// One of the account's characters, in the list (`GET /v1/online/characters`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct OnlineCharacterSlot {
    pub id: String,
    pub game: String,
    #[serde(default)]
    pub slot: i16,
    pub cartridge: String,
    pub name: String,
    pub team_name: String,
    #[serde(default = "default_online_look")]
    pub look: u16,
    #[serde(default, deserialize_with = "lenient_avatar")]
    pub avatar: Option<crate::avatar::Avatar>,
    #[serde(default)]
    pub last_played_at: Option<String>,
    /// Being deleted: the day it is erased.
    #[serde(default)]
    pub delete_after: Option<String>,
    /// In the game now.
    #[serde(default)]
    pub connected: bool,
    #[serde(default)]
    pub save: Option<OnlineSlotSave>,
}

/// The latest save of a character, in the list.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct OnlineSlotSave {
    pub chapter: Option<i32>,
    pub level: Option<i32>,
    pub play_frames: Option<i64>,
    pub saved_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct OnlineCharacters {
    pub characters: Vec<OnlineCharacterSlot>,
    #[serde(default = "one")]
    pub max_per_game: i16,
    #[serde(default)]
    pub deletion_days: i32,
}

fn one() -> i16 {
    1
}

/// Every character of the account, the last played first; `None` when the server only knows one.
pub fn online_characters(data_dir: &Path, base_url: &str) -> Result<Option<OnlineCharacters>, String> {
    let url = format!("{}/v1/online/characters", base_url.trim_end_matches('/'));
    let (status, headers, bytes) = authed_send(data_dir, base_url, |c| c.get(&url))?;
    if status == StatusCode::NOT_FOUND || status == StatusCode::METHOD_NOT_ALLOWED {
        return Ok(None);
    }
    if !status.is_success() {
        let retry = headers.get(reqwest::header::RETRY_AFTER).and_then(|v| v.to_str().ok());
        return Err(map_http_error(status, retry, &String::from_utf8_lossy(&bytes)));
    }
    read(&bytes).map(Some)
}

fn no_character_err() -> String {
    api_err("online.errors.characterNotFound", "This character no longer exists")
}

/// Puts a character aside; the server erases it a few days later (`name` typed again).
pub fn online_delete_character(data_dir: &Path, base_url: &str, id: &str, name: &str) -> Result<(), String> {
    let url = format!("{}/v1/online/characters/{}", base_url.trim_end_matches('/'), path_id(id)?);
    let payload = serde_json::json!({ "name": name.trim() });
    send(data_dir, base_url, Some(no_character_err), |c| c.delete(&url).json(&payload)).map(|_| ())
}

/// Takes a deleted character back before it is erased.
pub fn online_restore_character(data_dir: &Path, base_url: &str, id: &str) -> Result<(), String> {
    let url = format!("{}/v1/online/characters/{}/restore", base_url.trim_end_matches('/'), path_id(id)?);
    send(data_dir, base_url, Some(no_character_err), |c| c.post(&url)).map(|_| ())
}

/// A club found by its name or its tag.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct OnlineClubFound {
    pub id: String,
    pub name: String,
    pub tag: String,
    pub leader_name: String,
    pub members: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct OnlineClubsFound {
    pub max_members: i64,
    pub clubs: Vec<OnlineClubFound>,
}

/// Clubs to join (`GET /v1/online/clubs?q=`); an empty search gives those with room.
pub fn online_find_clubs(data_dir: &Path, base_url: &str, search: &str) -> Result<OnlineClubsFound, String> {
    let search: String = search.trim().chars().filter(|c| !c.is_control()).take(24).collect();
    let url = online_url(base_url, "/v1/online/clubs");
    let bytes = send(data_dir, base_url, None, |c| {
        let req = c.get(&url);
        if search.is_empty() { req } else { req.query(&[("q", search.as_str())]) }
    })?;
    read(&bytes)
}

fn no_member_err() -> String {
    api_err("online.errors.memberNotFound", "This player is no longer in the club")
}

/// Changes a member's role (`leader` hands the club over); the leader only.
pub fn online_set_club_role(data_dir: &Path, base_url: &str, character_id: &str, role: &str) -> Result<(), String> {
    if !matches!(role, "leader" | "officer" | "member") {
        return Err(bad_id_err());
    }
    let url = online_url(base_url, &format!("/v1/online/clubs/members/{}/role", path_id(character_id)?));
    let payload = serde_json::json!({ "role": role });
    send(data_dir, base_url, Some(no_member_err), |c| c.post(&url).json(&payload)).map(|_| ())
}

/// Puts a member out of the club.
pub fn online_kick_club_member(data_dir: &Path, base_url: &str, character_id: &str) -> Result<(), String> {
    let url = online_url(base_url, &format!("/v1/online/clubs/members/{}", path_id(character_id)?));
    send(data_dir, base_url, Some(no_member_err), |c| c.delete(&url)).map(|_| ())
}

/// A player the account blocked; the name is known when it was blocked from the game or the chat.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct OnlineBlock {
    pub account_id: String,
    #[serde(default)]
    pub character_id: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub created_at: String,
}

#[derive(Deserialize)]
struct WireBlocks {
    blocked: Vec<OnlineBlock>,
}

pub fn online_blocks(data_dir: &Path, base_url: &str) -> Result<Vec<OnlineBlock>, String> {
    let url = format!("{}/v1/online/blocks", base_url.trim_end_matches('/'));
    read::<WireBlocks>(&send(data_dir, base_url, None, |c| c.get(&url))?).map(|w| w.blocked)
}

pub fn online_unblock(data_dir: &Path, base_url: &str, account_id: &str) -> Result<(), String> {
    let url = format!("{}/v1/online/blocks/{}", base_url.trim_end_matches('/'), path_id(account_id)?);
    send(data_dir, base_url, None, |c| c.delete(&url)).map(|_| ())
}

/// What the running game asked: the status and the JSON body it gets.
pub type GameAnswer = (u16, Vec<u8>);

fn refusal(status: u16, code: &str) -> GameAnswer {
    (status, serde_json::json!({ "error": { "code": code } }).to_string().into_bytes())
}

/// The lists the game shows (`GET`): friends and requests, the club, the characters blocked.
fn game_social_state(data_dir: &Path, base_url: &str, scope: &OnlineScope) -> Result<GameAnswer, String> {
    let get = |path: &str| {
        let url = scope.url(base_url, path);
        authed_send(data_dir, base_url, |c| c.get(&url)).map(|(s, _, b)| (s, b))
    };
    let (status, friends) = get("/v1/online/friends")?;
    if !status.is_success() {
        return Ok((status.as_u16(), friends));
    }
    let friends: serde_json::Value = serde_json::from_slice(&friends).unwrap_or_default();
    let club = get("/v1/online/clubs/me")
        .ok()
        .filter(|(s, _)| s.is_success())
        .and_then(|(_, b)| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .filter(|v| v.is_object())
        .map(|v| serde_json::json!({ "id": v["id"], "name": v["name"], "tag": v["tag"] }));
    let blocked: Vec<String> = online_blocks(data_dir, base_url)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|b| b.character_id)
        .collect();
    let list = |key: &str| friends.get(key).cloned().unwrap_or_else(|| serde_json::json!([]));
    let body = serde_json::json!({
        "friends": list("friends"),
        "incoming_requests": list("incoming_requests"),
        "outgoing_requests": list("outgoing_requests"),
        "club": club,
        "blocked": blocked,
    });
    Ok((200, body.to_string().into_bytes()))
}

#[derive(Deserialize)]
struct GameAsk {
    action: String,
    #[serde(default)]
    id: String,
    #[serde(default)]
    character_id: String,
    #[serde(default)]
    category: String,
    #[serde(default)]
    excerpt: String,
    #[serde(default)]
    channel: String,
}

/// One action of the game (`POST`); nothing else than these six goes through.
fn game_social_action(data_dir: &Path, base_url: &str, scope: &OnlineScope, ask: &[u8]) -> Result<GameAnswer, String> {
    let Ok(ask) = serde_json::from_slice::<GameAsk>(ask) else { return Ok(refusal(400, "bad_request")) };
    let by_id = matches!(ask.action.as_str(), "accept" | "decline" | "remove");
    let target = if by_id { &ask.id } else { &ask.character_id };
    if !valid_path_id(target) {
        return Ok(refusal(400, "bad_request"));
    }
    let url = |path: &str| scope.url(base_url, path);
    let target_body = serde_json::json!({ "target_character_id": target });
    let (status, _, body) = match ask.action.as_str() {
        "friend" => {
            let url = url("/v1/online/friends/requests");
            authed_send(data_dir, base_url, |c| c.post(&url).json(&target_body))?
        }
        "accept" => {
            let url = url(&format!("/v1/online/friends/{target}/accept"));
            authed_send(data_dir, base_url, |c| c.post(&url))?
        }
        "decline" | "remove" => {
            let url = url(&format!("/v1/online/friends/{target}"));
            authed_send(data_dir, base_url, |c| c.delete(&url))?
        }
        "block" => {
            let url = url("/v1/online/blocks");
            authed_send(data_dir, base_url, |c| c.post(&url).json(&target_body))?
        }
        "report" => {
            let mut payload = serde_json::json!({
                "target_character_id": target,
                "category": ask.category,
                "reason": format!("Reported from the game: {}", ask.category),
            });
            if !ask.excerpt.is_empty() {
                payload["message_excerpt"] = ask.excerpt.chars().take(REPORT_REASON_MAX_CHARS).collect::<String>().into();
            }
            if !ask.channel.is_empty() {
                payload["channel"] = ask.channel.into();
            }
            let url = url("/v1/reports");
            authed_send(data_dir, base_url, |c| c.post(&url).json(&payload))?
        }
        _ => return Ok(refusal(400, "bad_request")),
    };
    Ok(if status.is_success() { (200, b"{}".to_vec()) } else { (status.as_u16(), body) })
}

/// Answers the running game: `ask` none for the lists, else one action.
pub fn online_game_social(data_dir: &Path, base_url: &str, scope: &OnlineScope, ask: Option<&[u8]>) -> GameAnswer {
    if load_session(data_dir, base_url).is_none() {
        return refusal(401, "signed_out");
    }
    let answer = match ask {
        None => game_social_state(data_dir, base_url, scope),
        Some(body) => game_social_action(data_dir, base_url, scope, body),
    };
    answer.unwrap_or_else(|_| {
        if load_session(data_dir, base_url).is_none() { refusal(401, "signed_out") } else { refusal(503, "unavailable") }
    })
}
