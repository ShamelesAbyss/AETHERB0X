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
    private static final int LEGACY = 0x41424331; // ABC1 authenticates ACP1 directly.
    private static final int FRONTIER = 0x41424332; // ABC2 authenticates the AFP1 digest.
    private static final int TAG_BYTES = 32;
    private static final int HEADER_BYTES = 4 + 36 + 4 + 32 + 4;
    static final int MAX_LEGACY = 8 * 1024 * 1024 + 12 + 36 * 24;
    static final int MAX_PAYLOAD = 32 * 1024 * 1024;
    private static final Object LOCK = new Object();
    private final Context context;

    LocalCheckpointStore(Context context) {
        this.context = context.getApplicationContext();
    }

    byte[] read(String slot, byte[] abj) {
        if (!validInput(slot, abj)) return null;
        synchronized (LOCK) {
            try {
                File file = path(slot, abj, false);
                if (file == null || recovery(file) || !file.isFile()
                        || !validLength(abj, file.length())) return null;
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
        if (!validInput(slot, abj) || !matchesPayload(abj, payload))
            return false;
        synchronized (LOCK) {
            try {
                File file = path(slot, abj, true);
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

    private File path(String slot, byte[] abj, boolean create) throws IOException {
        File raw = context.getNoBackupFilesDir();
        if (raw == null || Files.isSymbolicLink(raw.toPath())) return null;
        File base = raw.getCanonicalFile();
        if (!base.isDirectory()) return null;
        File dir = child(base, DIRECTORY);
        if (!dir.isDirectory() && (!create || (!dir.mkdir() && !dir.isDirectory()))) return null;
        return child(dir, slot + (abj[3] == 'F' ? ".abc2" : ".abc1"));
    }

    static File child(File parent, String name) throws IOException {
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
        return loadKey(ALIAS, create);
    }

    static SecretKey rollingKey(boolean create) throws IOException, GeneralSecurityException {
        return loadKey("aetherbox.private-world.hmac.v1", create);
    }

    private static SecretKey loadKey(String alias, boolean create) throws IOException, GeneralSecurityException {
        KeyStore store = KeyStore.getInstance(KEYSTORE);
        store.load(null);
        if (store.containsAlias(alias)) {
            Key key = store.getKey(alias, null);
            return key instanceof SecretKey && HMAC.equalsIgnoreCase(key.getAlgorithm())
                    ? (SecretKey) key : null;
        }
        if (!create) return null;
        KeyGenerator generator = KeyGenerator.getInstance(HMAC, KEYSTORE);
        generator.init(new KeyGenParameterSpec.Builder(alias,
                KeyProperties.PURPOSE_SIGN | KeyProperties.PURPOSE_VERIFY)
                .setDigests(KeyProperties.DIGEST_SHA256).setKeySize(256).build());
        return generator.generateKey();
    }

    private static boolean validInput(String slot, byte[] abj) {
        return WorldSlots.validUuid(slot) && WorldSlots.canUseLocalCache(abj);
    }

    private static boolean validPayload(byte[] abj, long length) {
        return length >= 12 && length <= (abj[3] == 'F' ? MAX_PAYLOAD : MAX_LEGACY);
    }

    private static boolean matchesPayload(byte[] abj, byte[] payload) {
        return payload != null && validPayload(abj, payload.length)
                && payload[0] == 'A' && payload[1] == (abj[3] == 'F' ? 'F' : 'C')
                && payload[2] == 'P' && payload[3] == '1';
    }

    private static boolean validLength(byte[] abj, long length) {
        return length >= HEADER_BYTES + TAG_BYTES
                && validPayload(abj, length - HEADER_BYTES - TAG_BYTES);
    }

    private static byte[] header(String slot, byte[] abj, int length)
            throws GeneralSecurityException {
        return ByteBuffer.allocate(HEADER_BYTES).putInt(abj[3] == 'F' ? FRONTIER : LEGACY)
                .put(slot.getBytes(StandardCharsets.US_ASCII))
                .putInt(abj.length).put(MessageDigest.getInstance("SHA-256").digest(abj))
                .putInt(length).array();
    }

    // Keep large AFP1 buffers out of Keystore IPC. The ABC2 header separates
    // this construction from ABC1 even when the same installation key is used.
    private static final class Authenticator {
        private final Mac mac;
        private final MessageDigest hash;
        Authenticator(SecretKey key, byte[] head) throws GeneralSecurityException {
            mac = Mac.getInstance(HMAC);
            mac.init(key);
            mac.update(head);
            hash = ByteBuffer.wrap(head).getInt() == FRONTIER
                    ? MessageDigest.getInstance("SHA-256") : null;
        }
        void update(byte[] part, int n) {
            if (hash == null) mac.update(part, 0, n);
            else hash.update(part, 0, n);
        }
        byte[] finish() {
            return hash == null ? mac.doFinal() : mac.doFinal(hash.digest());
        }
    }

    // Package-visible codecs let desktop JVM tests use an ephemeral test key.
    static byte[] writeFrame(OutputStream out, SecretKey key, String slot,
            byte[] abj, byte[] payload) throws IOException, GeneralSecurityException {
        if (!validInput(slot, abj) || !matchesPayload(abj, payload))
            throw new IOException("Invalid checkpoint cache input");
        byte[] head = header(slot, abj, payload.length);
        Authenticator auth = new Authenticator(key, head);
        auth.update(payload, payload.length);
        byte[] tag = auth.finish();
        out.write(head);
        out.write(payload);
        out.write(tag);
        return tag;
    }

    /** Returns payload only after auth. With expectedTag, verifies publication without copying it. */
    static byte[] readFrame(InputStream stream, long size, SecretKey key, String slot,
            byte[] abj, byte[] expectedTag) throws IOException, GeneralSecurityException {
        if (!validInput(slot, abj) || !validLength(abj, size)) return null;
        DataInputStream in = new DataInputStream(stream);
        byte[] head = new byte[HEADER_BYTES];
        in.readFully(head);
        int length = ByteBuffer.wrap(head).getInt(HEADER_BYTES - 4);
        if (!validPayload(abj, length) || size != HEADER_BYTES + (long) length + TAG_BYTES
                || !MessageDigest.isEqual(head, header(slot, abj, length))) return null;
        Authenticator auth = new Authenticator(key, head);
        byte[] payload = null;
        if (expectedTag == null) {
            try {
                payload = new byte[length];
            } catch (OutOfMemoryError tooLargeForCache) {
                return null; // The small authoritative ABJ remains readable.
            }
            in.readFully(payload);
            auth.update(payload, payload.length);
        } else {
            byte[] chunk = new byte[8192];
            for (int left = length; left > 0;) {
                int n = Math.min(chunk.length, left);
                in.readFully(chunk, 0, n);
                auth.update(chunk, n);
                left -= n;
            }
        }
        byte[] tag = new byte[TAG_BYTES];
        in.readFully(tag);
        if (in.read() != -1 || !MessageDigest.isEqual(auth.finish(), tag)
                || (expectedTag != null && !MessageDigest.isEqual(expectedTag, tag))) return null;
        if (expectedTag == null && !matchesPayload(abj, payload)) return null;
        return expectedTag == null ? payload : tag;
    }
}
