import { mutation, query } from "./_generated/server";
import { v } from "convex/values";
import { Id } from "./_generated/dataModel";

/**
 * Destination Service - Waypoint Engine
 * 
 * Manages the shared destination (Waypoint) for a session.
 * All participants navigate toward this single point.
 */

/**
 * Verify that the caller is an active participant in the given session.
 * Throws if the session doesn't exist or the device is not a participant.
 */
async function verifyParticipantOrThrow(
    ctx: any,
    sessionId: Id<"sessions">,
    deviceId: string,
    options?: { requireActive?: boolean }
) {
    const session = await ctx.db.get(sessionId);
    if (!session) {
        throw new Error("Session not found");
    }

    if (options?.requireActive && session.status !== "active") {
        throw new Error("Session not active");
    }

    const participant = await ctx.db
        .query("participants")
        .withIndex("by_device_session", (q: any) =>
            q.eq("deviceId", deviceId).eq("sessionId", sessionId)
        )
        .first();

    if (!participant) {
        throw new Error("Not authorized: must be a participant in this session");
    }

    return { session, participant };
}

/**
 * Invalidate all cached routes for a session.
 * Called when the destination changes or is cleared.
 */
async function invalidateSessionRoutes(ctx: any, sessionId: Id<"sessions">) {
    const routes = await ctx.db
        .query("routes")
        .withIndex("by_session", (q: any) => q.eq("sessionId", sessionId))
        .collect();

    for (const route of routes) {
        await ctx.db.delete(route._id);
    }
}

/**
 * Set the session destination (Waypoint)
 * 
 * When destination changes:
 * - All cached routes become stale
 * - ETA will be recomputed for all participants
 */
export const setWaypoint = mutation({
    args: {
        sessionId: v.id("sessions"),
        deviceId: v.string(),
        latitude: v.number(),
        longitude: v.number(),
        name: v.optional(v.string()),
    },
    handler: async (ctx, { sessionId, deviceId, latitude, longitude, name }) => {
        await verifyParticipantOrThrow(ctx, sessionId, deviceId, { requireActive: true });

        await ctx.db.patch(sessionId, {
            destination: {
                latitude,
                longitude,
                name,
                updatedAt: Date.now()
            },
        });

        await invalidateSessionRoutes(ctx, sessionId);

        return { success: true };
    },
});

/**
 * Clear the session destination
 */
export const clearWaypoint = mutation({
    args: {
        sessionId: v.id("sessions"),
        deviceId: v.string(),
    },
    handler: async (ctx, { sessionId, deviceId }) => {
        await verifyParticipantOrThrow(ctx, sessionId, deviceId);

        await ctx.db.patch(sessionId, {
            destination: undefined,
        });

        await invalidateSessionRoutes(ctx, sessionId);

        return { success: true };
    },
});

/**
 * Get the current destination
 */
export const getWaypoint = query({
    args: {
        sessionId: v.id("sessions"),
    },
    handler: async (ctx, { sessionId }) => {
        const session = await ctx.db.get(sessionId);
        if (!session) return null;

        return session.destination ?? null;
    },
});
