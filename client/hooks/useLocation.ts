import { useEffect, useState } from 'react';
// In a real app, this imports from the generated SpacetimeDB SDK
import { UpdateLocation, Participant, Session } from '../spacetime-sdk';
import * as Location from 'expo-location'; // Assuming Expo React Native

/**
 * Custom hook to replace Convex's useMutation for location updates.
 * It directly calls the SpacetimeDB reducer 'UpdateLocation' which sends
 * a fast WebSocket message to the server without HTTP overhead.
 */
export function useLocation(sessionId: number, deviceId: string) {
    const [error, setError] = useState<string | null>(null);

    useEffect(() => {
        let locationSubscription: Location.LocationSubscription | null = null;

        const startTracking = async () => {
            let { status } = await Location.requestForegroundPermissionsAsync();
            if (status !== 'granted') {
                setError('Permission to access location was denied');
                return;
            }

            locationSubscription = await Location.watchPositionAsync(
                {
                    accuracy: Location.Accuracy.High,
                    timeInterval: 2000, // Update every 2 seconds
                    distanceInterval: 1, // Or every 1 meter
                },
                (location) => {
                    // Instantly push to SpacetimeDB via WebSockets
                    UpdateLocation.call(
                        sessionId,
                        deviceId,
                        location.coords.latitude,
                        location.coords.longitude,
                        location.coords.heading,
                        location.coords.speed,
                        location.coords.accuracy
                    );
                }
            );
        };

        startTracking();

        return () => {
            if (locationSubscription) {
                locationSubscription.remove();
            }
        };
    }, [sessionId, deviceId]);

    return { error };
}
