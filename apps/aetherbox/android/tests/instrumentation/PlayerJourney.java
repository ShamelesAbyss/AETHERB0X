// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox.tests;

import android.app.Activity;
import android.app.Instrumentation;
import android.app.UiAutomation;
import android.content.Intent;
import android.graphics.Bitmap;
import android.graphics.Rect;
import android.os.Build;
import android.os.Bundle;
import android.os.SystemClock;
import android.view.InputDevice;
import android.view.MotionEvent;
import android.view.accessibility.AccessibilityNodeInfo;

import java.io.File;
import java.io.RandomAccessFile;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.security.MessageDigest;
import java.util.Arrays;
import java.util.HashSet;
import java.util.Locale;
import java.util.zip.CRC32;

/**
 * Platform-only connected tests. No AndroidX, test build type, reflection,
 * production entry point, direct JNI calls or modifications to saved games.
 * Gameplay changes use the UI. The optional checkpoint journey also injects
 * a fault in one newly created disposable cache tag. ABJs stay read-only.
 */
public final class PlayerJourney extends Instrumentation {
    private static final String APP = "com.shamelessabyss.aetherbox";
    private String phase, stage, fixture;
    private UiAutomation ui;
    private final Bundle results = new Bundle();

    @Override public void onCreate(Bundle arguments) {
        super.onCreate(arguments);
        phase = arguments.getString("phase", "");
        fixture = arguments.getString("fixture", "");
        start();
    }

    @Override public void onStart() {
        try {
            check(Build.HARDWARE.contains("ranchu") || Build.HARDWARE.contains("goldfish"),
                    "Requires a disposable Android emulator");
            stage = "launch";
            check(APP.equals(getTargetContext().getPackageName()), "Unexpected target");
            android.content.pm.PackageInfo info = getTargetContext().getPackageManager().getPackageInfo(APP, 0);
            boolean prior = "baseline".equals(phase);
            check(info.versionCode == (prior ? 8 : 9)
                    && (prior ? "0.7.0" : "0.8.0").equals(info.versionName),
                    "Wrong build " + info.versionName + " (" + info.versionCode + ")");
            ui = getUiAutomation();
            if (Build.VERSION.SDK_INT == 35 && ("baseline".equals(phase) || "checkpoint-save".equals(phase))) {
                settleLauncher();
                stage = "launch";
            }
            Intent intent = new Intent(Intent.ACTION_MAIN).setClassName(APP, APP + ".WorldActivity")
                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            Activity screen = startActivitySync(intent);
            check(screen != null, "No activity");
            ready();
            switch (phase) {
                case "baseline": baseline(); break;
                case "upgrade": upgrade(); break;
                case "journey": journey(); break;
                case "unfolded": unfolded(); break;
                case "everbloom": everbloom(); break;
                case "checkpoint-save":
                case "checkpoint-hit":
                case "checkpoint-fallback":
                case "checkpoint-repaired":
                    checkpoint(); break;
                case "checkpoint-private":
                case "checkpoint-resume":
                    privateWorld(); break;
                default: throw new AssertionError("Unknown phase " + phase);
            }
            results.putString("result", "OMNI_PASS " + phase);
            finish(Activity.RESULT_OK, results);
        } catch (Throwable t) {
            results.putString("failure", "OMNI_FAIL " + phase + " at " + stage + " " + t);
            results.putString("stack", android.util.Log.getStackTraceString(t));
            // The host's exit trap runs after finish() has torn down this
            // process. Capture the active window and frame while still here.
            if (ui != null) {
                try {
                    AccessibilityNodeInfo root = ui.getRootInActiveWindow();
                    if (root != null) results.putString("failure_window",
                            s(root.getPackageName()) + " #" + root.getWindowId());
                    shot("failure-" + phase);
                } catch (Throwable capture) {
                    results.putString("capture_error", capture.toString());
                }
            }
            finish(Activity.RESULT_CANCELED, results);
        }
    }

    private static void check(boolean ok, String why) {
        if (!ok) throw new AssertionError(why);
    }
    private static void waitMs(long ms) { SystemClock.sleep(ms); }
    private static long now() { return SystemClock.uptimeMillis(); }
    private static String s(CharSequence text) { return text == null ? "" : text.toString(); }

