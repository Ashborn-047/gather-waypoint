use spacetimedb::{ReducerContext, Timestamp, TimeDuration, Table, reducer, table};

// --- SCHEMA ---

#[table(public, accessor = session)]
#[derive(Clone)]
pub struct Session {
    #[primary_key]
    #[auto_inc]
    pub id: u64,
    #[unique]
    pub code: String,
    pub status: String, // "active", "ended"
    pub destination_lat: Option<f64>,
    pub destination_lng: Option<f64>,
    pub destination_name: Option<String>,
    pub destination_updated_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub expires_at: Timestamp,
}

#[table(public, accessor = participant)]
#[derive(Clone)]
pub struct Participant {
    #[primary_key]
    #[auto_inc]
    pub id: u64,
    pub session_id: u64, // Foreign key to Session
    pub device_id: String,
    pub display_name: String,
    pub color: String,
    pub joined_at: Timestamp,
    pub last_seen_at: Timestamp,
}

#[table(public, accessor = presence)]
#[derive(Clone)]
pub struct Presence {
    #[primary_key]
    pub participant_id: u64, // Ensures 1:1 relationship with Participant
    pub session_id: u64,
    pub latitude: f64,
    pub longitude: f64,
    pub heading: Option<f64>,
    pub speed: Option<f64>,
    pub accuracy: Option<f64>,
    pub updated_at: Timestamp,
    // Delay fields inline for fast querying
    pub delay_type: Option<String>,
    pub delay_minutes: Option<u32>,
    pub delay_reported_at: Option<Timestamp>,
}

#[table(public, accessor = route_cache)]
#[derive(Clone)]
pub struct RouteCache {
    #[primary_key]
    pub participant_id: u64,
    pub session_id: u64,
    pub polyline: String,
    pub distance_meters: f64,
    pub eta_seconds: f64,
    pub origin_lat: f64,
    pub origin_lng: f64,
    pub computed_at: Timestamp,
}

// --- CONSTANTS ---
// SESSION_TTL_MICROS: 4 hours
const SESSION_TTL_MICROS: i64 = 4 * 60 * 60 * 1000 * 1000;
const COLORS: [&str; 8] = [
    "#34D399", "#60A5FA", "#F472B6", "#FBBF24",
    "#A78BFA", "#FB923C", "#14B8A6", "#EC4899"
];

// --- UTILS ---

/// A simple Linear Congruential Generator for deterministic random codes
struct SimpleRng {
    state: u64,
}

impl SimpleRng {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_mul(6364136223846793005).wrapping_add(1);
        self.state
    }

    fn gen_range(&mut self, range: std::ops::Range<usize>) -> usize {
        let span = range.end - range.start;
        range.start + (self.next() as usize % span)
    }
}

fn generate_code(seed: u64) -> String {
    let chars: Vec<char> = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789".chars().collect();
    let mut rng = SimpleRng::new(seed);
    (0..6).map(|_| {
        let idx = rng.gen_range(0..chars.len());
        chars[idx]
    }).collect()
}

// --- REDUCERS ---

#[reducer]
pub fn create_session(ctx: &ReducerContext, device_id: String, display_name: String) -> Result<(), String> {
    let now = ctx.timestamp;
    let seed = now.to_micros_since_unix_epoch() as u64;
    
    let mut code = generate_code(seed);
    let mut attempts = 0u64;
    while ctx.db.session().code().find(&code).is_some() && attempts < 10 {
        code = generate_code(seed + attempts);
        attempts += 1;
    }

    if ctx.db.session().code().find(&code).is_some() {
        return Err("Could not generate a unique session code.".to_string());
    }

    let expires_at = now + TimeDuration::from_micros(SESSION_TTL_MICROS);

    let session = Session {
        id: 0,
        code: code.clone(),
        status: "active".to_string(),
        destination_lat: None,
        destination_lng: None,
        destination_name: None,
        destination_updated_at: None,
        created_at: now,
        expires_at,
    };

    ctx.db.session().insert(session);

    let session_id = ctx.db.session().code().find(&code).unwrap().id;

    let participant = Participant {
        id: 0,
        session_id,
        device_id: device_id.clone(),
        display_name,
        color: COLORS[0].to_string(),
        joined_at: now,
        last_seen_at: now,
    };

    ctx.db.participant().insert(participant);

    let participant_id = ctx.db.participant().iter()
        .find(|p| p.session_id == session_id && p.device_id == device_id)
        .unwrap()
        .id;

    ctx.db.presence().insert(Presence {
        participant_id,
        session_id,
        latitude: 0.0,
        longitude: 0.0,
        heading: None,
        speed: None,
        accuracy: None,
        updated_at: now,
        delay_type: None,
        delay_minutes: None,
        delay_reported_at: None,
    });

    Ok(())
}

