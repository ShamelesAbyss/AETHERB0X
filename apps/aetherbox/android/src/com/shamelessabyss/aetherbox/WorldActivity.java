// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.content.res.ColorStateList;
import android.graphics.Bitmap;
import android.graphics.Typeface;
import android.graphics.drawable.BitmapDrawable;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.RippleDrawable;
import android.net.Uri;
import android.os.Bundle;
import android.os.Handler;
import android.os.HandlerThread;
import android.os.Looper;
import android.os.SystemClock;
import android.text.InputFilter;
import android.text.InputType;
import android.text.TextUtils;
import android.view.Gravity;
import android.util.AtomicFile;
import android.view.Choreographer;
import android.view.MotionEvent;
import android.view.ViewConfiguration;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.view.WindowInsets;
import android.widget.ArrayAdapter;
import android.widget.Button;
import android.widget.CheckBox;
import android.widget.EditText;
import android.widget.Spinner;
import android.widget.LinearLayout;
import android.widget.TextView;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.List;
import org.json.JSONException;
import org.json.JSONObject;

public final class WorldActivity extends Activity implements SurfaceHolder.Callback {
    private static final int[] STEP_DELAY_MS={250,125,62,25,7};
    private static final String[] STEP_SPEED={"0.5×","1×","2×","5×","20×"};
    private static final int FRAME_RETRIES = 80;
    private static final String[] SPECIMEN_POSES={"Idle A","Idle B","Walk A","Walk B"};
    private static final int SAF_WRITE=831, SAF_READ=832, MAX_PNG_BYTES=2*1024*1024, ETH1_BYTES=228;
    private final Handler ui = new Handler(Looper.getMainLooper());
    private HandlerThread ownerThread;
    private Handler work;
    private SurfaceView board;
    private LinearLayout rootLayout;
    private TextView status;
    private Button play, studioPoseButton, watch, watchPlay, watchNormal, watchSpeed;
    private TextView watchTick;
    private int displayedSpeed=-1;
    private LinearLayout simRow, studioRow, watchRow;
    private static final int SHELL=0xff11191d, PAPER=0xffeedbc0, BRASS=0xffd9a762;
    private String statusDetail;
    private volatile boolean studioOpen, recoveringStudioRenderer;
    private volatile int studioPose;
    private SoundscapePlayer audio;
    private volatile boolean audioOptIn;
    private volatile boolean requestedAudio;
    private volatile int audioRequest;
    private MapPinch pinch;
    private int touchSlop, doubleTapSlop;
    private android.view.GestureDetector momentum;
    private android.widget.OverScroller drift;
    private int driftX, driftY;
    private volatile boolean observing;
    private static final int FOCUS_TILE=14, CENSUS_TEXT=11;
    private static final float ZOOM_STEP=1.55f;
    private long nextWatchMs;
    private volatile float toolScale;
    private static final int OBSERVE=11, NAVIGATE=12, TOOL_SCALE=13, ROAM=18, VISIT=19;
    private static native int[] terrainPreview(long seed,int index,int side);
    private boolean down, drag, scaled, uiSurface;
    private boolean brushDragEnabled, brushGesture;
    private static final int BRUSH_BEGIN=6, BRUSH_MOVE=7, BRUSH_END=8, BRUSH_CANCEL=9;
    private float lastX,lastY,startX,startY;
    private int width,height;
    private long lastMoveMs;
    private volatile int requestedGeneration;
    private volatile boolean destroyed, foreground, storagePending;
    // Main-thread ticket only. The chooser is explicitly user-directed;
    // process recreation cancels the in-memory ticket, never auto-writes.
    private DocumentTicket pendingDocument;
    private Uri returnedDocument;
    private boolean readingWorldBackup; // Main-thread guard for one provider read.

    // World owner only: all gameplay JNI calls, game clock and slot selection.
    private long nativeHost;
    private boolean hasSurface, resumed, playing, dirty, proof, busy;
    private int speed=1, retries, surfaceGeneration;
    private WorldSlots slots;
    private WorldSlots.Saved activeSlot;
    private volatile RollingShelf.Cursor privateSlot;
    private volatile long worldRevision=1;
    private final java.util.concurrent.atomic.AtomicLong storageEpoch=new java.util.concurrent.atomic.AtomicLong();
    private LocalCheckpointStore localCache;
    // A slow document provider cannot block the private shelf. Each worker
    // accepts one queued job at most, so pending byte arrays stay bounded.
    private final java.util.concurrent.ThreadPoolExecutor checkpointIo=storageWorker("AetherCheckpointIO");
    private final java.util.concurrent.ThreadPoolExecutor documentIo=storageWorker("AetherDocumentIO");
    private static java.util.concurrent.ThreadPoolExecutor storageWorker(String name){
        return new java.util.concurrent.ThreadPoolExecutor(1,1,0L,
                    java.util.concurrent.TimeUnit.MILLISECONDS,
                    new java.util.concurrent.ArrayBlockingQueue<>(1),
                    job->{Thread t=new Thread(job,name);t.setDaemon(true);return t;});
    }
    private static final int STEP_REPLAY_CEILING=-1;
    private static final int CHRONICLE_TEXT=4,HISTORY_CSV=5,LAST_OUTCOME_TEXT=6,MAX_CHRONICLE_BYTES=32*1024;
    private static final int WORLD_BACKUP=7; // Java-only SAF document kind, not a JNI export kind.
    private long pulseAttempts, vsyncCallbacks, frameRequests, gameplayReceipts, audioQueueAccepts;
    private Choreographer choreographer;
    private boolean drawPending;
    private volatile long surfaceChanges, surfaceDestroys;
    private long nextStepMs, nextDrawMs, nextCueMs, nextScoreObserveMs, scoreTicket;
    private final DeferredCue deferredCue = new DeferredCue();
    private static final java.util.concurrent.atomic.AtomicLong SCORE_TICKETS=new java.util.concurrent.atomic.AtomicLong();
    private String baseNote="Starting native Vulkan host";
    private final Runnable pulse = new Runnable() {
        @Override public void run() {
            ++pulseAttempts;
            if (!active()) return;
            long now=SystemClock.uptimeMillis();
            if (!studioOpen && playing && now>=nextStepMs) {
                final int response=action(nativeHost,0,0,0,1);
                if(response==1){dirty=true;maybeCue();updateWatch(false);}
                else reportStepRefusal(response);
                // Never catch up after an expensive step or an activity pause.
                // Also cap CPU duty for the 20× target when real ticks are expensive.
                final long finish=SystemClock.uptimeMillis();
                final long workCost=Math.max(1,finish-now);
                nextStepMs=finish+Math.max(workCost,STEP_DELAY_MS[speed]-workCost);
            }
            if (now>=nextDrawMs && wantsDraw() && !drawPending) {
                drawPending=true;
                choreographer.postFrameCallback(drawFrame);
            }
            long due=Long.MAX_VALUE;
            if (playing) due=nextStepMs;
            if (!drawPending&&wantsDraw()) due=Math.min(due,nextDrawMs);
            if(due!=Long.MAX_VALUE)work.postAtTime(this,Math.max(due,SystemClock.uptimeMillis()+1));
        }
    };
    private DominionView chart;
    private LinearLayout mapBar;
    private Button mapButton,legendButton;
    private long lastSurvey=-1, surveyedRevision=-1, nextSurvey;
    private long surveyedReceipts=-1;
    private int surveyedSeat=-1,surveyedKind=-1;

    private void updateLegend(){
        legendButton.setVisibility(chart.hasLegend()?android.view.View.VISIBLE:android.view.View.GONE);
        if(chart.hasLegend()){
            String title=chart.legendTitle();
            if(!title.contentEquals(legendButton.getText())){
                legendButton.setText(title);
                legendButton.setContentDescription( "Map legend · "+title);
            }
        }
    }

    private void surveyMap() {
        if (chart==null || !chart.enabled() || studioOpen || !active())return;
        long revision=worldRevision;
        int seat=chart.seat;
        if (revision!=surveyedRevision)seat=0;
        byte[] lens=prepareExport(nativeHost,17);
        if(lens==null||lens.length!=44)return;
        long tick=java.nio.ByteBuffer.wrap(lens).order(java.nio.ByteOrder.LITTLE_ENDIAN).getLong(16);
        long now=SystemClock.uptimeMillis();
        int kind=chart.exportKind();
        boolean forced=chart.refresh.getAndSet(false)||seat!=surveyedSeat||revision!=surveyedRevision
            ||kind!=surveyedKind||surveyedReceipts!=gameplayReceipts;
        // The final paused frame may be the last redraw for this tick.
        boolean sample=forced||(tick!=lastSurvey&&(!playing||now>=nextSurvey));
        if(forced&&(kind==16||kind==20)&&action(nativeHost,20,0,0,seat)!=1){
            action(nativeHost,20,0,0,0);
        }
        byte[] survey=sample?prepareExport(nativeHost,kind):null;
        if(sample){
            nextSurvey=now+550;
            if(survey!=null){
                lastSurvey=tick;surveyedRevision=revision;surveyedSeat=seat;
                surveyedKind=kind;surveyedReceipts=gameplayReceipts;
            }
        }
        ui.post(()->{
            if(!destroyed&&revision==worldRevision&&chart.enabled()&&!studioOpen&&kind==chart.exportKind()){
                chart.accept(revision,lens,survey);
                if(sample)updateLegend();
            }
        });
    }

    private final Choreographer.FrameCallback drawFrame=frameTimeNs->{
        drawPending=false;
        ++vsyncCallbacks;
        if(!active())return;
        ++frameRequests;
        boolean proven=frame(nativeHost);
        if(proven)surveyMap();
        if(proven!=proof){proof=proven;publishStatus();}
        dirty=false;
        nextDrawMs=SystemClock.uptimeMillis()+33;
        if(!proven&&retries>0&&--retries==0) {
            if(studioOpen)recoverStudioRenderer();
            else publishStatus();
        }
        kick();
    };

    static { System.loadLibrary("aetherbox_android"); }
    private static native long create(long seed,int preset);
    private static native void destroy(long host);
    private static native boolean surface(long host,Surface window,int width,int height);
    private static native boolean detach(long host);
    private static native void pause(long host,boolean stopped);
    private static native boolean frame(long host);
    private static native int action(long host,int operation,float x,float y,float value);
    private static native byte[] snapshot(long host);
    private static native boolean restore(long host,byte[] bytes);
    private static native byte[] localCheckpoint(long host,byte[] importedJournal);
    private static native boolean prepareLocalCheckpoint(long host,byte[] abj,byte[] payload);
    private static native byte[][] capturePrivate(long host,boolean enroll,long generation);
    private static native boolean preparePrivate(long host,byte[] base,byte[] tail);
    private static native boolean prepareJournalRestore(long host,byte[] abj);
    private static native boolean finishLocalCheckpoint(long host,boolean commit);
    private static native int newWorld(long host,long seed,int preset,boolean ecology,int side);
    private static native int populationCount(long host);
    private static native float[] cue(long host,boolean allow);
    private static native boolean scoreObserve(long host,long ticket);
    private static native boolean scorePcm(long ticket,float[] output);
    private static native long ambienceTicket(long host);
    private static native float[] ambiencePcm(long ticket);
    private static native long[] rendererDiagnostics(long host);
    private static native int[] rehearse();
    private static native byte[] prepareExport(long host,int kind);
    private static native int inspectedTile(long host);
    private static native byte[] inspectorReport(long host,int token);
    private static native byte[] surveyReport(long host,int token,long request,long revision,int generation,boolean begin);
    private static final java.util.concurrent.atomic.AtomicLong SURVEY_SEQUENCE=new java.util.concurrent.atomic.AtomicLong(1);

    private static native boolean importEth1(long host,int tile,byte[] bytes);
    private static native boolean specimenStudio(long host,int pose);

    private boolean active() { return foreground && resumed && hasSurface && surfaceGeneration==requestedGeneration && nativeHost!=0 && !busy && !storagePending && !recoveringStudioRenderer && !destroyed; }
    private boolean wantsDraw() {return playing||dirty||(!proof&&retries>0);}
    private void cancelDraw() {
        if(drawPending&&choreographer!=null){
            choreographer.removeFrameCallback(drawFrame);
            drawPending=false;
        }
    }
    private void kick() {
        work.removeCallbacks(pulse);
        if(active()) work.post(pulse);
        else cancelDraw();
    }
    private void changed() {dirty=true;kick();}
    private void toggleScore() {
        work.post(()->{
            if(!active()||studioOpen)return;
            if(audio.scoreActive()){
                audio.stopScore();
                cancelDeferredCue();
                work.removeCallbacks(refreshScore);
                scoreTicket=0;
                cue(nativeHost,false);
                announce("Live world score stopped");
                return;
            }
            if(!requestedAudio||!audioOptIn||!audio.hasService()){
                announce("Turn on Sound to start the live world score");
                return;
            }
            final long ticket=SCORE_TICKETS.incrementAndGet();
            if(!scoreObserve(nativeHost,ticket)){
                announce("Live world score unavailable");
                return;
            }
            final float[] block=new float[8192];
            if(audio.startScore(()->scorePcm(ticket,block)?block:null)){
                cancelDeferredCue();
                work.removeCallbacks(refreshScore);
                scoreTicket=ticket;
                nextScoreObserveMs=SystemClock.uptimeMillis()+250;
                cue(nativeHost,false);
                announce("Live world score requested · gameplay sounds stay on");
            }else announce("Live world score unavailable");
        });
    }

    private final Runnable refreshScore=()->{
        if(scoreTicket==0||!active()||studioOpen||!audio.scoreActive())return;
        if(!scoreObserve(nativeHost,scoreTicket))audio.stopScore();
        nextScoreObserveMs=SystemClock.uptimeMillis()+250;
    };

    private final Runnable retryDeferredCue = () -> {
        if(deferredCue.consume(requestedGeneration,worldRevision,storageEpoch.get(),audioRequest,audio.cueEpoch()))
            maybeCue();
    };

    private void cancelDeferredCue() {
        work.removeCallbacks(retryDeferredCue);
        deferredCue.clear();
    }

    private void maybeCue() {
        if(!requestedAudio||!audioOptIn||!active()||studioOpen)return;
        final boolean scoring = scoreTicket != 0;
        final long now=SystemClock.uptimeMillis();
        if(scoring){
            if(!audio.scoreActive()){
                scoreTicket=0;
                cue(nativeHost,false); // Do not replay events from the stopped score.
                return;
            }
            work.removeCallbacks(refreshScore);
            if(now>=nextScoreObserveMs) refreshScore.run();
            else work.postAtTime(refreshScore,nextScoreObserveMs);
            if(!audio.scoreActive())return;
        }
        if(now<nextCueMs){
            if(deferredCue.arm(requestedGeneration,worldRevision,storageEpoch.get(),audioRequest,audio.cueEpoch())){
                work.removeCallbacks(retryDeferredCue);
                if(!work.postAtTime(retryDeferredCue,nextCueMs))deferredCue.clear();
            }
            return;
        }
        cancelDeferredCue();
        final long playbackEpoch = audio.cueEpoch();
        final float[] pcm=cue(nativeHost,true);
        if(pcm!=null){
            nextCueMs=now+500;
            final boolean queued = scoring ? audio.submitScoreCue(pcm,playbackEpoch) : audio.submit(pcm);
            if(queued)++audioQueueAccepts;
        }else nextCueMs=now+125;
    }
    private void toggleAudio() {
        requestedAudio=!requestedAudio;
        final boolean enable=requestedAudio;
        final int request=++audioRequest;
        audioOptIn=false;
        if(!enable)audio.setEnabled(false);
        work.post(()->{
            if(request!=audioRequest||destroyed)return;
            cancelDeferredCue();
            if(nativeHost!=0)cue(nativeHost,false);
            nextCueMs=0;
            if(request!=audioRequest||destroyed)return;
            audio.setEnabled(enable);
            audioOptIn=enable;
            announce(enable?"Sound enabled":"Sound muted");
        });
    }
    static final class FirstLightHint {
        static final String WELCOME="First Light  ·  Press Play to wake the valley";

        // Keep the native outcome intact for diagnostics and the details sheet.
        static String statusLine(String note){
            return note.startsWith("OK: ") ? note.substring(4) : note;
        }

        static String afterPlayback(String note,boolean started){
            if(!started)return note;
            if(WELCOME.equals(note))return "First Light  ·  Menu → Find & follow";
            String pause=" · paused";
            return note.endsWith(pause)?note.substring(0,note.length()-pause.length()):note;
        }
    }

