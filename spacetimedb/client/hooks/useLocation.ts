import { useEffect, useState, useCallback } from 'react';
import { UpdateLocation } from "../sdk";
import * as Location from 'expo-location';

interface UseLocationOptions {
    sessionId: number | null;
    deviceId: string | null;
    enabled?: boolean;
    interval?: number;
}

/**
 * useLocation Hook
 * 
 * Periodically gets the device location and sends it to SpacetimeDB via the UpdateLocation reducer.
 */
export const useLocation = ({ sessionId, deviceId, enabled = true, interval = 10000 }: UseLocationOptions) => {
    const [location, setLocation] = useState<{ latitude: number, longitude: number } | null>(null);
    const [error, setError] = useState<string | null>(null);
    const [isTracking, setIsTracking] = useState(false);
    const [permissionStatus, setPermissionStatus] = useState<Location.PermissionStatus | null>(null);

    const requestPermission = useCallback(async () => {
        const { status } = await Location.requestForegroundPermissionsAsync();
        setPermissionStatus(status);
        return status === Location.PermissionStatus.GRANTED;
    }, []);

    const startTracking = useCallback(() => {
        setIsTracking(true);
    }, []);

    const stopTracking = useCallback(() => {
        setIsTracking(false);
    }, []);

    useEffect(() => {
        (async () => {
            const { status } = await Location.getForegroundPermissionsAsync();
            setPermissionStatus(status);
        })();
    }, []);

    useEffect(() => {
        if (!enabled || !isTracking || !sessionId || !deviceId) return;

        let isMounted = true;
        let timer: any;

        const update = async () => {
            try {
                const loc = await Location.getCurrentPositionAsync({
                    accuracy: Location.Accuracy.Balanced,
                });
                
                if (isMounted) {
                    setLocation({
                        latitude: loc.coords.latitude,
                        longitude: loc.coords.longitude
                    });
                    UpdateLocation.call(
                        sessionId,
                        deviceId,
                        loc.coords.latitude,
                        loc.coords.longitude,
                        loc.coords.heading,
                        loc.coords.speed,
                        loc.coords.accuracy
                    );
                }
            } catch (err) {
                if (isMounted) {
                    setError('Could not get location');
                }
            }
        };

        update();
        timer = setInterval(update, interval);

        return () => {
            isMounted = false;
            if (timer) clearInterval(timer);
        };
    }, [enabled, isTracking, sessionId, deviceId, interval]);

    return {
        location,
        error,
        isTracking,
        permissionStatus,
        requestPermission,
        startTracking,
        stopTracking
    };
};
