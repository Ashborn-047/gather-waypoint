## 2026-01-11 - [CRITICAL] Authorization Bypass in Session Waypoints
**Vulnerability:** The `setWaypoint` and `clearWaypoint` mutations in the `convex/destination.ts` service only required a `sessionId` to perform updates to the shared waypoint.
**Learning:** This constitutes an Insecure Direct Object Reference (IDOR) / authorization bypass vulnerability, as any user who guesses or obtains the `sessionId` could maliciously modify the shared destination without participating in the session.
**Prevention:** Always verify authorization explicitly in mutations. Operations that modify session state should confirm the caller is an active participant in that specific session. The `deviceId` should be required and cross-checked against the `participants` table.