    private void updateFirstLightHint(boolean started){
        String next=FirstLightHint.afterPlayback(baseNote,started);
        if(!next.equals(baseNote))announce(next);
    }

    private void updatePlay() {
        final boolean running=playing;
        updateFirstLightHint(running);
        updateWatch(true);
        ui.post(()->{
            if(destroyed)return;
            play.setText(running?"Pause":"Play");
            play.setContentDescription(running?"Pause simulation":"Play simulation");
            decorateControl(play,true,running);
            watchPlay.setText(running?"Pause":"Play");
            watchPlay.setContentDescription(running?"Pause simulation":"Play simulation");
            decorateControl(watchPlay,true,running);
            board.setKeepScreenOn(observing&&running);
        });
    }

    // On the world thread, at most once a second during unattended play.
    // Speed is the selected target. The displayed tick is the real world clock.
    private void updateWatch(boolean force){
        if(!observing||!active())return;
        long now=SystemClock.uptimeMillis();
        if(!force&&now<nextWatchMs)return;
        nextWatchMs=now+1000;
        long[] proof=rendererDiagnostics(nativeHost);
        if(proof==null||proof.length!=6)return;
        String tick="Tick "+proof[4];
        byte[] summary=prepareExport(nativeHost,CENSUS_TEXT);
        String detail=summary!=null&&summary.length>0&&summary.length<=2048
                ?new String(summary,StandardCharsets.UTF_8):tick;
        final int selected=speed;
        final long revision=worldRevision;
        ui.post(()->{
            if(!observing||destroyed||revision!=worldRevision)return;
            watchTick.setText(tick);
            watchTick.setContentDescription(detail);
            if(displayedSpeed!=selected){
                displayedSpeed=selected;
                boolean normal=selected==1;
                watchNormal.setSelected(normal);
                watchSpeed.setSelected(!normal);
                decorateControl(watchNormal,normal,normal);
                decorateControl(watchSpeed,!normal,!normal);
                watchSpeed.setTextSize(normal?20:13);
                watchSpeed.setText(normal?"»":STEP_SPEED[selected]+" »");
                String next=STEP_SPEED[selected==STEP_SPEED.length-1?1:selected+1];
                watchSpeed.setContentDescription("Target speed "+STEP_SPEED[selected]+
                        ". Tap for "+next+", hold for all speeds.");
            }
        });
    }

    private void togglePlayback(){
        work.post(()->{
            if(!active()||studioOpen)return;
            playing=!playing;
            action(nativeHost,5,0,0,playing?1:0);
            nextStepMs=0;
            updatePlay();changed();
        });
    }

