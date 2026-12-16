package com.qfluidsynthmobile;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.os.Build;
import android.os.IBinder;
import android.util.Log;

/**
 * Service au premier plan : affiche la notification permanente qui signale
 * que qfluidsynth-mobile fait tourner son moteur MIDI/audio, et empêche
 * Android de tuer le processus quand l'écran s'éteint.
 */
public final class SynthService extends Service {
    private static final String TAG = "qfluidsynth-mobile";
    private static final String CHANNEL_ID = "qfluidsynth-mobile-running";
    private static final int NOTIFICATION_ID = 1001;

    public static void start(Context context) {
        Intent intent = new Intent(context, SynthService.class);
        if (Build.VERSION.SDK_INT >= 26) {
            context.startForegroundService(intent);
        } else {
            context.startService(intent);
        }
    }

    public static void stop(Context context) {
        try {
            context.stopService(new Intent(context, SynthService.class));
        } catch (Throwable ignored) {
        }
    }

    @Override
    public void onTaskRemoved(Intent rootIntent) {
        stopSelf();
        super.onTaskRemoved(rootIntent);
    }

    private void ensureChannel(NotificationManager manager) {
        if (Build.VERSION.SDK_INT < 26 || manager == null) {
            return;
        }
        NotificationChannel channel = new NotificationChannel(
                CHANNEL_ID, "Synthèse MIDI", NotificationManager.IMPORTANCE_LOW);
        channel.setDescription("Clavier MIDI et synthèse FluidSynth actifs");
        channel.setShowBadge(false);
        manager.createNotificationChannel(channel);
    }

    @Override
    public void onCreate() {
        super.onCreate();
        NotificationManager manager =
                (NotificationManager) getSystemService(Context.NOTIFICATION_SERVICE);
        ensureChannel(manager);
        Notification notification;
        if (Build.VERSION.SDK_INT >= 26) {
            notification = new Notification.Builder(this, CHANNEL_ID)
                    .setContentTitle("qfluidsynth-mobile")
                    .setContentText("Synthétiseur MIDI prêt")
                    .setSmallIcon(android.R.drawable.ic_media_play)
                    .setOngoing(true)
                    .build();
        } else {
            @SuppressWarnings("deprecation")
            Notification legacy = new Notification.Builder(this)
                    .setContentTitle("qfluidsynth-mobile")
                    .setContentText("Synthétiseur MIDI prêt")
                    .setSmallIcon(android.R.drawable.ic_media_play)
                    .setOngoing(true)
                    .build();
            notification = legacy;
        }
        startForeground(NOTIFICATION_ID, notification);
        Log.i(TAG, "Service de notification démarré");
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        return START_NOT_STICKY;
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }
}
