// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import android.app.Activity;
import android.app.AlertDialog;
import android.os.Bundle;
import android.os.Handler;
import android.os.HandlerThread;
import android.os.Looper;
import android.os.SystemClock;
import android.text.InputFilter;
import android.text.InputType;
import android.util.AtomicFile;
import android.view.MotionEvent;
import android.view.ScaleGestureDetector;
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
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.util.Arrays;
import java.util.List;

public final class WorldActivity extends Activity implements SurfaceHolder.Callback {
    private static final int[] STEP_DELAY_MS={250,125,62,25,7};
    private static final String[] STEP_SPEED={"0.5×","1×","2×","5×","20×"};
    private static final int FRAME_RETRIES = 80;
    private final Handler ui = new Handler(Looper.getMainLooper());
    private HandlerThread ownerThread;
    private Handler work;
    private SurfaceView board;
    private TextView status;
    private Button play, speedButton, audioButton;
    private SoundscapePlayer audio;
    private volatile boolean audioOptIn;
    private volatile boolean requestedAudio;
    private volatile int audioRequest;
    private ScaleGestureDetector pinch;
    private boolean down, drag, scaled, uiSurface;
    private float lastX,lastY,startX,startY;
    private int width,height;
    private long lastMoveMs;
    private volatile int requestedGeneration;
    private volatile boolean destroyed, foreground, storagePending;

    // Worker-thread only: all JNI calls, game clock and app-private file operations.
    private long nativeHost;
    private boolean hasSurface, resumed, playing, dirty, proof, busy;
    private int speed=1, retries, surfaceGeneration;
    private WorldSlots slots;
    private String activeSlot;
    private long nextStepMs, nextDrawMs, nextCueMs;
    private String baseNote="Starting native Vulkan host";
    private final Runnable pulse = new Runnable() {
        @Override public void run() {
            if (!active()) return;
            long now=SystemClock.uptimeMillis();
            if (playing && now>=nextStepMs) {
                if (action(nativeHost,0,0,0,1)!=0) { dirty=true; maybeCue(); }
                else {
                    stopSimulation();
                    announce("Simulation reached a limit");
                }
                // Never catch up after an expensive step or an activity pause.
                // Also cap CPU duty for the 20× target when real ticks are expensive.
                final long finish=SystemClock.uptimeMillis();
                final long workCost=Math.max(1,finish-now);
                nextStepMs=finish+Math.max(workCost,STEP_DELAY_MS[speed]-workCost);
            }
            if (now>=nextDrawMs && (dirty || (!proof && retries>0))) {
                boolean proven=frame(nativeHost);
                if (proven!=proof) {
                    proof=proven;
                    publishStatus();
                }
                dirty=false;
                nextDrawMs=SystemClock.uptimeMillis()+33;
                if (!proven && --retries==0) publishStatus();
            }
            long due=Long.MAX_VALUE;
            if (playing) due=nextStepMs;
            if (dirty || (!proof && retries>0)) due=Math.min(due,nextDrawMs);
            if (due!=Long.MAX_VALUE) work.postAtTime(this,Math.max(due,SystemClock.uptimeMillis()+1));
        }
    };

    static { System.loadLibrary("aetherbox_android"); }
    private static native long create(long seed,int preset);
    private static native void destroy(long host);
    private static native boolean surface(long host,Surface window,int width,int height);
    private static native void detach(long host);
    private static native void pause(long host,boolean stopped);
    private static native boolean frame(long host);
    private static native int action(long host,int operation,float x,float y,float value);
    private static native byte[] snapshot(long host);
    private static native boolean restore(long host,byte[] bytes);
    private static native int newWorld(long host,long seed,int preset,boolean ecology);
    private static native int populationCount(long host);
    private static native float[] cue(long host,boolean allow);