    private void watchSpeed(boolean normal){
        work.post(()->{
            if(!active()||!observing||studioOpen)return;
            speed=normal||speed==STEP_SPEED.length-1?1:speed+1;
            nextStepMs=0;
            updateWatch(true);
            kick();
        });
    }
    private void stopSimulation() {
        playing=false;
        if (resumed && hasSurface && nativeHost!=0) action(nativeHost,5,0,0,0);
        updatePlay();
    }
    // Written only on the game thread. A focus is local to one world revision.
    private int trailResident;
    private long trailRevision;
    private int[] trailStitch;
    private final HouseholdCloth.Visits loomVisits = new HouseholdCloth.Visits();
    private void announce(String text) {
        if(!text.startsWith("Following "))trailResident=0;
        baseNote=text;
        publishStatus();
    }
    private void publishStatus() {
        final String presentation=proof?" · Vulkan queue accepted":hasSurface&&resumed
                ? retries==0?" · Vulkan unproven":" · Waiting for Vulkan":"";
        final String line=FirstLightHint.statusLine(baseNote), detail=baseNote+presentation;
        final int resident=trailRevision==worldRevision?trailResident:0;
        final int[] stitch=resident>0?trailStitch:null;
        final long revision=worldRevision;
        ui.post(()->{
            if(destroyed)return;
            statusDetail=detail;
            status.setText(line);
            BitmapDrawable mark=null;
            if(stitch!=null){
                Bitmap image=Bitmap.createBitmap(stitch,WovenBand.SIDE,WovenBand.SIDE,Bitmap.Config.ARGB_8888);
                mark=new BitmapDrawable(getResources(),image);
                mark.setFilterBitmap(false);
                mark.setBounds(0,0,status.getLineHeight(),status.getLineHeight());
            }
            status.setCompoundDrawablesRelative(mark,null,null,null);
            status.setContentDescription(line+presentation+(resident==0?". Tap for details.":
                    stitch!=null?". Tap to return to the loom.":". Tap for relatives or drag the map to release."));
            status.setOnClickListener(v->{
                if(resident>0)openTrail(resident,revision,stitch!=null);
                else showReport("World status",detail);
            });
        });
    }

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        toolScale=getPreferences(MODE_PRIVATE).getFloat("toolScale",0f);
        setVolumeControlStream(android.media.AudioManager.STREAM_MUSIC);
        audio=new SoundscapePlayer(this);
        audio.setEnabled(false);
        ownerThread=new HandlerThread("AetherboxWorldOwner");
        ownerThread.start();
        work=new Handler(ownerThread.getLooper());
        LinearLayout root=new LinearLayout(this);rootLayout=root;root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(SHELL);
        root.setOnApplyWindowInsetsListener((v,insets)->{
            if (android.os.Build.VERSION.SDK_INT>=30) {
                android.graphics.Insets bars=insets.getInsets(WindowInsets.Type.systemBars()|WindowInsets.Type.displayCutout());
                // Watch hides all top controls. Map pixels may reach behind a
                // camera cutout there. Keep the time strip inside safe edges.
                v.setPadding(bars.left,observing?0:bars.top,bars.right,bars.bottom);
            }
            return insets;
        });
        status=new TextView(this);
        statusDetail=baseNote;
        status.setText(baseNote);
        status.setTextColor(PAPER);
        status.setTextSize(13);
        status.setCompoundDrawablePadding(dp(6));
        status.setSingleLine(true);
        status.setEllipsize(TextUtils.TruncateAt.END);
        status.setPadding(dp(12),dp(6),dp(8),dp(6));
        status.setGravity(Gravity.CENTER_VERTICAL);
        status.setAccessibilityLiveRegion(android.view.View.ACCESSIBILITY_LIVE_REGION_POLITE);
        status.setContentDescription(baseNote+". Tap for details.");
        status.setOnClickListener(v->showReport("World status",statusDetail));
        mapBar=new LinearLayout(this);
        mapBar.setGravity(Gravity.CENTER_VERTICAL);
        mapBar.addView(status,new LinearLayout.LayoutParams(0,-2,1f));
        legendButton=button(mapBar,"Legend","Map legend",false,()->chart.showLegend());
        legendButton.setLayoutParams(new LinearLayout.LayoutParams(dp(88),dp(46)));
        mapButton=button(mapBar,"Map","Map modes and borders",true,()->chart.choose());
        mapButton.setLayoutParams(new LinearLayout.LayoutParams(dp(76),dp(46)));
        root.addView(mapBar,new LinearLayout.LayoutParams(-1,-2));
        board=new SurfaceView(this);
        board.setContentDescription("World map. Drag to pan, pinch to zoom. Tap the game toolbar to choose powers.");
        android.widget.FrameLayout viewport=new android.widget.FrameLayout(this);
        viewport.addView(board,new android.widget.FrameLayout.LayoutParams(-1,-1));
        chart=new DominionView(this,()->{updateLegend();work.post(()->{if(active())changed();});},
                (town,name,revision)->navigate(town,name,revision));
        updateLegend();
        viewport.addView(chart,new android.widget.FrameLayout.LayoutParams(-1,-1));
        root.addView(viewport,new LinearLayout.LayoutParams(-1,0,1f));
        simRow=controlRail(root);
        play=button(simRow,"Play","Play simulation",true,this::togglePlayback);
        final Button zoomOut=button(simRow,"−","Zoom out. Touch and hold to fit the whole map.",
                false,()->centerZoom(1f/ZOOM_STEP));
        zoomOut.setOnLongClickListener(v->{fitWorld();return true;});
        final Button atlas=button(simRow,"World","World menu. Hold to hide controls.",false,this::showWorldControls);
        atlas.setOnLongClickListener(v->{toggleObservation();return true;});
        button(simRow,"+","Zoom in",false,()->centerZoom(ZOOM_STEP));
        button(simRow,"Menu","Simulation and world tools menu",false,this::showMore);
        watch=button(simRow,"Watch","Watch the world fullscreen. Hold for Field notes.",false,this::toggleObservation);
        watch.setOnLongClickListener(v->{showFieldNotes();return true;});
        watchRow=controlRail(root);
        watchRow.setVisibility(android.view.View.GONE);
        watchPlay=button(watchRow,"Play","Play simulation",true,this::togglePlayback);
        watchNormal=button(watchRow,"1×","Return to normal speed",true,()->watchSpeed(true));
        watchSpeed=button(watchRow,"»","Cycle simulation speed",false,()->watchSpeed(false));
        watchSpeed.setOnLongClickListener(v->{chooseSimulationSpeed();return true;});
        watchTick=new TextView(this);
        watchTick.setSingleLine(true);
        watchTick.setGravity(Gravity.CENTER);
        watchTick.setTextColor(PAPER);
        watchTick.setTextSize(13);
        watchTick.setTypeface(Typeface.DEFAULT,Typeface.BOLD);
        watchRow.addView(watchTick,new LinearLayout.LayoutParams(0,-2,1.8f));
        button(watchRow,"Fit","Fit the whole map",false,this::fitWorld);
        studioRow=controlRail(root);
        studioRow.setVisibility(android.view.View.GONE);
        studioPoseButton=button(studioRow,"Pose · Idle A",null,false,this::chooseStudioPose);
        button(studioRow,"Back to world",null,true,
                ()->work.post(()->leaveStudio("World resumed in pause · no specimen installed")));
        drift=new android.widget.OverScroller(this);
        momentum=new android.view.GestureDetector(this,new android.view.GestureDetector.SimpleOnGestureListener(){
            @Override public boolean onDown(MotionEvent e){stopDrift();return true;}
            @Override public boolean onFling(MotionEvent start,MotionEvent end,float vx,float vy){
                if(!down||!drag||scaled||brushGesture||storagePending)return false;
                driftX=driftY=0;
                drift.fling(0,0,(int)(0.54f*vx),(int)(0.54f*vy),-width,width,-height,height);
                board.postOnAnimation(glide);
                return true;
            }
        });
        momentum.setIsLongpressEnabled(false);
        pinch=new MapPinch(dp(12),this::moveCamera);
        touchSlop=ViewConfiguration.get(this).getScaledTouchSlop();
        doubleTapSlop=ViewConfiguration.get(this).getScaledDoubleTapSlop();
        board.setOnTouchListener((view,e)->touch(e));
        board.getHolder().addCallback(this);
        work.post(()->{
            if(destroyed)return;
            choreographer=Choreographer.getInstance();
            // Fresh sessions use the same sovereign Watershed as the picker.
            // The restore path always takes its rules from the saved journal.
            nativeHost=create(9181,0x2709);
            boolean living=nativeHost!=0;
            if(!living)nativeHost=create(4507,0x2500);
            try {
                slots=new WorldSlots(getFilesDir());
                announce(nativeHost==0?"Rust world or procedural atlas unavailable":
                        slots.list().isEmpty()?(living?FirstLightHint.WELCOME:"New world · not saved"):"Saved worlds  ·  World → Load");
            }catch(IOException unavailable) {
                announce("World storage unavailable · gameplay remains temporary");
            }
        });
        setContentView(root);
    }

    private int dp(int value){
        return Math.round(value*getResources().getDisplayMetrics().density);
    }

    private LinearLayout controlRail(LinearLayout root) {
        // Weighted children must be measured inside their final insets on the
        // first pass. Padding added after layout clips Play and Watch on tablets.
        final LinearLayout rail=new LinearLayout(this){
            @Override protected void onMeasure(int widthSpec,int heightSpec){
                int width=MeasureSpec.getSize(widthSpec);
                int side=Math.max(dp(4),(width-dp(512))/2);
                if(side!=getPaddingLeft())setPadding(side,dp(2),side,dp(2));
                if(this==simRow&&watch!=null){
                    // The World long press remains available in narrow split screen.
                    float scale=Math.max(1f,getResources().getConfiguration().fontScale);
                    int visibility=width>=dp(336)*scale?VISIBLE:GONE;
                    if(watch.getVisibility()!=visibility)watch.setVisibility(visibility);
                }
                super.onMeasure(widthSpec,heightSpec);
            }
        };
        rail.setGravity(Gravity.CENTER_VERTICAL);
        rail.setBackgroundColor(SHELL);
        root.addView(rail,new LinearLayout.LayoutParams(-1,-2));
        return rail;
    }

    private void decorateControl(Button control,boolean primary,boolean running) {
        final GradientDrawable shape=new GradientDrawable();
        shape.setCornerRadius(dp(8));
        shape.setColor(primary?(running?0xff493727:0xff37291e):0xff202a2d);
        shape.setStroke(dp(1),primary?(running?0xfff0bf77:0xffa57d4a):0xff3f5355);
        control.setTextColor(primary?BRASS:PAPER);
        control.setBackground(new RippleDrawable(ColorStateList.valueOf(0x4486c4bb),shape,null));
    }

    private Button button(LinearLayout row,String title,String description,boolean primary,Runnable listener) {
        final Button control=new Button(this);
        control.setText(title);
        control.setAllCaps(false);
        control.setTextSize(title.equals("+")||title.equals("−")?20:13);
        control.setTypeface(Typeface.DEFAULT,Typeface.BOLD);
        control.setMinWidth(0);
        control.setMinimumWidth(0);
        control.setMinimumHeight(dp(48));
        control.setPadding(dp(3),0,dp(3),0);
        control.setSingleLine(true);
        control.setEllipsize(TextUtils.TruncateAt.END);
        if(description!=null)control.setContentDescription(description);
        decorateControl(control,primary,false);
        final LinearLayout.LayoutParams part=new LinearLayout.LayoutParams(0,-2,1f);
        part.setMargins(dp(2),0,dp(2),0);
        row.addView(control,part);
        control.setOnClickListener(v->listener.run());
        return control;
    }

    private void centerZoom(float factor) {
        stopDrift();
        moveCamera(board.getWidth()*.5f,board.getHeight()*.5f,factor,0,0);
    }

    private void fitWorld(){
        stopDrift();
        postInput(4,0,0,1);
    }

    private void moveCamera(float ax,float ay,float factor,float dx,float dy){
        if(!uiSurface||storagePending||studioOpen||destroyed)return;
        boolean translate=dx!=0||dy!=0;
        if(factor==1f&&!translate)return;
        final float anchorX=px(ax),anchorY=py(ay),panX=px(dx),panY=py(dy);
        final int generation=requestedGeneration;
        final long epoch=storageEpoch.get(),revision=worldRevision;
        // One owner callback per sample. No frame can split the two halves
        // of a pinch and leave the map lagging behind the user's fingers.
        work.post(()->{
            if(!active()||studioOpen||generation!=requestedGeneration||
                    epoch!=storageEpoch.get()||revision!=worldRevision)return;
            if(factor!=1f)action(nativeHost,2,anchorX,anchorY,factor);
            if(translate){
                action(nativeHost,1,panX,panY,1);
                if(trailResident!=0)announce("Free camera · Menu → Find & follow");
            }
            nextDrawMs=0;
            changed();
        });
    }

    private void showWorldControls() {
        if(storagePending||studioOpen||destroyed||!foreground)return;
        new AlertDialog.Builder(this).setTitle("World")
                .setItems(new String[]{"New world","Starter worlds…",privateSlot==null?"Save current world":"Save private world","Load saved world","Fit whole map","Export world backup…","Import world backup as new slot…","Chronicle","Find a town or follow a resident","Observe fullscreen","Private worlds…"},
                        (d,index)->{
                            if(index==0)showNewWorld();
                            else if(index==1)showStarterWorlds();
                            else if(index==2)requestStorage(null);
                            else if(index==3)showWorldShelf();
                            else if(index==4)fitWorld();
                            else if(index==5)exportWorldBackup();
                            else if(index==6)chooseWorldBackup();
                            else if(index==7)showAnnals();
                            else if(index==8)showDirectory();
                            else if(index==9)toggleObservation();
                            else if(index==10)showPrivateWorlds();
                        }).setNegativeButton("Close",null).show();
    }

    private void chooseSimulationSpeed() {
        work.post(()->{
            if(!active()||studioOpen)return;
            final int current=speed;
            ui.post(()->{
                if(destroyed||!foreground||studioOpen||storagePending)return;
                new AlertDialog.Builder(this).setTitle("Simulation speed")
                    .setSingleChoiceItems(STEP_SPEED,current,(dialog,index)->{
                        dialog.dismiss();
                        work.post(()->{
                            if(!active()||studioOpen)return;
                            speed=index;
                            nextStepMs=0;
                            if(observing)updateWatch(true);
                            else announce("Simulation speed · "+STEP_SPEED[index]);
                            kick();
                        });
                    }).setNegativeButton("Cancel",null).show();
            });
        });
    }

    private float px(float logical){return logical*width/Math.max(1,board.getWidth());}
    private float py(float logical){return logical*height/Math.max(1,board.getHeight());}

    private void reportStepRefusal(int response) {
        stopSimulation();
        announce(response==STEP_REPLAY_CEILING
                ?"Replay limit reached · this world can still be inspected, saved or exported"
                :"Simulation step refused · no new tick recorded");
    }

    private static final int POLITICS_LENS=10;
    private static final String[] POLITICS_MODES={"Off","Territorial claims","Diplomatic relations","Claims and relations"};

    private void postInput(int op,float x,float y,float value) {
        if(storagePending||studioOpen) return;
        final int generation=requestedGeneration;
        final boolean brushOperation=op>=BRUSH_BEGIN&&op<=BRUSH_CANCEL;
        final boolean contextBound=brushOperation||op==POLITICS_LENS||op==FOCUS_TILE;
        final long inputEpoch=contextBound?storageEpoch.get():0L;
        final long inputRevision=contextBound?worldRevision:0L;
        work.post(()->{
            if(!active()||studioOpen||generation!=requestedGeneration)return;
            if(contextBound&&(inputEpoch!=storageEpoch.get()||inputRevision!=worldRevision||storagePending))return;
            int response=action(nativeHost,op,x,y,value);
            if(trailResident!=0&&(op==1||op==3||op==4||op==BRUSH_BEGIN||op==FOCUS_TILE&&response==1))
                announce("Free camera · Menu → Find & follow");
            if(op==POLITICS_LENS){
                if(response==1){
                    announce("Politics lens · "+POLITICS_MODES[(int)value]);
                    changed();
                }
                return;
            }
            if(brushOperation){
                // Preview is part of native LUMEN; even a rejected release
                // or a MOVE with no gameplay receipt may change its pixels.
                changed();
                if(op!=BRUSH_END)return;
                if(response==4||response==6){
                    ++gameplayReceipts;
                    maybeCue();
                }
                final byte[] outcome=prepareExport(nativeHost,LAST_OUTCOME_TEXT);
                if(outcome!=null&&outcome.length>0&&outcome.length<=512)
                    announce(new String(outcome,StandardCharsets.UTF_8));
                else if(response==6)announce("Some tiles could not be painted");
                else if(response==7)announce("No tiles painted");
                return;
            }
            if((op==0&&response!=1)||response==STEP_REPLAY_CEILING){reportStepRefusal(response);return;}
            if(response==2||response==3) {
                playing=response==3;nextStepMs=0;updatePlay();
            }
            if(response!=0) {
                if(op==0||response==4){++gameplayReceipts;maybeCue();}
                if(op==3&&response!=5){
                    final byte[] outcome=prepareExport(nativeHost,LAST_OUTCOME_TEXT);
                    if(outcome!=null&&outcome.length>0&&outcome.length<=512){
                        announce(new String(outcome,StandardCharsets.UTF_8));
                    }
                }
                // A single step from Menu or the map dock can advance a paused world.
                if(op==0||response==4)updateFirstLightHint(true);
                if(response==5){
                    int token=inspectedTile(nativeHost);
                    if(token>0) {
                        announce("Inspected tile "+((token-1)>>>16)+", "+((token-1)&65535)+" · files in More");
                        final byte[] snapshot=inspectorReport(nativeHost,token);
                        if(snapshot!=null&&snapshot.length>0&&snapshot.length<=4096) {
                            final String details=new String(snapshot,StandardCharsets.UTF_8);
                            final long revision=worldRevision;
                            ui.post(()->openInspector(token,generation,revision,details));
                        }
                    }
                }
                changed();
            }
        });
    }

    private void cancelBrushGesture() {
        if(!brushGesture)return;
        brushGesture=false;
        // This cancellation is ordered before a queued resize/stop or a plain tap.
        // Do not route it through active(), which storage/pause may have closed.
        final long revision=worldRevision;
        if(work!=null)work.post(()->{
            if(nativeHost!=0&&revision==worldRevision){
                action(nativeHost,BRUSH_CANCEL,0,0,0);
                changed();
            }
        });
    }

    private void toggleBrushDrag() {
        cancelBrushGesture();
        down=false;
        brushDragEnabled=!brushDragEnabled;
        final boolean enabled=brushDragEnabled;
        work.post(()->{
            if(!destroyed)announce(enabled?"Brush drag on · drag brush tools or pan with other tools; pinch to zoom"
                    :"Brush drag off · one finger pans");
        });
    }

    private boolean pendingTap,secondTap;
    private float pendingX,pendingY;
    private final Runnable restoreControls=()->{
        pendingTap=false;
        if(observing&&!down&&foreground)toggleObservation();
    };

    private void cancelWatchTap(){
        ui.removeCallbacks(restoreControls);
        pendingTap=secondTap=false;
    }

    private void observationTap(float x,float y){
        if(secondTap){
            cancelWatchTap();
            postInput(FOCUS_TILE,px(x),py(y),1);
        }else{
            pendingTap=true;pendingX=x;pendingY=y;
            ui.postDelayed(restoreControls,ViewConfiguration.getDoubleTapTimeout());
        }
    }

    private void samplePair(MotionEvent e,int skip){
        int a=skip==0?1:0,b=skip==0||skip==1?2:1;
        pinch.sample(e.getX(a),e.getY(a),e.getX(b),e.getY(b));
    }

    private boolean touch(MotionEvent e) {
        if(!uiSurface||storagePending||studioOpen){cancelBrushGesture();return true;}
        final int gesture=e.getActionMasked();
        if(gesture==MotionEvent.ACTION_POINTER_DOWN||gesture==MotionEvent.ACTION_CANCEL)
            cancelBrushGesture();
        momentum.onTouchEvent(e);
        final float x=e.getX(),y=e.getY();
        switch(gesture){
            case MotionEvent.ACTION_DOWN:
                cancelBrushGesture();
                pinch.reset();
                secondTap=observing&&pendingTap&&Math.hypot(x-pendingX,y-pendingY)<=doubleTapSlop;
                pendingTap=false;
                ui.removeCallbacks(restoreControls);
                down=true;drag=false;scaled=false;lastMoveMs=0;
                startX=lastX=x;startY=lastY=y;
                brushGesture=!observing&&brushDragEnabled&&e.getPointerCount()==1;
                if(brushGesture)postInput(BRUSH_BEGIN,px(x),py(y),1);
                break;
            case MotionEvent.ACTION_POINTER_DOWN:
                if(!down)break;
                scaled=drag=true;
                pinch.reset();
                samplePair(e,-1);
                break;
            case MotionEvent.ACTION_POINTER_UP:
                if(!down)break;
                samplePair(e,-1);
                pinch.reset();
                if(e.getPointerCount()>2)samplePair(e,e.getActionIndex());
                else{
                    // A pinch may continue into a pan with either finger.
                    int survivor=1-e.getActionIndex();
                    lastX=e.getX(survivor);lastY=e.getY(survivor);
                }
                break;
            case MotionEvent.ACTION_MOVE:
            case MotionEvent.ACTION_UP:
                if(!down)break;
                if(e.getPointerCount()>=2){samplePair(e,-1);break;}
                final boolean release=gesture==MotionEvent.ACTION_UP;
                if(!drag&&Math.hypot(x-startX,y-startY)>(brushGesture?dp(12):touchSlop))drag=true;
                if(drag){
                    if(brushGesture){
                        if(release){
                            brushGesture=false;
                            postInput(BRUSH_END,px(x),py(y),1);
                        }else if(e.getEventTime()-lastMoveMs>=16){
                            postInput(BRUSH_MOVE,px(x),py(y),1);
                            lastMoveMs=e.getEventTime();
                        }
                    }else{
                        moveCamera(0,0,1,x-lastX,y-lastY);
                        lastX=x;lastY=y;
                    }
                }else if(release&&!scaled){
                    cancelBrushGesture();
                    if(observing)observationTap(x,y);
                    else postInput(3,px(x),py(y),1);
                }
                if(release)down=false;
                break;
            case MotionEvent.ACTION_CANCEL:
                cancelWatchTap();
                pinch.reset();
                down=false;break;
            default: break;
        }
        return true;
    }

    private void stopDrift(){
        if(drift!=null)drift.abortAnimation();
        if(board!=null)board.removeCallbacks(glide);
    }

    private final Runnable glide=new Runnable(){
        @Override public void run(){
            if(!uiSurface||!foreground||destroyed||down||storagePending||studioOpen)return;
            if(!drift.computeScrollOffset())return;
            int x=drift.getCurrX(),y=drift.getCurrY();
            if(x!=driftX||y!=driftY)moveCamera(0,0,1,x-driftX,y-driftY);
            driftX=x;driftY=y;
            if(!drift.isFinished())board.postOnAnimation(this);
        }
    };

    private void showFieldNotes(){
        final long revision=worldRevision;
        work.post(()->{
            if(!active()||studioOpen||storagePending||revision!=worldRevision)return;
            byte[] bytes=prepareExport(nativeHost,15);
            if(bytes!=null&&bytes.length>32768)return;
            String[] labels=(bytes==null||bytes.length==0)?new String[0]
                :new String(bytes,StandardCharsets.UTF_8).split("\n");
            ui.post(()->{
                if(!foreground||destroyed||storagePending||studioOpen||revision!=worldRevision)return;
                if(labels.length==0){
                    showReport("Field notes","Nothing to visit just yet. Give the world time to grow or start an Everbloom valley.");
                    return;
                }
                new AlertDialog.Builder(this).setTitle("Field notes · Choose a view")
                    .setAdapter(new ArrayAdapter<String>(this,android.R.layout.simple_list_item_1,labels){
                        @Override public android.view.View getView(int position,android.view.View convert,android.view.ViewGroup parent){
                            TextView row=(TextView)super.getView(position,convert,parent);
                            row.setLayoutParams(new android.widget.AbsListView.LayoutParams(-1,-2));
                            row.setSingleLine(false);
                            row.setMaxLines(6);
                            row.setContentDescription(labels[position]);
                            row.setImportantForAccessibility(android.view.View.IMPORTANT_FOR_ACCESSIBILITY_YES);
                            row.setTextSize(16);
                            row.setPadding(dp(22),dp(12),dp(22),dp(12));
                            return row;
                        }
                    },(dialog,row)->visitNote(revision,row,labels[row]))
                    .setNegativeButton("Close",null).show();
            });
        });
    }

    private void visitNote(long revision,int row,String label){
        stopDrift();
        work.post(()->{
            if(!active()||studioOpen||storagePending||revision!=worldRevision)return;
            if(action(nativeHost,VISIT,0,0,row)!=1){
                announce("That moment has passed · Reopen Field notes");
                return;
            }
            trailResident=0;
            trailStitch=null;
            announce(label);
            changed();
        });
    }

    private void chooseTour(){
        new AlertDialog.Builder(this).setTitle("Where should we look?")
            .setItems(new String[]{"Across the world","Gardens & wildlife","Families & villages",
                "Ships & caravans","Armies & monsters","Field notes…"},(dialog,index)->{
                    if(index==5)showFieldNotes();
                    else toggleObservation(index+1);
                })
            .setNegativeButton("Close",null).show();
    }
    private void toggleObservation(){toggleObservation(0);}
    private void toggleObservation(int interest){
        final boolean guided=interest>0;
        if(!uiSurface||storagePending||studioOpen||destroyed)return;
        cancelWatchTap();
        stopDrift();
        cancelBrushGesture();
        final boolean hide=!observing;
        final long revision=worldRevision;
        work.post(()->{
            if(!active()||studioOpen||revision!=worldRevision)return;
            if(action(nativeHost,OBSERVE,0,0,hide?1:0)!=1)return;
            final boolean touring=hide&&guided&&action(nativeHost,ROAM,0,0,interest)==1;
            if(touring)trailResident=0;
            changed();
            ui.post(()->{
                if(destroyed||revision!=worldRevision)return;
                observing=hide;
                int visibility=hide?android.view.View.GONE:android.view.View.VISIBLE;
                simRow.setVisibility(visibility);
                mapBar.setVisibility(visibility);
                chart.setVisibility(visibility);
                watchRow.setVisibility(hide?android.view.View.VISIBLE:android.view.View.GONE);
                rootLayout.requestApplyInsets();
                work.post(this::updatePlay);
                if(android.os.Build.VERSION.SDK_INT>=30){
                    android.view.WindowInsetsController bars=getWindow().getInsetsController();
                    if(bars!=null){
                        bars.setSystemBarsBehavior(android.view.WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
                        if(hide)bars.hide(WindowInsets.Type.systemBars());
                        else bars.show(WindowInsets.Type.systemBars());
                    }
                }else{
                    getWindow().getDecorView().setSystemUiVisibility(hide?
                            android.view.View.SYSTEM_UI_FLAG_FULLSCREEN|android.view.View.SYSTEM_UI_FLAG_HIDE_NAVIGATION|
                            android.view.View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY:android.view.View.SYSTEM_UI_FLAG_VISIBLE);
                }
                String hint=touring?"World tour · Play to travel · Drag to take over":
                    guided?"No matching subjects · Drag to explore":"Double tap to focus · Tap once for controls";
                board.setContentDescription(hide?"Observation mode. "+hint+". Tap once to restore controls.":"World map. Drag to pan, pinch to zoom.");
                if(hide)android.widget.Toast.makeText(this,hint,android.widget.Toast.LENGTH_SHORT).show();
            });
        });
    }

    private void chooseToolScale(){
        float[] values={0f,1f,1.6f,2.2f,2.8f};
        int selected=0;
        for(int i=1;i<values.length;i++)if(toolScale==values[i])selected=i;
        new AlertDialog.Builder(this).setTitle("Map tools")
            .setSingleChoiceItems(new String[]{"Automatic","Compact","Medium","Large","Largest that fits"},selected,(d,i)->{
                toolScale=values[i];
                getPreferences(MODE_PRIVATE).edit().putFloat("toolScale",toolScale).apply();
                postInput(TOOL_SCALE,0,0,toolScale);
                d.dismiss();
            }).setNegativeButton("Close",null).show();
    }

    private void following(String name) {
        announce("Following "+name+(trailResident==0?" · drag to release":
                trailStitch!=null?" · Loom ›":" · Family trail ›"));
    }

    private void openTrail(int id,long revision,boolean weaving){
        work.post(()->{
            if(!active()||studioOpen||storagePending||revision!=worldRevision||id!=trailResident)return;
            FamilyTrail trail=FamilyTrail.from(FamilyBook.read(prepareExport(nativeHost,9)),id);
            HouseholdCloth cloth=weaving&&trail!=null?loomVisits.open(revision,trail):null;
            if(trail!=null&&(trailStitch!=null)!=weaving){
                trailStitch=weaving?WovenBand.stitch(trail.subject):null;
                following(trail.subject.name);
            }
            ui.post(()->{
                if(!foreground||destroyed||storagePending||revision!=worldRevision)return;
                Runnable report=()->showReport("World status",statusDetail);
                if(trail==null){report.run();return;}
                new TrailDialog(this,trail).show(p->navigate(-p.id,p.name,revision,true,
                        weaving?WovenBand.stitch(p):null),
                        ()->showFamilies(revision),report,()->openTrail(id,revision,!weaving),cloth);
            });
        });
    }

    private void navigate(int key,String name,long revision){
        navigate(key,name,revision,false,null);
    }

    private void navigate(int key,String name,long revision,boolean fromFamily,int[] stitch){
        stopDrift();
        work.post(()->{
            if(!active()||studioOpen||storagePending||revision!=worldRevision)return;
            if(action(nativeHost,NAVIGATE,0,0,key)==1){
                trailResident=key<0&&(fromFamily||FamilyTrail.from(
                        FamilyBook.read(prepareExport(nativeHost,9)),-key)!=null)?-key:0;
                trailRevision=revision;
                trailStitch=stitch;
                if(stitch!=null)loomVisits.visit(revision,trailResident);
                if(key>0)announce(name);
                else following(name);
                changed();
            }else announce("No single living subject here · try Find & follow");
        });
    }

    // Bookmarks stay on this device. They are bound to the exact private slot,
    // never to a seed or a portable file that may have forked independently.
    private volatile int favorite;
    private void showDirectory(){
        work.post(()->{
            if(!active()||studioOpen)return;
            byte[] data=prepareExport(nativeHost,8);
            if(data==null||data.length==0){announce("No towns yet · found one with Towns");return;}
            long revision=worldRevision;
            String body=new String(data,StandardCharsets.UTF_8);
            ui.post(()->{
                if(!foreground||destroyed||revision!=worldRevision||storagePending)return;
                java.util.ArrayList<String> labels=new java.util.ArrayList<>();
                java.util.ArrayList<Integer> keys=new java.util.ArrayList<>();
                for(String row:body.split("\n")){
                    int cut=row.indexOf('|');
                    if(cut<=0)continue;
                    int id=Integer.parseInt(row.substring(0,cut));
                    int index=id==favorite?0:labels.size();
                    String summary=row.substring(cut+1);
                    if(id>0)summary=summary.replace("  ·  1 homes","  ·  1 home")
                            .replace("  ·  1 residents","  ·  1 resident");
                    labels.add(index,(id==favorite?"★  ":"")+summary);
                    keys.add(index,id);
                }
                new AlertDialog.Builder(this).setTitle("Towns & residents")
                  .setItems(labels.toArray(new String[0]),(d,i)->{
                    int key=keys.get(i);
                    String label=labels.get(i).replace("★  ","");
                    if(key>0){navigate(key,label,revision);return;}
                    final String name=label.split("  ·  ")[0];
                    new AlertDialog.Builder(this).setTitle(name)
                        .setMessage(label+"\n\nFollow keeps this resident in view. Drag the map to release. One favorite per world is kept with your next local save.")
                        .setPositiveButton("Follow",(dlg,k)->navigate(key,name,revision))
                        .setNeutralButton(key==favorite?"Unstar":"Favorite",(dlg,k)->{
                            if(revision==worldRevision&&!storagePending){
                                favorite=key==favorite?0:key;
                                showDirectory();
                            }
                        }).setNegativeButton("Close",null).show();
                  }).setNegativeButton("Close",null).show();
            });
        });
    }

    private void showAnnals(){
        work.post(()->{
            if(!active()||studioOpen)return;
            long revision=worldRevision;
            final byte[] data=prepareExport(nativeHost,7);
            if(data==null||data.length==0){announce("History unavailable");return;}
            String history=new String(data,StandardCharsets.UTF_8);
            ui.post(()->{
                if(!foreground||destroyed||revision!=worldRevision||storagePending)return;
                new ChronicleReader(this,history).show(this::showDirectory,()->worldChronicle(false),
                        ()->showFamilies(revision),()->showTrade(revision));
            });
        });
    }

    private void showTrade(long revision){
        work.post(()->{
            if(!active()||studioOpen||revision!=worldRevision||storagePending)return;
            TradeBook book=TradeBook.read(prepareExport(nativeHost,10));
            if(book==null){announce("Exchange records unavailable in this world");return;}
            ui.post(()->{
                if(!foreground||destroyed||revision!=worldRevision||storagePending)return;
                new TradeDialog(this,book).open();
            });
        });
    }

    private void showFamilies(long revision){
        work.post(()->{
            if(!active()||studioOpen||revision!=worldRevision||storagePending)return;
            FamilyBook book=FamilyBook.read(prepareExport(nativeHost,9));
            if(book==null){announce("Family records are available in First Light worlds");return;}
            if(book.people.isEmpty()){announce("Found a town to begin a family register");return;}
            final int pinned=-favorite;
            // Keep a lost favorite visible too. The rest stay in registration order.
            if(pinned>0){
                for(int i=0;i<book.people.size();i++)if(book.people.get(i).id==pinned){
                    book.people.add(0,book.people.remove(i));
                    break;
                }
            }
            ui.post(()->{
                if(!foreground||destroyed||revision!=worldRevision||storagePending)return;
                new FamilyReader(this,book,pinned,(id,name)->navigate(-id,name,revision,true,null)).show();
            });
        });
    }

    private void showMore() {
        if(storagePending||studioOpen||destroyed||!foreground)return;
        new AlertDialog.Builder(this).setTitle("Menu")
            .setItems(new String[]{"Step one tick","Simulation speed",requestedAudio?"Mute sound":"Enable sound","World tools",
                "Sound level: "+audio.soundLevel().label,"Observe fullscreen","Chronicle","Find & follow","Tool size","The Pantheon","World tour","Deeds & titles"},
                    (d,index)->{
                        if(index==0)postInput(0,0,0,1);
                        else if(index==1)chooseSimulationSpeed();
                        else if(index==2)toggleAudio();
                        else if(index==3)showWorldTools();
                        else if(index==4)chooseSoundLevel();
                        else if(index==5)toggleObservation();
                        else if(index==6)showAnnals();
                        else if(index==7)showDirectory();
                        else if(index==8)chooseToolScale();
                        else if(index==9)showPantheon();
                        else if(index==10)chooseTour();
                        else if(index==11)showDeeds();
                    }).setNegativeButton("Close",null).show();
    }

    private void showPantheon(){
        final long revision=worldRevision;
        work.post(()->{
            if(!active()||storagePending||studioOpen||revision!=worldRevision)return;
            byte[] bytes=prepareExport(nativeHost,12);
            if(bytes==null||bytes.length==0||bytes.length>32768)return;
            String report=new String(bytes,StandardCharsets.UTF_8);
            byte[] people=prepareExport(nativeHost,13);
            ui.post(()->{
                if(!foreground||destroyed||storagePending||revision!=worldRevision)return;
                int line=report.indexOf('\n');
                if(line<0)return;
                String body=report.substring(line+1);
                if(report.startsWith("Unavailable")){
                    showReport("The Pantheon",body);
                    return;
                }
                boolean awake=report.startsWith("Awake");
                String help=awake
                    ?"Let the world play and return to read the latest petitions. Quiet the gods to prevent further interventions."
                    :"Awaken the gods for this session. Residents may call down blessings or summon destructive creatures. A stocked fort can turn a dangerous rite aside.";
                AlertDialog.Builder dialogBox=new AlertDialog.Builder(this).setTitle("The Pantheon · "+(awake?"Awake":"Quiet"))
                    .setMessage(help+"\n\nWorld changes are saved. The circles and their petitions reset on load.\n\n"+body)
                    .setNegativeButton("Close",null)
                    .setPositiveButton(awake?"Quiet the gods":"Awaken",(dialog,which)->work.post(()->{
                        if(!active()||storagePending||studioOpen||revision!=worldRevision)return;
                        if(action(nativeHost,17,0,0,awake?0:1)==1){
                            chart.refresh.set(true);
                            changed();
                            announce(awake?"The gods fall quiet":"The gods are listening · press Play");
                        }
                    }));
                if(people!=null&&people.length>0&&people.length<=32768)
                    dialogBox.setNeutralButton("Speakers",(d,button)->chooseResident(people,revision,"Follow a speaker"));
                dialogBox.show();
            });
        });
    }

    private void showDeeds(){
        final long revision=worldRevision;
        work.post(()->{
            if(!active()||storagePending||studioOpen||revision!=worldRevision)return;
            byte[] deeds=prepareExport(nativeHost,14);
            ui.post(()->{
                if(!foreground||destroyed||storagePending||revision!=worldRevision)return;
                if(deeds==null||deeds.length==0){
                    showReport("Deeds & titles","No recent deeds to follow. Watch a house rise, a new town take shape or supplies reach a hungry port in Living World. Titles reflect recent deeds by living residents.");
                    return;
                }
                chooseResident(deeds,revision,"Follow a recent deed");
            });
        });
    }

    private void chooseResident(byte[] people,long revision,String heading) {
        if(!foreground||destroyed||storagePending||revision!=worldRevision)return;
        java.util.ArrayList<String> labels=new java.util.ArrayList<>();
        java.util.ArrayList<String> names=new java.util.ArrayList<>();
        java.util.ArrayList<Integer> workers=new java.util.ArrayList<>();
        for(String row:new String(people,StandardCharsets.UTF_8).split("\n")){
            if(labels.size()>=48)break;
            int a=row.indexOf('|'),b=row.indexOf('|',a+1);
            if(a<1||b<=a+1||b>=row.length()-1)continue;
            try{
                int id=Integer.parseInt(row.substring(0,a));
                if(id<=0||id>16777215)continue;
                String name=row.substring(a+1,b);
                labels.add(name+"\n"+row.substring(b+1));
                names.add(name);
                workers.add(id);
            }catch(NumberFormatException ignored){ /* skip invalid snapshot rows */ }
        }
        if(labels.isEmpty())return;
        new AlertDialog.Builder(this).setTitle(heading)
            .setItems(labels.toArray(new String[0]),(d,i)->navigate(-workers.get(i),names.get(i),revision))
            .setNegativeButton("Close",null).show();
    }

    private void chooseSoundLevel() {
        if(storagePending||studioOpen||destroyed||!foreground)return;
        final SoundLevel[] levels=SoundLevel.values();
        final String[] labels=new String[levels.length];
        for(int i=0;i<levels.length;++i)labels[i]=levels[i].label;
        new AlertDialog.Builder(this).setTitle("Game sound level")
            .setSingleChoiceItems(labels,audio.soundLevel().ordinal(),(dialog,index)->{
                if(!destroyed&&foreground){
                    audio.setSoundLevel(levels[index]);
                    announce("Game sound level: "+levels[index].label
                        +(requestedAudio?"":" · Sound is muted"));
                }
                dialog.dismiss();
            }).setNegativeButton("Cancel",null).show();
    }

    private void showWorldTools() {
        if(storagePending||studioOpen||destroyed||!foreground)return;
        new AlertDialog.Builder(this).setTitle("World tools")
            .setItems(new String[]{"Renderer & lifecycle report","Run separate rehearsal","Export map PNG",
                "Export ORACLE diagnostics JSON","Export inspected creature portrait PNG",
                "Export inspected creature ETH1","Import ETH1 at inspected tile","Specimen Studio","Preview living ambience","World Chronicle","Export history CSV",
                audio.scoreActive()?"Stop live world score":"Start live world score",
                brushDragEnabled?"Brush drag: On (turn off)":"Brush drag: Off (turn on)",
                "Politics lens"},(dialog,index)->{
                if(index==0)showDiagnostics();
                else if(index==1)new AlertDialog.Builder(this).setTitle("Run separate rehearsal?")
                        .setMessage("Runs a six-tick scripted test in a temporary world. Your current world pauses. No checkpoint or live world is modified.")
                        .setPositiveButton("Run",(d,which)->startRehearsal())
                        .setNegativeButton("Cancel",null).show();
                else if(index==2)stageExport(0);
                else if(index==3)stageExport(3);
                else if(index==4)stageExport(1);
                else if(index==5)stageExport(2);
                else if(index==6)stageImport();
                else if(index==7)openStudio();
                else if(index==8)previewAmbience();
                else if(index==9)worldChronicle(false);
                else if(index==10)worldChronicle(true);
                else if(index==11)toggleScore();
                else if(index==12)toggleBrushDrag();
                else if(index==13)choosePoliticsLens();
            }).setNegativeButton("Close",null).show();
    }

    private void choosePoliticsLens() {
        if(storagePending||studioOpen||destroyed||!foreground)return;
        new AlertDialog.Builder(this)
            .setTitle("Politics lens")
            .setItems(POLITICS_MODES,(dialog,mode)->postInput(POLITICS_LENS,0,0,mode))
            .setNegativeButton("Cancel",null)
            .setNeutralButton("Map key",(dialog,ignored)->new AlertDialog.Builder(this)
                .setTitle("Politics map key")
                .setMessage("Claims shade land each settlement owns. Dotted lines show diplomacy, not travel or trade routes. The lens does not change your world.")
                .setPositiveButton("Close",null).show())
            .show();
    }

    private void previewAmbience() {
        work.post(()->{
            if(!active()||studioOpen)return;
            if(!requestedAudio||!audioOptIn||!audio.hasService()){
                announce("Turn on Sound to hear the living ambience preview");
                return;
            }
            if(audio.scoreActive()){announce("Stop the live score before previewing ambience");return;}
            final long ticket=ambienceTicket(nativeHost);
            if(ticket==0){announce("No active life to preview");return;}
            if(audio.submitGenerated(()->ambiencePcm(ticket))){
                ++audioQueueAccepts;
                announce("Living ambience preview queued");
            }else announce("Sound queue busy · try again");
        });
    }

    private void renderStudioControls() {
        final boolean open=studioOpen;
        final int pose=studioPose;
        ui.post(()->{
            if(destroyed)return;
            simRow.setVisibility(open?android.view.View.GONE:android.view.View.VISIBLE);
            mapButton.setEnabled(!open);
            legendButton.setEnabled(!open);
            chart.setVisibility(open||observing?android.view.View.GONE:android.view.View.VISIBLE);
            studioRow.setVisibility(open?android.view.View.VISIBLE:android.view.View.GONE);
            studioPoseButton.setText("Pose · "+SPECIMEN_POSES[pose]);
            board.setContentDescription(open
                ?"Representative-only Specimen Studio. Use Pose to compare previews or Back to world to leave."
                :"World map. Drag to pan, pinch to zoom. Tap the game toolbar to choose powers.");
        });
    }

    private void presentStudioPose(int pose) {
        studioPose=pose;
        proof=false;
        retries=FRAME_RETRIES;
        nextDrawMs=0;
        announce("Specimen Studio · "+SPECIMEN_POSES[pose]+" · representative only");
        renderStudioControls();changed();
    }

    private void openStudio() {
        if(studioOpen||storagePending)return;
        queueStorage(()->{
            if(!hasSurface||surfaceGeneration!=requestedGeneration)
                throw new IOException("A live surface is required");
            announce("Preparing the representative Specimen Studio…");
            if(!specimenStudio(nativeHost,0))throw new IOException("Scene page unavailable");
            studioOpen=true;
            presentStudioPose(0);
        },"Specimen Studio unavailable · world unchanged");
    }

    private void chooseStudioPose() {
        if(!studioOpen||destroyed||!foreground)return;
        new AlertDialog.Builder(this).setTitle("Representative pose preview")
            .setSingleChoiceItems(SPECIMEN_POSES,studioPose,(dialog,index)->{
                dialog.dismiss();
                work.post(()->{
                    if(!active()||!studioOpen||index==studioPose)return;
                    if(specimenStudio(nativeHost,index))presentStudioPose(index);
                    else leaveStudio("Specimen Studio pose unavailable · world unchanged");
                });
            }).setNegativeButton("Cancel",null).show();
    }

    private void leaveStudio(String notice) {
        if(!studioOpen||nativeHost==0)return;
        if(!specimenStudio(nativeHost,-1))return;
        studioOpen=false;
        if(foreground&&hasSurface&&!recoveringStudioRenderer)audio.resume();
        proof=false;retries=FRAME_RETRIES;nextDrawMs=0;
        renderStudioControls();
        announce(notice);
        changed();
    }

    @Override public void onBackPressed() {
        if(observing){toggleObservation();return;}
        if(recoveringStudioRenderer)return;
        if(studioOpen){
            work.post(()->leaveStudio("Back to world · paused"));
        }else super.onBackPressed();
    }

    private void recoverStudioRenderer() {
        if(!studioOpen||nativeHost==0||recoveringStudioRenderer)return;
        if(!specimenStudio(nativeHost,-2)){
            leaveStudio("Studio unproven · world paused; presentation may remain unavailable");
            return;
        }
        recoveringStudioRenderer=true;
        studioOpen=false;
        proof=false;
        announce("Specimen Studio unproven · retiring its surface");
        kick();
        ui.post(()->{
            if(destroyed||!recoveringStudioRenderer)return;
            final SurfaceView retired=board;
            final boolean hadSurface=uiSurface;
            rootLayout.removeView(retired);
            // If Android already issued surfaceDestroyed, the isolated native
            // detach win can proceed; otherwise that exact callback drives it.
            if(!hadSurface)work.post(()->completeStudioRetirement(retired));
        });
    }

    private void completeStudioRetirement(SurfaceView retired) {
        if(!recoveringStudioRenderer||destroyed||nativeHost==0)return;
        hasSurface=proof=false;
        final boolean replaced=detach(nativeHost);
        recoveringStudioRenderer=false;
        retries=FRAME_RETRIES;nextDrawMs=0;
        announce(replaced?"Same world paused · new renderer requested":
            "World unchanged · renderer unavailable; Save still works");
        ui.post(()->{
            if(destroyed||board!=retired)return;
            retired.getHolder().removeCallback(this);
            if(retired.getParent()==rootLayout)rootLayout.removeView(retired);
            board=new SurfaceView(this);
            board.setOnTouchListener((view,event)->touch(event));
            board.getHolder().addCallback(this);
            rootLayout.addView(board,1,new LinearLayout.LayoutParams(-1,0,1f));
            renderStudioControls();
        });
    }

    private void showDiagnostics() {
        work.post(()->{
            if(destroyed)return;
            final long[] info=nativeHost==0?null:rendererDiagnostics(nativeHost);
            final String nativeLines=info==null||info.length!=6
                ? "Native host: unavailable\n"
                : "Native surface attachment accepted: "+(info[5]!=0?"YES":"NO")+"\n"+
                  "Vulkan request epoch: "+Long.toUnsignedString(info[1])+"\n"+
                  "Vulkan swapchain generation: "+Long.toUnsignedString(info[2])+"\n"+
                  "Current Vulkan present accepted: "+(info[0]!=0?"PROVEN":"NOT PROVEN")+"\n"+
                  "Cumulative Vulkan accepted presents: "+Long.toUnsignedString(info[3])+"\n"+
                  "Authoritative logical tick (current world): "+Long.toUnsignedString(info[4])+"\n";
            final String report="App Surface callback serial: "+requestedGeneration+"\n"+
                "Surface changed / destroyed callbacks: "+surfaceChanges+" / "+surfaceDestroys+"\n"+
                "Worker clock callbacks attempted: "+pulseAttempts+"\n"+
                "Choreographer callbacks received: "+vsyncCallbacks+" (not measured FPS)\n"+
                "JNI frame requests attempted: "+frameRequests+"\n"+
                nativeLines+
                "Accepted manual gameplay receipts (activity): "+gameplayReceipts+"\n"+
                "Android audio service: "+(audio.hasService()?"PRESENT":"UNAVAILABLE")+"\n"+
                "Audio toggle: "+(requestedAudio?"ON":"OFF")+"\n"+
                "PCM clips accepted by queue: "+audioQueueAccepts+" (not proof of playback)\n"+
                "Hardware playback, OLED scanout, FPS, GPU/thermal performance, and physical Fold behavior: UNMEASURED";
            ui.post(()->showReport("Renderer & lifecycle",report));
        });
    }

    private void startRehearsal() {
        queueStorage(()->{
            announce("Running isolated rehearsal…");
            final int[] result=rehearse();
            if(result==null||result.length!=4)throw new IOException("Rehearsal did not complete");
            final boolean pass=result[0]==6&&result[1]==result[3]&&result[2]==1;
            announce(pass?"Isolated rehearsal passed · current world paused":"Isolated rehearsal incomplete · current world paused");
            final String report="Result: "+(pass?"PASS":"INCOMPLETE")+"\n"+
                    "Temporary fixture: Continents · seed 4507 · 32 × 32\n"+
                    "Authoritative fixture ticks: "+result[0]+"\n"+
                    "Accepted scripted commands: "+result[1]+" / "+result[3]+"\n"+
                    "Cold replay matched exact journal and canonical world bytes: "+(result[2]==1?"YES":"NO")+"\n"+
                    "Current world and checkpoint files: unchanged\n"+
                    "Vulkan, audio, device performance, and Fold transitions: not tested by this rehearsal.";
            ui.post(()->showReport("Separate rehearsal",report));
        },"Rehearsal failed · current world and files unchanged");
    }

    // The alert and timer stay on the main thread. Only the game owner calls JNI.
    private static final long INSPECTOR_REFRESH_MS=700;
    private InspectorSheet inspectorSheet;

    private boolean inspectorContextCurrent(int generation,long revision) {
        return foreground&&!destroyed&&!storagePending&&generation==requestedGeneration
                &&revision==worldRevision;
    }

    private void closeInspector() {
        final InspectorSheet previous=inspectorSheet;
        if(previous!=null)previous.close();
    }

    private void openInspector(int token,int generation,long revision,String initial) {
        if(isFinishing()||!inspectorContextCurrent(generation,revision))return;
        closeInspector();
        final InspectorSheet sheet=new InspectorSheet(token,generation,revision,initial);
        inspectorSheet=sheet;
        sheet.show();
    }

    private final class InspectorSheet {
        private final int token,generation;
        private final long revision;
        private final TextView text;
        private final AlertDialog dialog;
        private long surveyId;
        private final Runnable surveyPoll=()->enqueueSurvey(false);
        private String shown;
        private volatile boolean open;

        InspectorSheet(int token,int generation,long revision,String initial) {
            this.token=token;
            this.generation=generation;
            this.revision=revision;
            shown=initial;
            final android.widget.ScrollView scroll=new android.widget.ScrollView(WorldActivity.this);
            text=new TextView(WorldActivity.this);
            text.setText(initial);
            text.setTextIsSelectable(true);
            final int pad=Math.round(20*getResources().getDisplayMetrics().density);
            text.setPadding(pad,pad,pad,pad);
            scroll.addView(text);
            dialog=new AlertDialog.Builder(WorldActivity.this).setTitle("World inspector")
                    .setView(scroll).setPositiveButton("Close",null)
                    .setNegativeButton("Follow",(d,i)->navigate(0,"Inspected life",revision))
                    .setNeutralButton("Survey strata",null).create();
            dialog.setOnDismissListener(d->stop());
        }

        void show() {
            open=true;
            dialog.show();
            dialog.getButton(AlertDialog.BUTTON_NEUTRAL).setOnClickListener(v->{
                if(surveyId!=0)return;
                surveyId=SURVEY_SEQUENCE.getAndIncrement();
                dialog.getButton(AlertDialog.BUTTON_NEUTRAL).setEnabled(false);
                enqueueSurvey(true);
            });
            ui.postDelayed(refresh,INSPECTOR_REFRESH_MS);
        }

        void close() {
            stop();
            if(dialog.isShowing())dialog.dismiss();
        }

        private void stop() {
            open=false;
            ui.removeCallbacks(refresh);
            ui.removeCallbacks(surveyPoll);
            surveyId=0;
            if(inspectorSheet==this)inspectorSheet=null;
        }

        private void enqueueSurvey(boolean begin) {
            if(!open||surveyId==0||!inspectorContextCurrent(generation,revision))return;
            final long request=surveyId;
            if(!work.post(()->{
                final byte[] report=open&&inspectorContextCurrent(generation,revision)&&active()&&!studioOpen
                    ?surveyReport(nativeHost,token,request,revision,generation,begin):null;
                ui.post(()->{
                    if(!open||surveyId!=request||!inspectorContextCurrent(generation,revision))return;
                    final int status=report==null||report.length<1?0:report[0];
                    if(status==1){
                        ui.postDelayed(surveyPoll,120);
                        return;
                    }
                    surveyId=0;
                    dialog.getButton(AlertDialog.BUTTON_NEUTRAL).setEnabled(true);
                    if(status==2&&report.length<=768){
                        showReport("Seed geology projection",new String(report,1,report.length-1,StandardCharsets.UTF_8));
                    }else if(status==3){
                        announce("Another survey is finishing · try again shortly");
                    }else announce("Seed geology survey unavailable");
                });
            })){
                surveyId=0;
                dialog.getButton(AlertDialog.BUTTON_NEUTRAL).setEnabled(true);
            }
        }

        private final Runnable refresh=this::enqueueRefresh;

        private void enqueueRefresh() {
            if(!open||!dialog.isShowing()||!inspectorContextCurrent(generation,revision)){
                close();
                return;
            }
            // No next refresh is scheduled until this owner-thread call replies.
            if(!work.post(()->{
                String next=null;
                if(open&&inspectorContextCurrent(generation,revision)&&active()&&!studioOpen){
                    final byte[] report=inspectorReport(nativeHost,token);
                    if(report!=null&&report.length>0&&report.length<=4096)
                        next=new String(report,StandardCharsets.UTF_8);
                }
                final String details=next;
                ui.post(()->applyRefresh(details));
            }))close();
        }

        private void applyRefresh(String details) {
            if(!open||!dialog.isShowing()||!inspectorContextCurrent(generation,revision)){
                close();
                return;
            }
            if(details!=null&&!details.equals(shown)&&!text.hasSelection()){
                shown=details;
                text.setText(details);
            }
            ui.postDelayed(refresh,INSPECTOR_REFRESH_MS);
        }
    }

    private void showReport(String title,String body) {
        if(destroyed||!foreground||isFinishing())return;
        final android.widget.ScrollView scroll=new android.widget.ScrollView(this);
        final TextView text=new TextView(this);
        text.setText(body);
        text.setTextIsSelectable(true);
        final int pad=Math.round(20*getResources().getDisplayMetrics().density);
        text.setPadding(pad,pad,pad,pad);
        scroll.addView(text);
        new AlertDialog.Builder(this).setTitle(title).setView(scroll)
                .setPositiveButton("Close",null).show();
    }

    private static final class DocumentTicket {
        final int request,tile,kind;
        final long world;
        final byte[] payload;
        DocumentTicket(int request,int tile,int kind,long world,byte[] payload) {
            this.request=request;this.tile=tile;this.kind=kind;this.world=world;this.payload=payload;
        }
    }

    private byte[] oracleJson() throws IOException {
        final long[] nativeInfo=nativeHost==0?null:rendererDiagnostics(nativeHost);
        try {
            final JSONObject j=new JSONObject();
            j.put("schema","aetherbox.android.oracle.v1");
            j.put("provenance","in-app observation; accepted Vulkan present is not scanout");
            j.put("surface_callback_serial",requestedGeneration);
            j.put("surface_changed_callbacks",surfaceChanges);
            j.put("surface_destroyed_callbacks",surfaceDestroys);
            j.put("worker_clock_callbacks",pulseAttempts);
            j.put("choreographer_callbacks",vsyncCallbacks);
            j.put("requested_frames",frameRequests);
            j.put("manual_gameplay_receipts",gameplayReceipts);
            if(nativeInfo!=null&&nativeInfo.length==6){
                j.put("current_vulkan_present_accepted",nativeInfo[0]!=0);
                j.put("vulkan_request_epoch",Long.toUnsignedString(nativeInfo[1]));
                j.put("vulkan_swapchain_generation",Long.toUnsignedString(nativeInfo[2]));
                j.put("vulkan_queue_accepts",Long.toUnsignedString(nativeInfo[3]));
                j.put("logical_tick",Long.toUnsignedString(nativeInfo[4]));
                j.put("native_surface_attachment_accepted",nativeInfo[5]!=0);
            }else j.put("native_observations",JSONObject.NULL);
            j.put("android_audio_service_available",audio.hasService());
            j.put("audio_requested",requestedAudio);
            j.put("pcm_queue_accepts",audioQueueAccepts);
            for(String key:new String[]{"hardware_playback","panel_scanout","fps","gpu_performance","thermal","physical_fold"})
                j.put(key,"UNMEASURED");
            final byte[] bytes=(j.toString(2)+"\n").getBytes(StandardCharsets.UTF_8);
            if(bytes.length>16*1024)throw new IOException("Diagnostic report too large");
            return bytes;
        }catch(JSONException failure){throw new IOException("Diagnostic report unavailable",failure);}
    }

    private void worldChronicle(boolean csv) {
        if(csv&&(pendingDocument!=null||returnedDocument!=null))return;
        work.post(()->{
            if(!active()||studioOpen)return;
            final byte[] data=prepareExport(nativeHost,csv?HISTORY_CSV:CHRONICLE_TEXT);
            if(data==null||data.length==0||data.length>MAX_CHRONICLE_BYTES
                    ||(csv&&!validDocument(HISTORY_CSV,data))){
                announce("World Chronicle unavailable");
                return;
            }
            final long revision=worldRevision;
            ui.post(()->{
                if(destroyed||!foreground||revision!=worldRevision)return;
                if(csv)openDocument(new DocumentTicket(SAF_WRITE,0,HISTORY_CSV,revision,data));
                else showReport("World Chronicle",new String(data,StandardCharsets.UTF_8));
            });
        });
    }

    private void exportWorldBackup() {
        if(pendingDocument!=null||returnedDocument!=null||storagePending||studioOpen
                ||destroyed||!foreground)return;
        if(privateSlot!=null){
            new AlertDialog.Builder(this).setTitle("Private world")
                    .setMessage("Private worlds stay on this installation. Save private progress here, or load the original portable world to export that earlier save.")
                    .setPositiveButton("OK",null).show();
            return;
        }
        final long revision=worldRevision;
        // Capture the canonical journal on the native owner thread, not
        // the last saved slot. Taking a snapshot never writes the shelf.
        work.post(()->{
            if(nativeHost==0||busy||storagePending||studioOpen||destroyed||!foreground
                    ||!resumed||worldRevision!=revision)return;
            final byte[] bytes=WorldSlots.freezePortableBackup(snapshot(nativeHost));
            if(bytes==null){announce("World backup unavailable");return;}
            final DocumentTicket ticket=new DocumentTicket(SAF_WRITE,0,WORLD_BACKUP,revision,bytes);
            ui.post(()->{
                if(worldRevision==revision&&!studioOpen&&!storagePending)openDocument(ticket);
            });
        });
    }

    private void chooseWorldBackup() {
        if(readingWorldBackup||pendingDocument!=null||returnedDocument!=null||storagePending||studioOpen
                ||recoveringStudioRenderer||destroyed||!foreground)return;
        new AlertDialog.Builder(this).setTitle("Import a world backup?")
                .setMessage("Choose an AETHERB0X .abj file. It will be validated and copied into a new Realm Shelf slot. Your current world and other saves stay unchanged.")
                .setPositiveButton("Choose backup",(d,which)->{
                    if(!storagePending&&!studioOpen&&!recoveringStudioRenderer)
                        openDocument(new DocumentTicket(SAF_READ,0,WORLD_BACKUP,worldRevision,null));
                }).setNegativeButton("Cancel",null).show();
    }

    private void stageExport(int kind) {
        if(pendingDocument!=null||returnedDocument!=null)return;
        queueStorage(()->{
            final byte[] data=kind==3?oracleJson():prepareExport(nativeHost,kind);
            if(!validDocument(kind,data))throw new IOException("Export unavailable");
            final DocumentTicket ticket=new DocumentTicket(SAF_WRITE,0,kind,worldRevision,data);
            ui.post(()->openDocument(ticket));
        },kind==0?"Map export unavailable":kind==3?"Diagnostic export unavailable":
            "Inspect a tile containing exactly one standard Bestiary creature first");
    }

    private void stageImport() {
        if(pendingDocument!=null||returnedDocument!=null)return;
        queueStorage(()->{
            final int tile=inspectedTile(nativeHost);
            if(tile==0)throw new IOException("Inspect a tile first");
            final DocumentTicket ticket=new DocumentTicket(SAF_READ,tile,2,worldRevision,null);
            ui.post(()->{
                if(destroyed||!foreground)return;
                final int cell=tile-1;
                new AlertDialog.Builder(this).setTitle("Import ETH1 at "+(cell>>>16)+", "+(cell&65535)+"?")
                        .setMessage("Choose a 228-byte ETH1 creature card. Habitat, lineage and world mode are checked. Import into a different world seed. No checkpoint is written.")
                        .setPositiveButton("Choose card",(dialog,which)->openDocument(ticket))
                        .setNegativeButton("Cancel",null).show();
            });
        },"Inspect a destination tile before importing ETH1");
    }

    private static boolean validDocument(int kind,byte[] data){
        if(data==null)return false;
        if(kind==HISTORY_CSV){
            final byte[] header="tick,source,kind,receipt\n".getBytes(StandardCharsets.UTF_8);
            if(data.length<header.length||data.length>MAX_CHRONICLE_BYTES)return false;
            for(int i=0;i<header.length;i++)if(data[i]!=header[i])return false;
            return true;
        }
        if(kind==3)return data.length>0&&data.length<=16*1024&&data[0]=='{';
        if(kind==2)return data.length==ETH1_BYTES&&data[0]=='E'&&data[1]=='T'&&data[2]=='H'&&data[3]=='1';
        return data.length>=8&&data.length<=MAX_PNG_BYTES&&(data[0]&255)==137
                &&data[1]=='P'&&data[2]=='N'&&data[3]=='G'&&data[4]==13&&data[5]==10&&data[6]==26&&data[7]==10;
    }

    private void openDocument(DocumentTicket ticket) {
        if(destroyed||!foreground||pendingDocument!=null)return;
        Intent chooser=new Intent(ticket.request==SAF_WRITE?Intent.ACTION_CREATE_DOCUMENT:Intent.ACTION_OPEN_DOCUMENT);
        chooser.addCategory(Intent.CATEGORY_OPENABLE);
        if(ticket.request==SAF_WRITE){
            chooser.setType(ticket.kind==HISTORY_CSV?"text/csv":ticket.kind==3?"application/json":(ticket.kind==2||ticket.kind==WORLD_BACKUP)?"application/octet-stream":"image/png");
            final String name=ticket.kind==0?"AETHERB0X-map.png":ticket.kind==1?"AETHERB0X-portrait.png":
                ticket.kind==2?"AETHERB0X-creature.eth1":ticket.kind==HISTORY_CSV?"AETHERB0X-world-history.csv":
                ticket.kind==WORLD_BACKUP?"AETHERB0X-world.abj":"AETHERB0X-oracle.json";
            chooser.putExtra(Intent.EXTRA_TITLE,name);
            chooser.addFlags(Intent.FLAG_GRANT_WRITE_URI_PERMISSION);
        }else{
            chooser.setType("*/*");
            chooser.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        }
        pendingDocument=ticket;
        try{startActivityForResult(chooser,ticket.request);}
        catch(ActivityNotFoundException|SecurityException unavailable){
            pendingDocument=null;
            work.post(()->announce("Android document chooser unavailable"));
        }
    }

    @Override protected void onActivityResult(int request,int result,Intent data) {
        super.onActivityResult(request,result,data);
        if(pendingDocument==null||request!=pendingDocument.request)return;
        final Uri uri=data==null?null:data.getData();
        if(result!=RESULT_OK||uri==null||!"content".equals(uri.getScheme())){
            pendingDocument=null;
            returnedDocument=null;
            return;
        }
        returnedDocument=uri;
        dispatchReturnedDocument();
    }

    private void writeWorldBackup(Uri uri,DocumentTicket ticket) {
        // The chooser authorized just these immutable bytes at this URI.
        // Do not pause or touch the live owner, active slot, or private cache
        // when provider I/O completes; a newly opened world is unrelated.
        if(!submit(documentIo,()->{
            if(destroyed)return;
            boolean written=false;
            try {
                WorldSlots.writePortableBackup(ticket.payload,
                        ()->getContentResolver().openOutputStream(uri,"wt"));
                written=true;
            } catch(IOException|RuntimeException failure) {
                // SAF providers need not offer atomic writes: report failure
                // rather than claiming the chosen document was preserved.
            }
            final String result=written
                    ?"World backup exported · includes unsaved changes at capture"
                    :"World backup export failed · check the chosen destination";
            work.post(()->{if(!destroyed)announce(result);});
        }))work.post(()->{if(!destroyed)announce("World backup export busy · try again");});
    }

    private void importWorldBackup(Uri uri,DocumentTicket ticket) {
        if(readingWorldBackup||ticket.world!=worldRevision||recoveringStudioRenderer||studioOpen){
            work.post(()->{if(!destroyed)announce("World backup import not started · try again");});
            return;
        }
        // The chooser may pause the Activity; bind only after its authorized
        // result returns. A slow provider does not block the current realm.
        final long epoch=storageEpoch.get(), revision=ticket.world;
        final int generation=requestedGeneration;
        readingWorldBackup=true;
        if(!submit(documentIo,()->{
            byte[] read=null;
            if(storageCurrent(epoch,revision,generation)){
                try {
                    read=WorldSlots.readPortableBackup(()->getContentResolver().openInputStream(uri));
                } catch(IOException|RuntimeException ignored){/* do not touch the shelf */}
            }
            final byte[] candidate=read;
            ui.post(()->{
                readingWorldBackup=false;
                if(!storageCurrent(epoch,revision,generation)||storagePending){
                    work.post(()->{
                        if(!destroyed&&foreground&&worldRevision==revision)
                            announce("Import interrupted · choose the backup again");
                    });
                    return;
                }
                cancelBrushGesture();
                down=false;
                storagePending=true;
                if(!work.post(()->finishWorldBackupImport(epoch,revision,generation,candidate)))
                    storagePending=false;
            });
        })){
            readingWorldBackup=false;
            work.post(()->{if(!destroyed)announce("World backup import busy · try again");});
        }
    }

    private static final class FreshSlotCleanup extends IOException {
        private static final long serialVersionUID=1L;
        FreshSlotCleanup(){super("Fresh slot cleanup incomplete");}
    }

    private void finishWorldBackupImport(long epoch,long revision,int generation,byte[] bytes) {
        boolean publishing=false;
        try {
            if(!storageCurrent(epoch,revision,generation)||!resumed||nativeHost==0||busy)return;
            final WorldSlots.CheckpointStatus status=WorldSlots.checkpointStatus(bytes,bytes==null?0:bytes.length);
            if(status==WorldSlots.CheckpointStatus.NEWER_FORMAT){
                announce("Newer world backup · update AETHERB0X to import this file");
                return;
            }
            if(status!=WorldSlots.CheckpointStatus.READY)throw new IOException("Backup shape rejected");
            announce("Validating world backup · existing saves untouched…");
            // Always replay untrusted bytes. Preserve the resulting state only
            // after a canonical round trip. Never install it over the live world.
            final long owner=nativeHost;
            final boolean accepted;
            byte[] replayed=null;
            try {
                accepted=prepareJournalRestore(owner,bytes);
                if(accepted&&storageCurrent(epoch,revision,generation)
                        &&bytes[3]=='F'&&WorldSlots.canUseLocalCache(bytes)){
                    try { replayed=localCheckpoint(owner,bytes); }
                    catch(OutOfMemoryError optionalCopy){ /* keep the verified journal */ }
                }
            } finally {
                finishLocalCheckpoint(owner,false);
            }
            if(!storageCurrent(epoch,revision,generation))return;
            if(!accepted)throw new IOException("Native replay rejected");
            final byte[] payload=replayed;
            final LocalCheckpointStore cache=payload==null?null:checkpointCache();
            publishing=submit(checkpointIo,()->{
                String result;
                try{
                    result=writeFreshWorldBackup(epoch,revision,generation,bytes,cache,payload)
                            ?"World backup imported into a new Realm Shelf slot · current world unchanged"
                            :"Import interrupted · choose the backup again";
                }catch(FreshSlotCleanup failure){
                    result="World backup not imported · its new slot needs recovery";
                }catch(IOException|RuntimeException failure){
                    result="World backup not imported · existing worlds unchanged";
                }
                final String message=result;
                work.post(()->{
                    if(!destroyed&&foreground)announce(message);
                    finishBackupImport();
                });
            });
            if(!publishing)throw new IOException("Shelf worker unavailable");
        } catch(IOException|RuntimeException failure) {
            if(!destroyed&&foreground)announce("World backup not imported · existing worlds unchanged");
        } finally {
            if(!publishing)finishBackupImport();
        }
    }

    private void finishBackupImport(){
        // No change to running state, audio, active slot or world revision.
        storagePending=false;
        changed();
        ui.post(this::dispatchReturnedDocument);
    }

    private boolean writeFreshWorldBackup(long epoch,long revision,int generation,byte[] bytes,
            LocalCheckpointStore cache,byte[] payload)
            throws IOException {
        if(!storageCurrent(epoch,revision,generation))return false;
        final WorldSlots from=slots;
        if(from==null)throw new IOException("Realm Shelf unavailable");
        final String id=from.newId();
        final File file=from.path(id);
        final AtomicFile fresh=new AtomicFile(file);
        if(!storageCurrent(epoch,revision,generation))return false;
        // Exclusive empty reservation: never adopt an existing file, legacy
        // path, symlink, or a UUID with pending AtomicFile sidecars.
        if(from.recovery(file)||!file.createNewFile())throw new IOException("Fresh slot collision");
        boolean verified=false;
        FileOutputStream stream=null;
        try {
            stream=fresh.startWrite();
            stream.write(bytes);
            stream.getFD().sync();
            // After this claim, the already accepted one-file transaction may
            // finish even if Android publishes a pause or surface change.
            if(!storageCurrent(epoch,revision,generation)
                    ||!storageEpoch.compareAndSet(epoch,epoch+1))return false;
            fresh.finishWrite(stream);
            stream=null;
            if(!Arrays.equals(from.read(id).bytes,bytes))throw new IOException("Backup readback differs");
            verified=true;
            // The authoritative journal is now durable. Even a missing key or a
            // failed optional write must leave the new slot readable by replay.
            if(cache!=null&&payload!=null){
                try { cache.write(id,bytes,payload); }
                catch(OutOfMemoryError|RuntimeException unavailable){ /* best effort */ }
            }
            return true;
        } finally {
            if(!verified){
                try {
                    if(stream!=null)fresh.failWrite(stream);
                } finally {
                    fresh.delete(); // only the UUID reserved by this attempt
                    if(file.exists()||from.recovery(file))
                        throw new FreshSlotCleanup();
                }
            }
        }
    }

    @Override public void onWindowFocusChanged(boolean focused) {
        super.onWindowFocusChanged(focused);
        if(focused && returnedDocument!=null)dispatchReturnedDocument();
    }

    private void dispatchReturnedDocument() {
        if(!foreground||destroyed||returnedDocument==null||pendingDocument==null||storagePending)return;
        // The system picker commonly returns before SurfaceView has attached.
        // Keep the original ticket and grant until the foreground window settles.
        // Once the read starts, normal epoch, owner and world checks still apply.
        if(pendingDocument.request==SAF_READ && pendingDocument.kind==WORLD_BACKUP
                && (!uiSurface || !hasWindowFocus()))return;
        final Uri uri=returnedDocument;
        final DocumentTicket ticket=pendingDocument;
        returnedDocument=null;
        pendingDocument=null;
        if(ticket.kind==WORLD_BACKUP){
            if(ticket.request==SAF_WRITE)writeWorldBackup(uri,ticket);
            else if(ticket.request==SAF_READ)importWorldBackup(uri,ticket);
            return;
        }
        queueStorage(()->{
            if(ticket.request==SAF_WRITE){
                if(!validDocument(ticket.kind,ticket.payload))throw new IOException("Export payload invalid");
                try(OutputStream out=getContentResolver().openOutputStream(uri,"wt")){
                    if(out==null)throw new IOException("No document writer");
                    out.write(ticket.payload);
                }catch(RuntimeException providerFailure){throw new IOException("Provider rejected export",providerFailure);}
                announce("Document exported to chosen destination");
                return;
            }
            if(ticket.world!=worldRevision||ticket.tile!=inspectedTile(nativeHost))throw new IOException("Destination changed");
            final byte[] card=new byte[ETH1_BYTES+1];
            int len=0;
            try(InputStream in=getContentResolver().openInputStream(uri)){
                if(in==null)throw new IOException("No document reader");
                while(len<card.length){
                    int n=in.read(card,len,card.length-len);
                    if(n<0)break;
                    if(n==0)throw new IOException("Card stream stopped");
                    len+=n;
                }
            }catch(RuntimeException providerFailure){throw new IOException("Provider rejected import",providerFailure);}
            if(len!=ETH1_BYTES)throw new IOException("Expected exact ETH1 size");
            final byte[] exact=Arrays.copyOf(card,ETH1_BYTES);
            if(!validDocument(2,exact)||!importEth1(nativeHost,ticket.tile,exact))throw new IOException("Card or placement rejected");
            ++gameplayReceipts;
            announce("Creature card imported · Save to keep it");
        },ticket.request==SAF_WRITE?"Document export failed":"ETH1 rejected · current world and checkpoints unchanged");
    }

    private static boolean envelope(byte[] b) {
        return WorldSlots.checkpointStatus(b,b==null?0:b.length)==WorldSlots.CheckpointStatus.READY;
    }

    private void showNewWorld() {
        if(storagePending||destroyed||!foreground)return;
        LinearLayout form=new LinearLayout(this);
        form.setOrientation(LinearLayout.VERTICAL);
        form.setPadding(dp(20),dp(8),dp(20),dp(8));
        final android.widget.ImageView preview=new android.widget.ImageView(this);
        preview.setScaleType(android.widget.ImageView.ScaleType.FIT_CENTER);
        preview.setBackgroundColor(0xff101d22);
        preview.setContentDescription("Terrain preview");
        form.addView(preview,new LinearLayout.LayoutParams(-1,Math.min(dp(176),getWindow().getDecorView().getHeight()/4)));
        final TextView warning=new TextView(this);
        warning.setText("Create replaces unsaved play. Saved worlds stay on the shelf.");
        warning.setTextSize(13);
        warning.setTextColor(0xffefcb89);
        warning.setPadding(dp(4),dp(6),dp(4),dp(4));
        form.addView(warning);
        final EditText seed=new EditText(this);
        seed.setSingleLine(true);
        seed.setHint("Seed (0 to 18446744073709551615)");
        seed.setText("9181");
        seed.setInputType(InputType.TYPE_CLASS_NUMBER);
        seed.setFilters(new InputFilter[]{new InputFilter.LengthFilter(20)});
        final LinearLayout seedRow=new LinearLayout(this);
        seedRow.addView(seed,new LinearLayout.LayoutParams(0,-2,2.3f));
        button(seedRow,"Shuffle","Try a different seed",false,()->seed.setText(Long.toUnsignedString(java.util.concurrent.ThreadLocalRandom.current().nextLong())));
        form.addView(seedRow);
        final Spinner presets=new Spinner(this);
        presets.setContentDescription("World preset");
        ArrayAdapter<String> items=new ArrayAdapter<>(this,android.R.layout.simple_spinner_item,WorldSlots.PRESETS);
        items.setDropDownViewResource(android.R.layout.simple_spinner_dropdown_item);
        presets.setAdapter(items);
        presets.setSelection(6);
        form.addView(presets);
        final Spinner sizes=new Spinner(this);
        sizes.setContentDescription("World size");
        final int[] sides={0,64,96,128,256};
        ArrayAdapter<String> sizeItems=new ArrayAdapter<>(this,android.R.layout.simple_spinner_item,
                new String[]{"Automatic size","Standard · 64 × 64","Expanded · 96 × 96","Wide · 128 × 128","Frontier · 256 × 256"});
        sizeItems.setDropDownViewResource(android.R.layout.simple_spinner_dropdown_item);
        sizes.setAdapter(sizeItems);
        form.addView(sizes);
        final CheckBox arrivals=new CheckBox(this);
        arrivals.setText("Living World · towns and wildlife");
        arrivals.setChecked(true);
        form.addView(arrivals);
        final CheckBox peace=new CheckBox(this);
        peace.setText("Peaceful councils · no declarations of war");
        form.addView(peace);
        final CheckBox sovereign=new CheckBox(this);
        sovereign.setText("Independent civilizations · settlers keep their founding people");
        sovereign.setChecked(true);
        form.addView(sovereign);
        final TextView lawNote=new TextView(this);
        lawNote.setTextColor(0xffaadec7);
        lawNote.setPadding(dp(6),0,dp(6),dp(6));
        lawNote.setText("Different peoples can trade, form alliances and fight. Turn off to allow mixed settlements.");
        sovereign.setOnCheckedChangeListener((b,isOn)->lawNote.setText(isOn?
                "Settlements keep their own people. Alliances remain possible.":
                "Mixed settlements allowed. Children retain their ancestry."));
        form.addView(lawNote);
        final TextView sizeNote=new TextView(this);
        sizeNote.setTextColor(0xffaadec7);
        sizeNote.setPadding(dp(4),dp(4),dp(4),dp(6));
        form.addView(sizeNote);
        final CheckBox ecology=new CheckBox(this);
        ecology.setText("10k Ecology Mode · experimental");
        form.addView(ecology);
        final TextView ecologyNote=new TextView(this);
        ecologyNote.setText("Requests up to 10,000 agents. Map size and habitat set the admitted count. Standard Bestiary spawning is disabled in this mode.");
        form.addView(ecologyNote);
        final CheckBox legacyRules=new CheckBox(this);
        legacyRules.setText("Legacy v0.1.0 rules (official compatibility mode)");
        legacyRules.setChecked(false);
        form.addView(legacyRules);
        class Preview implements android.widget.AdapterView.OnItemSelectedListener,android.text.TextWatcher {
            boolean open=true;
            int sequence;
            final Runnable refresh=this::request;
            void invalidate(){
                ++sequence;
                ui.removeCallbacks(refresh);
                preview.setImageDrawable(null);
                boolean barren=presets.getSelectedItemPosition()==4;
                arrivals.setVisibility(android.view.View.VISIBLE);
                arrivals.setEnabled(!barren&&!ecology.isChecked()&&!legacyRules.isChecked());
                peace.setEnabled(!legacyRules.isChecked());
                sovereign.setEnabled(!legacyRules.isChecked());
                lawNote.setVisibility(legacyRules.isChecked()?android.view.View.GONE:android.view.View.VISIBLE);
                ecologyNote.setVisibility(ecology.isChecked()?android.view.View.VISIBLE:android.view.View.GONE);
                int n=side();
                boolean frontier=!legacyRules.isChecked();
                int years=Math.min(2048,(frontier?536870912:67108864)/(n*n*32));
                sizeNote.setText(n+" × "+n+" tiles  ·  "+years+" civic years of replay"+
                    (barren?"\nWasteland has no growing sites. Begin empty and restore the soil.":
                     arrivals.isEnabled()&&arrivals.isChecked()?"\nCouncils can build, trade and settle.":"\nEmpty sandbox · place your own founders.")+
                    (n==256?"\nLarge worlds take longer to run and reopen.":""));
                if(open)ui.postDelayed(refresh,180);
            }
            int side(){
                int choice=sizes.getSelectedItemPosition();
                return choice<=0?(ecology.isChecked()?96:64):sides[choice];
            }
            void request(){
                long value;
                try{value=WorldSlots.parseSeed(seed.getText().toString());}
                catch(NumberFormatException bad){return;}
                int n=side(),index=presets.getSelectedItemPosition(),version=sequence;
                work.post(()->{
                    if(destroyed)return;
                    int[] pixels=terrainPreview(value,index,n);
                    if(pixels==null||pixels.length!=n*n)return;
                    android.graphics.Bitmap image=android.graphics.Bitmap.createBitmap(pixels,n,n,android.graphics.Bitmap.Config.ARGB_8888);
                    ui.post(()->{
                        if(!open||destroyed||sequence!=version)return;
                        android.graphics.drawable.BitmapDrawable map=new android.graphics.drawable.BitmapDrawable(getResources(),image);
                        map.setFilterBitmap(false);
                        preview.setImageDrawable(map);
                        preview.setContentDescription(WorldSlots.PRESETS[index]+" terrain, "+n+" tiles across");
                    });
                });
            }
            public void onItemSelected(android.widget.AdapterView<?> parent,android.view.View item,int position,long id){invalidate();}
            public void onNothingSelected(android.widget.AdapterView<?> parent){}
            public void afterTextChanged(android.text.Editable s){invalidate();}
            public void beforeTextChanged(CharSequence s,int start,int count,int after){}
            public void onTextChanged(CharSequence s,int start,int before,int count){}
        }
        final Preview generator=new Preview();
        presets.setOnItemSelectedListener(generator);
        sizes.setOnItemSelectedListener(generator);
        seed.addTextChangedListener(generator);
        ecology.setOnCheckedChangeListener((b,on)->generator.invalidate());
        legacyRules.setOnCheckedChangeListener((b,on)->{
            if(on&&generator.side()==256)sizes.setSelection(3);
            generator.invalidate();
        });
        arrivals.setOnCheckedChangeListener((b,on)->generator.invalidate());
        generator.invalidate();
        final android.widget.ScrollView scroll=new android.widget.ScrollView(this);
        scroll.addView(form);
        AlertDialog dialog=new AlertDialog.Builder(this).setTitle("New world")
                .setView(scroll).setNegativeButton("Cancel",null)
                .setPositiveButton("Create",null).create();
        dialog.setOnDismissListener(d->{generator.open=false;ui.removeCallbacks(generator.refresh);});
        dialog.show();
        dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener(v->{
            final long value;
            try{value=WorldSlots.parseSeed(seed.getText().toString());}
            catch(NumberFormatException invalid){seed.setError("Enter an unsigned 64-bit seed.");return;}
            final int preset=presets.getSelectedItemPosition();
            // Android selector 6 is the legacy Harbor Pact shortcut.
            final int selector=preset==6?9:preset;
            final boolean settle=arrivals.isEnabled()&&arrivals.isChecked();
            final int encodedPreset=selector|(legacyRules.isChecked()?0:(sovereign.isChecked()?0x2500:0x6500))|(settle?0x200:0)
                    |(peace.isEnabled()&&peace.isChecked()?0x800:0);
            final boolean mass=ecology.isChecked();
            final int choice=sizes.getSelectedItemPosition();
            final int side=choice<=0?(mass?96:64):sides[choice];
            if(legacyRules.isChecked()&&side==256){
                sizeNote.setText("Choose 128 × 128 or smaller for legacy rules.");
                return;
            }
            final int generation=requestedGeneration;
            if(queueStorage(()->{
                announce("Creating "+WorldSlots.PRESETS[preset]+"…");
                final int admitted=newWorld(nativeHost,value,encodedPreset,mass,side);
                if(keepPreviousWorldOnFailure(admitted))return;
                activeSlot=null;privateSlot=null;favorite=0;
                ++worldRevision;
                if(hasSurface&&resumed)action(nativeHost,TOOL_SCALE,0,0,toolScale);
                announce(WorldSlots.PRESETS[preset]+" · "+side+" × "+side+" · Seed "+Long.toUnsignedString(value)+
                        (mass?" · Ecology "+admitted+" admitted":"")+" · not saved");
            },"New world failed · previous world kept",generation))dialog.dismiss();
        });
    }

    static String newWorldFailure(int result) {
        switch(result) {
            case -1: return "World generation rejected the request";
            case -2: return "World generated, but renderer assets could not be loaded";
            case -3: return "Renderer not ready for a new world";
            default: return "New world failed";
        }
    }

    private boolean keepPreviousWorldOnFailure(int result) {
        if(result>=0)return false;
        announce(newWorldFailure(result)+" · previous world kept");
        return true;
    }

    private void showStarterWorlds() {
        if(storagePending||destroyed||!foreground||studioOpen)return;
        new AlertDialog.Builder(this).setTitle("Starter worlds")
                .setItems(new String[]{"Harbor Pact","Wildsong","Three Hearths","Everbloom"},(d,which)->{
                    if(which==0)showHarborPact();
                    else if(which==1)showWildsong();
                    else if(which==2)showThreeHearths();
                    else if(which==3)showEverbloom();
                }).setNegativeButton("Cancel",null).show();
    }

    private void showEverbloom() {
        if(storagePending||destroyed||!foreground||studioOpen)return;
        final long[] valley={9181L};
        final String invitation="Watch allied towns plant their first crops during Seedtide. Follow a farmer, or use World tour to find wildlife in the glades. Peaceful councils can expand without declaring war.\n\n"
                +"Starting replaces this unsaved session. Saved worlds stay on the shelf.\n\n64 × 64 · Watershed · Seed ";
        AlertDialog prompt=new AlertDialog.Builder(this).setTitle("Everbloom")
                .setMessage(invitation+valley[0])
                .setNeutralButton("Shuffle",null)
                .setNegativeButton("Cancel",null)
                .setPositiveButton("Start paused",(d,which)->startEverbloom(valley[0])).create();
        prompt.show();
        prompt.getButton(AlertDialog.BUTTON_NEUTRAL).setOnClickListener(v->{
            valley[0]=java.util.concurrent.ThreadLocalRandom.current().nextLong();
            prompt.setMessage(invitation+Long.toUnsignedString(valley[0]));
        });
    }

    private void startEverbloom(long seed) {
        // New-world selector only. Backups use the regular peaceful Watershed journal.
        final int gardens=0x2000|0x1000|0x800|0x400|0x100|9;
        queueStorage(()->{
            final int admitted=newWorld(nativeHost,seed,gardens,false,64);
            if(keepPreviousWorldOnFailure(admitted))return;
            activeSlot=null;privateSlot=null;favorite=0;
            ++worldRevision;
            if(hasSurface&&resumed)action(nativeHost,TOOL_SCALE,0,0,toolScale);
            announce("Everbloom · paused · Seed "+Long.toUnsignedString(seed)+" · Play to watch the harvest");
        },"Everbloom failed · previous world kept",requestedGeneration);
    }

    private void showThreeHearths() {
        if(storagePending||destroyed||!foreground||studioOpen)return;
        new AlertDialog.Builder(this).setTitle("Three Hearths")
                .setMessage("Open a paused 64 × 64 three-settlement scenario (seed 7433): Verdant timber harbor, Stonekin highland quarry, and Emberborn coastal bastion across a navigable strait with an active Flintskitter calamity. Tap towns to inspect stages, leaders, decisions, and siege readiness. Saved checkpoints stay untouched.")
                .setPositiveButton("Start paused",(d,which)->queueStorage(()->{
                    final int admitted=newWorld(nativeHost,7433L,8,false,64);
                    if(keepPreviousWorldOnFailure(admitted))return;
                    activeSlot=null;privateSlot=null;favorite=0;
                    ++worldRevision;
                    if(hasSurface&&resumed)action(nativeHost,TOOL_SCALE,0,0,toolScale);
                    announce("Three Hearths · paused · Seed 7433 · inspect towns or press Play");
                },"Three Hearths failed · previous world kept"))
                .setNegativeButton("Cancel",null).show();
    }

    private void showWildsong() {
        if(storagePending||destroyed||!foreground||studioOpen)return;
        new AlertDialog.Builder(this).setTitle("Wildsong")
                .setMessage("Open a paused 64 × 64 living ring map. Use Play to watch the ecosystem move and change. Hunting depends on what happens in the world. Your current session is replaced; saved checkpoints stay untouched.")
                .setPositiveButton("Start paused",(d,which)->queueStorage(()->{
                    final int admitted=newWorld(nativeHost,4507L,7,false,64);
                    if(keepPreviousWorldOnFailure(admitted))return;
                    activeSlot=null;privateSlot=null;favorite=0;
                    ++worldRevision;
                    if(hasSurface&&resumed)action(nativeHost,TOOL_SCALE,0,0,toolScale);
                    announce("Wildsong · paused · not saved · Play to watch the ecosystem");
                },"Wildsong failed · previous world kept"))
                .setNegativeButton("Cancel",null).show();
    }

    private void showHarborPact() {
        if(storagePending||destroyed||!foreground||studioOpen)return;
        new AlertDialog.Builder(this).setTitle("Harbor Pact")
                .setMessage("Start a paused 32 × 32 harbor scenario. This replaces only the current unsaved session. Existing saved checkpoints are untouched. It opens paused, with a stocked harbor. The first supply voyage waits for your order.")
                .setPositiveButton("Start paused",(d,which)->queueStorage(()->{
                    final int admitted=newWorld(nativeHost,3L,6,false,32);
                    if(keepPreviousWorldOnFailure(admitted))return;
                    activeSlot=null;privateSlot=null;favorite=0;
                    ++worldRevision;
                    if(hasSurface&&resumed)action(nativeHost,TOOL_SCALE,0,0,toolScale);
                    announce("Harbor Pact · paused · not saved · Towns → Supply voyage → Verdant → Emberborn, then Play");
                },"Harbor Pact failed · previous world kept"))
                .setNegativeButton("Cancel",null).show();
    }

    private void showPrivateWorlds(){
        if(storagePending||destroyed||!foreground)return;
        AlertDialog.Builder dialog=new AlertDialog.Builder(this).setTitle("Private worlds")
                .setNegativeButton("Cancel",null)
                .setNeutralButton("Load private",(d,w)->listPrivateWorlds());
        if(privateSlot==null){
            dialog.setMessage("Save your Frontier world first. A separate private copy can keep growing beyond portable replay limits. The original saved world stays on the Realm Shelf.\n\nPrivate progress cannot be exported or transferred. Clearing storage or uninstalling removes it. Use Save private world to keep progress.")
                    .setPositiveButton("Create copy",(d,w)->requestStorage(null,true));
        }else{
            dialog.setMessage("This world uses rolling checkpoints. Save private world keeps your progress on this installation. Clearing storage or uninstalling removes it. Your original portable world stays on the Realm Shelf.")
                    .setPositiveButton("Save private",(d,w)->requestStorage(null,false));
        }
        dialog.show();
    }

    private RollingShelf privateShelf() throws IOException {
        return new RollingShelf(getNoBackupFilesDir(),LocalCheckpointStore::rollingKey);
    }

    private void listPrivateWorlds(){
        final long revision=worldRevision;
        if(!submit(checkpointIo,()->{
            try{
                List<WorldSlots.Entry> entries=privateShelf().list();
                ui.post(()->{
                    if(destroyed||!foreground||storagePending||revision!=worldRevision)return;
                    AlertDialog.Builder dialog=new AlertDialog.Builder(this).setTitle("Load private world")
                            .setNegativeButton("Cancel",null);
                    if(entries.isEmpty())dialog.setMessage("No private copies yet. Save a Frontier world, then choose Create copy.");
                    else{
                        String[] labels=new String[entries.size()];
                        for(int i=0;i<labels.length;i++)labels[i]=entries.get(i).display();
                        dialog.setItems(labels,(d,i)->new AlertDialog.Builder(this)
                                .setTitle("Open private world?")
                                .setMessage("Unsaved play will be lost. If a save is damaged, the last intact version will open. Private progress stays on this installation.")
                                .setPositiveButton("Open",(confirm,w)->requestStorage(entries.get(i).id,true))
                                .setNegativeButton("Cancel",null).show());
                    }
                    dialog.show();
                });
            }catch(IOException|RuntimeException failure){
                work.post(()->{if(!destroyed)announce("Private worlds unavailable · saved files unchanged");});
            }
        }))work.post(()->{if(!destroyed)announce("Private shelf busy · try again");});
    }

    private void showWorldShelf() {
        if(storagePending||destroyed||!foreground)return;
        work.post(()->{
            try {
                if(slots==null)throw new IOException("Storage unavailable");
                final List<WorldSlots.Entry> saved=slots.list();
                ui.post(()->{
                    if(destroyed||!foreground||storagePending)return;
                    if(saved.isEmpty()){
                        new AlertDialog.Builder(this).setTitle("Realm Shelf").setMessage("No saved worlds yet.")
                                .setPositiveButton("OK",null).show();
                        return;
                    }
                    String[] labels=new String[saved.size()];
                    for(int i=0;i<labels.length;i++)labels[i]=saved.get(i).display();
                    new AlertDialog.Builder(this).setTitle("Load world")
                        .setItems(labels,(dialog,index)->{
                            WorldSlots.Entry chosen=saved.get(index);
                            if(chosen.status==WorldSlots.CheckpointStatus.NEWER_FORMAT){
                                new AlertDialog.Builder(this).setTitle("Newer checkpoint format")
                                    .setMessage("Update AETHERB0X to open this checkpoint. Your saved file is untouched.")
                                    .setPositiveButton("OK",null).show();
                                return;
                            }
                            if(chosen.recover) {
                                new AlertDialog.Builder(this).setTitle("Checkpoint needs recovery")
                                    .setMessage("This checkpoint and any recovery sidecars are untouched.")
                                    .setPositiveButton("OK",null).show();
                                return;
                            }
                            new AlertDialog.Builder(this).setTitle("Load this checkpoint?")
                                .setMessage("Unsaved changes to the current session will not be carried over.")
                                .setPositiveButton("Load",(d,which)->requestStorage(chosen.id))
                                .setNegativeButton("Cancel",null).show();
                        }).setNegativeButton("Cancel",null).show();
                });
            } catch(IOException failure){announce("Realm Shelf could not be read");}
        });
    }

    private interface StorageJob {void run() throws IOException;}

    private void queueStorage(StorageJob job,String error) {
        queueStorage(job,error,null);
    }

    static boolean worldCreationSurfaceReady(int requested,int current,int attached,
            boolean foreground,boolean resumed,boolean hasSurface) {
        return requested==current&&requested==attached&&foreground&&resumed&&hasSurface;
    }

    private static final String WORLD_CREATION_INTERRUPTED=
            "Display reconnecting · previous world kept · try Create again";

    private boolean queueStorage(StorageJob job,String error,Integer createGeneration) {
        if(storagePending||recoveringStudioRenderer||destroyed||!foreground) {
            if(createGeneration!=null&&!destroyed&&foreground)announce(WORLD_CREATION_INTERRUPTED);
            return false;
        }
        cancelBrushGesture();
        stopDrift();
        storagePending=true;
        ui.post(this::closeInspector);
        down=false;
        if(!work.post(()->{
            if(nativeHost==0||busy||!resumed||destroyed
                    ||(createGeneration!=null&&!worldCreationSurfaceReady(createGeneration,
                            requestedGeneration,surfaceGeneration,foreground,resumed,hasSurface))) {
                storagePending=false;
                if(createGeneration!=null&&!destroyed)announce(WORLD_CREATION_INTERRUPTED);
                return;
            }
            stopSimulation();
            audio.pause();
            scoreTicket=0;
            cancelDeferredCue();
            cue(nativeHost,false);
            busy=true;
            try{job.run();}
            catch(IOException failure){announce(error);}
            finally{
                busy=false;storagePending=false;
                if(foreground&&!destroyed&&hasSurface&&!studioOpen&&!recoveringStudioRenderer)audio.resume();
                changed();
                ui.post(this::dispatchReturnedDocument);
            }
        })) {
            storagePending=false;
            if(createGeneration!=null&&!destroyed&&foreground)announce(WORLD_CREATION_INTERRUPTED);
            return false;
        }
        return true;
    }

    private static boolean submit(java.util.concurrent.Executor worker,Runnable workItem) {
        try{worker.execute(workItem);return true;}
        catch(java.util.concurrent.RejectedExecutionException unavailable){return false;}
    }
    private void finishStorageJob() {
        busy=false;storagePending=false;
        if(foreground&&!destroyed&&hasSurface&&!studioOpen&&!recoveringStudioRenderer)audio.resume();
        changed();
        ui.post(this::dispatchReturnedDocument);
    }
    private void showOpenedSlot(WorldSlots.Saved slot,boolean cached) {
        activeSlot=slot;
        privateSlot=null;
        favorite=getPreferences(MODE_PRIVATE).getInt("star."+slot.id,0);
        ++worldRevision;
        // A submission for the previous world cannot witness this load.
        proof=false;retries=FRAME_RETRIES;nextDrawMs=0;
        if(hasSurface&&resumed)action(nativeHost,TOOL_SCALE,0,0,toolScale);
        final int assigned=populationCount(nativeHost);
        final String what=assigned>0?"Saved ecology world reopened · "+assigned+" assigned":"Saved world reopened";
        announce(what+(cached?" · checkpoint":"")+" · paused");
    }
    private void requestStorage(String slot) {
        requestStorage(slot,false);
    }
    private void requestStorage(String slot,boolean privateWorld) {
        if(storagePending||recoveringStudioRenderer||destroyed||!foreground)return;
        cancelBrushGesture();
        stopDrift();
        storagePending=true;
        ui.post(this::closeInspector);
        down=false;
        final long epoch=storageEpoch.get();
        final long revision=worldRevision;
        final int generation=requestedGeneration;
        if(!work.post(()->{
            if(nativeHost==0||busy||!resumed||!storageCurrent(epoch,revision,generation)){
                storagePending=false;return;
            }
            stopSimulation();
            audio.pause();
            scoreTicket=0;
            cancelDeferredCue();
            cue(nativeHost,false);
            busy=true;
            if(privateWorld&&slot!=null){
                readPrivateVersion(slot,null,epoch,revision,generation);
                return;
            }
            if(slot==null){
                if(privateWorld||privateSlot!=null)savePrivateVersion(privateWorld,epoch,revision,generation);
                else savePortableWorld();
                return;
            }
            announce("Validating saved world…");
            final WorldSlots from=slots;
            final LocalCheckpointStore cache=checkpointCache();
            if(from!=null&&submit(checkpointIo,()->{
                WorldSlots.Saved saved=null;
                byte[] cached=null;
                try {
                    saved=from.read(slot);
                    cached=cache.read(saved.id,saved.bytes);
                }catch(IOException|RuntimeException ignored){/* preserve original */}
                final WorldSlots.Saved published=saved;
                final byte[] payload=cached;
                work.post(()->finishPrivateLoad(published,epoch,revision,generation,payload));
            }))return;
            announce("Realm Shelf unavailable · current world unchanged");
            finishStorageJob();
        }))storagePending=false;
    }
    private LocalCheckpointStore checkpointCache() {
        if(localCache==null)localCache=new LocalCheckpointStore(this);
        return localCache;
    }
    private boolean storageCurrent(long epoch,long revision,int generation) {
        return foreground&&!destroyed&&!studioOpen&&!recoveringStudioRenderer
                && storageEpoch.get()==epoch && worldRevision==revision && requestedGeneration==generation;
    }
    private void finishPrivateLoad(WorldSlots.Saved slot,long epoch,long revision,int generation,byte[] payload) {
        try {
            if(!storageCurrent(epoch,revision,generation))return;
            if(slot==null)throw new IOException("Missing journal");
            final byte[] abj=slot.bytes;
            if(WorldSlots.checkpointStatus(abj,abj.length)==WorldSlots.CheckpointStatus.NEWER_FORMAT){
                announce("Newer checkpoint format · update AETHERB0X · saved file unchanged");
                return;
            }
            if(!envelope(abj))throw new IOException("Journal rejected");
            final boolean cached=payload!=null&&prepareLocalCheckpoint(nativeHost,abj,payload);
            if(!cached){
                if(!storageCurrent(epoch,revision,generation))return;
                if(abj[3]=='F')announce("Replaying saved world history…");
                if(!prepareJournalRestore(nativeHost,abj))throw new IOException("Journal rejected");
            }
            // Linearize acceptance against a pause/resize/destroy published
            // during either preparation path. Do not hold a lock on the UI.
            final boolean claimed=storageCurrent(epoch,revision,generation)
                    &&storageEpoch.compareAndSet(epoch,epoch+1);
            final boolean installed=finishLocalCheckpoint(nativeHost,claimed);
            if(!claimed)return;
            if(!installed)throw new IOException("Saved world rendering unavailable");
            showOpenedSlot(slot,cached);
            // A cache miss, changed format or invalid frame is repaired only
            // after a successful native replay and installation of this slot.
            if(!cached&&WorldSlots.validUuid(slot.id)&&WorldSlots.canUseLocalCache(abj)){
                final byte[] fresh=captureCheckpoint(abj,true);
                final LocalCheckpointStore cache=checkpointCache();
                if(fresh!=null)submit(checkpointIo,()->cache.write(slot.id,abj,fresh));
            }
        } catch(IOException failure){
            announce("Load failed · current world and saved files left unchanged");
        } finally {
            finishStorageJob();
        }
    }
    private byte[] captureCheckpoint(byte[] journal,boolean verifyJournal){
        try{
            if(verifyJournal&&!Arrays.equals(snapshot(nativeHost),journal))return null;
            return localCheckpoint(nativeHost,null);
        }catch(OutOfMemoryError noRoomForOptionalCopy){
            return null;
        }
    }

    private void savePortableWorld() {
        // Capture both views at a single paused tick on the native owner.
        // Only detached byte arrays cross into the storage worker.
        announce("Saving world…");
        final WorldSlots shelf=slots;
        final WorldSlots.Saved previous=activeSlot;
        final int starred=favorite;
        final byte[] bytes=snapshot(nativeHost);
        if(shelf!=null&&envelope(bytes)){
            final byte[] payload=(previous==null||WorldSlots.validUuid(previous.id))
                    &&WorldSlots.canUseLocalCache(bytes)?captureCheckpoint(bytes,false):null;
            final LocalCheckpointStore cache=checkpointCache();
            if(submit(checkpointIo,()->{
                WorldSlots.Saved saved=null;
                try{
                    saved=shelf.publish(previous,bytes);
                    if(payload!=null)cache.write(saved.id,saved.bytes,payload);
                }catch(IOException|RuntimeException rejected){/* ABJ alone is authoritative */}
                final WorldSlots.Saved published=saved;
                work.post(()->finishPrivateSave(published,starred));
            }))return;
        }
        finishPrivateSave(null,starred);
    }

    private void finishPrivateSave(WorldSlots.Saved published,int starred){
        try{
            if(destroyed)return;
            if(published==null){
                announce("Save failed · shelf full, protected, or checkpoint not verified");
                return;
            }
            activeSlot=published;
            getPreferences(MODE_PRIVATE).edit().putInt("star."+published.id,starred).apply();
            announce("World saved · paused");
        }finally{
            finishStorageJob();
        }
    }

    private void privateFailure(String notice){
        if(!destroyed)announce(notice);
        finishStorageJob();
    }

    private void savePrivateVersion(boolean enroll,long epoch,long revision,int generation){
        final WorldSlots.Saved original=activeSlot;
        final RollingShelf.Cursor prior=privateSlot;
        final WorldSlots portable=slots;
        final int starred=favorite;
        if(enroll&&(original==null||prior!=null||original.bytes[3]!='F'
                ||!Arrays.equals(original.bytes,snapshot(nativeHost)))){
            privateFailure("Save your current Frontier world first · portable slot unchanged");
            return;
        }
        announce(enroll?"Creating private copy…":"Saving private world…");
        final byte[][] parts;
        try{parts=capturePrivate(nativeHost,enroll,enroll?-1:prior.generation);}
        catch(OutOfMemoryError unavailable){
            privateFailure("Private save needs more memory · previous save kept");
            return;
        }
        if(parts!=null&&parts.length==2&&submit(checkpointIo,()->{
            try{
                if(enroll&&(!storageCurrent(epoch,revision,generation)
                        ||!Arrays.equals(original.bytes,portable.read(original.id).bytes)))
                    throw new IOException("Portable world changed");
                final RollingShelf.Cursor saved=privateShelf().publish(prior,parts[0],parts[1]);
                work.post(()->{
                    if(enroll){
                        // Publication verified this exact base and signed tail.
                        installPrivateVersion(new RollingShelf.Loaded(saved,parts[0],parts[1]),
                                true,false,epoch,revision,generation);
                    }else{
                        privateSlot=saved;
                        getPreferences(MODE_PRIVATE).edit().putInt("private.star."+saved.id,starred).apply();
                        if(!destroyed)announce("Private world saved · Tick "+saved.tick+" · paused");
                        finishStorageJob();
                    }
                });
            }catch(IOException|RuntimeException failure){
                work.post(()->privateFailure("Private save unavailable · previous save kept"));
            }
        }))return;
        privateFailure("Private checkpoint unavailable · previous save kept");
    }

    private void readPrivateVersion(String id,RollingShelf.Cursor rejected,long epoch,long revision,int generation){
        announce(rejected==null?"Checking private world…":"Checking earlier private save…");
        if(!submit(checkpointIo,()->{
            try{
                final RollingShelf.Loaded data=privateShelf().open(id,rejected);
                work.post(()->installPrivateVersion(data,false,rejected==null,epoch,revision,generation));
            }catch(IOException|RuntimeException|OutOfMemoryError unavailable){
                work.post(()->privateFailure("Private world unavailable · current world kept"));
            }
        }))privateFailure("Private shelf busy · try again");
    }

    private void installPrivateVersion(RollingShelf.Loaded data,boolean created,boolean retry,
            long epoch,long revision,int generation){
        if(!storageCurrent(epoch,revision,generation)){finishStorageJob();return;}
        final RollingShelf.Cursor slot=data.cursor;
        if(!preparePrivate(nativeHost,data.base,data.tail)){
            if(retry)readPrivateVersion(slot.id,slot,epoch,revision,generation);
            else privateFailure("Private restore unavailable · current world kept");
            return;
        }
        boolean claimed=storageCurrent(epoch,revision,generation)&&storageEpoch.compareAndSet(epoch,epoch+1);
        boolean installed=finishLocalCheckpoint(nativeHost,claimed);
        try{
            if(!claimed)return;
            if(!installed){announce("Private world rendering unavailable · current world kept");return;}
            activeSlot=null;
            privateSlot=slot;
            if(created)getPreferences(MODE_PRIVATE).edit().putInt("private.star."+slot.id,favorite).apply();
            else favorite=getPreferences(MODE_PRIVATE).getInt("private.star."+slot.id,0);
            ++worldRevision;
            proof=false;retries=FRAME_RETRIES;nextDrawMs=0;
            if(hasSurface&&resumed)action(nativeHost,TOOL_SCALE,0,0,toolScale);
            String note=created?"Private copy created":slot.recovered?"Earlier private save recovered":"Private world reopened";
            announce(note+" · Tick "+slot.tick+" · paused");
        }finally{finishStorageJob();}
    }

    @Override public void surfaceCreated(SurfaceHolder holder) {}
    @Override public void surfaceChanged(SurfaceHolder holder,int format,int w,int h) {
        if(holder!=board.getHolder())return;
        cancelWatchTap();
        stopDrift();
        cancelBrushGesture();
        closeInspector();
        storageEpoch.incrementAndGet();
        audio.pause();
        ++surfaceChanges;
        down=false;width=w;height=h;uiSurface=w>0&&h>0;
        final int generation=++requestedGeneration;
        final Surface screen=holder.getSurface();
        work.post(()->{
            if(destroyed||generation!=requestedGeneration)return;
            scoreTicket=0;
            cancelDeferredCue();
            if(nativeHost!=0)cue(nativeHost,false);
            proof=false;retries=FRAME_RETRIES;nextDrawMs=0;
            surfaceGeneration=generation;
            hasSurface=nativeHost!=0&&screen.isValid()&&surface(nativeHost,screen,w,h);
            if(foreground&&resumed&&hasSurface&&!studioOpen&&!storagePending)audio.resume();
            if(hasSurface&&resumed&&!studioOpen)action(nativeHost,TOOL_SCALE,0,0,toolScale);
            if(hasSurface)updateWatch(true);
            if(hasSurface)ui.post(this::dispatchReturnedDocument);
            publishStatus();changed();
        });
    }
    @Override public void surfaceDestroyed(SurfaceHolder holder) {
        if(holder!=board.getHolder())return;
        cancelWatchTap();
        stopDrift();
        cancelBrushGesture();
        closeInspector();
        storageEpoch.incrementAndGet();
        audio.pause();
        ++surfaceDestroys;
        uiSurface=down=false;
        ++requestedGeneration;
        final SurfaceView retired=board;
        work.post(()->{
            if(recoveringStudioRenderer){completeStudioRetirement(retired);return;}
            hasSurface=proof=false;kick();
            if(nativeHost!=0)detach(nativeHost);
        });
    }
    @Override protected void onResume(){
        super.onResume();
        foreground=true;
        work.post(()->{
            resumed=true;retries=FRAME_RETRIES;
            if(hasSurface&&!studioOpen&&!storagePending&&!recoveringStudioRenderer)audio.resume();
            if(nativeHost!=0)pause(nativeHost,false);
            changed();
        });
        dispatchReturnedDocument();
    }
    @Override protected void onPause(){
        cancelWatchTap();
        stopDrift();
        cancelBrushGesture();
        closeInspector();
        storageEpoch.incrementAndGet();
        down=false;foreground=false;
        audio.pause();
        work.post(()->{
            scoreTicket=0;
            cancelDeferredCue();
            stopSimulation();resumed=proof=false;kick();
            if(nativeHost!=0){cue(nativeHost,false);pause(nativeHost,true);}
        });
        super.onPause();
    }
    @Override protected void onDestroy(){
        cancelBrushGesture();
        closeInspector();
        storageEpoch.incrementAndGet();
        destroyed=true;foreground=false;
        checkpointIo.shutdown();
        documentIo.shutdown();
        audio.close();
        board.getHolder().removeCallback(this);
        work.post(()->{
            work.removeCallbacks(pulse);
            cancelDraw();
            if(nativeHost!=0){destroy(nativeHost);nativeHost=0;}
            ownerThread.quitSafely();
        });
        super.onDestroy();
    }
}
