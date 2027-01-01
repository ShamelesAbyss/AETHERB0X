// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import android.app.Activity;
import android.app.Dialog;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Typeface;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.Window;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import java.util.Arrays;
import java.util.List;

/** The player can sever several contacts, compare isolation and restore
 * them in any order. All changes die with this view. */
final class TradeDialog {
    private static final int GOLD=0xffffd38d, MINT=0xffaadec7, INK=0xff11252b,
            CORAL=0xffff9985, PAPER=0xffefe4ce;
    private final Activity owner;
    private final TradeBook book;
    private int index;
    private TextView link, receipt, forecast, groups;
    private Button change,reset;
    private Chart chart;

    TradeDialog(Activity owner,TradeBook book){this.owner=owner;this.book=book;}
    private int dp(int n){return Math.round(n*owner.getResources().getDisplayMetrics().density);}
    private TextView label(LinearLayout p,int size,int color,String text){
        TextView line=new TextView(owner);
        line.setTextSize(size);line.setTextColor(color);line.setText(text);
        line.setGravity(Gravity.CENTER);
        line.setPadding(dp(12),dp(5),dp(12),dp(5));
        p.addView(line,new LinearLayout.LayoutParams(-1,-2));
        return line;
    }
    private Button control(LinearLayout p,String caption,Runnable click){
        Button b=new Button(owner);
        b.setText(caption);b.setAllCaps(false);b.setTextSize(15);
        b.setTextColor(MINT);b.setBackgroundColor(0xff20393d);
        b.setPadding(dp(3),0,dp(3),0);
        b.setMinimumHeight(dp(48));b.setMinimumWidth(0);
        p.addView(b,new LinearLayout.LayoutParams(0,-2,1));
        b.setOnClickListener(v->click.run());
        return b;
    }
    private void select(int delta){
        int n=book.links.length;
        index=(index+delta+n)%n;
        TradeBook.Link l=book.links[index];
        boolean cut=book.removed[index];
        change.setText(cut?"Restore":"Test loss");
        change.setBackgroundColor(cut?MINT:GOLD);
        change.setTextColor(INK);
        link.setText((index+1)+" / "+n+"   ·   "+book.town(l.a)+"  ↔  "+book.town(l.b));
        receipt.setText(l.count+(l.count==1?" delivery":" deliveries")+"   ·   Last at tick "+l.tick+
                "\n"+book.town(l.from)+" → "+book.town(l.to)+"\n"+l.goods);
        book.removed[index]=true;
        int[] other=book.route(l.a,l.b);
        book.removed[index]=cut;
        forecast.setTextColor(other.length==0?CORAL:MINT);
        forecast.setText(other.length==0?(cut?"Contact lost between these towns.":"Losing this link would divide a group."):
                "Other contacts   ·   "+book.describe(other," → "));
        int lost=0;
        for(boolean removed:book.removed)if(removed)lost++;
        List<int[]> clusters=book.groups(0);
        StringBuilder state=new StringBuilder();
        if(lost==0){
            state.append("Recorded contacts");
            if(book.hubs.length>0)state.append("\nPivotal towns   ·   ").append(book.describe(book.hubs,", "));
        }else state.append("What if ").append(lost).append(lost==1?" link vanished?":" links vanished?");
        state.append("\n").append(clusters.size()).append(clusters.size()==1?" group":" groups");
        for(int[] g:clusters)state.append("\n").append(book.describe(g," · "));
        groups.setText(state);
        reset.setEnabled(lost>0);reset.setAlpha(lost>0?1f:0.5f);
        chart.invalidate();
    }
    void open(){
        Dialog dialog=new Dialog(owner);
        dialog.requestWindowFeature(Window.FEATURE_NO_TITLE);
        ScrollView scroll=new ScrollView(owner);
        LinearLayout p=new LinearLayout(owner);
        p.setOrientation(LinearLayout.VERTICAL);
        p.setBackgroundColor(INK);
        scroll.addView(p);
        label(p,21,GOLD,"Trade Winds").setTypeface(Typeface.SERIF,Typeface.BOLD);
        label(p,14,MINT,"Tick "+book.through+"   ·   "+book.total+" deliveries   ·   "+book.towns.length+" towns");
        if(book.towns.length>0){
            chart=new Chart();
            p.addView(chart,new LinearLayout.LayoutParams(-1,dp(book.towns.length>6?240:172)));
        }
        if(book.links.length>0){
            link=label(p,17,GOLD,"");link.setTypeface(Typeface.DEFAULT_BOLD);
            receipt=label(p,15,PAPER,"");
            LinearLayout nav=new LinearLayout(owner);
            if(book.links.length>1)control(nav,"Previous",()->select(-1));
            change=control(nav,"Test loss",()->{book.removed[index]=!book.removed[index];select(0);});
            if(book.links.length>1)control(nav,"Next",()->select(1));
            p.addView(nav);
            forecast=label(p,15,MINT,"");
            groups=label(p,15,PAPER,"");
        }else label(p,16,PAPER,book.towns.length==0?"No populated towns.":
                "No deliveries between these towns yet. A dispatched caravan counts when the goods arrive.");
        StringBuilder key=new StringBuilder();
        for(int id:book.towns){
            if(key.length()!=0)key.append("     ");
            key.append(id).append("\u00a0").append(book.town(id).replace(' ','\u00a0'));
        }
        if(key.length()!=0)label(p,14,MINT,key.toString());
        String note="Only retained deliveries count. Other contacts may no longer be passable. Testing a loss leaves the world unchanged.";
        if(book.former!=0)note+="\nExcluded deliveries involving empty towns · "+book.former;
        label(p,14,0xffb2c0c0,note);
        LinearLayout bottom=new LinearLayout(owner);
        if(book.links.length>0){
            reset=control(bottom,"Reset links",()->{Arrays.fill(book.removed,false);select(0);});
            select(0);
        }
        control(bottom,"Done",dialog::dismiss);
        p.addView(bottom);
        dialog.setContentView(scroll);
        dialog.show();
        int width=owner.getWindow().getDecorView().getWidth();
        dialog.getWindow().setLayout(Math.min(dp(540),Math.round(width*0.96f)),
                ViewGroup.LayoutParams.WRAP_CONTENT);
    }

