/**
 * Manual SpacetimeDB SDK Mock (Fully Typed Version)
 */

// --- REDUCERS ---

export const CreateSession = {
    call: (deviceId: string, displayName: string) => {
        console.log("SpacetimeDB: Calling CreateSession", { deviceId, displayName });
    }
};

export const JoinSession = {
    call: (code: string, deviceId: string, displayName: string) => {
        console.log("SpacetimeDB: Calling JoinSession", { code, deviceId, displayName });
    }
};

export const LeaveSession = {
    call: (sessionId: number, deviceId: string) => {
        console.log("SpacetimeDB: Calling LeaveSession", { sessionId, deviceId });
    }
};

export const UpdateLocation = {
    call: (sessionId: number, deviceId: string, lat: number, lng: number, heading?: number | null, speed?: number | null, accuracy?: number | null) => {
        // Updated
    }
};

export const SetWaypoint = {
    call: (sessionId: number, lat: number, lng: number, name: string) => {
        console.log("SpacetimeDB: Calling SetWaypoint", { sessionId, lat, lng, name });
    }
};

export const ClearWaypoint = {
    call: (sessionId: number) => {
        console.log("SpacetimeDB: Calling ClearWaypoint", { sessionId });
    }
};

export const CacheRoute = {
    call: (sessionId: number, deviceId: string, polyline: string, distance: number, duration: number, lat: number, lng: number) => {
        // Updated
    }
};

// --- TABLES / MODELS ---

export class Session {
    id: number = 0;
    code: string = "";
    status: string = "active";
    hostId: number = 0; // Added missing field
    destinationLat: number | null = null;
    destinationLng: number | null = null;
    destinationName: string | null = null;

    // UI Convenience
    get destination() {
        if (this.destinationLat === null || this.destinationLng === null) return null;
        return {
            latitude: this.destinationLat,
            longitude: this.destinationLng,
            name: this.destinationName || "Destination"
        };
    }

    static findById(id: number): Session | null { return null; }
    static filterByCode(code: string): Session[] { return []; }
}

export class Participant {
    id: number = 0;
    sessionId: number = 0;
    deviceId: string = "";
    displayName: string = "";
    color: string = "#FF0000";
    delay: number = 0;

    // UI Convenience
    get location() {
        const presence = Presence.findByParticipantId(this.id);
        return presence ? { latitude: presence.latitude, longitude: presence.longitude } : null;
    }

    static findById(id: number): Participant | null { return null; }
    static filterBySessionId(sessionId: number): Participant[] { return []; }
}

export class Presence {
    participantId: number = 0;
    latitude: number = 0;
    longitude: number = 0;
    heading: number | null = null;
    speed: number | null = null;
    accuracy: number | null = null;
    lastUpdate: number = 0;

    static findByParticipantId(participantId: number): Presence | null { return null; }
    static filterBySessionId(sessionId: number): Presence[] { return []; }
}

export class RouteCache {
    participantId: number = 0;
    polyline: string = "";
    distance: number = 0;
    duration: number = 0;
    originLat: number = 0;
    originLng: number = 0;
    computedAt: number = 0;

    static findByParticipantId(participantId: number): RouteCache | null { return null; }
}
