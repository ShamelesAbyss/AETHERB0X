// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import java.io.File;
import java.util.Arrays;
import javax.sound.sampled.AudioFormat;
import javax.sound.sampled.AudioSystem;

/** Pass a real procedural audition from the native accepted-event rehearsal. */
public final class ScoreCueMixerTest {
    private static float[] acceptedCue(String path) throws Exception {
        try (var wav = AudioSystem.getAudioInputStream(new File(path))) {
            AudioFormat f = wav.getFormat();
            assert f.getEncoding() == AudioFormat.Encoding.PCM_SIGNED;
            assert f.getSampleRate() == 48_000f && f.getChannels() == 2;
            assert f.getSampleSizeInBits() == 16 && !f.isBigEndian();
            byte[] bytes = wav.readNBytes(34_560 * 2);
            assert bytes.length == 34_560 * 2;
            float[] cue = new float[bytes.length / 2];
            for (int i=0;i<cue.length;i++) {
                cue[i] = ((short)((bytes[2*i] & 255) | (bytes[2*i+1] << 8))) / 32_768f;
            }
            return cue;
        }
    }

    public static void main(String[] args) throws Exception {
        float[] cue = args.length == 1 ? acceptedCue(args[0]) : new float[] {.4f,-.4f,0f,0f};
        var mix = new ScoreCueMixer();
        assert !mix.offer(new float[34_562]);
        assert !mix.offer(new float[] {Float.NaN,0f});
        assert !mix.offer(new float[] {1f});
        assert mix.offer(cue);
        assert !mix.offer(cue);
        // Two sequential baselines span a phase boundary; mixing must not
        // replace the score or reset its producer. Silence remains bit-exact.
        float[] score = new float[cue.length + 8192];
        for (int i=0;i<score.length;i++) score[i] = .50f*(float)Math.sin(i*.017);
        float[] mixed = score.clone();
        mix.mix(mixed);
        assert !Arrays.equals(score,mixed);
        assert Arrays.equals(score, cue.length, score.length, mixed, cue.length, mixed.length);
        for (float v : mixed) assert Float.isFinite(v) && Math.abs(v)<=1f;
        assert mix.offer(cue);
        float[] split = new float[mixed.length];
        for (int off=0;off<score.length;off+=8192) {
            float[] block = Arrays.copyOfRange(score,off,Math.min(score.length,off+8192));
            mix.mix(block);
            System.arraycopy(block,0,split,off,block.length);
        }
        assert Arrays.equals(split,mixed);
        assert mix.offer(cue);
        var shortBlock = Arrays.copyOf(score,2);
        mix.mix(shortBlock);
        mix.clear(); // same reset used for pause, focus, mute and score exit
        float[] after = score.clone();
        mix.mix(after);
        assert Arrays.equals(score,after);
        assert mix.offer(new float[] {-1f,1f,-1f,1f});
        float[] peaks = {1f,1f,-1f,-1f};
        mix.mix(peaks);
        assert Arrays.equals(peaks,new float[]{1f,1f,-1f,-1f});
        System.out.println("ScoreCueMixerTest PASS; native audition="+(args.length==1));
    }
}
