// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import android.app.Activity;
import android.app.AlertDialog;
import android.graphics.Typeface;
import android.view.Gravity;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

/** A fixed snapshot. Switching pages never advances the simulation. */
final class ChronicleReader {
    private final Activity owner;
    private final String[] sections;
    private final String heading;
    private final Button[] tabs=new Button[3];
    private final ScrollView scroll;
    private final TextView text;
    private final Button families,trade;

    ChronicleReader(Activity owner,String source){
        this.owner=owner;
        families=new Button(owner);
        trade=new Button(owner);
        int a=source.indexOf("\nPopulation\n"),b=source.indexOf("\nSettlements\n"),c=source.indexOf("\nAnnals\n");
        if(a<0||b<=a||c<=b){
            heading="World chronicle";
            sections=new String[]{source};
        }else{
            heading=source.substring(0,source.indexOf('\n'));
            sections=new String[]{source.substring(c+8).trim().replace("\n","\n\n"),
                source.substring(b+13,c).trim(),
                source.substring(a+12,b).trim()+"\n\n"+source.substring(source.indexOf('\n')+1,a).trim()};
        }
        text=new TextView(owner);
        text.setTextColor(0xffefe4ce);
        text.setTextSize(16);
        text.setLineSpacing(0,1.16f);
        text.setTextIsSelectable(true);
        text.setTypeface(Typeface.SERIF);
        text.setPadding(dp(20),dp(16),dp(20),dp(24));
        scroll=new ScrollView(owner);
        scroll.addView(text);
    }

    private int dp(int value){return Math.round(owner.getResources().getDisplayMetrics().density*value);}
    private void select(int i){
        for(int t=0;t<sections.length;t++){
            tabs[t].setSelected(t==i);
            tabs[t].setTextColor(t==i?0xff142324:0xffaadec7);
            tabs[t].setBackgroundColor(t==i?0xffaadec7:0xff1b3034);
        }
        text.setText(sections[i]);
        families.setVisibility(i==2?android.view.View.VISIBLE:android.view.View.GONE);
        trade.setVisibility(i==1?android.view.View.VISIBLE:android.view.View.GONE);
        scroll.scrollTo(0,0);
    }

    void show(Runnable directory,Runnable receipts,Runnable explore,Runnable exchanges){
        LinearLayout page=new LinearLayout(owner),bar=new LinearLayout(owner);
        page.setOrientation(LinearLayout.VERTICAL);
        page.setBackgroundColor(0xff101d22);
        TextView title=new TextView(owner);
        title.setText(heading);
        title.setTypeface(Typeface.SERIF,Typeface.BOLD);
        title.setTextColor(0xffefcb89);
        title.setTextSize(22);
        title.setPadding(dp(18),dp(16),dp(12),dp(16));
        page.addView(title);
        String[] labels={"Annals","Towns","People"};
        for(int n=0;n<sections.length;n++){
            final int i=n;
            Button button=new Button(owner);
            tabs[n]=button;
            button.setText(labels[n]);
            button.setTextSize(14);
            button.setGravity(Gravity.CENTER);
            button.setAllCaps(false);
            button.setMinimumWidth(0);
            button.setPadding(0,0,0,0);
            button.setOnClickListener(v->select(i));
            bar.addView(button,new LinearLayout.LayoutParams(0,dp(48),1));
        }
        if(sections.length>1)page.addView(bar);
        page.addView(scroll,new LinearLayout.LayoutParams(-1,0,1));
        families.setAllCaps(false);
        families.setText("Explore families");
        families.setMinimumHeight(dp(48));
        page.addView(families);
        trade.setText("Trade Winds");
        trade.setAllCaps(false);
        trade.setMinimumHeight(dp(48));
        page.addView(trade);
        select(0);
        AlertDialog dialog=new AlertDialog.Builder(owner).setView(page)
            .setPositiveButton("Done",null).setNeutralButton("Find",(d,i)->directory.run())
            .setNegativeButton("Log",(d,i)->receipts.run()).create();
        families.setOnClickListener(v->{dialog.dismiss();explore.run();});
        trade.setOnClickListener(v->{dialog.dismiss();exchanges.run();});
        dialog.show();
        dialog.getWindow().setLayout(Math.min(dp(560),Math.round(owner.getWindow().getDecorView().getWidth()*0.96f)),
            Math.round(owner.getWindow().getDecorView().getHeight()*0.85f));
    }
}
