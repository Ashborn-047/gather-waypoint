import { useEffect } from 'react';
// In a real app, this imports from the generated SpacetimeDB SDK
import { RouteCache, Presence, Session, CacheRoute, UpdateLocation } from '../sdk';

const ROUTE_STALE_MS = 5 * 60 * 1000;
const ROUTE_ORIGIN_DRIFT_M = 500;
const OSRM_URL = process.env.EXPO_PUBLIC_OSRM_URL || "https://router.project-osrm.org";

function haversineDistance(lat1: number, lon1: number, lat2: number, lon2: number) {
    const R = 6371e3;
    const p1 = lat1 * Math.PI / 180;
    const p2 = lat2 * Math.PI / 180;
    const dp = (lat2 - lat1) * Math.PI / 180;
    const dl = (lon2 - lon1) * Math.PI / 180;
    const a = Math.sin(dp / 2) * Math.sin(dp / 2) +
              Math.cos(p1) * Math.cos(p2) *
              Math.sin(dl / 2) * Math.sin(dl / 2);
    const c = 2 * Math.atan2(Math.sqrt(a), Math.sqrt(1 - a));
    return R * c;
}

/**
 * Custom hook to handle client-side OSRM routing.
 * Replaces Convex's `computeRoute` and `eta.ts` logic.
 * Monitors the local SpacetimeDB cache synchronously and triggers an
 * HTTP call to OSRM only when the route is stale.
 */
export function useRouting(sessionId: number, deviceId: string, participantId: number) {
    useEffect(() => {
        // Read synchronously from local in-memory SpacetimeDB cache
        const session = Session.findById(sessionId);
        const presence = Presence.findByParticipantId(participantId);
        const currentRoute = RouteCache.findByParticipantId(participantId);

        if (!session?.destinationLat || !session?.destinationLng || !presence) {
            return;
        }

        const now = Date.now();
        let needsRecompute = false;

        if (!currentRoute) {
            needsRecompute = true;
        } else {
            const isTimeStale = now - currentRoute.computedAt > ROUTE_STALE_MS;
            const drift = haversineDistance(
                currentRoute.originLat,
                currentRoute.originLng,
                presence.latitude,
                presence.longitude
            );
            const isDriftStale = drift > ROUTE_ORIGIN_DRIFT_M;

            needsRecompute = isTimeStale || isDriftStale;
        }

        if (needsRecompute) {
            const fetchRoute = async () => {
                try {
                    const url = `${OSRM_URL}/route/v1/driving/${presence.longitude},${presence.latitude};${session.destinationLng},${session.destinationLat}?overview=full&geometries=geojson`;
                    const res = await fetch(url);
                    const data = await res.json();

                    if (data.routes && data.routes.length > 0) {
                        const route = data.routes[0];
                        const polyline = JSON.stringify(route.geometry);

                        // Push result to SpacetimeDB via WebSockets
                        CacheRoute.call(
                            sessionId,
                            deviceId,
                            polyline,
                            route.distance,
                            route.duration,
                            presence.latitude,
                            presence.longitude
                        );
                    }
                } catch (e) {
                    console.error("Failed to fetch route", e);
                }
            };

            fetchRoute();
        }

    }, [sessionId, deviceId, participantId]); // In a real app, depend on local cache updates
}
