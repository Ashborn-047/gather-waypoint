use spacetimedb::{spacetimedb, ReducerContext};
use rand::Rng;

// --- SCHEMA ---

#[spacetimedb(table)]
#[derive(Clone)]
pub struct Session {
    #[primarykey]
    #[autoinc]
    pub id: u64,
    #[unique]
    pub code: String,
    pub status: String, // "active", "ended"
    pub destination_lat: Option<f64>,
    pub destination_lng: Option<f64>,
    pub destination_name: Option<String>,
    pub destination_updated_at: Option<u64>,
    pub created_at: u64,
    pub expires_at: u64,
}

#[spacetimedb(table)]
#[derive(Clone)]
pub struct Participant {
    #[primarykey]
    #[autoinc]
    pub id: u64,
    pub session_id: u64, // Foreign key to Session
    pub device_id: String,
    pub display_name: String,
    pub color: String,
    pub joined_at: u64,
    pub last_seen_at: u64,
}

#[spacetimedb(table)]
pub struct Presence {
    #[primarykey]
    pub participant_id: u64, // Ensures 1:1 relationship with Participant
    pub session_id: u64,
    pub latitude: f64,
    pub longitude: f64,
    pub heading: Option<f64>,
    pub speed: Option<f64>,
    pub accuracy: Option<f64>,
    pub updated_at: u64,
    // Delay fields inline for fast querying
    pub delay_type: Option<String>,
    pub delay_minutes: Option<u32>,
    pub delay_reported_at: Option<u64>,
}

#[spacetimedb(table)]
pub struct RouteCache {
    #[primarykey]
    pub participant_id: u64,
    pub session_id: u64,
    pub polyline: String,
    pub distance_meters: f64,
    pub eta_seconds: f64,
    pub origin_lat: f64,
    pub origin_lng: f64,
    pub computed_at: u64,
}

// --- CONSTANTS ---
const SESSION_TTL_MS: u64 = 4 * 60 * 60 * 1000;
const COLORS: [&str; 8] = [
    "#34D399", "#60A5FA", "#F472B6", "#FBBF24",
    "#A78BFA", "#FB923C", "#14B8A6", "#EC4899"
];

// --- UTILS ---
fn generate_code() -> String {
    let chars: Vec<char> = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789".chars().collect();
    let mut rng = rand::thread_rng();
    (0..6).map(|_| {
        let idx = rng.gen_range(0..chars.len());
        chars[idx]
    }).collect()
}

// --- REDUCERS ---

#[spacetimedb(reducer)]
pub fn create_session(ctx: ReducerContext, device_id: String, display_name: String) -> Result<(), String> {
    let mut code = generate_code();
    let mut attempts = 0;
    while Session::filter_by_code(&code.clone()).is_some() && attempts < 10 {
        code = generate_code();
        attempts += 1;
    }

    if Session::filter_by_code(&code.clone()).is_some() {
        return Err("Could not generate a unique session code.".to_string());
    }

    let now_ms = 0;

    let session = Session {
        id: 0,
        code: code.clone(),
        status: "active".to_string(),
        destination_lat: None,
        destination_lng: None,
        destination_name: None,
        destination_updated_at: None,
        created_at: now_ms,
        expires_at: now_ms + SESSION_TTL_MS,
    };

    Session::insert(session.clone());

    let session_id = Session::filter_by_code(&code.clone()).unwrap().id;

    let participant = Participant {
        id: 0,
        session_id,
        device_id: device_id.clone(),
        display_name,
        color: COLORS[0].to_string(),
        joined_at: now_ms,
        last_seen_at: now_ms,
    };

    Participant::insert(participant.clone());

    let participant_id = Participant::iter()
        .find(|p| p.session_id == session_id && p.device_id == device_id)
        .unwrap()
        .id;

    Presence::insert(Presence {
        participant_id,
        session_id,
        latitude: 0.0,
        longitude: 0.0,
        heading: None,
        speed: None,
        accuracy: None,
        updated_at: now_ms,
        delay_type: None,
        delay_minutes: None,
        delay_reported_at: None,
    });

    Ok(())
}

