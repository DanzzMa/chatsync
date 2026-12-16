use std::convert::Infallible;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::extract::{Query, State};
use axum::response::sse::Event;
use axum::response::{Html, Sse};
use axum::routing::get;
use axum::{Json, Router};
use futures_core::Stream;
use piratetok_live_rs::structs::TikTokLiveEvent;
use piratetok_live_rs::TikTokLive;
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;
use tokio_stream::wrappers::BroadcastStream;
use tokio_stream::{iter as stream_iter, StreamExt};
use youtube_chat::item::{ChatItem, MessageItem};
use youtube_chat::live_chat::LiveChatClientBuilder;

#[derive(Clone, Deserialize, Serialize)]
struct Config {
    port: u16,
    tiktok: TikTok,
    youtube: Youtube,
    display: Display,
    #[serde(default)]
    tts: Tts,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            port: 6975,
            tiktok: TikTok::default(),
            youtube: Youtube::default(),
            display: Display::default(),
            tts: Tts::default(),
        }
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Tts {
    enabled: bool,
    gifts_only: bool,
    rate: f32,
    volume: f32,
}

impl Default for Tts {
    fn default() -> Self {
        Self {
            enabled: false,
            gifts_only: false,
            rate: 1.0,
            volume: 1.0,
        }
    }
}

#[derive(Clone, Deserialize, Serialize, Default)]
struct TikTok {
    username: String,
    #[serde(rename = "eulerApiKey", default)]
    euler_api_key: String,
}

