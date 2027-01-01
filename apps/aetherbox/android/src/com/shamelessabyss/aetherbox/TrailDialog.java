// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import android.app.Activity;
import android.app.AlertDialog;
import android.graphics.Bitmap;
import android.graphics.Typeface;
import android.graphics.drawable.BitmapDrawable;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.widget.BaseAdapter;
import android.widget.Button;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ListView;
import android.widget.SeekBar;
import android.widget.TextView;
import com.shamelessabyss.aetherbox.FamilyBook.Person;

/** Every row is a real living resident in this snapshot. Navigation is
 * revalidated by stable worker number in the owner's world on selection. */
final class TrailDialog {
    interface Destination { void visit(Person person); }
    private final Activity context;
    private final FamilyTrail trail;
    private int dp(int n) { return Math.round(n * context.getResources().getDisplayMetrics().density); }
    private TextView label(int size, int color) {
        TextView t=new TextView(context);
        t.setTextSize(size);
        t.setTextColor(color);
        t.setPadding(dp(16),dp(12),dp(16),dp(12));
        t.setCompoundDrawablePadding(dp(14));
        t.setGravity(Gravity.CENTER_VERTICAL);
        return t;
    }
    private void badge(TextView label, Person p, int size) {
        int n=HearthMark.SIDE;
        Bitmap b=Bitmap.createBitmap(HearthMark.draw(trail.founder,p.id,p.leader),n,n,Bitmap.Config.ARGB_8888);
        BitmapDrawable art=new BitmapDrawable(context.getResources(),b);
        art.setFilterBitmap(false);
        art.setBounds(0,0,dp(size),dp(size));
        label.setCompoundDrawablesRelative(art,null,null,null);
    }

    TrailDialog(Activity context,FamilyTrail trail) {this.context=context;this.trail=trail;}
    void show(Destination follow,Runnable register,Runnable details,Runnable switchView,HouseholdCloth cloth) {
        Person focus=trail.subject;
        LinearLayout page=new LinearLayout(context);
        page.setOrientation(LinearLayout.VERTICAL);
        page.setBackgroundColor(0xff0d1d22);
        LinearLayout bar=new LinearLayout(context);
        bar.setGravity(Gravity.CENTER_VERTICAL);
        TextView title=label(20,0xffffd78d);
        title.setTypeface(Typeface.SERIF,Typeface.BOLD);
        title.setText(cloth==null?"Family trail":"Family loom");
        bar.addView(title,new LinearLayout.LayoutParams(0,-2,1));
        Button toggle=new Button(context);
        toggle.setText(cloth==null?"Weave":"Family trail");
        toggle.setAllCaps(false);
        toggle.setTextColor(0xffffd78d);
        toggle.setBackgroundColor(0xff263b40);
        toggle.setMinHeight(dp(48));
        bar.addView(toggle);
        page.addView(bar);
        ListView list=new ListView(context);
        if(cloth==null) {
            TextView subject=label(16,0xffb2e0cb);
            subject.setBackgroundColor(0xff1a3338);
            String guide=trail.living.isEmpty()?"No other living relatives recorded.":"Tap a relative to follow them.";
            subject.setText(focus.title()+"\n"+focus.lifetime()+"\n"+guide);
            badge(subject,focus,58);
            list.addHeaderView(subject,null,false);
        } else {
            list.setItemsCanFocus(true);
            list.addHeaderView(loom(cloth),null,false);
        }
        list.setAdapter(new BaseAdapter(){
            @Override public int getCount(){return trail.living.size();}
            @Override public Person getItem(int i){return trail.living.get(i).person;}
            @Override public long getItemId(int i){return getItem(i).id;}
            @Override public View getView(int i,View row,ViewGroup parent) {
                TextView t=row==null?label(16,0xffefe5cc):(TextView)row;
                FamilyTrail.Stop stop=trail.living.get(i);
                int gain=cloth==null?0:cloth.gain(stop.person);
                String mark=cloth==null?"":gain==0?" · Woven":" · +"+gain;
                t.setText(stop.person.title()+mark+"\n"+stop.destination());
                t.setTextColor(gain>0?0xffffd78d:0xffefe5cc);
                badge(t,stop.person,40);
                return t;
            }
        });
        page.addView(list,new LinearLayout.LayoutParams(-1,-2));
        AlertDialog dialog=new AlertDialog.Builder(context).setView(page)
                .setNeutralButton("Register",(d,k)->register.run())
                .setNegativeButton("Status",(d,k)->details.run())
                .setPositiveButton("Done",null).create();
        toggle.setOnClickListener(v->{dialog.dismiss();switchView.run();});
        list.setOnItemClickListener((parent,row,pos,id)->{
            int i=pos-list.getHeaderViewsCount();
            if(i<0||i>=trail.living.size())return;
            Person p=trail.living.get(i).person;
            dialog.dismiss();
            follow.visit(p);
        });
        dialog.show();
        dialog.getWindow().setLayout(Math.min(dp(540),
                Math.round(context.getWindow().getDecorView().getWidth()*0.96f)),-2);
    }

