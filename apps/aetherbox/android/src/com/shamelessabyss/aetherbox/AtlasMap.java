// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import android.animation.ValueAnimator;
import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.RectF;
import android.os.SystemClock;
import android.view.GestureDetector;
import android.view.MotionEvent;
import android.view.ScaleGestureDetector;
import android.view.View;

/** A read-only chart. All geography, including shoreline foam, comes from WFA1. */
final class AtlasMap extends View {
    interface Listener {void visit(ForgeChart.Site site);}
    private final Listener listener;
    private final Paint ink=new Paint();
    private final Path path=new Path();
    private final RectF shore=new RectF(),sky=new RectF();
    private final GestureDetector gesture;
    private final ScaleGestureDetector scale;
    private float dp;
    private ForgeChart chart;
    private Bitmap island;
    private boolean contrast;
    private float zoom=1,x=.5f,y=.5f;
    private static final int GOLD=0xffddb574,IVORY=0xffffedc1,NIGHT=0xff061d2d;
    private static final int[] CLOUD={2,0,4,2, 1,1,7,3, 5,0,6,2, 0,2,9,3, 2,3,7,4};

    AtlasMap(Context context,Listener listener){
        super(context);
        this.listener=listener;
        // Recent Android versions enable bilinear sampling by default. Keep
        // the actual one-pixel chart cells legible at every magnification.
        ink.setFilterBitmap(false);
        dp=getResources().getDisplayMetrics().density;
        setClickable(true);
        setFocusable(true);
        setContentDescription("Worldforge atlas");
        scale=new ScaleGestureDetector(context,new ScaleGestureDetector.SimpleOnScaleGestureListener(){
            @Override public boolean onScale(ScaleGestureDetector g){
                magnify(g.getScaleFactor(),g.getFocusX(),g.getFocusY());return true;
            }
        });
        gesture=new GestureDetector(context,new GestureDetector.SimpleOnGestureListener(){
            @Override public boolean onDown(MotionEvent e){return true;}
            @Override public boolean onScroll(MotionEvent down,MotionEvent e,float dx,float dy){
                if(!scale.isInProgress()&&span()>0){
                    x+=dx/span();y+=dy/span();invalidate();
                }
                return true;
            }
            @Override public boolean onDoubleTap(MotionEvent e){
                if(zoom>=2)fit();else magnify(2.5f,e.getX(),e.getY());
                return true;
            }
            @Override public boolean onSingleTapConfirmed(MotionEvent e){
                if(chart==null)return false;
                float d=dp*25;
                ForgeChart.Site hit=null;
                for(ForgeChart.Site s:chart.sites){
                    float dx=e.getX()-atX(s),dy=e.getY()-atY(s)+dp*7;
                    float r=(float)Math.hypot(dx,dy);
                    if(r<d){d=r;hit=s;}
                }
                if(hit!=null)listener.visit(hit);else performClick();
                return true;
            }
        });
        gesture.setIsLongpressEnabled(false);
    }

