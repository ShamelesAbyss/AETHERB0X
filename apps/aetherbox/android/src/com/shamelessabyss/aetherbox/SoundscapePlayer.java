package com.shamelessabyss.aetherbox;

import android.content.Context;
import android.media.AudioAttributes;
import android.media.AudioFocusRequest;
import android.media.AudioFormat;
import android.media.AudioManager;
import android.media.AudioTrack;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import java.util.ArrayDeque;
import java.util.function.Supplier;

/** Optional sink for original engine PCM. Playback never gates the authoritative simulation. */
final class SoundscapePlayer implements AutoCloseable {
    private static final int RATE = 48000;
    private static final int MAX_SAMPLES = RATE * 2 * 2;
    private static final int MAX_PENDING = 2;
    private static final int CHUNK = 2048;
    private static final AudioAttributes ATTRIBUTES = new AudioAttributes.Builder()
            .setUsage(AudioAttributes.USAGE_GAME)
            .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
            .build();

    private final Object lock = new Object();
    private final AudioManager manager;
    private final Handler focusHandler = new Handler(Looper.getMainLooper());
    private final ArrayDeque<Supplier<float[]>> queue = new ArrayDeque<>(MAX_PENDING);
    private Supplier<float[]> score;
    private final ScoreCueMixer scoreCue = new ScoreCueMixer();
    private boolean closed;
    private boolean resumed;
    private boolean enabled = true;
    private long epoch;
    private long focusToken;
    private volatile SoundLevel soundLevel = SoundLevel.FULL;

    SoundscapePlayer(Context context) {
        manager = context.getApplicationContext().getSystemService(AudioManager.class);
        if (manager != null) {
            Thread thread = new Thread(this::run, "AetherAudio");
            thread.setDaemon(true);
            thread.start();
        }
    }

    boolean hasService() { return manager != null; }

    /** Focus/lifecycle invalidation marker for the world worker's delayed cue. */
    long cueEpoch() {
        synchronized (lock) { return epoch; }
    }
    SoundLevel soundLevel() { return soundLevel; }

    // A level change must not start, unmute, stop, or recreate a session.
    void setSoundLevel(SoundLevel value) {
        if (value != null) soundLevel = value;
    }

    void resume() {
        synchronized (lock) {
            if (!closed) resumed = true;
        }
    }

    void pause() {
        synchronized (lock) {
            resumed = false;
            cancelLocked();
        }
    }

    void setEnabled(boolean value) {
        synchronized (lock) {
            enabled = value;
            if (!enabled) cancelLocked();
        }
    }

    /** Enqueue finite, interleaved L/R float PCM. False means not queued, not a gameplay error. */
    boolean submit(float[] pcm) {
        if (!valid(pcm)) return false;
        float[] copy = pcm.clone();
        return submitGenerated(() -> copy);
    }

    /** Deferred synthesis runs only on AetherAudio, after focus and lifecycle checks. */
    boolean submitGenerated(Supplier<float[]> job) {
        if (manager == null || job == null) return false;
        synchronized (lock) {
            if (!readyLocked() || score!=null || queue.size() >= MAX_PENDING) return false;
            queue.addLast(job);
            lock.notifyAll();
            return true;
        }
    }

    /** No JNI supplier is queued here: only a complete bounded event packet. */
    boolean submitScoreCue(float[] pcm, long requestedEpoch) {
        synchronized (lock) {
            return readyLocked() && score != null && epoch == requestedEpoch && scoreCue.offer(pcm);
        }
    }

    /** Starting the score replaces standalone playback without adding a track. */
    boolean startScore(Supplier<float[]> job) {
        if(manager==null||job==null)return false;
        synchronized(lock) {
            if(!readyLocked()||score!=null)return false;
            cancelLocked();
            score=job;
            lock.notifyAll();
            return true;
        }
    }

    boolean scoreActive() {
        synchronized(lock){return score!=null&&readyLocked();}
    }

    void stopScore() {
        synchronized(lock){if(score!=null)cancelLocked();}
    }

    private static boolean valid(float[] pcm) {
        if (pcm == null || pcm.length == 0 || (pcm.length & 1) != 0
                || pcm.length > MAX_SAMPLES) return false;
        for (float v : pcm) if (!Float.isFinite(v) || v < -1f || v > 1f) return false;
        return true;
    }

    /** Nonblocking: the worker owns stop, release and audio-focus abandonment. */
    @Override public void close() {
        synchronized (lock) {
            closed = true;
            resumed = false;
            cancelLocked();
        }
    }

    private boolean readyLocked() {
        return resumed && enabled && !closed;
    }

    private void cancelLocked() {
        ++epoch;
        queue.clear();
        scoreCue.clear();
        score=null;
        lock.notifyAll();
    }

    private void focusChanged(long token, int change) {
        if (change >= 0) return;
        synchronized (lock) {
            if (focusToken == token) cancelLocked();
        }
    }

    private boolean usable(long generation) {
        synchronized (lock) {
            return generation == epoch && readyLocked();
        }
    }

    private void run() {
        for (;;) {
            final Supplier<float[]> first;
            final long generation;
            final long token;
            final boolean streaming;
            synchronized (lock) {
                while (!closed && queue.isEmpty() && score==null) {
                    try {
                        lock.wait();
                    } catch (InterruptedException interrupted) {
                        Thread.currentThread().interrupt();
                        return;
                    }
                }
                if (closed) return;
                streaming=score!=null;
                first=streaming?score:queue.removeFirst();
                generation = epoch;
                token = ++focusToken;
            }
            playBatch(first, generation, token, streaming);
        }
    }

