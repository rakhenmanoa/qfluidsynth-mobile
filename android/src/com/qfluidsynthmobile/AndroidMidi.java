package com.qfluidsynthmobile;

import android.Manifest;
import android.app.Activity;
import android.content.Context;
import android.content.pm.PackageManager;
import android.database.Cursor;
import android.hardware.usb.UsbDevice;
import android.media.midi.MidiDevice;
import android.media.midi.MidiDeviceInfo;
import android.media.midi.MidiInputPort;
import android.media.midi.MidiManager;
import android.media.midi.MidiOutputPort;
import android.media.midi.MidiReceiver;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.HandlerThread;
import android.os.Looper;
import android.provider.OpenableColumns;
import android.util.Log;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.lang.reflect.Method;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Comparator;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;

/**
 * Pont Java vers l'API MIDI Android (android.media.midi).
 *
 * Rust appelle uniquement les méthodes statiques de cette classe via JNI :
 * - listInputs(): une ligne "id\tlibellé" par clavier (ports de sortie > 0) ;
 * - open(deviceId): ouvre une session et renvoie un descripteur > 0 ;
 * - poll(handle): message MIDI reçu (octets bruts) ou null ;
 * - send(handle, data): envoie des octets au clavier (CC, SysEx…) ;
 * - close(handle): ferme la session ;
 * - deviceJson(deviceId): fiche matérielle (MidiDeviceInfo + UsbDevice) ;
 * - sysexQuery(deviceId, requête, délai): ouvre une session temporaire,
 *   envoie la requête et attend une réponse SysEx complète (F0…F7) ;
 * - filesDir()/importContentUri(): stockage privé et import d'un SoundFont
 *   choisi via le sélecteur Android (content://).
 *
 * Aucune dépendance à Qt côté Java : le contexte est obtenu par réflexion
 * (QtNative.activity() puis ActivityThread), ce qui permet de compiler cette
 * classe avec le seul SDK Android.
 */
public final class AndroidMidi {
    private static final String TAG = "qfluidsynth-mobile";
    private static final int PERMISSION_REQUEST = 1001;
    private static final String BUNDLED_SOUNDFONT = "FluidR3_GS.sf2";
    private static Context appContext;
    private static Activity appActivity;
    private static MidiManager midiManager;
    private static HandlerThread callbackThread;
    private static Handler callbackHandler;
    private static final Map<Integer, Session> sessions = new HashMap<>();
    private static int nextHandle = 1;

    private AndroidMidi() {}

    private static final class Session {
        MidiDevice device;
        MidiInputPort input;
        MidiOutputPort output;
        MidiReceiver receiver;
        final BlockingQueue<byte[]> queue = new LinkedBlockingQueue<>();
    }

    /**
     * Fournit le contexte Android depuis le C++ (QNativeInterface::
     * QAndroidApplication::context()). Depuis Qt 6.8, QtNative.activity()
     * n'est plus public : la réflexion échoue et sans ce contexte ni les
     * fichiers, ni MidiManager (USB), ni Oboe (audio) ne peuvent fonctionner.
     */
    public static synchronized void setContext(Context context) {
        if (context == null) {
            return;
        }
        if (context instanceof Activity) {
            appActivity = (Activity) context;
        }
        Context application = context.getApplicationContext();
        appContext = application != null ? application : context;
        Log.i(TAG, "Contexte Android initialisé : " + context.getClass().getName());
    }

    private static synchronized Context appContext() {
        if (appContext != null) {
            return appContext;
        }
        if (appActivity != null) {
            Context application = appActivity.getApplicationContext();
            appContext = application != null ? application : appActivity;
            return appContext;
        }
        try {
            Class<?> qtNative = Class.forName("org.qtproject.qt.android.QtNative");
            Method activityMethod = qtNative.getMethod("activity");
            Object activity = activityMethod.invoke(null);
            if (activity instanceof Context) {
                appContext = ((Context) activity).getApplicationContext();
                if (appContext == null) {
                    appContext = (Context) activity;
                }
                return appContext;
            }
        } catch (Throwable ignored) {
            // Qt 6.8 : QtNative.activity() est privé ; le contexte vient de setContext().
        }
        try {
            Class<?> activityThread = Class.forName("android.app.ActivityThread");
            Method currentApplication = activityThread.getMethod("currentApplication");
            Object application = currentApplication.invoke(null);
            if (application instanceof Context) {
                appContext = (Context) application;
            }
        } catch (Throwable ignored) {
            // Contexte indisponible : les appels échoueront proprement.
        }
        return appContext;
    }