    // Find visible, user-facing labels in the active window only. '+' prefix
    // denotes substring matching, '=' denotes exact (case-insensitive) text.
    private AccessibilityNodeInfo scan(AccessibilityNodeInfo n, String query) {
        if (n == null) return null;
        String text = s(n.getText()), desc = s(n.getContentDescription());
        String label = query.substring(1);
        if (n.isVisibleToUser() && (query.charAt(0) == '='
                ? label.equalsIgnoreCase(text) || label.equalsIgnoreCase(desc)
                : text.contains(label) || desc.contains(label))) return n;
        for (int i = 0; i < n.getChildCount(); i++) {
            AccessibilityNodeInfo match = scan(n.getChild(i), query);
            if (match != null) return match;
        }
        return null;
    }
    private AccessibilityNodeInfo node(String query) {
        stage = "waiting for " + query;
        long deadline = now() + 45_000;
        boolean scrolled = false;
        do {
            AccessibilityNodeInfo root = ui.getRootInActiveWindow();
            AccessibilityNodeInfo match = scan(root, query);
            if (match != null) return match;
            if (!scrolled && now() > deadline - 43_000 && root != null) {
                scrolled = scrollList(root);
            }
            waitMs(140);
        } while (now() < deadline);
        throw new AssertionError("Missing control or status " + query);
    }
    // Boot completion can precede a Quickstep input timeout. Recover only the
    // system launcher, before any player window or gameplay touch exists.
    private void settleLauncher() {
        stage = "waiting for Android Home";
        final long start = now();
        long since = 0;
        int window = -1, samples = 0;
        boolean recovered = false;
        while (now() - start < 75_000) {
            AccessibilityNodeInfo root = ui.getRootInActiveWindow();
            if (quickstep(root)) {
                check(!recovered, "Quickstep stalled again");
                int dialog = root.getWindowId();
                shot("quickstep-stall");
                stage = "waiting for Android Home";
                root = ui.getRootInActiveWindow();
                if (quickstep(root) && root.getWindowId() == dialog) {
                    AccessibilityNodeInfo close = scan(root, "=Close app");
                    check(close != null && close.performAction(AccessibilityNodeInfo.ACTION_CLICK),
                            "Quickstep system control unavailable");
                    recovered = true;
                    results.putString("launcher", "Quickstep system recovery once");
                    waitMs(1_500);
                }
                samples = 0;
                continue;
            }
            // Refresh across a full input-timeout interval. A stale, empty or
            // replaced active window cannot satisfy this check.
            if (root != null && "com.android.launcher3".equals(s(root.getPackageName()))
                    && root.refresh() && root.isVisibleToUser() && root.getChildCount() > 0) {
                if (samples == 0 || window != root.getWindowId()) {
                    window = root.getWindowId();
                    since = now();
                    samples = 0;
                }
                if (++samples >= 3 && now() - since >= 6_000) {
                    results.putLong("launcher_ready_ms", now() - start);
                    return;
                }
            } else {
                samples = 0;
            }
            waitMs(400);
        }
        shot("launcher-not-ready");
        throw new AssertionError("Quickstep did not settle before player launch");
    }
    private boolean quickstep(AccessibilityNodeInfo root) {
        return root != null && "android".equals(s(root.getPackageName()))
                && (scan(root, "=Quickstep isn't responding") != null
                    || scan(root, "=Quickstep isn’t responding") != null)
                && scan(root, "=Wait") != null && scan(root, "=Close app") != null;
    }
    private boolean scrollList(AccessibilityNodeInfo n) {
        if (n == null) return false;
        if (n.isScrollable() && s(n.getClassName()).contains("ListView")
                && n.performAction(AccessibilityNodeInfo.ACTION_SCROLL_FORWARD)) return true;
        for (int i=0;i<n.getChildCount();i++) if (scrollList(n.getChild(i))) return true;
        return false;
    }
    private void click(AccessibilityNodeInfo n) {
        Rect r = bounds(n);
        // Go through touch dispatch, including dialogs with a clickable row
        // but a non-clickable text child. Never invoke a listener directly.
        tap(r.centerX(), r.centerY());
        waitMs(340);
    }
    private void press(String name) { click(node("=" + name)); }
    private void expect(String text) { node("+" + text); }
    private Rect bounds(AccessibilityNodeInfo n) {
        Rect r = new Rect();
        n.getBoundsInScreen(r);
        check(!r.isEmpty(), "No screen bounds");
        return r;
    }
    private Rect map() { return bounds(node("+World map.")); }
    private void ready() {
        expect("Vulkan queue accepted");
        map();
        waitMs(600);
    }
    private void shot(String label) {
        stage = label;
        waitMs(420);
        Bundle b = new Bundle();
        b.putString("shot", label);
        sendStatus(1,b);
        // Allow the host to finish pulling this frame before another tab
        // replaces it. The Annals text scrolls as a single native view.
        waitMs("annals".equals(label) ? 2500 : 1250);
    }
    private void send(MotionEvent e) {
        try {
            e.setSource(InputDevice.SOURCE_TOUCHSCREEN);
            check(ui.injectInputEvent(e,true), "Touch injection rejected");
        } finally { e.recycle(); }
    }
    private void touch(long down,int action,float x,float y) {
        send(MotionEvent.obtain(down,now(),action,x,y,0));
    }
    private void tap(float x,float y) {
        long down=now();
        touch(down,MotionEvent.ACTION_DOWN,x,y);
        waitMs(55);
        touch(down,MotionEvent.ACTION_UP,x,y);
    }
    private void pinch(Rect r) {
        stage = "two-finger zoom";
        final long down = now();
        MotionEvent.PointerProperties[] properties = new MotionEvent.PointerProperties[2];
        MotionEvent.PointerCoords[] coords = new MotionEvent.PointerCoords[2];
        for (int i=0; i<2; i++) {
            properties[i]=new MotionEvent.PointerProperties();
            properties[i].id=i;
            properties[i].toolType=MotionEvent.TOOL_TYPE_FINGER;
            coords[i]=new MotionEvent.PointerCoords();
            coords[i].y=r.centerY();
            coords[i].size=0.1f;
            coords[i].pressure=1;
        }
        float side = Math.min(r.width(),r.height());
        for(int k=0;k<16;k++) {
            float delta = side * (0.08f + Math.max(0,Math.min(12,k-1))*0.022f);
            coords[0].x=r.centerX()-delta;
            coords[1].x=r.centerX()+delta;
            int code=k==0?MotionEvent.ACTION_DOWN:k==1?
                    MotionEvent.ACTION_POINTER_DOWN|(1<<MotionEvent.ACTION_POINTER_INDEX_SHIFT):
                    k==14?MotionEvent.ACTION_POINTER_UP|(1<<MotionEvent.ACTION_POINTER_INDEX_SHIFT):
                    k==15?MotionEvent.ACTION_UP:MotionEvent.ACTION_MOVE;
            send(MotionEvent.obtain(down,now(),code,(k==0||k==15)?1:2,properties,coords,
                    0,0,1,1,0,0,InputDevice.SOURCE_TOUCHSCREEN,0));
            // Leave multiple presentation intervals between changes in
            // span. Slow guests can otherwise batch all moves into the
            // detector's initial threshold crossing and lose the zoom.
            if (code == MotionEvent.ACTION_MOVE) waitForIdleSync();
            waitMs(110);
        }
        waitMs(760);
    }
    private void drag(Rect r) {
        long down=now();
        for(int i=0;i<=14;i++){
            int action=i==0?MotionEvent.ACTION_DOWN:i==14?MotionEvent.ACTION_UP:MotionEvent.ACTION_MOVE;
            touch(down,action,r.centerX()+r.width()*(0.10f-i*0.018f),r.centerY()+r.height()*0.006f*i);
            waitMs(33);
        }
        waitMs(640);
    }
    private int[] inspectPixels(Rect r) {
        Bitmap raw=ui.takeScreenshot();
        check(raw!=null,"Missing screenshot");
        Bitmap b=raw.copy(Bitmap.Config.ARGB_8888,false);
        raw.recycle();
        check(b!=null,"Could not read pixels");
        HashSet<Integer> colors=new HashSet<>();
        int[] samples=new int[32*32];
        int side=Math.min(r.width(),r.height());
        for(int j=0;j<32;j++)for(int i=0;i<32;i++) {
            int pixel=b.getPixel(r.centerX()+(i-16)*side/42,r.centerY()+(j-16)*side/42);
            samples[j*32+i]=pixel;
            colors.add(pixel);
        }
        b.recycle();
        check(colors.size()>15, "World surface is nearly blank");
        return samples;
    }
    private void play() {
        press("Play"); expect("Pause simulation");
        shot(phase+"-playing");
        press("Pause"); expect("Play simulation");
        waitMs(450);
    }
    private void save() {
        press("World");press("Save current world");expect("World saved");
        waitMs(340);
    }
    // A new dialog can expose nodes before its rows have stopped moving.
    // Wait for the same visible target in the same app window for 320 ms.
    // A ListView may own click handling for a non-clickable text child.
    private AccessibilityNodeInfo settledTarget(String context,String label,boolean button) {
        node(label);
        stage="settling "+label+" in "+context;
        final long deadline=now()+8000;
        int window=-1;
        Rect previous=null;
        long steadySince=0;
        do {
            AccessibilityNodeInfo root=ui.getRootInActiveWindow();
            AccessibilityNodeInfo current=scan(root,label);
            Rect target=new Rect();
            if(current!=null)current.getBoundsInScreen(target);
            if(current!=null&&!target.isEmpty()&&APP.equals(s(root.getPackageName()))
                    &&root.getWindowId()==current.getWindowId()&&current.isEnabled()
                    &&(!button||current.isClickable())&&scan(root,context)!=null) {
                if(window!=current.getWindowId()||!target.equals(previous)) {
                    window=current.getWindowId();
                    previous=target;
                    steadySince=now();
                }else if(now()-steadySince>=320)return current;
            }else previous=null;
            waitMs(80);
        }while(now()<deadline);
        throw new AssertionError("Unstable "+label+" in "+context);
    }
    private void load(String name) {
        press("World");press("Load saved world");click(node("+"+name));
        expect("Load this checkpoint?");
        // Android can expose a dialog through accessibility before the
        // window finishes laying out. Never tap a stale positive-button
        // rectangle. Confirm the active window and hit target twice.
        AccessibilityNodeInfo confirm=settledTarget("+Load this checkpoint?","=Load",true);
        // Measured up to the first observed status, including input and poll
        // latency. This is an upper bound, not native decode or render time.
        long started=now();
        click(confirm);
        AccessibilityNodeInfo status=node("+Saved world reopened");
        results.putLong("load_to_status_ms",now()-started);
        boolean cached=s(status.getContentDescription()).contains(" · checkpoint · paused");
        results.putString("restore_path",cached?"checkpoint":"replay");
        expect("Vulkan queue accepted");
        results.putLong("load_to_vulkan_ms",now()-started);
        map();
        waitMs(600);
    }

