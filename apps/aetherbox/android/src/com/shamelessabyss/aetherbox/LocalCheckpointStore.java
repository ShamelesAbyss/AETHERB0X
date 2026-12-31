// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import android.content.Context;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.util.AtomicFile;
import java.io.DataInputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.security.GeneralSecurityException;
import java.security.Key;
import java.security.KeyStore;
import java.security.MessageDigest;
import javax.crypto.KeyGenerator;
import javax.crypto.Mac;
import javax.crypto.SecretKey;

/**
 * Disposable, authenticated cache for named, app-private checkpoints only.
 * Call on a storage worker, never the UI, game/render, or audio thread. The
 * caller owns ABJ validation, native payload validation, and host replacement.
 * No cache failure may prevent the caller from trying the original ABJ.
 */
final class LocalCheckpointStore {
    private static final String DIRECTORY = "aetherbox-staged-v1";
    private static final String ALIAS = "aetherbox.local-checkpoint.hmac.v1";
    private static final String KEYSTORE = "AndroidKeyStore";
    private static final String HMAC = "HmacSHA256";
    private static final int MAGIC = 0x41424331; // ABC1, private Android cache only.
    private static final int TAG_BYTES = 32;
    private static final int HEADER_BYTES = 4 + 36 + 4 + 32 + 4;
    static final int MAX_PAYLOAD = 8 * 1024 * 1024 + 64 * 1024;
    private static final Object LOCK = new Object();
    private final Context context;

    LocalCheckpointStore(Context context) {
        this.context = context.getApplicationContext();
    }

    byte[] read(String slot, byte[] abj) {
        if (!validInput(slot, abj)) return null;
        synchronized (LOCK) {
            try {
                File file = path(slot, false);
                if (file == null || recovery(file) || !file.isFile()
                        || !validLength(file.length())) return null;
                SecretKey key = loadKey(false);
                if (key == null) return null;
                try (FileInputStream in = new FileInputStream(file)) {
                    return readFrame(in, file.length(), key, slot, abj, null);
                }
            } catch (IOException | GeneralSecurityException | RuntimeException unavailable) {
                return null;
            }
        }
    }

    boolean write(String slot, byte[] abj, byte[] payload) {
        if (!validInput(slot, abj) || payload == null || !validPayload(payload.length))
            return false;
        synchronized (LOCK) {
            try {
                File file = path(slot, true);
                if (file == null || recovery(file) || (file.exists() && !file.isFile()))
                    return false;
                SecretKey key = loadKey(true);
                if (key == null) return false;
                AtomicFile atomic = new AtomicFile(file);
                FileOutputStream stream = null;
                byte[] expected;
                try {
                    stream = atomic.startWrite();
                    expected = writeFrame(stream, key, slot, abj, payload);
                    atomic.finishWrite(stream);
                    stream = null;
                } finally {
                    if (stream != null) atomic.failWrite(stream);
                }
                if (recovery(file) || !file.isFile()) return false;
                try (FileInputStream in = new FileInputStream(file)) {
                    // In verify-only mode readFrame streams through a small buffer.
                    return readFrame(in, file.length(), key, slot, abj, expected) != null;
                }
            } catch (IOException | GeneralSecurityException | RuntimeException unavailable) {
                return false;
            }
        }
    }

    private File path(String slot, boolean create) throws IOException {
        File raw = context.getNoBackupFilesDir();
        if (raw == null || Files.isSymbolicLink(raw.toPath())) return null;
        File base = raw.getCanonicalFile();
        if (!base.isDirectory()) return null;
        File dir = child(base, DIRECTORY);
        if (!dir.isDirectory() && (!create || (!dir.mkdir() && !dir.isDirectory()))) return null;
        return child(dir, slot + ".abc1");
    }

    private static File child(File parent, String name) throws IOException {
        File file = new File(parent, name);
        if (Files.isSymbolicLink(file.toPath())
                || !parent.equals(file.getCanonicalFile().getParentFile()))
            throw new IOException("Checkpoint cache path escaped private storage");
        return file;
    }

    private static boolean recovery(File file) throws IOException {
        final File parent = file.getParentFile();
        return child(parent, file.getName() + ".new").exists()
                || child(parent, file.getName() + ".bak").exists();
    }