    private boolean active() { return foreground && resumed && hasSurface && surfaceGeneration==requestedGeneration && nativeHost!=0 && !busy && !storagePending && !destroyed; }
    private void kick() {
        work.removeCallbacks(pulse);
        if(active()) work.post(pulse);
    }
    private void changed() {dirty=true;kick();}
    private void maybeCue() {
        if(!requestedAudio||!audioOptIn||!active())return;
        final long now=SystemClock.uptimeMillis();
        if(now<nextCueMs)return;
        final float[] pcm=cue(nativeHost,true);
        if(pcm!=null){
            nextCueMs=now+500;
            audio.submit(pcm);
        }else nextCueMs=now+125;
    }
    private void toggleAudio() {
        requestedAudio=!requestedAudio;
        final boolean enable=requestedAudio;
        final int request=++audioRequest;
        audioOptIn=false;
        if(!enable)audio.setEnabled(false);
        audioButton.setText(enable?"Sound on":"Sound off");
        work.post(()->{
            if(request!=audioRequest||destroyed)return;
            if(nativeHost!=0)cue(nativeHost,false);
            nextCueMs=0;
            if(request!=audioRequest||destroyed)return;
            audio.setEnabled(enable);
            audioOptIn=enable;
        });
    }
    private void updatePlay() {
        final boolean running=playing;
        ui.post(()->{if(!destroyed)play.setText(running?"Pause":"Play");});
    }
    private void stopSimulation() {
        playing=false;
        if (resumed && hasSurface && nativeHost!=0) action(nativeHost,5,0,0,0);
        updatePlay();
    }
    private void announce(String text) {baseNote=text;publishStatus();}
    private void publishStatus() {
        final String presentation=proof?" · Vulkan queue accepted":hasSurface&&resumed
                ? retries==0?" · Vulkan unproven":" · Waiting for Vulkan":"";
        final String line=baseNote+presentation;
        ui.post(()->{if(!destroyed)status.setText(line);});
    }

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        audio=new SoundscapePlayer(this);
        audio.setEnabled(false);
        ownerThread=new HandlerThread("AetherboxWorldOwner");
        ownerThread.start();
        work=new Handler(ownerThread.getLooper());
        LinearLayout root=new LinearLayout(this);root.setOrientation(LinearLayout.VERTICAL);
        root.setOnApplyWindowInsetsListener((v,insets)->{
            if (android.os.Build.VERSION.SDK_INT>=30) {
                android.graphics.Insets bars=insets.getInsets(WindowInsets.Type.systemBars()|WindowInsets.Type.displayCutout());
                v.setPadding(bars.left,bars.top,bars.right,bars.bottom);
            }
            return insets;
        });
        status=new TextView(this);
        status.setText(baseNote);
        status.setPadding(12,8,12,8);
        status.setAccessibilityLiveRegion(android.view.View.ACCESSIBILITY_LIVE_REGION_POLITE);
        root.addView(status);
        board=new SurfaceView(this);
        board.setContentDescription("World map. Drag to pan, pinch to zoom. Tap the game toolbar to choose powers.");
        root.addView(board,new LinearLayout.LayoutParams(-1,0,1f));
        LinearLayout sim=new LinearLayout(this);root.addView(sim);
        play=button(sim,"Play",()->work.post(()->{
            if(!active())return;
            playing=!playing;
            action(nativeHost,5,0,0,playing?1:0);
            nextStepMs=0;
            updatePlay();changed();
        }));
        button(sim,"Step",()->postInput(0,0,0,1));
        speedButton=button(sim,"Speed 1×",()->work.post(()->{
            speed=(speed+1)%STEP_SPEED.length;
            final int current=speed;
            nextStepMs=0;
            ui.post(()->{if(!destroyed)speedButton.setText("Speed "+STEP_SPEED[current]);});
            kick();
        }));
        audioButton=button(sim,"Sound off",this::toggleAudio);
        LinearLayout files=new LinearLayout(this);root.addView(files);
        button(files,"Fit",()->postInput(4,0,0,1));
        button(files,"New",this::showNewWorld);
        button(files,"Save",()->requestStorage(null));
        button(files,"Load",this::showWorldShelf);
        pinch=new ScaleGestureDetector(this,new ScaleGestureDetector.SimpleOnScaleGestureListener() {
            @Override public boolean onScaleBegin(ScaleGestureDetector detector) {
                scaled=true;return uiSurface&&down;
            }
            @Override public boolean onScale(ScaleGestureDetector detector) {
                if(uiSurface&&down)postInput(2,px(detector.getFocusX()),py(detector.getFocusY()),detector.getScaleFactor());
                return true;
            }
        });
        board.setOnTouchListener((view,e)->touch(e));
        board.getHolder().addCallback(this);
        work.post(()->{
            if(destroyed)return;
            nativeHost=create(4507,0);
            try {
                slots=new WorldSlots(getFilesDir());
                announce(nativeHost==0?"Rust world or procedural atlas unavailable":
                        slots.list().isEmpty()?"New world · not saved":"Checkpoints available · tap Load");
            }catch(IOException unavailable) {
                announce("World storage unavailable · gameplay remains temporary");
            }
        });
        setContentView(root);
    }

    private Button button(LinearLayout row,String title,Runnable listener) {
        Button button=new Button(this);button.setText(title);button.setTextSize(13);
        row.addView(button,new LinearLayout.LayoutParams(0,-2,1f));
        button.setOnClickListener(v->listener.run());return button;
    }
    private float px(float logical){return logical*width/Math.max(1,board.getWidth());}
    private float py(float logical){return logical*height/Math.max(1,board.getHeight());}

    private void postInput(int op,float x,float y,float value) {
        if(storagePending) return;
        final int generation=requestedGeneration;
        work.post(()->{
            if(!active()||generation!=requestedGeneration)return;
            int response=action(nativeHost,op,x,y,value);
            if(response==2||response==3) {
                playing=response==3;nextStepMs=0;updatePlay();
            }
            if(response!=0) {
                if(op==0||response==4)maybeCue();
                changed();
            }
        });
    }

    private boolean touch(MotionEvent e) {
        if(!uiSurface||storagePending)return true;
        pinch.onTouchEvent(e);
        final float x=e.getX(),y=e.getY();
        switch(e.getActionMasked()){
            case MotionEvent.ACTION_DOWN:
                down=true;drag=false;scaled=false;lastMoveMs=0;
                startX=lastX=x;startY=lastY=y;
                break;
            case MotionEvent.ACTION_POINTER_DOWN:
            case MotionEvent.ACTION_POINTER_UP:
                scaled=true;
                break;
            case MotionEvent.ACTION_MOVE:
                if(down&&!scaled) {
                    if(Math.hypot(x-startX,y-startY)>12f*getResources().getDisplayMetrics().density)drag=true;
                    if(drag&&e.getEventTime()-lastMoveMs>=16) {
                        postInput(1,px(x-lastX),py(y-lastY),1);
                        lastMoveMs=e.getEventTime();
                    }
                    if(!drag||e.getEventTime()==lastMoveMs){lastX=x;lastY=y;}
                }
                break;
            case MotionEvent.ACTION_UP:
                if(down&&!scaled&&!drag)postInput(3,px(x),py(y),1);
                down=false;
                break;
            case MotionEvent.ACTION_CANCEL:
                down=false;break;
            default: break;
        }
        return true;
    }

    private static boolean envelope(byte[] b) {
        return b!=null&&b.length>=32&&b.length<=WorldSlots.MAX_JOURNAL
                &&b[0]=='A'&&b[1]=='B'&&b[2]=='J'&&b[3]=='1';
    }
    private byte[] readExisting(File file) throws IOException {
        // AtomicFile.openRead can consume its recovery sidecars. Explicit
        // checkpoint selection never adopts or removes a .bak/.new automatically.
        if(slots.recovery(file)||!file.isFile()||file.length()>WorldSlots.MAX_JOURNAL)
            throw new IOException("Checkpoint unavailable");
        try(FileInputStream in=new FileInputStream(file);
                ByteArrayOutputStream bytes=new ByteArrayOutputStream((int)file.length())){
            byte[] part=new byte[8192];
            for(int n;(n=in.read(part))!=-1;){
                if(n>WorldSlots.MAX_JOURNAL-bytes.size())throw new IOException("Checkpoint too large");
                bytes.write(part,0,n);
            }
            return bytes.toByteArray();
        }
    }

    private void showNewWorld() {
        if(storagePending||destroyed||!foreground)return;
        LinearLayout form=new LinearLayout(this);
        form.setOrientation(LinearLayout.VERTICAL);
        form.setPadding(20,12,20,4);
        final EditText seed=new EditText(this);
        seed.setSingleLine(true);
        seed.setHint("Seed (0 to 18446744073709551615)");
        seed.setText("4507");
        seed.setInputType(InputType.TYPE_CLASS_NUMBER);
        seed.setFilters(new InputFilter[]{new InputFilter.LengthFilter(20)});
        form.addView(seed);
        final Spinner presets=new Spinner(this);
        presets.setContentDescription("World preset");
        ArrayAdapter<String> items=new ArrayAdapter<>(this,android.R.layout.simple_spinner_item,WorldSlots.PRESETS);
        items.setDropDownViewResource(android.R.layout.simple_spinner_dropdown_item);
        presets.setAdapter(items);
        form.addView(presets);
        final CheckBox ecology=new CheckBox(this);
        ecology.setText("10k Ecology Mode · experimental");
        form.addView(ecology);
        final TextView ecologyNote=new TextView(this);
        ecologyNote.setText("Requests up to 10,000 agents on a larger map. Habitat sets the admitted count. Standard Bestiary spawning is disabled in this mode.");
        form.addView(ecologyNote);
        AlertDialog dialog=new AlertDialog.Builder(this).setTitle("New world")
                .setMessage("This replaces the current session. Existing saved checkpoints are untouched.")
                .setView(form).setNegativeButton("Cancel",null).setPositiveButton("Create",null).create();
        dialog.show();
        dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener(v->{
            final long value;
            try{value=WorldSlots.parseSeed(seed.getText().toString());}
            catch(NumberFormatException invalid){seed.setError("Enter an unsigned 64-bit seed.");return;}
            final int preset=presets.getSelectedItemPosition();
            final boolean mass=ecology.isChecked();
            dialog.dismiss();
            queueStorage(()->{
                announce("Creating "+WorldSlots.PRESETS[preset]+"…");
                final int admitted=newWorld(nativeHost,value,preset,mass);
                if(admitted<0)throw new IOException("New world rejected");
                activeSlot=null;
                announce(WorldSlots.PRESETS[preset]+" · Seed "+Long.toUnsignedString(value)+
                        (mass?" · Ecology "+admitted+" admitted":"")+" · not saved");
            },"New world failed · previous world kept");
        });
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
        if(storagePending||destroyed||!foreground)return;
        storagePending=true;
        down=false;
        if(!work.post(()->{
            if(nativeHost==0||busy||!resumed||destroyed){storagePending=false;return;}
            stopSimulation();
            audio.pause();
            cue(nativeHost,false);
            busy=true;
            try{job.run();}
            catch(IOException failure){announce(error);}
            finally{busy=false;storagePending=false;if(foreground&&!destroyed)audio.resume();changed();}
        }))storagePending=false;
    }

    private void requestStorage(String loadSlot) {
        queueStorage(()->{
            if(slots==null)throw new IOException("Storage unavailable");
            if(loadSlot!=null){
                announce("Validating saved world…");
                byte[] bytes=readExisting(slots.path(loadSlot));
                if(!envelope(bytes)||!restore(nativeHost,bytes))throw new IOException("Checkpoint rejected");
                activeSlot=loadSlot;
                final int assigned=populationCount(nativeHost);
                announce(assigned>0?"Saved ecology world reopened · "+assigned+" assigned · paused":"Saved world reopened · paused");
                return;
            }
            announce("Saving world…");
            final byte[] bytes=snapshot(nativeHost);
            if(!envelope(bytes))throw new IOException("Snapshot rejected");
            final String id=activeSlot!=null?activeSlot:slots.newId();
            final File file=slots.path(id);
            if(slots.recovery(file)||activeSlot==null&&file.exists())throw new IOException("Saved world protected");
            final AtomicFile slot=new AtomicFile(file);
            FileOutputStream stream=null;
            try {
                stream=slot.startWrite();
                stream.write(bytes);
                slot.finishWrite(stream);
                stream=null;
            }catch(IOException failure) {
                if(stream!=null)slot.failWrite(stream);
                throw failure;
            }
            if(!Arrays.equals(readExisting(file),bytes))throw new IOException("Save readback differs");
            activeSlot=id;
            announce("World saved · paused");
        },loadSlot==null?"Save failed · shelf full, protected, or checkpoint not verified":
                "Load failed · current world and saved files left unchanged");
    }

    @Override public void surfaceCreated(SurfaceHolder holder) {}
    @Override public void surfaceChanged(SurfaceHolder holder,int format,int w,int h) {
        down=false;width=w;height=h;uiSurface=w>0&&h>0;
        final int generation=++requestedGeneration;
        final Surface screen=holder.getSurface();
        work.post(()->{
            if(destroyed||generation!=requestedGeneration)return;
            proof=false;retries=FRAME_RETRIES;nextDrawMs=0;
            surfaceGeneration=generation;
            hasSurface=nativeHost!=0&&screen.isValid()&&surface(nativeHost,screen,w,h);
            publishStatus();changed();
        });
    }
    @Override public void surfaceDestroyed(SurfaceHolder holder) {
        uiSurface=down=false;
        ++requestedGeneration;
        work.post(()->{
            hasSurface=proof=false;kick();
            if(nativeHost!=0)detach(nativeHost);
        });
    }
    @Override protected void onResume(){
        super.onResume();
        foreground=true;
        audio.resume();
        work.post(()->{
            resumed=true;retries=FRAME_RETRIES;
            if(nativeHost!=0)pause(nativeHost,false);
            changed();
        });
    }
    @Override protected void onPause(){
        down=false;foreground=false;
        audio.pause();
        work.post(()->{
            stopSimulation();resumed=proof=false;kick();
            if(nativeHost!=0){cue(nativeHost,false);pause(nativeHost,true);}
        });
        super.onPause();
    }
    @Override protected void onDestroy(){
        destroyed=true;foreground=false;
        audio.close();
        board.getHolder().removeCallback(this);
        work.post(()->{
            work.removeCallbacks(pulse);
            if(nativeHost!=0){destroy(nativeHost);nativeHost=0;}
            ownerThread.quitSafely();
        });
        super.onDestroy();
    }
}
