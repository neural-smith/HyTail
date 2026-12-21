package com.fptbb.hytail;

import android.Manifest;
import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Build;
import org.json.JSONObject;

/**
 * The only surface the Rust CPUI interface calls into.
 *
 * It starts and stops the foreground service that owns the bridge and reads
 * its status. Keeping this small keeps the JNI side in Rust simple.
 */
public final class Bridge {
    private Bridge() {}

    /** The service's latest status JSON. */
    public static String snapshot() {
        return BridgeService.snapshot();
    }

    /**
     * Runs a request from the Rust interface:
     * {"action":"host"|"join"|"stop", ...}.
     */
    public static void command(Context context, String json) {
        try {
            JSONObject request = new JSONObject(json);
            String action = request.optString("action");
            Intent intent = new Intent(context, BridgeService.class);
            if ("host".equals(action)) {
                intent.setAction(BridgeService.START_HOST)
                        .putExtra("preset", request.optString("preset"))
                        .putExtra("protocol", request.optString("protocol"))
                        .putExtra("port", request.optString("port"))
                        .putExtra("target", request.optString("target"))
                        .putExtra("name", request.optString("name"))
                        .putExtra("original", request.optString("original"));
                context.startForegroundService(intent);
            } else if ("join".equals(action)) {
                intent.setAction(BridgeService.START_JOIN)
                        .putExtra("code", request.optString("code"))
                        .putExtra("bind", request.optString("bind", "loopback"))
                        .putExtra("localPort", request.optString("localPort"));
                context.startForegroundService(intent);
            } else if ("stop".equals(action)) {
                intent.setAction(BridgeService.STOP);
                context.startService(intent);
            }
        } catch (Exception ignored) {
            // A malformed request must not take the activity down.
        }
    }

    /** Asks for the notification permission the bridge's status needs. */
    public static void requestNotificationPermission(Activity activity) {
        if (Build.VERSION.SDK_INT >= 33
                && activity.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS)
                        != PackageManager.PERMISSION_GRANTED) {
            activity.requestPermissions(
                    new String[] {Manifest.permission.POST_NOTIFICATIONS}, 2);
        }
    }

    /** Opens a link from the About or footer text. */
    public static void openUrl(Context context, String url) {
        try {
            context.startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(url))
                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
        } catch (Exception ignored) {
            // No browser installed: nothing sensible to do from here.
        }
    }
}
