import { useState } from 'react';
// In a real app, this imports from the generated SpacetimeDB SDK
import { SetWaypoint } from '../spacetime-sdk';

const NOMINATIM_URL = process.env.EXPO_PUBLIC_NOMINATIM_URL || "https://nominatim.openstreetmap.org";

/**
 * Custom hook to handle client-side Nominatim Geocoding.
 * Replaces Convex's `geocodeSearch` action.
 */
export function useGeocoding() {
    const [results, setResults] = useState<any[]>([]);
    const [loading, setLoading] = useState(false);

    const search = async (query: string) => {
        if (!query || query.length < 2) {
            setResults([]);
            return;
        }

        setLoading(true);
        try {
            const url = `${NOMINATIM_URL}/search?format=json&q=${encodeURIComponent(query)}&limit=5`;
            const res = await fetch(url, { headers: { "User-Agent": "GatherWaypoint/1.0" } });
            if (res.ok) {
                const data = await res.json();
                const formatted = data.map((item: any) => ({
                    displayName: item.display_name,
                    name: item.name || item.display_name.split(",")[0],
                    lat: parseFloat(item.lat),
                    lng: parseFloat(item.lon),
                }));
                setResults(formatted);
            }
        } catch (e) {
            console.error("Geocoding failed", e);
            setResults([]);
        } finally {
            setLoading(false);
        }
    };

    const selectWaypoint = (sessionId: number, lat: number, lng: number, name: string) => {
        // Push the selected destination to SpacetimeDB via WebSockets
        SetWaypoint.call(sessionId, lat, lng, name);
    };

    return { search, results, loading, selectWaypoint };
}