#[derive(Clone, Deserialize, Serialize, Default)]
struct Youtube {
    #[serde(rename = "channelId", default)]
    channel_id: String,
    #[serde(default)]
    handle: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Display {
    max: usize,
    ttl: u64,
    font_size: u32,
    font_family: String,
    align: String,
    theme: String,
    show_avatar: bool,
    show_platform: bool,
    #[serde(default = "default_template")]
    template: String,
}

impl Default for Display {
    fn default() -> Self {
        Self {
            max: 50,
            ttl: 300,
            font_size: 14,
            font_family: "sans-serif".into(),
            align: "left".into(),
            theme: "dark".into(),
            show_avatar: true,
            show_platform: true,
            template: "clean".into(),
        }
    }
}

fn default_template() -> String {
    "clean".into()
}

#[derive(Clone, Serialize)]
struct Msg {
    id: String,
    ts: u64,
    platform: &'static str,
    msg_type: String, // "chat" | "gift" | "member"
    user: String,
    text: String,
    color: String,
    avatar: Option<String>,
    badge: Option<String>,
    owner: bool,
    // gift/superchat fields
    gift_name: Option<String>,
    gift_count: Option<i32>,
    gift_amount: Option<String>,
    gift_image: Option<String>,
}

static SEQ: AtomicU64 = AtomicU64::new(0);
const COLORS: [&str; 7] = [
    "#FE2C55", "#25F4EE", "#FFD166", "#8B5CF6", "#34D399", "#F472B6", "#60A5FA",
];

fn color_of(name: &str) -> String {
    let mut h: i64 = 0;
    for c in name.chars() {
        h = h.wrapping_mul(31).wrapping_add(c as i64);
    }
    COLORS[h.unsigned_abs() as usize % COLORS.len()].to_string()
}

fn new_msg(
    platform: &'static str,
    msg_type: String,
    user: String,
    text: String,
    avatar: Option<String>,
    badge: Option<String>,
    owner: bool,
    gift_name: Option<String>,
    gift_count: Option<i32>,
    gift_amount: Option<String>,
    gift_image: Option<String>,
) -> Msg {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    Msg {
        id: format!("{ts}-{seq}"),
        ts,
        platform,
        msg_type,
        color: color_of(&user),
        user,
        text,
        avatar,
        badge,
        owner,
        gift_name,
        gift_count,
        gift_amount,
        gift_image,
    }
}

#[derive(Clone)]
struct AppState {
    tx: broadcast::Sender<Msg>,
    history: Arc<Mutex<Vec<Msg>>>,
    config: Arc<Config>,
    overlay: Arc<String>,
    settings_html: String,
    studio_html: String,
}

fn push(state: &AppState, msg: Msg) {
    let max = state.config.display.max;
    if let Ok(mut h) = state.history.lock() {
        h.push(msg.clone());
        while h.len() > max {
            h.remove(0);
        }
    }
    let _ = state.tx.send(msg);
}

fn to_event(msg: Msg) -> Result<Event, Infallible> {
    Ok(Event::default().data(serde_json::to_string(&msg).unwrap_or_default()))
}

async fn index(State(state): State<AppState>) -> Html<String> {
    Html(state.overlay.as_ref().clone())
}

async fn popout_page(State(state): State<AppState>) -> Html<String> {
    Html(state.overlay.as_ref().clone())
}

async fn settings_page(State(state): State<AppState>) -> Html<String> {
    Html(state.settings_html.clone())
}

async fn studio_page(State(state): State<AppState>) -> Html<String> {
    Html(state.studio_html.clone())
}

async fn api_config(State(state): State<AppState>) -> Json<Config> {
    let cfg = (*state.config).clone();
    Json(cfg)
}

async fn api_settings(
    State(_state): State<AppState>,
    Json(new_cfg): Json<Config>,
) -> Result<&'static str, (axum::http::StatusCode, String)> {
    // ponytail: in-memory only, no persist. Add fs::write("config.json") for real save.
    let raw = serde_json::to_string_pretty(&new_cfg)
        .map_err(|e| (axum::http::StatusCode::BAD_REQUEST, e.to_string()))?;
    std::fs::write("config.json", raw)
        .map_err(|e| (axum::http::StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok("ok")
}

async fn config_handler(State(state): State<AppState>) -> Json<Config> {
    Json((*state.config).clone())
}

#[derive(Deserialize)]
struct DemoQuery {
    platform: Option<String>,
}

async fn demo(State(state): State<AppState>, Query(q): Query<DemoQuery>) -> &'static str {
    let platform = if q.platform.as_deref() == Some("youtube") {
        "youtube"
    } else {
        "tiktok"
    };
    push(
        &state,
        new_msg(
            platform,
            "chat".into(),
            "contoh_user".into(),
            "Halo dari chat demo 👋".into(),
            None,
            None,
            false,
            None,
            None,
            None,
            None,
        ),
    );
    "ok"
}

#[derive(Deserialize)]
struct EventsQuery {
    #[serde(rename = "type")]
    msg_type: Option<String>, // "chat" | "gift" | "member"
    platform: Option<String>, // "tiktok" | "youtube"
}

async fn events(
    State(state): State<AppState>,
    Query(q): Query<EventsQuery>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    // ponytail: SSE, one-way only. Add WebSocket only if overlay must push back.
    let past: Vec<Msg> = state.history.lock().map(|h| h.clone()).unwrap_or_default();

    // filter past
    let filtered_past: Vec<Msg> = past
        .into_iter()
        .filter(|m| {
            if let Some(ref t) = q.msg_type {
                if m.msg_type != *t {
                    return false;
                }
            }
            if let Some(ref p) = q.platform {
                if m.platform != *p {
                    return false;
                }
            }
            true
        })
        .collect();

    let replay = stream_iter(filtered_past.into_iter().map(to_event));

    let type_filter = q.msg_type.clone();
    let platform_filter = q.platform.clone();

    let live = BroadcastStream::new(state.tx.subscribe())
        .filter_map(move |r| {
            let msg = r.ok()?;
            let type_ok = type_filter.as_ref().map_or(true, |t| msg.msg_type == *t);
            let platform_ok = platform_filter
                .as_ref()
                .map_or(true, |p| msg.platform == *p);
            if type_ok && platform_ok {
                Some(msg)
            } else {
                None
            }
        })
        .map(to_event);
    Sse::new(replay.chain(live))
}

fn yt_chat_handler(tx: broadcast::Sender<Msg>) -> impl Fn(ChatItem) {
    move |item: ChatItem| {
        let user = item.author.name.clone().unwrap_or_else(|| "?".into());
        let avatar = item.author.thumbnail.as_ref().map(|t| t.url.clone());
        let badge = item.author.badge.as_ref().map(|b| b.label.clone());

        // superchat
        if let Some(sc) = &item.superchat {
            let text = format!("💰 {}", sc.amount);
            let gift_image = sc.sticker.as_ref().map(|s| s.url.clone());
            let _ = tx.send(new_msg(
                "youtube",
                "gift".into(),
                user,
                text,
                avatar,
                badge,
                item.is_owner,
                Some("Super Chat".into()),
                Some(1),
                Some(sc.amount.clone()),
                gift_image,
            ));
            return;
        }

        // membership
        if item.is_membership {
            let text: String = item
                .message
                .iter()
                .map(|m| match m {
                    MessageItem::Text(t) => t.clone(),
                    MessageItem::Emoji(e) => e.emoji_text.clone().unwrap_or_default(),
                })
                .collect();
            let _ = tx.send(new_msg(
                "youtube",
                "member".into(),
                user,
                if text.is_empty() {
                    "New member!".into()
                } else {
                    text
                },
                avatar,
                badge,
                item.is_owner,
                None,
                None,
                None,
                None,
            ));
            return;
        }

        // regular chat
        let text: String = item
            .message
            .iter()
            .map(|m| match m {
                MessageItem::Text(t) => t.clone(),
                MessageItem::Emoji(e) => e.emoji_text.clone().unwrap_or_default(),
            })
            .collect();

        if text.is_empty() {
            return;
        }

        let _ = tx.send(new_msg(
            "youtube",
            "chat".into(),
            user,
            text,
            avatar,
            badge,
            item.is_owner,
            None,
            None,
            None,
            None,
        ));
    }
}

async fn youtube_task(cfg: Youtube, tx: broadcast::Sender<Msg>) {
    let on_chat = yt_chat_handler(tx.clone());
    let on_err = |e: anyhow::Error| eprintln!("[YT] {e}");
    let on_start = |id: String| println!("[YT] live {id}");
    let on_end = || println!("[YT] end");

    let live_url = if !cfg.handle.is_empty() {
        format!(
            "https://www.youtube.com/@{}/live",
            cfg.handle.trim_start_matches('@')
        )
    } else if !cfg.channel_id.is_empty() {
        format!("https://www.youtube.com/channel/{}/live", cfg.channel_id)
    } else {
        return;
    };

    let mut client = LiveChatClientBuilder::new()
        .url(live_url)
        .expect("url live invalid")
        .on_start(on_start)
        .on_end(on_end)
        .on_chat(on_chat)
        .on_error(on_err)
        .build();

    if let Err(e) = client.start().await {
        eprintln!("[YT] start gagal: {e}");
        return;
    }
    loop {
        client.execute().await;
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

async fn tiktok_task(username: String, tx: broadcast::Sender<Msg>) {
    let mut stream = match TikTokLive::builder(&username).connect().await {
        Ok(s) => s,
        Err(e) => {
            eprintln!("[TT] connect gagal: {e}");
            return;
        }
    };
    println!("[TT] connected {username}");
    loop {
        match stream.next_event().await {
            Ok(TikTokLiveEvent::Chat(m)) => {
                let user = m
                    .user
                    .as_ref()
                    .map(|u| {
                        if u.nickname.is_empty() {
                            format!("user{}", u.user_id)
                        } else {
                            u.nickname.clone()
                        }
                    })
                    .unwrap_or_else(|| "?".into());
                let avatar = m
                    .user
                    .as_ref()
                    .and_then(|u| {
                        u.avatar_thumb
                            .as_ref()
                            .or(u.avatar_medium.as_ref())
                            .or(u.avatar_large.as_ref())
                    })
                    .and_then(|img| img.url_list.first().cloned());
                let _ = tx.send(new_msg(
                    "tiktok",
                    "chat".into(),
                    user,
                    m.comment,
                    avatar,
                    None,
                    false,
                    None,
                    None,
                    None,
                    None,
                ));
            }
            Ok(TikTokLiveEvent::Gift(g)) => {
                let user = g
                    .user
                    .as_ref()
                    .map(|u| {
                        if u.nickname.is_empty() {
                            format!("user{}", u.user_id)
                        } else {
                            u.nickname.clone()
                        }
                    })
                    .unwrap_or_else(|| "?".into());
                let avatar = g
                    .user
                    .as_ref()
                    .and_then(|u| {
                        u.avatar_thumb
                            .as_ref()
                            .or(u.avatar_medium.as_ref())
                            .or(u.avatar_large.as_ref())
                    })
                    .and_then(|img| img.url_list.first().cloned());
                let gift_name = g
                    .gift_details
                    .as_ref()
                    .map(|d| d.gift_name.clone())
                    .filter(|s| !s.is_empty());
                let gift_image = g
                    .gift_details
                    .as_ref()
                    .and_then(|d| d.icon.as_ref())
                    .and_then(|i| i.url_list.first().cloned());
                let count = if g.repeat_count > 0 {
                    g.repeat_count
                } else {
                    1
                };
                let text = if let Some(ref name) = gift_name {
                    format!("🎁 {} x{}", name, count)
                } else {
                    format!("🎁 Gift x{}", count)
                };
                let _ = tx.send(new_msg(
                    "tiktok",
                    "gift".into(),
                    user,
                    text,
                    avatar,
                    None,
                    false,
                    gift_name,
                    Some(count),
                    None,
                    gift_image,
                ));
            }
            Ok(TikTokLiveEvent::Join(m)) => {
                let user = m
                    .user
                    .as_ref()
                    .map(|u| {
                        if u.nickname.is_empty() {
                            format!("user{}", u.user_id)
                        } else {
                            u.nickname.clone()
                        }
                    })
                    .unwrap_or_else(|| "?".into());
                let avatar = m
                    .user
                    .as_ref()
                    .and_then(|u| {
                        u.avatar_thumb
                            .as_ref()
                            .or(u.avatar_medium.as_ref())
                            .or(u.avatar_large.as_ref())
                    })
                    .and_then(|img| img.url_list.first().cloned());
                let _ = tx.send(new_msg(
                    "tiktok",
                    "member".into(),
                    user,
                    "Joined!".into(),
                    avatar,
                    None,
                    false,
                    None,
                    None,
                    None,
                    None,
                ));
            }
            Ok(_) => {}
            Err(_) => {
                println!("[TT] stream putus");
                break;
            }
        }
    }
}

pub async fn run_server() -> Result<(), Box<dyn std::error::Error>> {
    let raw = std::fs::read_to_string("config.json").unwrap_or_else(|_| "{}".into());
    let cfg: Config = serde_json::from_str(&raw).unwrap_or_default();
    let overlay = std::fs::read_to_string("public/overlay.html")
        .unwrap_or_else(|_| include_str!("../public/overlay.html").to_string());
    let settings_html = std::fs::read_to_string("public/settings.html")
        .unwrap_or_else(|_| include_str!("../public/settings.html").to_string());
    let studio_html = std::fs::read_to_string("public/studio.html")
        .unwrap_or_else(|_| include_str!("../public/studio.html").to_string());

    let (tx, _) = broadcast::channel(256);
    let state = AppState {
        tx: tx.clone(),
        history: Arc::new(Mutex::new(Vec::new())),
        config: Arc::new(cfg.clone()),
        overlay: Arc::new(overlay),
        settings_html,
        studio_html,
    };

    if cfg.tiktok.username.is_empty() {
        println!("[TT] username kosong, skip");
    } else {
        tokio::spawn(tiktok_task(cfg.tiktok.username.clone(), tx.clone()));
    }
    if cfg.youtube.channel_id.is_empty() && cfg.youtube.handle.is_empty() {
        println!("[YT] channelId kosong, skip");
    } else {
        tokio::spawn(youtube_task(cfg.youtube.clone(), tx.clone()));
    }

    let port = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(cfg.port);
    let app = Router::new()
        .route("/", get(index))
        .route("/popout", get(popout_page))
        .route("/settings", get(settings_page))
        .route("/studio", get(studio_page))
        .route("/api/config", get(api_config))
        .route("/api/settings", axum::routing::post(api_settings))
        .route("/config", get(config_handler))
        .route("/events", get(events))
        .route("/demo", get(demo))
        .with_state(state);

    println!("OBS Browser Source: http://127.0.0.1:{port}/");
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port))
        .await
        .unwrap();
    axum::serve(listener, app).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use tower::ServiceExt;

    fn test_state() -> AppState {
        let cfg: Config = serde_json::from_str(
            r#"{
            "port":6975,"tiktok":{"username":""},"youtube":{"channelId":"","handle":""},
            "display":{"max":40,"ttl":20,"fontSize":28,"fontFamily":"sans-serif",
            "align":"left","theme":"dark","showAvatar":true,"showPlatform":true}
        }"#,
        )
        .unwrap();
        let (tx, _) = broadcast::channel(16);
        AppState {
            tx,
            history: Arc::new(Mutex::new(Vec::new())),
            config: Arc::new(cfg),
            overlay: Arc::new(include_str!("../public/overlay.html").to_string()),
            settings_html: String::new(),
        }
    }