    private LinearLayout loom(HouseholdCloth cloth) {
        LinearLayout header=new LinearLayout(context);
        header.setOrientation(LinearLayout.VERTICAL);
        header.setBackgroundColor(0xff1a3338);
        TextView count=label(16,0xffffd78d);
        count.setGravity(Gravity.CENTER);
        count.setText(cloth.progress());
        header.addView(count);
        if(cloth.stitches.isEmpty())return header;

        ImageView band=new ImageView(context);
        band.setAdjustViewBounds(true);
        band.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);
        band.setPadding(dp(12),0,dp(12),0);
        header.addView(band,new LinearLayout.LayoutParams(-1,-2));
        TextView story=label(15,0xffefe5cc);
        story.setPadding(0,dp(6),0,dp(6));
        story.setGravity(Gravity.CENTER);
        story.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);
        int size=cloth.stitches.size();
        SeekBar shuttle=new SeekBar(context);
        shuttle.setMax(size-1);
        shuttle.setContentDescription("Browse stitches");
        shuttle.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener(){
            @Override public void onStartTrackingTouch(SeekBar s){}
            @Override public void onStopTrackingTouch(SeekBar s){}
            @Override public void onProgressChanged(SeekBar s,int i,boolean fromUser) {
                display(cloth,i,band,story);
            }
        });
        LinearLayout reader=new LinearLayout(context);
        reader.setGravity(Gravity.CENTER_VERTICAL);
        if(size>1)reader.addView(step(shuttle,-1));
        reader.addView(story,new LinearLayout.LayoutParams(0,-2,1));
        if(size>1)reader.addView(step(shuttle,1));
        header.addView(reader);
        if(size>6)header.addView(shuttle,new LinearLayout.LayoutParams(-1,dp(48)));
        if(cloth.focus==0)display(cloth,0,band,story);
        else shuttle.setProgress(cloth.focus);

        TextView guide=label(15,0xffb2e0cb);
        guide.setGravity(Gravity.CENTER);
        guide.setText(cloth.complete()?"Every surviving stitch is here. New children can add their own."
                :"Follow kin to collect their stitches and those of their guardians. Tap Loom on the map to return.");
        header.addView(guide);
        return header;
    }

    private Button step(SeekBar shuttle,int delta) {
        Button button=new Button(context);
        button.setText(delta<0?"‹":"›");
        button.setContentDescription(delta<0?"Previous stitch":"Next stitch");
        button.setTextSize(26);
        button.setTextColor(0xffffd78d);
        button.setBackgroundColor(0xff1a3338);
        button.setLayoutParams(new LinearLayout.LayoutParams(dp(48),dp(56)));
        button.setPadding(0,0,0,0);
        button.setOnClickListener(v->shuttle.setProgress(
                Math.floorMod(shuttle.getProgress()+delta,shuttle.getMax()+1)));
        return button;
    }

    private void display(HouseholdCloth cloth,int i,ImageView band,TextView story) {
        Bitmap b=Bitmap.createBitmap(WovenBand.draw(cloth,i),
                WovenBand.WIDTH,WovenBand.HEIGHT,Bitmap.Config.ARGB_8888);
        BitmapDrawable art=new BitmapDrawable(context.getResources(),b);
        art.setFilterBitmap(false);
        band.setImageDrawable(art);
        story.setText(cloth.story(i));
    }
}