    private byte[] saveBytes(long seed) throws Exception {
        File[] files=new File(getTargetContext().getFilesDir(),"aetherbox-realms").listFiles();
        check(files!=null, "Missing shelf");
        byte[] found=null;
        for(File entry:files) {
            if(!entry.getName().endsWith(".abj1"))continue;
            check(entry.length()>=32 && entry.length()<=28+8192*32+4,"Unexpected save length");
            byte[] bytes=Files.readAllBytes(entry.toPath());
            ByteBuffer b=ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN);
            if(b.getLong(4)!=seed)continue;
            check(found==null,"Ambiguous test slot");
            boolean frontier=seed==9181 || seed==584;
            // 584 is created on the previous APK and must retain its old law.
            // Both fresh 9181 paths (launch and Create) require Independent.
            int rules=seed==9181?0xa1:seed==584?0x81:1;
            check(b.getInt(0)==(frontier?0x464a4241:0x384a4241)
                    &&(bytes[15]&255)==rules,"Wrong rules for seed "+seed+": "+(bytes[15]&255));
            check(b.getShort(12)==64,"Unexpected world side");
            int commands=b.getInt(24);
            check(commands>0 && bytes.length==32+commands*32,"Incorrect journal size");
            CRC32 crc=new CRC32();crc.update(bytes,0,bytes.length-4);
            check(b.getInt(bytes.length-4)==(int)crc.getValue(),"Save CRC mismatch");
            long tick=b.getLong(16);
            check(tick>(seed==7433?8:0),"Simulation never advanced");
            results.putLong(seed==584?"frontier_tick":"saved_tick",tick);
            if(seed==584) {
                check(bytes[14]==6 && tick==8,"Expected the original Watershed 584 at tick eight");
            }
            if(seed==9181) {
                check(bytes[14]==6,"Expected Watershed");
                if(phase.startsWith("checkpoint-")){
                    check(tick==8,"Expected exactly eight ordinary steps");
                }else{
                    boolean raised=false;
                    for(int at=28;at<bytes.length-4;at+=32)
                        raised|=bytes[at+8]==5 && bytes[at+13]==0;
                    check(raised,"No accepted Raise power in saved commands");
                }
            }
            found=bytes;
        }
        check(found!=null,"Missing saved seed "+seed);
        return found;
    }
    private String digest(byte[] bytes) throws Exception {
        StringBuilder out=new StringBuilder();
        for(byte b:MessageDigest.getInstance("SHA-256").digest(bytes))
            out.append(String.format(Locale.US,"%02x",b&255));
        return out.toString();
    }

    // Only the isolated checkpoint journey uses this witness. A path must
    // originate from this guest's unique fresh save and match its ABC2 header.
    private File checkpointFile(byte[] journal) throws Exception {
        File shelf=new File(getTargetContext().getFilesDir(),"aetherbox-realms");
        File[] files=shelf.listFiles();
        check(files!=null&&files.length==1,"Expected one new private world");
        String name=files[0].getName();
        check(name.matches("[0-9a-f-]{36}\\.abj1"),"Unexpected slot name");
        String id=name.substring(0,36);
        java.util.UUID uuid=java.util.UUID.fromString(id);
        check(uuid.version()==4&&uuid.variant()==2&&id.equals(uuid.toString()),"Invalid slot");
        String binding=id+"-"+digest(journal);
        if(!"checkpoint-save".equals(phase))check(binding.equals(fixture),"Different guest fixture");
        results.putString("fixture",binding);
        File base=getTargetContext().getNoBackupFilesDir().getCanonicalFile();
        File cache=new File(new File(base,"aetherbox-staged-v1"),id+".abc2");
        check(cache.equals(cache.getCanonicalFile())&&cache.isFile(),"Private cache missing");
        try(RandomAccessFile in=new RandomAccessFile(cache,"r")){
            check(in.readInt()==0x41424332,"Not ABC2");
            byte[] owner=new byte[36],hash=new byte[32];
            in.readFully(owner);
            check(id.equals(new String(owner,StandardCharsets.US_ASCII)),"Wrong cache slot");
            check(in.readInt()==journal.length,"Wrong journal length");
            in.readFully(hash);
            check(Arrays.equals(hash,MessageDigest.getInstance("SHA-256").digest(journal)),"Wrong journal digest");
            int size=in.readInt();
            check(size>=12&&size<=32*1024*1024&&in.length()==80L+size+32,"Wrong AFP1 size");
            check(in.readInt()==0x41465031,"Not AFP1");
            results.putInt("checkpoint_bytes",size);
        }
        return cache;
    }

    private byte[] checkpointTag(File cache) throws Exception {
        byte[] tag=new byte[32];
        try(RandomAccessFile frame=new RandomAccessFile(cache,"r")){
            frame.seek(frame.length()-tag.length);
            frame.readFully(tag);
        }
        return tag;
    }

    private void checkpoint() throws Exception {
        results.putInt("checkpoint_pid",android.os.Process.myPid());
        boolean first="checkpoint-save".equals(phase);
        boolean fallback="checkpoint-fallback".equals(phase);
        if(first){
            check(fixture.isEmpty(),"Expected a fresh run");
            File[] files=new File(getTargetContext().getFilesDir(),"aetherbox-realms").listFiles();
            check(files==null||files.length==0,"Fresh shelf required");
            for(int i=0;i<8;i++){
                press("Menu");press("Step one tick");
            }
            save();
        }
        byte[] journal=saveBytes(9181);
        File cache=checkpointFile(journal);
        if(!first){
            byte[] damaged=null;
            if(fallback){
                // Keep the original private frame in the disposable guest,
                // never in CI artifacts. Only the final tag byte is changed.
                Files.copy(cache.toPath(),cache.toPath().resolveSibling(cache.getName()+".qa-original"));
                try(RandomAccessFile frame=new RandomAccessFile(cache,"rw")){
                    long at=frame.length()-1;
                    frame.seek(at);
                    int last=frame.readUnsignedByte();
                    frame.seek(at);
                    frame.writeByte(last^1);
                    frame.getFD().sync();
                }
                damaged=checkpointTag(cache);
            }
            load("Watershed · 9181");
            String path=results.getString("restore_path");
            check((fallback?"replay":"checkpoint").equals(path),"Unexpected restore path "+path);
            if(fallback){
                long deadline=now()+30_000;
                while(now()<deadline && (!cache.isFile()||Arrays.equals(damaged,checkpointTag(cache))))
                    waitMs(300);
                check(!Arrays.equals(damaged,checkpointTag(cache)),"Cache never repaired");
                checkpointFile(journal);
            }
        }
        check(Arrays.equals(journal,saveBytes(9181)),"The journal changed while opening");
        press("World");press("Observe fullscreen");
        node("=Play");
        check(observeTick("checkpoint_census")==8,"Wrong restored tick");
        inspectPixels(bounds(node("+Observation mode.")));
        shot(phase);
    }

    private void privateWorld() throws Exception {
        results.putInt("checkpoint_pid",android.os.Process.myPid());
        byte[] original=saveBytes(9181);
        checkpointFile(original);
        if("checkpoint-private".equals(phase)){
            load("Watershed · 9181");
            press("World");press("Private worlds…");press("Create copy");
            expect("Private copy created · Tick 8");ready();
            // Establish the second side, then pass the 32-tick compaction
            // point on the same owner. Neither action changes the ABJF.
            for(int step=1;step<=34;step++){
                press("Menu");press("Step one tick");
                if(step==2||step==34){
                    press("World");press("Save private world");
                    expect("Private world saved · Tick "+(step+8));ready();
                }
            }
            press("World");press("Export world backup…");
            expect("Private worlds stay on this installation");press("OK");
        }else{
            press("World");press("Private worlds…");press("Load private");
            click(node("+Seed 9181 · Tick 42"));
            expect("Open private world?");
            AccessibilityNodeInfo confirm=node("=Open");
            long started=now();
            click(confirm);
            expect("Private world reopened · Tick 42");
            results.putLong("load_to_status_ms",now()-started);
            expect("Vulkan queue accepted");
            results.putLong("load_to_vulkan_ms",now()-started);
            results.putString("restore_path","private");
        }
        check(Arrays.equals(original,saveBytes(9181)),"Portable source changed in private world");
        press("World");press("Observe fullscreen");
        node("=Play");
        check(observeTick("private_census")==42,"Incorrect private tick");
        inspectPixels(bounds(node("+Observation mode.")));
        shot(phase);
    }

    private void openStarter(String name) {
        press("World");
        click(settledTarget("=World","=Starter worlds…",false));
        click(settledTarget("=Starter worlds","="+name,false));
    }

    private void baseline() throws Exception {
        openStarter("Three Hearths");
        click(settledTarget("=Three Hearths","=Start paused",true));
        expect("Three Hearths · paused");ready();
        inspectPixels(map());
        play();save();
        results.putString("legacy",digest(saveBytes(7433)));
        shot("baseline-saved");
        // A distinct seed keeps the later editable 9181 journal unambiguous.
        press("World");press("New world");
        expect("Watershed terrain, 64 tiles across");
        setSeed("9181","584");waitMs(650);
        expect("Watershed terrain, 64 tiles across");
        press("Create");expect("Seed 584");ready();
        for(int step=0;step<8;step++){
            press("Menu");press("Step one tick");
        }
        save();
        frontierWitness(saveBytes(584));
    }

    private void frontierWitness(byte[] journal) throws Exception {
        press("World");press("Observe fullscreen");
        node("=Play");
        check(observeTick("frontier_census")==8,"Wrong Frontier tick");
        Rect board=bounds(node("+Observation mode."));
        inspectPixels(board);
        shot(phase+"-frontier");
        check(Arrays.equals(journal,saveBytes(584)),"Frontier journal changed");
        results.putString("frontier",digest(journal));
    }

    private void upgrade() throws Exception {
        byte[] old=saveBytes(7433);
        load("Box World · 7433");
        inspectPixels(map());shot("upgrade-restored");
        press("Menu");press("Chronicle");expect("founded");
        press("Towns");expect("Verdant");expect("Emberborn");expect("Stonekin");
        shot("upgrade-towns");
        press("People");expect("living residents");press("Done");
        check(Arrays.equals(old,saveBytes(7433)),"Upgrade modified the original save");
        results.putString("legacy",digest(old));
        byte[] frontier=saveBytes(584);
        load("Watershed · 584");
        frontierWitness(frontier);
        check(Arrays.equals(old,saveBytes(7433)),"Frontier load modified Three Hearths");
    }

    private static long censusField(String census,String key) {
        for(String part:census.split(" ")) {
            if(part.startsWith(key+"="))return Long.parseLong(part.substring(key.length()+1));
        }
        throw new AssertionError("Missing "+key+" in "+census);
    }

    private long observeTick(String sample) {
        // UiAutomation reads a single live node. Waiting for idle on a
        // continuously updating strip can time out on software Vulkan.
        AccessibilityNodeInfo clock=node("+tick=");
        String census=s(clock.getContentDescription());
        long tick=censusField(census,"tick");
        check(("Tick "+tick).equals(s(clock.getText())),"Clock disagrees with census");
        check(censusField(census,"people")>0 && censusField(census,"towns")>0,
                "No functioning settlement in "+census);
        results.putString(sample,census);
        return tick;
    }

    private void liveObservation(boolean gardens) {
        if(gardens) {
            press("Menu");
            click(settledTarget("=Menu","=World tour",false));
            click(settledTarget("=Where should we look?","=Gardens & wildlife",false));
        } else {
            press("World");press("Observe fullscreen");
        }
        // A failed guided tour can still open observation mode. Require a
        // positively acquired subject, then measure the moving world itself.
        Rect board=bounds(node(gardens?"+Observation mode. World tour":"+Observation mode."));
        expect("Target speed 1×.");
        node("=Play");
        check(observeTick("initial_census")==0,"Opening world was not paused at creation");
        String initial=results.getString("initial_census");
        check(censusField(initial,"people")==20 && censusField(initial,"towns")==4
                && censusField(initial,"realms")==4,"Unexpected starting population: "+initial);
        int[] before=inspectPixels(board);
        press("Play");expect("Pause simulation");
        long deadline=now()+30_000;
        int changes=0;
        do {
            waitMs(340);
            if(observeTick("live_census")<(gardens?8:1))continue;
            int[] after=inspectPixels(board);
            changes=0;
            for(int i=0;i<before.length;i++)if(before[i]!=after[i])changes++;
        }while(changes==0 && now()<deadline);
        check(changes>0,"No advancing clock and visible world change in observation");
        results.putInt("live_map_samples_changed",changes);
        expect("Target speed 1×.");
        shot(gardens?"everbloom-gardens":"observe-live");
        press("Pause");expect("Play simulation");
        check(observeTick("paused_census")>=censusField(results.getString("live_census"),"tick"),
                "Clock rolled back when paused");
        tap(board.centerX(),board.centerY());
        ready();
    }

    // Opt-in on the candidate only. The old build has no Everbloom row.
    private void everbloom() {
        openStarter("Everbloom");
        expect("Watershed · Seed 9181");
        node("=Shuffle");node("=Cancel");
        shot("everbloom-invitation");
        click(settledTarget("=Everbloom","=Start paused",true));
        expect("Everbloom · paused · Seed 9181 · Play to watch the harvest");
        ready();
        inspectPixels(map());
        shot("everbloom-paused");
        liveObservation(true);
    }

    private void journey() throws Exception {
        // Observe the untouched opening world first. The independent power,
        // journal and cold-reopen assertions start from a new world below.
        liveObservation(false);
        press("World");press("New world");
        expect("Watershed terrain, 64 tiles across");
        // Change the editable seed twice to exercise the asynchronous preview.
        setSeed("9181","4507"); waitMs(580);
        setSeed("4507","9181"); waitMs(650);
        expect("Watershed terrain, 64 tiles across");
        shot("preview");
        press("Create"); expect("Seed 9181");ready();
        Rect r=map();
        int[] before=inspectPixels(r);
        shot("valley");
        pinch(r);
        // Input dispatch returns before SwiftShader presents the frame.
        // Send one gesture and wait for a genuinely different map surface.
        long zoomStart=now();
        int changed;
        do {
            int[] after=inspectPixels(r);
            changed=0;
            for(int i=0;i<before.length;i++) if(before[i]!=after[i]) changed++;
            if(changed>100) break;
            waitMs(250);
        } while(now()-zoomStart<12_000);
        results.putLong("zoom_wait_ms",now()-zoomStart);
        check(changed>100,"Pinch failed to change the map, samples="+changed);
        results.putInt("zoom_samples_changed",changed);
        shot("close");
        drag(r);shot("pan");

        // The rendered dock is native, not a View. Match HudTransform's
        // automatic scale and its bottom-aligned six-tab, two-column layout.
        float scale=Math.min(2.8f,Math.max(1f,Math.min(r.width(),r.height())/700f));
        float width=Math.min(668f*scale,r.width());
        float panelX=r.exactCenterX()-width/2f;
        float tabX=panelX+width/12f,tabY=r.bottom-20f*scale;
        tap(tabX,tabY);
        shot("land");
        tap(panelX+width/4f,r.bottom-131f*scale);
        waitMs(520);
        tap(r.centerX(),r.centerY());
        expect("Power applied");
        shot("raised");
        tap(tabX,tabY);waitMs(380);
        play();

        press("Menu");press("Chronicle");expect("Terrain raised");
        shot("annals");press("Towns");expect("Verdant");shot("towns");
        press("People");expect("living residents");shot("people");
        press("Find");expect("Towns & residents");
        // A living leader, never a generated list index.
        click(node("+Leader"));
        // The dialog's accessibility tree can appear before its hit targets
        // settle on a software-rendered display. Never send a speculative
        // second tap, as the same action would clear an existing favorite.
        expect("Follow keeps this resident in view.");
        waitMs(550);
        press("Favorite");
        expect("Towns & residents");
        expect("★");click(node("+★"));
        node("=Unstar");waitMs(400);press("Follow");
        expect("Following ");ready();shot("following");
        press("Menu");press("Observe fullscreen");
        Rect fullscreen=bounds(node("+Observation mode."));
        check(fullscreen.height()>r.height(),"Observation did not reclaim the rails");
        expect("Target speed ");
        expect("Tick ");
        node("=Fit");
        shot("observe");
        tap(fullscreen.centerX(),fullscreen.centerY());ready();
        save();
        byte[] original=saveBytes(9181);
        shot("saved");
        load("Watershed · 9181");
        check(Arrays.equals(original,saveBytes(9181)),"Reopen modified the world");
        press("Menu");press("Find & follow");expect("★");shot("favorite-reopened");
        press("Close");ready();
        press("Menu");press("Chronicle");press("People");press("Explore families");
        expect("Adoptive families");press("Town history");
        expect("All towns");expect("Tick ");shot("town-history");
        press("Residents");click(node("+★"));expect("Everyone");shot("family");
        press("Life story");expect("Life and immediate family");expect("Tick ");shot("life-story");
        press("Follow");expect("Following ");ready();
        // Platform AlertDialog actions can be exposed in upper case.
        // Match the entire button label, as press() does for the same controls.
        click(node("+Family trail"));node("=Register");node("=Done");shot("family-trail");
        press("Weave");expect("Family loom");expect("Generation ");shot("family-loom");
        press("Done");expect("Loom ›");ready();
        click(node("+Loom ›"));expect("Family loom");press("Family trail");
        expect("Weave");press("Done");expect("Following ");ready();
        check(Arrays.equals(original,saveBytes(9181)),"Reading families modified the save");
        results.putString("watershed",digest(original));
    }

    private void setSeed(String old,String value) {
        AccessibilityNodeInfo field=node("="+old);
        Bundle input=new Bundle();
        input.putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE,value);
        check(field.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT,input),"Cannot edit seed");
        node("="+value);
    }

    private void unfolded() throws Exception {
        // Check before touching the screen. A later layout can hide a cold
        // start regression even when accessibility reports both labels.
        Rect board=map(), play=bounds(node("=Play")), watch=bounds(node("=Watch"));
        float density=getTargetContext().getResources().getDisplayMetrics().density;
        int inset=Math.max(0,(board.width()-Math.round(512*density))/2);
        check(play.left>=board.left+inset && watch.right<=board.right-inset
                && play.right<watch.left && play.top==watch.top
                && Math.min(play.width(),watch.width())>=Math.round(48*density),
                "Clipped wide toolbar at launch "+play+" / "+watch+" in "+board);
        byte[] saved=saveBytes(9181);
        load("Watershed · 9181");
        inspectPixels(map());shot("wide-reopened");
        press("Menu");press("Find & follow");
        click(node("+★"));press("Follow");expect("Following ");ready();
        shot("wide-following");
        press("Menu");press("Chronicle");expect("Terrain raised");
        shot("wide-annals");press("Done");
        check(Arrays.equals(saved,saveBytes(9181)),"Wide view changed the world");
        results.putString("watershed",digest(saved));
    }
}
