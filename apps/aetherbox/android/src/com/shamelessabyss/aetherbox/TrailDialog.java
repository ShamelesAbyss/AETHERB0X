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
import android.widget.LinearLayout;
import android.widget.ListView;
import android.widget.TextView;
import com.shamelessabyss.aetherbox.FamilyBook.Person;

/** Every row is a real living resident in this snapshot. Navigation is
 * revalidated by stable worker number in the owner's world on selection. */
final class TrailDialog {
    interface Destination { void visit(int id, String name); }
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
    void show(Destination follow,Runnable register,Runnable details) {
        Person focus=trail.subject;
        LinearLayout page=new LinearLayout(context);
        page.setOrientation(LinearLayout.VERTICAL);
        page.setBackgroundColor(0xff0d1d22);
        TextView title=label(21,0xffffd78d);
        title.setTypeface(Typeface.SERIF,Typeface.BOLD);
        title.setText("Family trail");
        page.addView(title);
        ListView list=new ListView(context);
        TextView subject=label(16,0xffb2e0cb);
        subject.setBackgroundColor(0xff1a3338);
        String guide=trail.living.isEmpty()?"No other living relatives recorded.":"Tap a relative to follow them.";
        subject.setText(focus.title()+"\n"+focus.lifetime()+"\n"+guide);
        badge(subject,focus,58);
        list.addHeaderView(subject,null,false);
        list.setAdapter(new BaseAdapter(){
            @Override public int getCount(){return trail.living.size();}
            @Override public Person getItem(int i){return trail.living.get(i).person;}
            @Override public long getItemId(int i){return getItem(i).id;}
            @Override public View getView(int i,View row,ViewGroup parent) {
                TextView t=row==null?label(16,0xffefe5cc):(TextView)row;
                FamilyTrail.Stop stop=trail.living.get(i);
                t.setText(stop.person.title()+"\n"+stop.destination());
                badge(t,stop.person,40);
                return t;
            }
        });
        page.addView(list,new LinearLayout.LayoutParams(-1,-2));
        AlertDialog dialog=new AlertDialog.Builder(context).setView(page)
                .setNeutralButton("Register",(d,k)->register.run())
                .setNegativeButton("Status",(d,k)->details.run())
                .setPositiveButton("Done",null).create();
        list.setOnItemClickListener((parent,row,pos,id)->{
            int i=pos-list.getHeaderViewsCount();
            if(i<0||i>=trail.living.size())return;
            Person p=trail.living.get(i).person;
            dialog.dismiss();
            follow.visit(p.id,p.name);
        });
        dialog.show();
        dialog.getWindow().setLayout(Math.min(dp(540),
                Math.round(context.getWindow().getDecorView().getWidth()*0.96f)),-2);
    }
}