#[reducer]
pub fn join_session(ctx: &ReducerContext, code: String, device_id: String, display_name: String) -> Result<(), String> {
    let session = ctx.db.session().code().find(&code.to_uppercase()).ok_or("Session not found")?;

    if session.status != "active" {
        return Err("Session has ended".to_string());
    }

    let now = ctx.timestamp;
    if now.to_micros_since_unix_epoch() > session.expires_at.to_micros_since_unix_epoch() {
        return Err("Session has expired".to_string());
    }

    if let Some(_) = ctx.db.participant().iter().find(|p| p.session_id == session.id && p.device_id == device_id) {
        return Ok(());
    }

    let count = ctx.db.participant().iter().filter(|p| p.session_id == session.id).count();
    let color = COLORS[count % COLORS.len()].to_string();

    ctx.db.participant().insert(Participant {
        id: 0,
        session_id: session.id,
        device_id: device_id.clone(),
        display_name,
        color,
        joined_at: now,
        last_seen_at: now,
    });

    let participant_id = ctx.db.participant().iter()
        .find(|p| p.session_id == session.id && p.device_id == device_id)
        .unwrap()
        .id;

    ctx.db.presence().insert(Presence {
        participant_id,
        session_id: session.id,
        latitude: 0.0,
        longitude: 0.0,
        heading: None,
        speed: None,
        accuracy: None,
        updated_at: now,
        delay_type: None,
        delay_minutes: None,
        delay_reported_at: None,
    });

    Ok(())
}

#[reducer]
pub fn leave_session(ctx: &ReducerContext, session_id: u64, device_id: String) -> Result<(), String> {
    let participant = ctx.db.participant().iter()
        .find(|p| p.session_id == session_id && p.device_id == device_id)
        .ok_or("Not in session")?;

    ctx.db.presence().participant_id().delete(&participant.id);
    ctx.db.route_cache().participant_id().delete(&participant.id);
    ctx.db.participant().id().delete(&participant.id);

    let count = ctx.db.participant().iter().filter(|p| p.session_id == session_id).count();
    if count == 0 {
        if let Some(mut session) = ctx.db.session().id().find(&session_id) {
            session.status = "ended".to_string();
            ctx.db.session().id().update(session);
        }
    }

    Ok(())
}

#[reducer]
pub fn end_session(ctx: &ReducerContext, session_id: u64) -> Result<(), String> {
    let mut session = ctx.db.session().id().find(&session_id).ok_or("Session not found")?;
    session.status = "ended".to_string();
    ctx.db.session().id().update(session);
    Ok(())
}

#[reducer]
pub fn update_location(
    ctx: &ReducerContext,
    session_id: u64,
    device_id: String,
    latitude: f64,
    longitude: f64,
    heading: Option<f64>,
    speed: Option<f64>,
    accuracy: Option<f64>
) -> Result<(), String> {
    let session = ctx.db.session().id().find(&session_id).ok_or("Session not found")?;
    if session.status != "active" {
        return Err("Session not active".to_string());
    }

    let mut participant = ctx.db.participant().iter()
        .find(|p| p.session_id == session_id && p.device_id == device_id)
        .ok_or("Not in session")?;

    if let Some(acc) = accuracy {
        if acc > 100.0 {
            return Err("GPS accuracy too low".to_string());
        }
    }

    let now = ctx.timestamp;

    participant.last_seen_at = now;
    ctx.db.participant().id().update(participant.clone());

    if let Some(mut presence) = ctx.db.presence().participant_id().find(&participant.id) {
        presence.latitude = latitude;
        presence.longitude = longitude;
        presence.heading = heading;
        presence.speed = speed;
        presence.accuracy = accuracy;
        presence.updated_at = now;

        ctx.db.presence().participant_id().update(presence);
    } else {
        ctx.db.presence().insert(Presence {
            participant_id: participant.id,
            session_id,
            latitude,
            longitude,
            heading,
            speed,
            accuracy,
            updated_at: now,
            delay_type: None,
            delay_minutes: None,
            delay_reported_at: None,
        });
    }

    Ok(())
}