    fn app(state: AppState) -> Router {
        Router::new()
            .route("/", get(index))
            .route("/settings", get(settings_page))
        .route("/studio", get(studio_page))
            .route("/api/config", get(api_config))
            .route("/api/settings", axum::routing::post(api_settings))
            .route("/config", get(config_handler))
            .route("/events", get(events))
            .route("/demo", get(demo))
            .with_state(state)
    }

    #[test]
    fn warna_konsisten() {
        assert_eq!(color_of("danma"), color_of("danma"));
        assert!(!color_of("danma").is_empty());
    }

    #[tokio::test]
    async fn demo_masuk_history_dan_config_terservir() {
        let state = test_state();
        let res = app(state.clone())
            .oneshot(
                Request::builder()
                    .uri("/demo?platform=youtube")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), 200);
        let h = state.history.lock().unwrap();
        assert_eq!(h.len(), 1);
        assert_eq!(h[0].platform, "youtube");
        assert_eq!(h[0].msg_type, "chat");
        assert_eq!(h[0].text, "Halo dari chat demo 👋");
        assert!(!h[0].color.is_empty());
        drop(h);

        let res = app(state.clone())
            .oneshot(
                Request::builder()
                    .uri("/config")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let body = axum::body::to_bytes(res.into_body(), 1024).await.unwrap();
        let cfg: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(cfg["display"]["fontSize"], 28);
        assert_eq!(cfg["tts"]["enabled"], false);
        assert_eq!(cfg["tiktok"]["eulerApiKey"], "");
    }
}