#[spacetimedb(reducer)]
pub fn join_session(ctx: ReducerContext, code: String, device_id: String, display_name: String) -> Result<(), String> {
    let session = Session::filter_by_code(&code.to_uppercase()).ok_or("Session not found")?;

    if session.status != "active" {
        return Err("Session has ended".to_string());
    }

    let now_ms = 0;
    if now_ms > session.expires_at {
        return Err("Session has expired".to_string());
    }

    if let Some(_) = Participant::iter().find(|p| p.session_id == session.id && p.device_id == device_id) {
        return Ok(());
    }

    let count = Participant::iter().filter(|p| p.session_id == session.id).count();
    let color = COLORS[count % COLORS.len()].to_string();

    Participant::insert(Participant {
        id: 0,
        session_id: session.id,
        device_id: device_id.clone(),
        display_name,
        color,
        joined_at: now_ms,
        last_seen_at: now_ms,
    });

    let participant_id = Participant::iter()
        .find(|p| p.session_id == session.id && p.device_id == device_id)
        .unwrap()
        .id;

    Presence::insert(Presence {
        participant_id,
        session_id: session.id,
        latitude: 0.0,
        longitude: 0.0,
        heading: None,
        speed: None,
        accuracy: None,
        updated_at: now_ms,
        delay_type: None,
        delay_minutes: None,
        delay_reported_at: None,
    });

    Ok(())
}

#[spacetimedb(reducer)]
pub fn leave_session(_ctx: ReducerContext, session_id: u64, device_id: String) -> Result<(), String> {
    let participant = Participant::iter()
        .find(|p| p.session_id == session_id && p.device_id == device_id)
        .ok_or("Not in session")?;

    if let Some(presence) = Presence::filter_by_participant_id(&participant.id) {
        Presence::delete_by_participant_id(&presence.participant_id);
    }

    if let Some(route) = RouteCache::filter_by_participant_id(&participant.id) {
        RouteCache::delete_by_participant_id(&route.participant_id);
    }

    Participant::delete_by_id(&participant.id);

    let count = Participant::iter().filter(|p| p.session_id == session_id).count();
    if count == 0 {
        if let Some(mut session) = Session::filter_by_id(&session_id) {
            session.status = "ended".to_string();
            Session::update_by_id(&session_id, session);
        }
    }

    Ok(())
}

#[spacetimedb(reducer)]
pub fn end_session(_ctx: ReducerContext, session_id: u64) -> Result<(), String> {
    let mut session = Session::filter_by_id(&session_id).ok_or("Session not found")?;
    session.status = "ended".to_string();
    Session::update_by_id(&session_id, session);
    Ok(())
}

#[spacetimedb(reducer)]
pub fn update_location(
    ctx: ReducerContext,
    session_id: u64,
    device_id: String,
    latitude: f64,
    longitude: f64,
    heading: Option<f64>,
    speed: Option<f64>,
    accuracy: Option<f64>
) -> Result<(), String> {
    let session = Session::filter_by_id(&session_id).ok_or("Session not found")?;
    if session.status != "active" {
        return Err("Session not active".to_string());
    }

    let mut participant = Participant::iter()
        .find(|p| p.session_id == session_id && p.device_id == device_id)
        .ok_or("Not in session")?;

    if let Some(acc) = accuracy {
        if acc > 100.0 {
            return Err("GPS accuracy too low".to_string());
        }
    }

    let now_ms = 0;

    participant.last_seen_at = now_ms;
    Participant::update_by_id(&participant.id, participant.clone());

    if let Some(mut presence) = Presence::filter_by_participant_id(&participant.id) {
        presence.latitude = latitude;
        presence.longitude = longitude;
        presence.heading = heading;
        presence.speed = speed;
        presence.accuracy = accuracy;
        presence.updated_at = now_ms;

        Presence::update_by_participant_id(&participant.id, presence);
    } else {
        Presence::insert(Presence {
            participant_id: participant.id,
            session_id,
            latitude,
            longitude,
            heading,
            speed,
            accuracy,
            updated_at: now_ms,
            delay_type: None,
            delay_minutes: None,
            delay_reported_at: None,
        });
    }

    Ok(())
}

