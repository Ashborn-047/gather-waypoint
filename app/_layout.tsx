import { Stack } from "expo-router";
import { StatusBar } from "expo-status-bar";
import { View, StyleSheet } from "react-native";
import "react-native-get-random-values";
import "react-native-url-polyfill/auto";
// SpacetimeDB client initialization will go here
// import SpacetimeDBClient from "../spacetimedb/client/sdk";

/**
 * Root Layout
 * 
 * Sets up providers and navigation structure for the Gather app.
 */

export default function RootLayout() {

    return (
        <View style={styles.container}>
            <StatusBar style="light" />
            <Stack
                screenOptions={{
                    headerShown: false,
                    contentStyle: { backgroundColor: "#0a0a0a" },
                    animation: "slide_from_right",
                }}
            >
                <Stack.Screen name="index" />
                <Stack.Screen name="session/[id]" />
                <Stack.Screen name="join/[code]" />
            </Stack>
        </View>
    );
}

const styles = StyleSheet.create({
    container: {
        flex: 1,
        backgroundColor: "#0a0a0a",
    },
});