    /** Contexte exposé à Rust pour initialiser ndk-context/Oboe. */
    public static Context context() {
        return appContext();
    }

    /** Préparation au démarrage : permissions runtime et notification d'activité. */
    public static void startup() {
        Context context = appContext();
        if (context == null) {
            Log.w(TAG, "Contexte Android indisponible au démarrage");
            return;
        }
        final Activity activity = appActivity;
        if (activity != null) {
            activity.runOnUiThread(() -> requestRuntimePermissions(activity));
        } else {
            Log.w(TAG, "Aucune activité pour demander les permissions runtime");
        }
        try {
            SynthService.start(context);
        } catch (Throwable error) {
            Log.w(TAG, "Service de notification non démarré", error);
        }
    }

    /** Arrête la notification permanente à la fermeture de l'interface. */
    public static void shutdown() {
        Context context = appContext();
        if (context != null) {
            SynthService.stop(context);
        }
    }

    private static void requestRuntimePermissions(Activity activity) {
        List<String> wanted = new ArrayList<>();
        try {
            if (Build.VERSION.SDK_INT >= 33) {
                if (activity.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS)
                        != PackageManager.PERMISSION_GRANTED) {
                    wanted.add(Manifest.permission.POST_NOTIFICATIONS);
                }
                if (activity.checkSelfPermission("android.permission.READ_MEDIA_AUDIO")
                        != PackageManager.PERMISSION_GRANTED) {
                    wanted.add("android.permission.READ_MEDIA_AUDIO");
                }
            } else if (activity.checkSelfPermission(Manifest.permission.READ_EXTERNAL_STORAGE)
                    != PackageManager.PERMISSION_GRANTED) {
                wanted.add(Manifest.permission.READ_EXTERNAL_STORAGE);
            }
            if (!wanted.isEmpty()) {
                Log.i(TAG, "Demande des permissions : " + wanted);
                activity.requestPermissions(wanted.toArray(new String[0]), PERMISSION_REQUEST);
            }
        } catch (Throwable error) {
            Log.w(TAG, "Demande de permissions impossible", error);
        }
    }

    private static synchronized MidiManager manager() {
        if (midiManager != null) {
            return midiManager;
        }
        Context context = appContext();
        if (context == null) {
            return null;
        }
        midiManager = (MidiManager) context.getSystemService(Context.MIDI_SERVICE);
        if (callbackThread == null) {
            callbackThread = new HandlerThread("qfluidsynth-midi");
            callbackThread.start();
            callbackHandler = new Handler(callbackThread.getLooper());
        }
        return midiManager;
    }

    private static MidiDeviceInfo[] devices() {
        MidiManager manager = manager();
        if (manager == null) {
            return new MidiDeviceInfo[0];
        }
        try {
            MidiDeviceInfo[] result;
            if (Build.VERSION.SDK_INT >= 33) {
                result = manager
                        .getDevicesForTransport(MidiManager.TRANSPORT_MIDI_BYTE_STREAM)
                        .toArray(new MidiDeviceInfo[0]);
            } else {
                result = manager.getDevices();
            }
            Arrays.sort(result, Comparator.comparingInt(MidiDeviceInfo::getId));
            return result == null ? new MidiDeviceInfo[0] : result;
        } catch (Throwable error) {
            return new MidiDeviceInfo[0];
        }
    }

    private static String propString(MidiDeviceInfo info, String key) {
        try {
            Bundle properties = info.getProperties();
            if (properties == null) {
                return "";
            }
            String value = properties.getString(key);
            return value == null ? "" : value;
        } catch (Throwable ignored) {
            return "";
        }
    }

    private static String displayName(MidiDeviceInfo info) {
        String name = propString(info, MidiDeviceInfo.PROPERTY_NAME);
        String product = propString(info, MidiDeviceInfo.PROPERTY_PRODUCT);
        String manufacturer = propString(info, MidiDeviceInfo.PROPERTY_MANUFACTURER);
        StringBuilder builder = new StringBuilder();
        if (!manufacturer.isEmpty()
                && !name.toLowerCase().contains(manufacturer.toLowerCase())) {
            builder.append(manufacturer).append(' ');
        }
        if (!name.isEmpty()) {
            builder.append(name);
        } else if (!product.isEmpty()) {
            builder.append(product);
        } else {
            builder.append("Clavier MIDI");
        }
        if (!product.isEmpty()
                && !builder.toString().toLowerCase().contains(product.toLowerCase())) {
            builder.append(" — ").append(product);
        }
        return builder.toString().trim();
    }

    private static String sanitize(String text) {
        return text.replace('\t', ' ').replace('\n', ' ').replace('\r', ' ').trim();
    }

    /** Une ligne par entrée : "android:<id>\t<libellé>\n". */
    public static String listInputs() {
        StringBuilder out = new StringBuilder();
        for (MidiDeviceInfo info : devices()) {
            try {
                if (info.getOutputPortCount() == 0) {
                    continue; // aucun port ne peut envoyer de MIDI vers nous
                }
            } catch (Throwable ignored) {
                continue;
            }
            out.append("android:").append(info.getId()).append('\t')
                    .append(sanitize(displayName(info))).append('\n');
        }
        return out.toString();
    }

    private static MidiDeviceInfo findDevice(String deviceId) {
        if (deviceId == null) {
            return null;
        }
        String id = deviceId.startsWith("android:")
                ? deviceId.substring("android:".length())
                : deviceId;
        int wanted;
        try {
            wanted = Integer.parseInt(id.trim());
        } catch (NumberFormatException error) {
            return null;
        }
        for (MidiDeviceInfo info : devices()) {
            if (info.getId() == wanted) {
                return info;
            }
        }
        return null;
    }

    private static Session openDevice(String deviceId) {
        MidiManager manager = manager();
        MidiDeviceInfo info = findDevice(deviceId);
        if (manager == null || info == null) {
            return null;
        }
        CountDownLatch latch = new CountDownLatch(1);
        final MidiDevice[] opened = new MidiDevice[1];
        try {
            manager.openDevice(info, device -> {
                opened[0] = device;
                latch.countDown();
            }, callbackHandler);
        } catch (Throwable error) {
            return null;
        }
        try {
            if (!latch.await(3, TimeUnit.SECONDS) || opened[0] == null) {
                return null;
            }
        } catch (InterruptedException error) {
            Thread.currentThread().interrupt();
            return null;
        }
        Session session = new Session();
        session.device = opened[0];
        try {
            int inputNumber = -1;
            int outputNumber = -1;
            for (MidiDeviceInfo.PortInfo port : info.getPorts()) {
                if (port.getType() == MidiDeviceInfo.PortInfo.TYPE_INPUT && inputNumber < 0) {
                    inputNumber = port.getPortNumber();
                } else if (port.getType() == MidiDeviceInfo.PortInfo.TYPE_OUTPUT && outputNumber < 0) {
                    outputNumber = port.getPortNumber();
                }
            }
            if (inputNumber < 0 && info.getInputPortCount() > 0) {
                inputNumber = 0;
            }
            if (outputNumber < 0 && info.getOutputPortCount() > 0) {
                outputNumber = 0;
            }
            if (inputNumber >= 0) {
                session.input = session.device.openInputPort(inputNumber);
            }
            if (outputNumber >= 0) {
                session.output = session.device.openOutputPort(outputNumber);
                session.receiver = new MidiReceiver() {
                    @Override
                    public void onSend(byte[] msg, int offset, int count, long timestamp) {
                        if (count > 0) {
                            session.queue.offer(Arrays.copyOfRange(msg, offset, offset + count));
                        }
                    }
                };
                session.output.connect(session.receiver);
            }
        } catch (Throwable error) {
            closeSession(session);
            return null;
        }
        if (session.input == null && session.output == null) {
            closeSession(session);
            return null;
        }
        return session;
    }

    private static void closeSession(Session session) {
        if (session == null) {
            return;
        }
        try {
            if (session.output != null) {
                if (session.receiver != null) {
                    try {
                        session.output.disconnect(session.receiver);
                    } catch (Throwable ignored) {
                    }
                }
                session.output.close();
            }
        } catch (Throwable ignored) {
        }
        try {
            if (session.input != null) {
                session.input.close();
            }
        } catch (Throwable ignored) {
        }
        try {
            if (session.device != null) {
                session.device.close();
            }
        } catch (Throwable ignored) {
        }
    }

    /** Ouvre une session ; renvoie un descripteur > 0, ou -1 en cas d'échec. */
    public static synchronized int open(String deviceId) {
        Session session = openDevice(deviceId);
        if (session == null) {
            return -1;
        }
        int handle = nextHandle++;
        sessions.put(handle, session);
        return handle;
    }

    /** Message MIDI suivant (octets bruts), ou null si la file est vide. */
    public static byte[] poll(int handle) {
        Session session;
        synchronized (AndroidMidi.class) {
            session = sessions.get(handle);
        }
        if (session == null) {
            return null;
        }
        return session.queue.poll();
    }

    public static boolean send(int handle, byte[] data) {
        Session session;
        synchronized (AndroidMidi.class) {
            session = sessions.get(handle);
        }
        if (session == null || session.input == null || data == null || data.length == 0) {
            return false;
        }
        try {
            session.input.send(data, 0, data.length);
            return true;
        } catch (Throwable error) {
            return false;
        }
    }

    public static synchronized void close(int handle) {
        Session session = sessions.remove(handle);
        closeSession(session);
    }

    /** Envoi ponctuel (CC122, CC121/123…) : session temporaire courte. */
    public static boolean sendToDevice(String deviceId, byte[] data) {
        int handle = open(deviceId);
        if (handle < 0) {
            return false;
        }
        boolean ok = send(handle, data);
        try {
            Thread.sleep(30);
        } catch (InterruptedException error) {
            Thread.currentThread().interrupt();
        }
        close(handle);
        return ok;
    }

    /**
     * Requête SysEx avec attente bornée : renvoie la réponse complète
     * commençant par F0 et finissant par F7, ou null.
     */
    public static byte[] sysexQuery(String deviceId, byte[] request, int timeoutMs) {
        int handle = open(deviceId);
        if (handle < 0) {
            return null;
        }
        try {
            if (!send(handle, request)) {
                return null;
            }
            ByteArrayOutputStream collected = new ByteArrayOutputStream();
            long deadline = System.currentTimeMillis() + Math.max(50, timeoutMs);
            while (System.currentTimeMillis() < deadline) {
                byte[] chunk = poll(handle);
                if (chunk == null) {
                    try {
                        Thread.sleep(15);
                    } catch (InterruptedException error) {
                        Thread.currentThread().interrupt();
                        break;
                    }
                    continue;
                }
                collected.write(chunk, 0, chunk.length);
                byte[] all = collected.toByteArray();
                int start = -1;
                for (int i = 0; i < all.length; i++) {
                    if ((all[i] & 0xFF) == 0xF0) {
                        start = i;
                        break;
                    }
                }
                if (start < 0) {
                    collected.reset();
                    continue;
                }
                for (int i = start + 1; i < all.length; i++) {
                    if ((all[i] & 0xFF) == 0xF7) {
                        return Arrays.copyOfRange(all, start, i + 1);
                    }
                }
            }
            return null;
        } finally {
            close(handle);
        }
    }

    private static String jsonEscape(String value) {
        if (value == null) {
            return "";
        }
        StringBuilder out = new StringBuilder();
        for (int i = 0; i < value.length(); i++) {
            char c = value.charAt(i);
            switch (c) {
                case '"': out.append("\\\""); break;
                case '\\': out.append("\\\\"); break;
                case '\n': out.append("\\n"); break;
                case '\r': out.append("\\r"); break;
                case '\t': out.append("\\t"); break;
                default:
                    if (c < 0x20) {
                        out.append(String.format("\\u%04x", (int) c));
                    } else {
                        out.append(c);
                    }
            }
        }
        return out.toString();
    }

    private static String jsonString(String value) {
        return "\"" + jsonEscape(value == null ? "" : value) + "\"";
    }

    private static String deviceTypeLabel(int type) {
        switch (type) {
            case 1: return "USB";
            case 2: return "Virtuel (inter-applications)";
            case 3: return "Bluetooth";
            case 4: return "USB hôte";
            default: return "type " + type;
        }
    }

    /** Fiche matérielle exposée par Android (MidiDeviceInfo + UsbDevice). */
    public static String deviceJson(String deviceId) {
        MidiDeviceInfo info = findDevice(deviceId);
        if (info == null) {
            return "";
        }
        String name = propString(info, MidiDeviceInfo.PROPERTY_NAME);
        String manufacturer = propString(info, MidiDeviceInfo.PROPERTY_MANUFACTURER);
        String product = propString(info, MidiDeviceInfo.PROPERTY_PRODUCT);
        String version = propString(info, MidiDeviceInfo.PROPERTY_VERSION);
        int serial = -1;
        try {
            serial = info.getProperties().getInt(MidiDeviceInfo.PROPERTY_SERIAL_NUMBER, -1);
        } catch (Throwable ignored) {
        }
        int inputPorts = info.getInputPortCount();
        int outputPorts = info.getOutputPortCount();

        String usbDeviceName = "";
        String usbManufacturer = "";
        String usbProduct = "";
        String usbSerial = "";
        String usbId = "";
        try {
            Bundle properties = info.getProperties();
            UsbDevice usb = null;
            if (properties != null) {
                if (Build.VERSION.SDK_INT >= 33) {
                    usb = properties.getParcelable(MidiDeviceInfo.PROPERTY_USB_DEVICE, UsbDevice.class);
                } else {
                    @SuppressWarnings("deprecation")
                    UsbDevice deprecated = properties.getParcelable(MidiDeviceInfo.PROPERTY_USB_DEVICE);
                    usb = deprecated;
                }
            }
            if (usb != null) {
                usbDeviceName = usb.getDeviceName() == null ? "" : usb.getDeviceName();
                usbId = String.format("%04X:%04X", usb.getVendorId(), usb.getProductId());
                try {
                    usbManufacturer = usb.getManufacturerName() == null ? "" : usb.getManufacturerName();
                } catch (SecurityException ignored) {
                }
                try {
                    usbProduct = usb.getProductName() == null ? "" : usb.getProductName();
                } catch (SecurityException ignored) {
                }
                try {
                    usbSerial = usb.getSerialNumber() == null ? "" : usb.getSerialNumber();
                } catch (SecurityException ignored) {
                    usbSerial = "Non autorisé (permission USB)";
                }
            }
        } catch (Throwable ignored) {
        }

        return "{" +
                "\"name\":" + jsonString(name) + "," +
                "\"manufacturer\":" + jsonString(manufacturer) + "," +
                "\"product\":" + jsonString(product) + "," +
                "\"version\":" + jsonString(version) + "," +
                "\"serialNumber\":" + serial + "," +
                "\"inputPorts\":" + inputPorts + "," +
                "\"outputPorts\":" + outputPorts + "," +
                "\"transport\":" + jsonString(deviceTypeLabel(info.getType())) + "," +
                "\"usbDeviceName\":" + jsonString(usbDeviceName) + "," +
                "\"usbManufacturer\":" + jsonString(usbManufacturer) + "," +
                "\"usbProduct\":" + jsonString(usbProduct) + "," +
                "\"usbSerial\":" + jsonString(usbSerial) + "," +
                "\"usbId\":" + jsonString(usbId) +
                "}";
    }

    /** Copie le SoundFont GM embarqué dans l'APK au premier lancement. */
    private static void ensureBundledSoundfont(Context context) {
        File dir = new File(context.getFilesDir(), "soundfonts");
        File target = new File(dir, BUNDLED_SOUNDFONT);
        if (target.isFile() && target.length() > 0) {
            return;
        }
        if (!dir.exists() && !dir.mkdirs()) {
            return;
        }
        try (InputStream in = context.getAssets().open("soundfonts/" + BUNDLED_SOUNDFONT);
             OutputStream out = new FileOutputStream(target)) {
            byte[] buffer = new byte[64 * 1024];
            int read;
            while ((read = in.read(buffer)) > 0) {
                out.write(buffer, 0, read);
            }
            Log.i(TAG, "SoundFont par défaut copié : " + target.getAbsolutePath());
        } catch (Throwable error) {
            Log.w(TAG, "SoundFont par défaut indisponible", error);
        }
    }

    /** Dossier privé de l'application (config.json et soundfonts/). */
    public static String filesDir() {
        Context context = appContext();
        if (context == null) {
            return System.getProperty("java.io.tmpdir", ".");
        }
        ensureBundledSoundfont(context);
        File dir = context.getFilesDir();
        if (dir == null) {
            return System.getProperty("java.io.tmpdir", ".");
        }
        if (!dir.exists()) {
            dir.mkdirs();
        }
        return dir.getAbsolutePath();
    }

    /**
     * Résout un chemin choisi dans l'interface : un content:// est copié dans
     * files/soundfonts/ (FluidSynth exige un chemin de fichier), un file://
     * est converti en chemin, le reste est rendu tel quel.
     */
    public static String importContentUri(String path) {
        if (path == null) {
            return null;
        }
        String trimmed = path.trim();
        if (trimmed.startsWith("file://")) {
            try {
                String decoded = Uri.parse(trimmed).getPath();
                return decoded == null ? trimmed : decoded;
            } catch (Throwable error) {
                return trimmed;
            }
        }
        if (!trimmed.startsWith("content://")) {
            return trimmed;
        }
        Context context = appContext();
        if (context == null) {
            return null;
        }
        File dir = new File(context.getFilesDir(), "soundfonts");
        if (!dir.exists() && !dir.mkdirs()) {
            return null;
        }
        String name = "soundfont.sf2";
        try {
            String last = null;
            Uri uri = Uri.parse(trimmed);
            try (Cursor cursor = context.getContentResolver().query(
                    uri, new String[]{OpenableColumns.DISPLAY_NAME}, null, null, null)) {
                if (cursor != null && cursor.moveToFirst() && !cursor.isNull(0)) {
                    last = cursor.getString(0);
                }
            } catch (Throwable ignored) {
            }
            if (last == null || last.isEmpty()) {
                last = uri.getLastPathSegment();
                if (last != null) {
                    last = Uri.decode(last);
                }
            }
            if (last != null && !last.isEmpty()) {
                last = last.replaceAll("[^A-Za-z0-9._-]", "_");
                if (last.toLowerCase().endsWith(".sf2") || last.toLowerCase().endsWith(".sf3")) {
                    name = last;
                } else {
                    name = last + ".sf2";
                }
            }
        } catch (Throwable ignored) {
        }
        File target = new File(dir, name);
        try (InputStream in = context.getContentResolver().openInputStream(Uri.parse(trimmed));
             OutputStream out = new FileOutputStream(target)) {
            if (in == null) {
                Log.w(TAG, "Flux illisible pour " + trimmed);
                return null;
            }
            byte[] buffer = new byte[64 * 1024];
            int read;
            while ((read = in.read(buffer)) > 0) {
                out.write(buffer, 0, read);
            }
            Log.i(TAG, "SoundFont importé : " + target.getAbsolutePath());
            return target.getAbsolutePath();
        } catch (Throwable error) {
            Log.w(TAG, "Import du SoundFont impossible", error);
            return null;
        }
    }
}
