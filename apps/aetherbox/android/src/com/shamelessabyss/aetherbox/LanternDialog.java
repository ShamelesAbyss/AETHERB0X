// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import android.app.Activity;
import android.app.Dialog;
import android.graphics.Bitmap;
import android.graphics.Typeface;
import android.graphics.drawable.BitmapDrawable;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.Window;
import android.widget.Button;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.SeekBar;
import android.widget.TextView;

/** A read-only theatre inside Routes. The family at the selected event and
 * the current game world have separate clocks. */
final class LanternDialog {
    interface Select { void story(FamilyBook.Person person); }
    private final Activity owner;
    private final LanternYears years;
    private final LanternBay art;
    private final Dialog dialog;
    private final ImageView screen;
    private final TextView when, account, key, tally;
    private final SeekBar bar;
    private final Button back, play, next, story;
    private final Bitmap pixels=Bitmap.createBitmap(LanternBay.W,LanternBay.H,Bitmap.Config.ARGB_8888);
    private boolean playing;
    private int clock;
    private static final int MINT=0xffaadec7, GOLD=0xffffd38d, INK=0xff102327;

    private int dp(int i) {return Math.round(i*owner.getResources().getDisplayMetrics().density);}
    private TextView line(LinearLayout parent,int size,int color) {
        TextView label=new TextView(owner);
        label.setTextColor(color);
        label.setTextSize(size);
        label.setGravity(Gravity.CENTER);
        label.setPadding(dp(12),dp(4),dp(12),dp(4));
        parent.addView(label,new LinearLayout.LayoutParams(-1,-2));
        return label;
    }
    private Button button(LinearLayout row,String caption) {
        Button b=new Button(owner);
        b.setAllCaps(false);
        b.setText(caption);
        b.setTextSize(15);
        b.setTextColor(MINT);
        b.setMinHeight(dp(48));
        b.setMinimumWidth(0);
        b.setPadding(dp(4),0,dp(4),0);
        b.setBackgroundColor(0xff20393d);
        row.addView(b,new LinearLayout.LayoutParams(0,-2,1));
        return b;
    }

    LanternDialog(Activity owner,LanternYears years,Select open) {
        this.owner=owner;
        this.years=years;
        art=new LanternBay(years);
        dialog=new Dialog(owner);
        dialog.requestWindowFeature(Window.FEATURE_NO_TITLE);
        ScrollView scroll=new ScrollView(owner);
        LinearLayout page=new LinearLayout(owner);
        page.setOrientation(LinearLayout.VERTICAL);
        page.setBackgroundColor(INK);
        page.setPadding(0,dp(8),0,0);
        scroll.addView(page);
        TextView title=line(page,20,GOLD);
        title.setTypeface(Typeface.SERIF,Typeface.BOLD);
        title.setText("Lantern Years");
        tally=line(page,14,MINT);
        screen=new ImageView(owner);
        screen.setAdjustViewBounds(true);
        BitmapDrawable artView=new BitmapDrawable(owner.getResources(),pixels);
        artView.setFilterBitmap(false);
        screen.setImageDrawable(artView);
        page.addView(screen,new LinearLayout.LayoutParams(-1,-2));
        key=line(page,14,MINT);
        when=line(page,16,GOLD);
        when.setTypeface(Typeface.DEFAULT_BOLD);
        account=line(page,16,0xfff5e4cb);
        account.setMinLines(2);
        bar=new SeekBar(owner);
        bar.setContentDescription("Family event");
        bar.setMax(years.changes.size());
        page.addView(bar,new LinearLayout.LayoutParams(-1,dp(48)));
        LinearLayout transport=new LinearLayout(owner);
        back=button(transport,"Earlier");
        play=button(transport,"Play");
        play.setTextColor(INK);
        play.setBackgroundColor(MINT);
        next=button(transport,"Later");
        page.addView(transport);
        LinearLayout links=new LinearLayout(owner);
        story=button(links,"Life story");
        Button done=button(links,"Routes");
        page.addView(links);
        bar.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener() {
            public void onStartTrackingTouch(SeekBar b){pause();}
            public void onStopTrackingTouch(SeekBar b){}
            public void onProgressChanged(SeekBar b,int n,boolean user){
                if(user){pause();show(n);}
            }
        });
        done.setOnClickListener(v->dialog.dismiss());
        story.setOnClickListener(v->{
            FamilyBook.Memory e=years.event();
            dialog.dismiss();
            open.story(e==null?years.root:e.subject);
        });
        back.setOnClickListener(v->{pause();show(years.position()-1);});
        next.setOnClickListener(v->{pause();show(years.position()+1);});
        play.setOnClickListener(v->{
            if(playing){pause();return;}
            if(years.position()==years.changes.size())show(0);
            playing=true;
            play.setText("Pause");
            screen.postDelayed(advance,2100);
        });
        dialog.setContentView(scroll);
        dialog.setOnDismissListener(d->{pause();screen.removeCallbacks(frame);});
    }

    private void pause(){
        playing=false;
        play.setText("Play");
        screen.removeCallbacks(advance);
    }
    private final Runnable advance=new Runnable(){
        public void run(){
            if(!playing||!dialog.isShowing())return;
            show(years.position()+1);
            if(years.position()==years.changes.size())pause();
            else screen.postDelayed(this,2800);
        }
    };
    private final Runnable frame=new Runnable(){
        public void run(){
            if(!dialog.isShowing())return;
            if(screen.isShown())paint();
            screen.postDelayed(this,110);
        }
    };
    private void paint(){
        pixels.setPixels(art.render(clock++),0,LanternBay.W,0,0,LanternBay.W,LanternBay.H);
        screen.invalidate();
    }
    private void show(int step){
        years.seek(step);
        clock=0;
        bar.setProgress(years.position());
        int total=years.carriers();
        tally.setText(WovenBand.name(years.root)+"  ·  "+years.root.title()+"  ·  "+total+" living");
        key.setText(years.key());
        when.setText(years.when());
        account.setText(years.account());
        back.setEnabled(years.position()>0);
        back.setAlpha(back.isEnabled()?1f:0.45f);
        next.setEnabled(years.position()<years.changes.size());
        next.setAlpha(next.isEnabled()?1f:0.45f);
        FamilyBook.Memory e=years.event();
        story.setText("Life story  #"+(e==null?years.root:e.subject).id);
        paint();
    }
    void open() {
        show(years.changes.size());
        dialog.show();
        View root=owner.getWindow().getDecorView();
        dialog.getWindow().setLayout(Math.min(dp(520),Math.round(root.getWidth()*0.96f)),
                ViewGroup.LayoutParams.WRAP_CONTENT);
        screen.post(frame);
    }
}