    private static SecretKey loadKey(boolean create) throws IOException, GeneralSecurityException {
        KeyStore store = KeyStore.getInstance(KEYSTORE);
        store.load(null);
        if (store.containsAlias(ALIAS)) {
            Key key = store.getKey(ALIAS, null);
            return key instanceof SecretKey && HMAC.equalsIgnoreCase(key.getAlgorithm())
                    ? (SecretKey) key : null;
        }
        if (!create) return null;
        KeyGenerator generator = KeyGenerator.getInstance(HMAC, KEYSTORE);
        generator.init(new KeyGenParameterSpec.Builder(ALIAS,
                KeyProperties.PURPOSE_SIGN | KeyProperties.PURPOSE_VERIFY)
                .setDigests(KeyProperties.DIGEST_SHA256).setKeySize(256).build());
        return generator.generateKey();
    }

    private static boolean validInput(String slot, byte[] abj) {
        return WorldSlots.validUuid(slot) && abj != null && abj.length >= 32
                && abj.length <= WorldSlots.MAX_JOURNAL
                && abj[0] == 'A' && abj[1] == 'B' && abj[2] == 'J'
                && (abj[3] == '1' || abj[3] == '2');
    }

    private static boolean validPayload(int length) {
        return length > 0 && length <= MAX_PAYLOAD;
    }

    private static boolean validLength(long length) {
        return length > HEADER_BYTES + TAG_BYTES
                && length <= HEADER_BYTES + (long) MAX_PAYLOAD + TAG_BYTES;
    }

    private static byte[] header(String slot, byte[] abj, int length)
            throws GeneralSecurityException {
        return ByteBuffer.allocate(HEADER_BYTES).putInt(MAGIC)
                .put(slot.getBytes(StandardCharsets.US_ASCII))
                .putInt(abj.length).put(MessageDigest.getInstance("SHA-256").digest(abj))
                .putInt(length).array();
    }

    private static Mac mac(SecretKey key) throws GeneralSecurityException {
        Mac mac = Mac.getInstance(HMAC);
        mac.init(key);
        return mac;
    }

    // Package-visible codecs let desktop JVM tests use an ephemeral test key.
    static byte[] writeFrame(OutputStream out, SecretKey key, String slot,
            byte[] abj, byte[] payload) throws IOException, GeneralSecurityException {
        if (!validInput(slot, abj) || payload == null || !validPayload(payload.length))
            throw new IOException("Invalid checkpoint cache input");
        byte[] head = header(slot, abj, payload.length);
        Mac mac = mac(key);
        mac.update(head);
        mac.update(payload);
        byte[] tag = mac.doFinal();
        out.write(head);
        out.write(payload);
        out.write(tag);
        return tag;
    }

    /** Returns payload only after auth. With expectedTag, verifies publication without copying it. */
    static byte[] readFrame(InputStream stream, long size, SecretKey key, String slot,
            byte[] abj, byte[] expectedTag) throws IOException, GeneralSecurityException {
        if (!validInput(slot, abj) || !validLength(size)) return null;
        DataInputStream in = new DataInputStream(stream);
        byte[] head = new byte[HEADER_BYTES];
        in.readFully(head);
        int length = ByteBuffer.wrap(head).getInt(HEADER_BYTES - 4);
        if (!validPayload(length) || size != HEADER_BYTES + (long) length + TAG_BYTES
                || !MessageDigest.isEqual(head, header(slot, abj, length))) return null;
        Mac mac = mac(key);
        mac.update(head);
        byte[] payload = null;
        if (expectedTag == null) {
            payload = new byte[length];
            in.readFully(payload);
            mac.update(payload);
        } else {
            byte[] chunk = new byte[8192];
            for (int left = length; left > 0;) {
                int n = Math.min(chunk.length, left);
                in.readFully(chunk, 0, n);
                mac.update(chunk, 0, n);
                left -= n;
            }
        }
        byte[] tag = new byte[TAG_BYTES];
        in.readFully(tag);
        if (in.read() != -1 || !MessageDigest.isEqual(mac.doFinal(), tag)
                || (expectedTag != null && !MessageDigest.isEqual(expectedTag, tag))) return null;
        return expectedTag == null ? payload : tag;
    }
}
