# SpacetimeDB Migration Architecture Proposal

This document outlines the migration of Gather's backend from Convex to SpacetimeDB, emphasizing why SpacetimeDB is a superior architecture for this specific use case and detailing the new data model, reducers, and client-side handling of external HTTP APIs.

## Why SpacetimeDB over Convex?

Gather is a mobile-first, session-based application requiring high-frequency GPS updates (every 1-3 seconds per user) to coordinate small groups toward a shared destination.

While Gather presents itself as a utility application, its underlying technical requirements mirror those of a real-time multiplayer game. Users are essentially "players" moving around a shared map (the game world), their GPS coordinates are "player transforms" (position and rotation), and the navigation destination is a shared "objective."

**The Convex Problem (Traditional Web Architecture):**
Convex is an excellent general-purpose backend-as-a-service, but its pricing and architecture are optimized for typical web and mobile CRUD applications. High-frequency mutations (like GPS location updates every second for multiple users in a session) quickly become prohibitively expensive and inefficient at scale. In Convex, every location update is a distinct HTTP-based RPC mutation, incurring write costs, triggering full re-evaluations of reactive queries, and causing network overhead for all connected clients. This "request-response" paradigm breaks down when forced to act as a 1Hz game loop.

**The SpacetimeDB Advantage (Gamified Multiplayer Architecture):**
SpacetimeDB's architecture—database-as-a-backend, synchronous local reads, and high-tick-rate WebSocket syncing—is explicitly purpose-built for multiplayer games and high-frequency state synchronization.

*   **The Game Loop Paradigm:** SpacetimeDB operates natively at game-loop speeds (capable of 60+ server ticks per second). It holds the entire database in memory (with transaction logging to disk) allowing reducers to execute with sub-millisecond read/write latencies. It treats GPS updates not as expensive database writes, but as continuous ephemeral state streams.
*   **Cost-Efficiency:** Because it is engineered to expect thousands of state changes per second, you aren't penalized per mutation in the same way as traditional serverless databases. The architecture assumes high-frequency updates are the default.
*   **Synchronous Local Reads (Zero Latency UI):** In a traditional architecture, polling or subscribing to presence data incurs network jitter. SpacetimeDB’s client SDK maintains a local in-memory replica of the relevant database tables, kept continuously in sync via a single persistent WebSocket connection. React hooks read synchronously from this local memory. This means rendering the map with other users' markers happens with zero network latency, resulting in a buttery-smooth UI that feels instantly responsive, exactly like rendering entities in a game engine.
*   **Deterministic Reducers:** State transitions (like joining a session, updating location, or setting a waypoint) are handled by SpacetimeDB reducers. These are pure functions executing directly inside the database memory space, ensuring authoritative and conflict-free state resolution among all clients perfectly in sync.

## Proposed SpacetimeDB Schema (Rust)

The schema will be written in Rust using the `#[spacetimedb(table)]` macro. It translates the Convex tables into a high-performance relational model.

### 1. Session Table
```rust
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
```

### 2. Participant Table
```rust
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
```

### 3. Presence Table (Snapshot Model)
Maintains the invariant: One row per participant. Always updated via reducers.
```rust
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
```

### 4. RouteCache Table
```rust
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
```

## Solving External HTTP Calls (OSRM & Nominatim)

**The Challenge:**
In Convex, external API calls (Geocoding via Nominatim, Routing via OSRM) were handled by server-side `action` functions. SpacetimeDB reducers, however, must be highly deterministic and fast. Making synchronous arbitrary HTTP calls from within a reducer is not natively supported or recommended, as it blocks the game loop.

**The Solution: Client-Side Orchestration**

We will shift the responsibility of interacting with these external APIs to the **React Native Client**.

1.  **Geocoding (Nominatim):**
    *   The user types an address in the Gather app.
    *   The React Native app makes an HTTP `fetch` request directly to the Railway Nominatim proxy.
    *   Once the client receives the coordinates (`lat`, `lng`) and name, it calls the SpacetimeDB reducer: `SetWaypoint::call(session_id, lat, lng, name)`.

2.  **Routing and ETA Calculation (OSRM):**
    *   The Convex `eta.ts` logic (`checkRouteStale`, `haversineDistance`) is moved into a custom React Hook (e.g., `useRouting()`).
    *   The React Native app constantly monitors the local SpacetimeDB cache for changes to its own location and the session's destination.
    *   When the client detects that a new route is needed (e.g., destination changed, drifted >500m from route origin, or >5 mins elapsed), the **Client** makes the HTTP call to the Railway OSRM proxy.
    *   The client receives the `polyline`, `distance`, and `eta`.
    *   The client then pushes this data to the backend by calling the SpacetimeDB reducer: `CacheRoute::call(session_id, polyline, distance, eta, origin_lat, origin_lng)`.
    *   Because SpacetimeDB syncs state via WebSockets, all other participants instantly receive the updated `RouteCache` row for that user and can render the new ETA and polyline.

## Client (React Native) Migration Strategy

1.  **Replace Convex with SpacetimeDB SDK:** Generate the TypeScript SDK from the Rust backend. Replace `ConvexProvider` with SpacetimeDB initialization.
2.  **Local Reads (Hooks):** Replace Convex `useQuery` with custom hooks that query the local SpacetimeDB replica synchronously. For example, `useSession(code)` will call `Session.filterByCode(code)`.
3.  **Writes (Reducers):** Replace Convex `useMutation` with direct calls to generated reducer functions on the SpacetimeDB client (e.g., `UpdateLocation.call(...)`). This sends a fast WebSocket message to the server to execute the state transition.