#[reducer]
pub fn set_waypoint(
    ctx: &ReducerContext,
    session_id: u64,
    latitude: f64,
    longitude: f64,
    name: Option<String>
) -> Result<(), String> {
    let mut session = ctx.db.session().id().find(&session_id).ok_or("Session not found")?;
    if session.status != "active" {
        return Err("Session not active".to_string());
    }

    let now = ctx.timestamp;
    session.destination_lat = Some(latitude);
    session.destination_lng = Some(longitude);
    session.destination_name = name;
    session.destination_updated_at = Some(now);

    ctx.db.session().id().update(session);

    let routes_to_delete: Vec<u64> = ctx.db.route_cache().iter()
        .filter(|r| r.session_id == session_id)
        .map(|r| r.participant_id)
        .collect();

    for p_id in routes_to_delete {
        ctx.db.route_cache().participant_id().delete(&p_id);
    }

    Ok(())
}

#[reducer]
pub fn clear_waypoint(ctx: &ReducerContext, session_id: u64) -> Result<(), String> {
    let mut session = ctx.db.session().id().find(&session_id).ok_or("Session not found")?;

    session.destination_lat = None;
    session.destination_lng = None;
    session.destination_name = None;
    session.destination_updated_at = None;

    ctx.db.session().id().update(session);

    let routes_to_delete: Vec<u64> = ctx.db.route_cache().iter()
        .filter(|r| r.session_id == session_id)
        .map(|r| r.participant_id)
        .collect();

    for p_id in routes_to_delete {
        ctx.db.route_cache().participant_id().delete(&p_id);
    }

    Ok(())
}

#[reducer]
pub fn report_delay(
    ctx: &ReducerContext,
    session_id: u64,
    device_id: String,
    delay_type: String,
    delay_minutes: u32
) -> Result<(), String> {
    let participant = ctx.db.participant().iter()
        .find(|p| p.session_id == session_id && p.device_id == device_id)
        .ok_or("Not in session")?;

    let mut presence = ctx.db.presence().participant_id().find(&participant.id)
        .ok_or("No presence record")?;

    let now = ctx.timestamp;
    presence.delay_type = Some(delay_type);
    presence.delay_minutes = Some(delay_minutes);
    presence.delay_reported_at = Some(now);

    ctx.db.presence().participant_id().update(presence);
    Ok(())
}

#[reducer]
pub fn clear_delay(ctx: &ReducerContext, session_id: u64, device_id: String) -> Result<(), String> {
    let participant = ctx.db.participant().iter()
        .find(|p| p.session_id == session_id && p.device_id == device_id)
        .ok_or("Not in session")?;

    let mut presence = ctx.db.presence().participant_id().find(&participant.id)
        .ok_or("No presence record")?;

    presence.delay_type = None;
    presence.delay_minutes = None;
    presence.delay_reported_at = None;

    ctx.db.presence().participant_id().update(presence);
    Ok(())
}

#[reducer]
pub fn cache_route(
    ctx: &ReducerContext,
    session_id: u64,
    device_id: String,
    polyline: String,
    distance_meters: f64,
    eta_seconds: f64,
    origin_lat: f64,
    origin_lng: f64
) -> Result<(), String> {
    let participant = ctx.db.participant().iter()
        .find(|p| p.session_id == session_id && p.device_id == device_id)
        .ok_or("Not in session")?;

    let now = ctx.timestamp;

    let route = RouteCache {
        participant_id: participant.id,
        session_id,
        polyline,
        distance_meters,
        eta_seconds,
        origin_lat,
        origin_lng,
        computed_at: now,
    };

    if ctx.db.route_cache().participant_id().find(&participant.id).is_some() {
        ctx.db.route_cache().participant_id().update(route);
    } else {
        ctx.db.route_cache().insert(route);
    }

    Ok(())
}