    /** Stable positions by town number. A severed link is a dotted gap.
     * The travelling bead follows the direction of the latest receipt. */
    private final class Chart extends View {
        private final Paint paint=new Paint(Paint.ANTI_ALIAS_FLAG);
        private final float[] x=new float[13],y=new float[13];
        Chart(){super(owner);setBackgroundColor(0xff0d1b29);}
        private void node(Canvas c,int id,int color){
            float r=dp(book.towns.length>6?14:18);
            paint.setColor(color);
            c.drawCircle(x[id],y[id],r,paint);
            paint.setColor(INK);
            c.drawCircle(x[id],y[id],r-dp(2),paint);
            paint.setColor(color);
            paint.setTypeface(Typeface.DEFAULT_BOLD);
            paint.setTextSize(dp(14));paint.setTextAlign(Paint.Align.CENTER);
            c.drawText(Integer.toString(id),x[id],y[id]-(paint.ascent()+paint.descent())/2,paint);
        }
        private void edge(Canvas c,int i){
            TradeBook.Link l=book.links[i];
            int a=l.from,b=l.to;
            float u=x[a],v=y[a],dx=x[b]-u,dy=y[b]-v;
            paint.setStrokeWidth(dp(i==index?3:2));
            if(book.removed[i]){
                paint.setColor(i==index?CORAL:0xff985d58);
                for(int j=0;j<=20;j+=2)c.drawCircle(u+dx*j/20,v+dy*j/20,dp(1),paint);
                if(i==index){
                    float cx=u+dx/2,cy=v+dy/2,w=dp(4);
                    c.drawLine(cx-w,cy-w,cx+w,cy+w,paint);c.drawLine(cx-w,cy+w,cx+w,cy-w,paint);
                }
            }else{
                paint.setColor(i==index?0xffb07d43:0xff497579);
                c.drawLine(u,v,x[b],y[b],paint);
                if(i==index){
                    float phase=(android.os.SystemClock.uptimeMillis()%2400)/2400f;
                    paint.setColor(GOLD);
                    c.drawCircle(u+phase*dx,v+phase*dy,dp(4),paint);
                    postInvalidateDelayed(65);
                }
            }
        }
        @Override protected void onDraw(Canvas c){
            if(getWidth()==0||getHeight()==0)return;
            int n=book.towns.length;
            float w=getWidth()/2f,h=getHeight()/2f;
            paint.setColor(0xff253e4a);
            for(int i=0;i<48;i++)c.drawCircle(i*71%getWidth(),(i*37+3)%getHeight(),dp(1),paint);
            for(int i=0;i<n;i++){
                int t=book.towns[i];
                double theta=2*Math.PI*i/n;
                x[t]=n==2?w+(i==0?-0.52f:0.52f)*w:w+(w-dp(32))*(float)Math.sin(theta);
                y[t]=n<3?h:h-(h-dp(26))*(float)Math.cos(theta)+(n==3?dp(12):0);
            }
            for(int i=0;i<book.links.length;i++)if(i!=index)edge(c,i);
            TradeBook.Link chosen=book.links.length==0?null:book.links[index];
            if(chosen!=null)edge(c,index);
            for(int t:book.towns)node(c,t,chosen!=null&&(t==chosen.a||t==chosen.b)?
                    (book.removed[index]?CORAL:GOLD):MINT);
        }
    }
}