    private void playBatch(Supplier<float[]> first, long generation, long token, boolean streaming) {
        AudioFocusRequest request = null;
        AudioTrack track = null;
        boolean granted = false;
        try {
            if (!usable(generation)) return;
            request = new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN_TRANSIENT_MAY_DUCK)
                    .setAudioAttributes(ATTRIBUTES)
                    .setOnAudioFocusChangeListener(change -> focusChanged(token, change), focusHandler)
                    .build();
            granted = manager.requestAudioFocus(request) == AudioManager.AUDIOFOCUS_REQUEST_GRANTED;
            if (!granted) {
                dropFailedBatch(generation);
                return;
            }
            if (!usable(generation)) return;
            int minimum = AudioTrack.getMinBufferSize(RATE,
                    AudioFormat.CHANNEL_OUT_STEREO, AudioFormat.ENCODING_PCM_FLOAT);
            if (minimum <= 0 || minimum > 192000) {
                dropFailedBatch(generation);
                return;
            }
            track = new AudioTrack.Builder()
                    .setAudioAttributes(ATTRIBUTES)
                    .setAudioFormat(new AudioFormat.Builder().setSampleRate(RATE)
                            .setChannelMask(AudioFormat.CHANNEL_OUT_STEREO)
                            .setEncoding(AudioFormat.ENCODING_PCM_FLOAT).build())
                    .setTransferMode(AudioTrack.MODE_STREAM)
                    .setBufferSizeInBytes(Math.max(minimum, CHUNK * Float.BYTES * 2))
                    .build();
            if (track.getState() != AudioTrack.STATE_INITIALIZED) {
                dropFailedBatch(generation);
                return;
            }
            if (!usable(generation)) return;
            final AudioTrack playback = track;
            final SoundLevel.TrackGain gain = new SoundLevel.TrackGain(
                    value -> playback.setVolume(value) == AudioTrack.SUCCESS);
            if (!gain.refresh(soundLevel)) {
                dropFailedBatch(generation);
                return;
            }
            if(streaming){
                boolean started=false;
                while(usable(generation)){
                    final float[] block=first.get();
                    if(!usable(generation)||!valid(block))return;
                    synchronized (lock) {
                        if (generation != epoch || !readyLocked()) return;
                        scoreCue.mix(block);
                    }
                    if(!started){track.play();started=true;}
                    if(!writeClip(track,gain,block,block.length,generation))return;
                }
                return;
            }
            long totalFrames = 0;
            // One focus session cannot grow forever under an always-producing caller.
            for (int clips = 0; clips <= MAX_PENDING; ++clips) {
                Supplier<float[]> job;
                synchronized (lock) {
                    if (generation != epoch || !readyLocked()) return;
                    job = clips == 0 ? first : queue.pollFirst();
                }
                if (job == null) break;
                if (!usable(generation)) return;
                float[] pcm = job.get();
                if (!usable(generation)) return;
                if (!valid(pcm)) continue;
                if (totalFrames == 0) track.play();
                if (!writeClip(track,gain, pcm, pcm.length, generation)) {
                    dropFailedBatch(generation);
                    return;
                }
                totalFrames += pcm.length / 2;
            }
            if (totalFrames == 0) return;
            // A streaming track may wait for a full start buffer. Pad only the tail
            // of a short batch, not the gap between queued clips.
            int padding = (int) Math.max(0, Math.min(24000, track.getBufferSizeInFrames() - totalFrames));
            if (padding > 0) {
                float[] silence = new float[CHUNK];
                for (int left = padding * 2; left > 0; left -= CHUNK) {
                    if (!writeClip(track,gain, silence, Math.min(CHUNK, left), generation)) return;
                }
            }
            // WRITE_NON_BLOCKING returns when queued, not heard. Wait for the playback head
            // within a finite deadline; pause/close immediately invalidates the batch.
            long deadline = SystemClock.elapsedRealtime() + 1200L;
            while (usable(generation) && SystemClock.elapsedRealtime() < deadline
                    && Integer.toUnsignedLong(track.getPlaybackHeadPosition()) < totalFrames) {
                if (!gain.refresh(soundLevel)) {
                    dropFailedBatch(generation);
                    return;
                }
                SystemClock.sleep(5L);
            }
        } catch (RuntimeException unusableDevice) {
            dropFailedBatch(generation);
        } finally {
            if(streaming)dropFailedBatch(generation);
            synchronized (lock) {
                if (focusToken == token) ++focusToken;
            }
            if (track != null) {
                try { track.pause(); } catch (RuntimeException ignored) { /* optional sink */ }
                try { track.flush(); } catch (RuntimeException ignored) { /* optional sink */ }
                try { track.release(); } catch (RuntimeException ignored) { /* optional sink */ }
            }
            if (granted) {
                try { manager.abandonAudioFocusRequest(request); }
                catch (RuntimeException ignored) { /* optional sink */ }
            }
        }
    }

    private boolean writeClip(AudioTrack track, SoundLevel.TrackGain gain, float[] pcm, int length, long generation) {
        int offset = 0;
        long deadline = SystemClock.elapsedRealtime() + 3500L;
        while (offset < length && usable(generation)
                && SystemClock.elapsedRealtime() < deadline) {
            if (!gain.refresh(soundLevel)) return false;
            int requested = Math.min(CHUNK, length - offset);
            int wrote = track.write(pcm, offset, requested, AudioTrack.WRITE_NON_BLOCKING);
            if (wrote < 0 || wrote > requested || (wrote & 1) != 0) return false;
            if (wrote == 0) SystemClock.sleep(4L);
            else offset += wrote;
        }
        return offset == length;
    }

    private void dropFailedBatch(long generation) {
        synchronized (lock) {
            if (generation == epoch) cancelLocked();
        }
    }
}
