import { useEffect, useRef, useCallback } from "react";
import { CacheRoute, Session, Participant } from "../sdk";

/**
 * useRouteRecomputation Hook (SpacetimeDB version)
 * 
 * Triggers route recomputation and caches the result in SpacetimeDB.
 */

const DRIFT_THRESHOLD_M = 500;
const STALE_THRESHOLD_MS = 5 * 60 * 1000; // 5 minutes
const OSRM_URL = process.env.EXPO_PUBLIC_OSRM_URL || "https://router.project-osrm.org";

function haversineDistance(lat1: number, lng1: number, lat2: number, lng2: number) {
    const R = 6371000;
    const dLat = ((lat2 - lat1) * Math.PI) / 180;
    const dLng = ((lng2 - lng1) * Math.PI) / 180;
    const a = Math.sin(dLat / 2) * Math.sin(dLat / 2) +
              Math.cos((lat1 * Math.PI) / 180) * Math.cos((lat2 * Math.PI) / 180) *
              Math.sin(dLng / 2) * Math.sin(dLng / 2);
    const c = 2 * Math.atan2(Math.sqrt(a), Math.sqrt(1 - a));
    return R * c;
}

interface UseRouteRecomputationOptions {
    sessionId: number;
    participantId: number;
    userLocation: { latitude: number; longitude: number } | null;
    destination: { latitude: number; longitude: number } | null;
    enabled?: boolean;
}

export function useRouteRecomputation({
    sessionId,
    participantId,
    userLocation,
    destination,
    enabled = true,
}: UseRouteRecomputationOptions) {
    const lastComputeRef = useRef<{
        destLat: number;
        destLng: number;
        originLat: number;
        originLng: number;
        timestamp: number;
    } | null>(null);

    const isComputing = useRef(false);

    const recompute = useCallback(async () => {
        if (!userLocation || !destination || isComputing.current) return;

        isComputing.current = true;
        try {
            const url = `${OSRM_URL}/route/v1/driving/${userLocation.longitude},${userLocation.latitude};${destination.longitude},${destination.latitude}?overview=full&geometries=geojson`;
            const res = await fetch(url);
            const data = await res.json();

            if (data.routes && data.routes.length > 0) {
                const route = data.routes[0];
                const polyline = JSON.stringify(route.geometry);

                // Push to SpacetimeDB
                CacheRoute.call(
                    sessionId,
                    "device-id-placeholder", // Ideally passed in
                    polyline,
                    route.distance,
                    route.duration,
                    userLocation.latitude,
                    userLocation.longitude
                );

                lastComputeRef.current = {
                    destLat: destination.latitude,
                    destLng: destination.longitude,
                    originLat: userLocation.latitude,
                    originLng: userLocation.longitude,
                    timestamp: Date.now(),
                };
            }
        } catch (error) {
            console.error("Route computation failed:", error);
        } finally {
            isComputing.current = false;
        }
    }, [sessionId, participantId, userLocation, destination]);

    useEffect(() => {
        if (!enabled || !userLocation || !destination) return;
        const last = lastComputeRef.current;

        if (!last || 
            last.destLat !== destination.latitude || 
            last.destLng !== destination.longitude ||
            haversineDistance(last.originLat, last.originLng, userLocation.latitude, userLocation.longitude) > DRIFT_THRESHOLD_M ||
            (Date.now() - last.timestamp) > STALE_THRESHOLD_MS
        ) {
            recompute();
        }
    }, [userLocation, destination, enabled, recompute]);

    return { recompute };
}