    @Override public boolean performClick(){super.performClick();fit();return true;}
    @Override public boolean onTouchEvent(MotionEvent event){
        scale.onTouchEvent(event);gesture.onTouchEvent(event);return true;
    }
    @Override protected void onConfigurationChanged(android.content.res.Configuration config){
        super.onConfigurationChanged(config);
        dp=getResources().getDisplayMetrics().density;
        invalidate();
    }
    void display(ForgeChart next,boolean highContrast){
        if(chart!=next){
            chart=next;
            island=next==null?null:Bitmap.createBitmap(next.pixels,next.request.side,next.request.side,Bitmap.Config.ARGB_8888);
            fit();
        }
        contrast=highContrast;
        invalidate();
    }
    void fit(){zoom=1;x=y=.5f;invalidate();}
    void focus(ForgeChart.Site s){
        if(chart==null)return;
        x=(s.x+.5f)/chart.request.side;y=(s.y+.5f)/chart.request.side;
        zoom=3;invalidate();
    }
    private float span(){return zoom*Math.max(1,Math.min(getWidth(),getHeight())-12*dp);}
    private float atX(ForgeChart.Site s){return shore.left+(s.x+.5f)*shore.width()/chart.request.side;}
    private float atY(ForgeChart.Site s){return shore.top+(s.y+.5f)*shore.height()/chart.request.side;}
    private void magnify(float by,float fx,float fy){
        float old=span();
        zoom=Math.max(1,Math.min(10,zoom*by));
        x+=(fx-getWidth()*.5f)*(1/old-1/span());
        y+=(fy-getHeight()*.5f)*(1/old-1/span());
        invalidate();
    }
    private static float bound(float point,float visible){
        float half=Math.min(.5f,visible*.5f);
        return Math.max(half,Math.min(1-half,point));
    }
    @Override protected void onDraw(Canvas c){
        float w=getWidth(),h=getHeight(),size=span();
        c.drawColor(NIGHT);
        ink.setStyle(Paint.Style.FILL);
        if(island!=null){
            x=bound(x,w/size);y=bound(y,h/size);
            float l=Math.round(w/2-size*x),t=Math.round(h/2-size*y);
            shore.set(l,t,l+size,t+size);
            // Extend the chart's own colors into a subdued ocean beyond the frame.
            ink.setAlpha(35);
            sky.set(0,0,w,h);
            c.drawBitmap(island,null,sky,ink);
            ink.setAlpha(255);
            c.drawColor(0x70102335);
            c.drawBitmap(island,null,shore,ink);
            ink.setStyle(Paint.Style.STROKE);ink.setStrokeWidth(dp);
            ink.setColor(contrast?IVORY:0xaeceae6a);
            c.drawRect(shore,ink);ink.setStyle(Paint.Style.FILL);
        }
        c.save();
        c.scale(dp,dp);
        int a=Math.round(w/dp),b=Math.round(h/dp);
        if(!contrast&&a>110&&b>110){
            boolean moving=ValueAnimator.areAnimatorsEnabled();
            float drift=moving?(float)Math.sin(SystemClock.uptimeMillis()/10400d)*14:0;
            ink.setColor(0x448ae3ec);
            for(int i=0;i<4;i++){
                float l=i%2==0?(-9+drift):(a-32-drift);
                float t=b*(i==0?.27f:i==1?.42f:i==2?.77f:.87f);
                for(int off=0;off<CLOUD.length;off+=4)c.drawRect(l+4*CLOUD[off],t+3*CLOUD[off+1],
                        l+4*CLOUD[off+2],t+3*CLOUD[off+3],ink);
            }
            if(moving&&isShown()&&hasWindowFocus())postInvalidateDelayed(100);
        }
        ink.setColor(contrast?IVORY:GOLD);
        for(int i=0;i<4;i++){
            c.save();c.translate(i%2==0?6:a-6,i<2?6:b-6);
            c.scale(i%2==0?1:-1,i<2?1:-1);
            c.drawRect(0,0,20,1,ink);c.drawRect(0,0,1,20,ink);
            c.drawRect(2,2,5,5,ink);c.drawRect(6,3,11,4,ink);c.drawRect(3,6,4,11,ink);
            c.restore();
        }
        if(b>108&&a>100){
            c.save();c.translate(29,29);
            ink.setColor(0xb0092032);c.drawCircle(0,0,16,ink);
            for(int i=0;i<4;i++){
                path.rewind();path.moveTo(0,i==0?-18:-13);path.lineTo(4,0);path.lineTo(-4,0);path.close();
                ink.setColor(i==0?IVORY:GOLD);c.drawPath(path,ink);
                path.rewind();path.moveTo(0,i==0?-18:-13);path.lineTo(4,0);path.lineTo(0,0);path.close();
                ink.setColor(0xff957041);c.drawPath(path,ink);c.rotate(90);
            }
            c.restore();
        }
        c.restore();
        if(chart!=null)for(ForgeChart.Site s:chart.sites){
            c.save();c.translate(atX(s),atY(s));c.scale(dp,dp);
            if(atX(s)>w-21*dp)c.scale(-1,1);
            if(atY(s)<26*dp)c.scale(1,-1);
            ink.setColor(NIGHT);c.drawRect(-2,-21,2,2,ink);c.drawRect(-3,-2,3,1,ink);
            c.drawRect(0,-20,15,-9,ink);
            ink.setColor(IVORY);c.drawRect(-1,-21,1,1,ink);c.drawRect(0,-19,14,-10,ink);
            ink.setColor(s.color|0xff000000);c.drawRect(1,-18,13,-11,ink);
            ink.setColor(NIGHT);c.drawRect(4,-16,10,-13,ink);c.drawRect(6,-18,8,-11,ink);
            ink.setColor(IVORY);c.drawRect(6,-16,8,-13,ink);
            c.restore();
        }
    }
    @Override public void onWindowFocusChanged(boolean on){super.onWindowFocusChanged(on);if(on)invalidate();}
}