#[spacetimedb(reducer)]
pub fn set_waypoint(
    ctx: ReducerContext,
    session_id: u64,
    latitude: f64,
    longitude: f64,
    name: Option<String>
) -> Result<(), String> {
    let mut session = Session::filter_by_id(&session_id).ok_or("Session not found")?;
    if session.status != "active" {
        return Err("Session not active".to_string());
    }

    let now_ms = 0;
    session.destination_lat = Some(latitude);
    session.destination_lng = Some(longitude);
    session.destination_name = name;
    session.destination_updated_at = Some(now_ms);

    Session::update_by_id(&session_id, session);

    let routes_to_delete: Vec<u64> = RouteCache::iter()
        .filter(|r| r.session_id == session_id)
        .map(|r| r.participant_id)
        .collect();

    for p_id in routes_to_delete {
        RouteCache::delete_by_participant_id(&p_id);
    }

    Ok(())
}

#[spacetimedb(reducer)]
pub fn clear_waypoint(_ctx: ReducerContext, session_id: u64) -> Result<(), String> {
    let mut session = Session::filter_by_id(&session_id).ok_or("Session not found")?;

    session.destination_lat = None;
    session.destination_lng = None;
    session.destination_name = None;
    session.destination_updated_at = None;

    Session::update_by_id(&session_id, session);

    let routes_to_delete: Vec<u64> = RouteCache::iter()
        .filter(|r| r.session_id == session_id)
        .map(|r| r.participant_id)
        .collect();

    for p_id in routes_to_delete {
        RouteCache::delete_by_participant_id(&p_id);
    }

    Ok(())
}

#[spacetimedb(reducer)]
pub fn report_delay(
    ctx: ReducerContext,
    session_id: u64,
    device_id: String,
    delay_type: String,
    delay_minutes: u32
) -> Result<(), String> {
    let participant = Participant::iter()
        .find(|p| p.session_id == session_id && p.device_id == device_id)
        .ok_or("Not in session")?;

    let mut presence = Presence::filter_by_participant_id(&participant.id)
        .ok_or("No presence record")?;

    let now_ms = 0;
    presence.delay_type = Some(delay_type);
    presence.delay_minutes = Some(delay_minutes);
    presence.delay_reported_at = Some(now_ms);

    Presence::update_by_participant_id(&participant.id, presence);
    Ok(())
}

#[spacetimedb(reducer)]
pub fn clear_delay(_ctx: ReducerContext, session_id: u64, device_id: String) -> Result<(), String> {
    let participant = Participant::iter()
        .find(|p| p.session_id == session_id && p.device_id == device_id)
        .ok_or("Not in session")?;

    let mut presence = Presence::filter_by_participant_id(&participant.id)
        .ok_or("No presence record")?;

    presence.delay_type = None;
    presence.delay_minutes = None;
    presence.delay_reported_at = None;

    Presence::update_by_participant_id(&participant.id, presence);
    Ok(())
}

#[spacetimedb(reducer)]
pub fn cache_route(
    ctx: ReducerContext,
    session_id: u64,
    device_id: String,
    polyline: String,
    distance_meters: f64,
    eta_seconds: f64,
    origin_lat: f64,
    origin_lng: f64
) -> Result<(), String> {
    let participant = Participant::iter()
        .find(|p| p.session_id == session_id && p.device_id == device_id)
        .ok_or("Not in session")?;

    let now_ms = 0;

    let route = RouteCache {
        participant_id: participant.id,
        session_id,
        polyline,
        distance_meters,
        eta_seconds,
        origin_lat,
        origin_lng,
        computed_at: now_ms,
    };

    if RouteCache::filter_by_participant_id(&participant.id).is_some() {
        RouteCache::update_by_participant_id(&participant.id, route);
    } else {
        RouteCache::insert(route);
    }

    Ok(())
}
