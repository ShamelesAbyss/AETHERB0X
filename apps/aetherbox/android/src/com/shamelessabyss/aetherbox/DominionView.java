// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import android.app.AlertDialog;
import android.content.Context;
import android.content.SharedPreferences;
import android.graphics.*;
import android.view.*;
import android.widget.*;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.concurrent.atomic.AtomicBoolean;
import com.shamelessabyss.aetherbox.DominionChart.Town;
import com.shamelessabyss.aetherbox.DominionChart.Column;
import com.shamelessabyss.aetherbox.DominionChart.Route;

/** Screen-space cartography over the actual Vulkan surface. No simulation commands. */
final class DominionView extends View {
    interface Visit {void city(int key,String title,long revision);}
    private static final int NATURAL=0,AUTO=1,KINGDOMS=2,CITIES=3,SPECIES=4,
        CULTURE=5,DIPLOMACY=6,MILITARY=7,PEOPLE=8,STORES=9,TRADE=10,BIOMES=11,MIRE=12,RELIGIONS=13,ECOLOGY=14;
    // Layer numbers are persisted. Keep the terrain lens near the top on small screens.
    private static final int[] MENU={NATURAL,AUTO,KINGDOMS,BIOMES,ECOLOGY,MIRE,CITIES,SPECIES,CULTURE,RELIGIONS,
        DIPLOMACY,MILITARY,PEOPLE,STORES,TRADE};
    private static final String[] MODES={"Natural world","Automatic","Kingdoms","Cities","Species",
        "Cultures","Diplomacy","Military","Population","Food stores","Trade routes","Biomes","Supernatural corruption","Religions","Ecology"};
    private static final String[] KEY={"","Zoom out for borders","♛ Capital    ◆ Dispute    ↑ Gain    ↓ Loss","Thin lines · provinces",
        "Founding peoples","Local traditions","Choose a flag to compare","Standards · troops    Lines · targets",
        "Darker gold · larger towns","Amber · hunger    Mint · food","Cargo in transit",
        "Live terrain · open Legend to isolate a biome", "Aethermire · follow active spills","Local prayer circles · this session",
        "Wildlife · amber means low energy"};
    private static final int[] TIES={0xffa5adbb,0xff48cf81,0xfff25350,0xff50acff,0xffffd554,0xffff9040,0xffb391ff,0xfffcfaf0};
    private static final int[] SAFE={0xff57bdee,0xffed9729,0xff009e73,0xffe18dc1,0xfff4dc50,0xff8679ee,0xffff6245,0xff46e6cf};
    private static final int[] KIN={0xffefb753,0xff49d69f,0xff9dbbff,0xffff7356,0xffce87f2,0xff1ed6c7,0xff9fabb5};
    private static final int INK=0xf215222a, PAPER=0xfffff3d8, GOLD=0xfff4bf61;
    private static final String[] OPT={"Names","Borders","Population","Rulers","Armies","Diplomatic ties",
        "High contrast","Colorblind palette","March destinations"};
    private static final int NAMES=1,EDGES=2,POP=4,KINGS=8,ARMIES=16,TREATIES=32,CONTRAST=64,SAFE_COLORS=128,DEST=256;
    private final SharedPreferences prefs;
    private final Runnable redraw;
    private final Visit visit;
    private final float d;
    private final Paint paint=new Paint(Paint.ANTI_ALIAS_FLAG),tiles=new Paint();
    private final boolean politicalFilter=tiles.isFilterBitmap();
    private final RectF world=new RectF(),scratch=new RectF(),dock=new RectF();
    private final Path shield=new Path();
    private final HashMap<Integer,Path> lines=new HashMap<>();
    private final Path provinces=new Path(), disputed=new Path(), occupied=new Path();
    private final List<Tag> tags=new ArrayList<>();
    private final List<Town> order=new ArrayList<>();
    private Bitmap fill;
    private DominionChart map;
    private SurfaceChart terrain;
    private int surfaceOpacity,focus=-1;
    // Transient choices belong to this world and this map only.
    private int wildlifeKind=-1;
    private boolean lowOnly;
    private volatile int mode;
    private int options,opacity;
    private long revision=-1;
    private float left,top,dx,dy;
    private float dockLeft,dockTop,dockRight,dockBottom;
    private Tag pressed;
    private float downX,downY;
    volatile int seat;
    final AtomicBoolean refresh=new AtomicBoolean(true);

    DominionView(Context context,Runnable redraw,Visit visit){
        super(context);
        this.redraw=redraw;this.visit=visit;
        d=getResources().getDisplayMetrics().density;
        prefs=context.getSharedPreferences("dominion.display",Context.MODE_PRIVATE);
        mode=prefs.getInt("layer",AUTO);
        if(mode<0||mode>=MODES.length)mode=AUTO;
        options=prefs.getInt("options",NAMES|EDGES|POP|ARMIES|TREATIES|DEST);
        setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_YES);
        describeLayer();
        opacity=prefs.getInt("opacity",33);
        surfaceOpacity=prefs.getInt("surfaceOpacity",72);
        paint.setTypeface(Typeface.create("sans-serif-medium",Typeface.NORMAL));
        setWillNotDraw(false);
    }
    boolean enabled(){return mode!=NATURAL;}
    boolean surfaceLayer(){return mode==BIOMES||mode==MIRE||mode==ECOLOGY;}
    private SurfaceChart.Band[] bands(){return mode==ECOLOGY?SurfaceChart.HABITAT:mode==MIRE?SurfaceChart.MIRE:SurfaceChart.BIOMES;}
    int exportKind(){return mode==ECOLOGY?21:mode==RELIGIONS?20:mode==MIRE?19:mode==BIOMES?18:16;}
    private void describeLayer(){
        setContentDescription(MODES[mode]+" map. "+(surfaceLayer()
            ?"Use Legend to explore this layer.":"Choose Map for display modes and a list of courts."));
    }
    private boolean has(int bit){return (options&bit)!=0;}
    private int px(float n){return (int)(n*d+0.5f);}
    private int ink(Town t){return has(SAFE_COLORS)?SAFE[(t.capital-1)%SAFE.length]:t.color;}
    boolean hasLegend(){return surfaceLayer()||mode==RELIGIONS;}
    private int hue(Town t){
        if(mode==RELIGIONS){
            if(t.circle==null)return 0xff657783;
            switch(t.circle.domain){
            case "Harvest":return has(SAFE_COLORS)?SAFE[2]:0xff8ac867;
            case "Embers":return has(SAFE_COLORS)?SAFE[1]:0xffff7550;
            case "Tides":return has(SAFE_COLORS)?SAFE[0]:0xff52d9ec;
            default:return has(SAFE_COLORS)?SAFE[3]:0xffc89afa;
            }
        }
        if(mode==SPECIES){
            String species=t.species();
            for(int i=0;i<DominionChart.KIN.length;i++)if(species.equals(DominionChart.KIN[i]))return has(SAFE_COLORS)?SAFE[i]:KIN[i];
            return KIN[KIN.length-1];
        }
        if(mode==CULTURE)return SAFE[t.culture%SAFE.length];
        if(mode==DIPLOMACY&&seat>0)return has(SAFE_COLORS)?SAFE[t.tie]:TIES[t.tie];
        if(mode==STORES)return t.hungry>0||t.food==0?0xffff843d:0xff48e6b7;
        if(mode==PEOPLE)return Color.rgb(248,215-Math.min(150,t.people*2),110-Math.min(95,t.people));
        if(mode==CITIES)return SAFE[(t.id-1)%SAFE.length];
        return ink(t);
    }
    private void clearSurvey(){
        wildlifeKind=-1;lowOnly=false;
        map=null;terrain=null;fill=null;order.clear();tags.clear();pressed=null;
    }
    void accept(long epoch,byte[] lens,byte[] packet){
        ByteBuffer b=ByteBuffer.wrap(lens).order(ByteOrder.LITTLE_ENDIAN);
        left=b.getFloat();top=b.getFloat();dx=b.getFloat();dy=b.getFloat();
        b.getLong();int side=b.getInt();
        dockLeft=b.getFloat();dockTop=b.getFloat();dockRight=b.getFloat();dockBottom=b.getFloat();
        if(epoch!=revision){
            clearSurvey();seat=0;revision=epoch;focus=-1;
        }
        if(surfaceLayer()){
            if(packet!=null){
                try{
                    terrain=new SurfaceChart(packet,exportKind(),terrain);
                    if(terrain.side!=side)throw new IllegalArgumentException("Mismatched surface");
                    rebuild();
                }catch(IllegalArgumentException ex){clearSurvey();refresh.set(true);}
            }else if(terrain!=null&&terrain.side!=side){clearSurvey();refresh.set(true);}
        }else if(packet!=null){
            try {
                DominionChart next=new DominionChart(packet,mode==RELIGIONS);
                next.compareBorders(map);
                map=next;seat=next.seat;
                order.clear();order.addAll(map.cities.values());
                Collections.sort(order,(a,c)->{
                    if(a.court()!=c.court())return a.court()?-1:1;
                    return Integer.compare(c.court()?c.subjects:c.people,a.court()?a.subjects:a.people);
                });
                rebuild();
            } catch(IllegalArgumentException|java.nio.BufferUnderflowException ex){
                clearSurvey();refresh.set(true);
            }
        }
        if(map!=null&&map.side!=side){clearSurvey();refresh.set(true);}
        invalidate();
    }
    private int neighbor(int f){
        Town t=map.owner(f);
        return t==null?0:t.capital;
    }
    private void edge(Town t,int f,int other,int x,int y,int vx,int vy){
        if((f&DominionChart.ID)==(other&DominionChart.ID))return;
        int next=neighbor(other);
        boolean internal=next==t.capital;
        // Two independent nations share an edge. Give each a narrow ribbon.
        if(internal&&(vx<0||vy<0))return;
        Path path=internal?provinces:lines.computeIfAbsent(t.capital,k->new Path());
        float inset=!internal&&next!=0?0.09f:0;
        float x0=x+Math.max(0,vx)+vx*-inset;
        float y0=y+Math.max(0,vy)+vy*-inset;
        path.moveTo(x0,y0);path.lineTo(x0+(vx==0?1:0),y0+(vy==0?1:0));
    }
    private void rebuild(){
        if(surfaceLayer()){
            if(terrain==null)return;
            int n=terrain.side;
            if(fill==null||fill.getWidth()!=n)fill=Bitmap.createBitmap(n,n,Bitmap.Config.ARGB_8888);
            int[] colors=new int[terrain.cells.length];
            boolean safe=has(SAFE_COLORS);
            for(int i=0;i<colors.length;i++){
                int code=terrain.cells[i];
                colors[i]=focus<0||code==focus?bands()[code].ink(safe):0xff102032;
            }
            fill.setPixels(colors,0,n,0,0,n,n);
            return;
        }
        if(map==null)return;
        lines.clear();provinces.rewind();disputed.rewind();occupied.rewind();
        int n=map.side;
        if(fill==null||fill.getWidth()!=n)fill=Bitmap.createBitmap(n,n,Bitmap.Config.ARGB_8888);
        int[] colors=new int[n*n];
        for(int i=0;i<colors.length;i++){
            int f=map.tiles[i];
            if((f&DominionChart.ID)==0)continue;
            Town t=map.owner(f);if(t==null)continue;
            int x=i%n,y=i/n;
            int alpha=(f&DominionChart.MARITIME)!=0?116:255;
            if(mode==RELIGIONS){
                if(t.circle==null)continue;
                colors[i]=(hue(t)&0x00ffffff)|(alpha<<24);
                continue;
            }
            if(seat>0&&seat!=t.capital&&mode!=DIPLOMACY)alpha=alpha*2/3;
            colors[i]=(hue(t)&0x00ffffff)|(alpha<<24);
            if((f&DominionChart.DISPUTED)!=0){
                disputed.moveTo(x,y+1);disputed.lineTo(x+1,y);
            }else if((f&DominionChart.OCCUPIED)!=0){
                occupied.moveTo(x,y);occupied.lineTo(x+1,y+1);
            }
            edge(t,f,x>0?map.tiles[i-1]:0,x,y,-1,0);
            edge(t,f,x+1<n?map.tiles[i+1]:0,x,y,1,0);
            edge(t,f,y>0?map.tiles[i-n]:0,x,y,0,-1);
            edge(t,f,y+1<n?map.tiles[i+n]:0,x,y,0,1);
        }
        fill.setPixels(colors,0,n,0,0,n,n);
    }

    private void stroke(Canvas c,Path p,int color,float w,int alpha){
        paint.setColor(color);paint.setAlpha(alpha);paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeJoin(Paint.Join.ROUND);paint.setStrokeWidth(w);
        c.drawPath(p,paint);
    }
    private float sx(float x){return (left+dx*x)*getWidth();}
    private float sy(float y){return (top+dy*y)*getHeight();}
    private void flag(Canvas c,float x,float y,Town t,float r){
        paint.setStyle(Paint.Style.FILL);
        shield.rewind();
        shield.moveTo(x-r,y-r);shield.lineTo(x+r,y-r);
        shield.lineTo(x+r*.86f,y+r*.38f);shield.lineTo(x,y+r*1.1f);
        shield.lineTo(x-r*.86f,y+r*.38f);shield.close();
        paint.setColor(ink(t));c.drawPath(shield,paint);
        c.save();c.clipPath(shield);paint.setColor(t.accent);
        if((t.pattern&1)==0)c.drawRect(x-r,y-r,x-r*.26f,y+r,paint);
        else c.drawRect(x-r,y-r*.55f,x+r,y,paint);
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth(Math.max(d,r*.23f));paint.setColor(0xff08111c);
        int arms=3+(t.emblem&3);
        for(int i=0;i<arms;i++){
            double a=(i+((t.emblem>>2)*.25))*Math.PI*2/arms;
            c.drawLine(x,y,x+r*.74f*(float)Math.cos(a),y+r*.74f*(float)Math.sin(a),paint);
        }
        c.restore();stroke(c,shield,PAPER,d*.8f,255);paint.setStyle(Paint.Style.FILL);
    }
    private static final class Tag {
        final RectF rect;final Town t;final Column army;
        Tag(RectF rect,Town t,Column army){this.rect=rect;this.t=t;this.army=army;}
    }
    private boolean tag(Canvas c,Town t,Column army,String label,float x,float y,boolean capital){
        if(x<0||x>=getWidth()||y<0||y>=getHeight())return false;
        paint.setStyle(Paint.Style.FILL);
        paint.setTextSize((capital?11.5f:10.5f)*d);
        float width=paint.measureText(label)+32*d,height=(capital?25:22)*d;
        if(width>getWidth()-6*d)return false;
        float l=Math.min(Math.max(3*d,x-width*.5f),getWidth()-width-3*d);
        for(int step=0;step<4;step++){
            float top=y+(step%2==0?-height-6*d:6*d)+(step==2?-height-4*d:step==3?height+4*d:0);
            if(top<3*d||top+height>getHeight()-Math.min(42*d,getHeight()*.18f))continue;
            scratch.set(l-2*d,top-2*d,l+width+2*d,top+height+2*d);
            // A label must never intercept a tap meant for the native tool rail.
            if(!dock.isEmpty()&&RectF.intersects(dock,scratch))continue;
            boolean clear=true;
            for(Tag prev:tags)if(RectF.intersects(prev.rect,scratch)){clear=false;break;}
            if(!clear)continue;
            RectF r=new RectF(l,top,l+width,top+height);
            tags.add(new Tag(r,t,army));
            int key=army!=null&&army.contact?0xffff7655:hue(t);
            paint.setColor(key);paint.setStrokeWidth(1.2f*d);
            c.drawLine(x,y,r.centerX(),r.centerY(),paint);
            c.drawCircle(x,y,2.6f*d,paint);
            paint.setColor(has(CONTRAST)?Color.BLACK:INK);c.drawRoundRect(r,7*d,7*d,paint);
            paint.setStyle(Paint.Style.STROKE);paint.setColor(t.capital==seat?PAPER:key);
            paint.setStrokeWidth(t.capital==seat?2*d:d);c.drawRoundRect(r,7*d,7*d,paint);
            flag(c,r.left+12*d,r.centerY(),t,7*d);
            paint.setColor(army!=null&&army.contact?0xffffa57d:capital?GOLD:PAPER);
            c.drawText(label,r.left+23*d,r.centerY()-(paint.descent()+paint.ascent())*.5f,paint);
            return true;
        }
        return false;
    }
    private void line(Canvas c,float ax,float ay,float bx,float by,int color,float w){
        paint.setColor(color);paint.setStrokeWidth(w*d);
        c.drawLine(sx(ax+.5f),sy(ay+.5f),sx(bx+.5f),sy(by+.5f),paint);
    }
    private void wildlife(Canvas c){
        SurfaceChart.Wildlife w=terrain.wildlife;
        if(w==null)return;
        float pitch=dx*getWidth(),radius=Math.min(5*d,Math.max(1.35f*d,pitch*.17f));
        c.save();c.clipRect(world);
        for(int i=0;i<w.at.length;i++){
            int at=w.at[i],n=terrain.side;
            if(!terrain.visible(i,focus,wildlifeKind,lowOnly))continue;
            float x=sx(at%n+.5f),y=sy(at/n+.5f);
            if(x< -2*radius||y< -2*radius||x>getWidth()+2*radius||y>getHeight()+2*radius)continue;
            // Same individual, previous sample. A hollow point never implies
            // which route it took between sightings.
            int prior=w.origin[i];
            if(prior!=at&&pitch>=7*d){
                paint.setStyle(Paint.Style.STROKE);paint.setStrokeWidth(1.25f*d);
                paint.setColor(0xcce2faff);
                c.drawCircle(sx(prior%n+.5f),sy(prior/n+.5f),radius,paint);
            }
            boolean hungry=w.energy[i]<SurfaceChart.Wildlife.LOW_ENERGY;
            paint.setStyle(Paint.Style.FILL);paint.setColor(0xff101a2b);
            c.drawCircle(x,y,radius+d,paint);
            paint.setColor(hungry?(has(SAFE_COLORS)?0xffffde30:0xffff992d):0xffe9fff9);
            c.drawCircle(x,y,radius,paint);
            if(hungry){
                paint.setStyle(Paint.Style.STROKE);paint.setStrokeWidth(d);
                c.drawCircle(x,y,radius+1.9f*d,paint);
            }
        }
        paint.setStyle(Paint.Style.FILL);c.restore();
    }
    private void drawMire(Canvas c){
        // Keep a single eroding tile visible at world zoom. The field
        // itself remains at tile resolution. Larger rings mean more charge.
        float pitch=dx*getWidth();
        c.save();c.clipRect(world);
        paint.setStyle(Paint.Style.STROKE);
        for(int at:terrain.active){
            int band=terrain.cells[at];
            if(focus>=0&&focus!=band)continue;
            float x=sx(at%terrain.side+.5f),y=sy(at/terrain.side+.5f);
            float radius=Math.max(d*(1.7f+band),pitch*(.16f+band*.05f));
            paint.setColor(0xff17142a);paint.setStrokeWidth(3*d);
            c.drawCircle(x,y,radius,paint);
            paint.setColor(has(CONTRAST)?PAPER:bands()[band].ink(has(SAFE_COLORS)));
            paint.setStrokeWidth(1.45f*d);
            c.drawCircle(x,y,radius,paint);
        }
        paint.setStyle(Paint.Style.FILL);c.restore();
    }
    @Override protected void onDraw(Canvas c){
        tags.clear();
        if(mode==NATURAL||fill==null||dx<=0||dy<=0)return;
        dock.set(dockLeft*getWidth(),dockTop*getHeight(),dockRight*getWidth(),dockBottom*getHeight());
        int checkpoint=c.save();
        try{
            if(!dock.isEmpty())c.clipOutRect(dock);
            drawOverlay(c);
        }finally{
            c.restoreToCount(checkpoint);
        }
    }
    private void drawOverlay(Canvas c){
        if(surfaceLayer()){
            if(terrain==null)return;
            world.set(sx(0),sy(0),sx(terrain.side),sy(terrain.side));
            // Sparse deposits and isolated biomes should end at tile boundaries.
            tiles.setFilterBitmap(politicalFilter&&mode==BIOMES&&focus<0&&!has(CONTRAST));
            tiles.setAlpha(has(CONTRAST)?255:surfaceOpacity*255/100);
            c.drawBitmap(fill,null,world,tiles);
            if(mode==MIRE&&(has(CONTRAST)||surfaceOpacity>0))drawMire(c);
            if(mode==ECOLOGY&&(has(CONTRAST)||surfaceOpacity>0))wildlife(c);
            return;
        }
        if(map==null)return;
        float pitch=dx*getWidth(),zoom=pitch/d;
        float fades=mode==AUTO?Math.min(1f,Math.max(0,(16-zoom)/8f)):1f;
        if(fades<=0||map.cities.isEmpty())return;
        world.set(sx(0),sy(0),sx(map.side),sy(map.side));
        c.save();c.clipRect(world);
        tiles.setFilterBitmap(politicalFilter);
        tiles.setAlpha((int)(opacity*2.55f*fades));
        c.drawBitmap(fill,null,world,tiles);
        c.save();c.translate(world.left,world.top);c.scale(pitch,dy*getHeight());
        float unit=d/pitch;
        if(has(EDGES)){
            int alpha=(int)(255*fades);
            stroke(c,provinces,0xffefeddd,.66f*unit,(int)(155*fades));
            for(Map.Entry<Integer,Path> e:lines.entrySet()){
                Town court=map.courts.get(e.getKey());
                if(court==null)continue;
                float width=seat==court.id?3:has(CONTRAST)?2.1f:1.55f;
                stroke(c,e.getValue(),0xff101822,(width+1.2f)*unit,(int)(212*fades));
                stroke(c,e.getValue(),seat==court.id?PAPER:hue(court),width*unit,alpha);
            }
        }
        stroke(c,occupied,0xffdbacff,Math.min(.26f,1.5f*unit),(int)(235*fades));
        stroke(c,disputed,has(CONTRAST)?0xffffffff:0xffffda72,Math.min(.32f,1.6f*unit),(int)(255*fades));
        c.restore();paint.setStyle(Paint.Style.FILL);
        if(mode==TRADE){
            for(Route route:map.routes){
                Town a=map.cities.get(route.from),b=map.cities.get(route.to);
                if(a==null||b==null)continue;
                int color=route.ship?0xff95ebff:0xffffd681;
                line(c,a.x,a.y,route.x,route.y,color,1);
                line(c,route.x,route.y,b.x,b.y,color,1);
                paint.setColor(INK);c.drawCircle(sx(route.x+.5f),sy(route.y+.5f),4*d,paint);
                paint.setColor(color);c.drawCircle(sx(route.x+.5f),sy(route.y+.5f),2.5f*d,paint);
            }
        }
        if(mode!=RELIGIONS&&(has(ARMIES)||mode==MILITARY)){
            for(Column a:map.troops){
                Town t=map.cities.get(a.origin);
                if(t==null)continue;
                if(has(DEST)){
                    line(c,a.x,a.y,a.goalX,a.goalY,0xc3111520,2.8f);
                    line(c,a.x,a.y,a.goalX,a.goalY,ink(t),1.4f);
                    paint.setStyle(Paint.Style.STROKE);
                    paint.setColor(a.returning()?0xff65e6bf:0xffffb05c);
                    c.drawCircle(sx(a.goalX+.5f),sy(a.goalY+.5f),5*d,paint);
                    paint.setStyle(Paint.Style.FILL);
                }
                float x=sx(a.x+.5f),y=sy(a.y+.5f);
                if(a.contact){
                    paint.setColor(0x80ee472b);c.drawCircle(x,y,13*d,paint);
                    paint.setStyle(Paint.Style.STROKE);paint.setStrokeWidth(1.6f*d);
                    paint.setColor(0xffffdf86);c.drawCircle(x,y,11*d,paint);
                    paint.setStyle(Paint.Style.FILL);
                }
                flag(c,x,y,t,5*d);
            }
        }
        for(Town t:order){
            if(mode==RELIGIONS){
                if(t.circle==null)continue;
                float x=sx(t.x+.5f),y=sy(t.y+.5f);
                paint.setColor(INK);c.drawCircle(x,y,6*d,paint);
                paint.setColor(hue(t));c.drawCircle(x,y,4.5f*d,paint);
                paint.setColor(PAPER);c.drawCircle(x,y,1.8f*d,paint);
                continue;
            }
            if(!t.court()&&zoom<3&&mode!=CITIES)continue;
            paint.setColor(0xff14202a);
            float x=sx(t.x+.5f),y=sy(t.y+.5f);
            c.drawCircle(x,y,(t.court()?3.6f:2.1f)*d,paint);
            paint.setColor(t.court()?GOLD:PAPER);c.drawCircle(x,y,(t.court()?2.5f:1.1f)*d,paint);
        }
        c.restore();
        int max=Math.min(44,Math.max(5,(int)(getWidth()/d*getHeight()/d/10500)));
        if(fades<.35f)return;
        if(mode!=RELIGIONS&&(has(ARMIES)||mode==MILITARY))for(Column a:map.troops){
            if(tags.size()>=max/2)break;
            Town t=map.cities.get(a.origin);
            if(t==null)continue;
            String shortName=(a.contact?"⚔ ":a.returning()?"↩ ":"⚑ ")+a.count;
            float x=sx(a.x+.5f),y=sy(a.y+.5f);
            if(mode!=MILITARY||!tag(c,t,a,shortName+" · "+t.name,x,y,false))
                tag(c,t,a,shortName,x,y,false);
        }
        // Base detail on the visible tile span even on a wide tablet.
        boolean close=Math.min(1f/dx,1f/dy)<32;
        if(has(NAMES))for(Town t:order){
            if(tags.size()>=max)break;
            if(mode==RELIGIONS){
                if(t.circle!=null){
                    String text=t.circle.deity+(has(POP)?" · "+t.circle.size():"");
                    tag(c,t,null,text,sx(t.x+.5f),sy(t.y+.5f),false);
                }
                continue;
            }
            if(!(mode==CITIES||close||t.court()||mode==STORES||mode==PEOPLE))continue;
            boolean realm=t.court()&&mode!=CITIES;
            String label=(t.court()?"♛ ":"")+t.name;
            if(mode==SPECIES)label+=" · "+t.species()+(has(POP)?" · "+t.people:"");
            else if((mode==AUTO||mode==KINGDOMS)&&realm&&map.courts.size()<=6&&getWidth()>=px(340))
                label+=" · "+t.species()+(has(POP)?" · "+t.subjects:"");
            else if(mode==CULTURE)label+=" · "+t.tradition;
            else if(mode==STORES)label+=" · "+t.food;
            else if(mode==DIPLOMACY&&has(TREATIES)&&seat>0)label+=" · "+DominionChart.TIES[t.tie];
            else if(has(POP))label+=" · "+(realm?t.subjects:t.people);
            if(has(KINGS)&&realm&&!t.ruler.isEmpty())label+=" · "+t.ruler;
            String signal=realm&&(mode==KINGDOMS||mode==AUTO)?t.frontier():"";
            if(realm&&mode==KINGDOMS&&has(EDGES)&&t.challenged>0)signal+=" ◆";
            if(t.hungry>0)signal+=" !";
            float x=sx(t.x+.5f),y=sy(t.y+.5f);
            if(!tag(c,t,null,label+signal,x,y,t.court())&&realm&&(mode==KINGDOMS||mode==AUTO)){
                // Keep the crown visible on narrow phones when the long form collides.
                String compact="♛ "+t.name+(has(POP)?" · "+t.subjects:"")+signal;
                if(!compact.equals(label+signal))tag(c,t,null,compact,x,y,true);
            }
        }
    }

    @Override public boolean onTouchEvent(MotionEvent event){
        float x=event.getX(),y=event.getY();
        switch(event.getActionMasked()){
        case MotionEvent.ACTION_DOWN:
            pressed=null;
            if(dock.contains(x,y))return false;
            for(Tag tag:tags)if(tag.rect.contains(x,y)){pressed=tag;break;}
            downX=x;downY=y;
            return pressed!=null;
        case MotionEvent.ACTION_POINTER_DOWN:
        case MotionEvent.ACTION_CANCEL:
            pressed=null;return true;
        case MotionEvent.ACTION_MOVE:
            if(Math.abs(x-downX)+Math.abs(y-downY)>14*d)pressed=null;
            return true;
        case MotionEvent.ACTION_UP:
            if(pressed!=null)performClick();
            pressed=null;return true;
        default:return true;
        }
    }
    @Override public boolean performClick(){
        super.performClick();
        if(pressed==null||map==null)return false;
        Town current=map.cities.get(pressed.t.id);
        if(current==null)return false;
        detail(current,pressed.army);return true;
    }
    private void change(int selected){
        if(selected!=mode&&(mode==RELIGIONS||selected==RELIGIONS||surfaceLayer()||selected==BIOMES||selected==MIRE||selected==ECOLOGY)){
            clearSurvey();focus=-1;
        }
        mode=selected;tags.clear();pressed=null;
        describeLayer();
        prefs.edit().putInt("layer",mode).putInt("options",options).putInt("opacity",opacity)
            .putInt("surfaceOpacity",surfaceOpacity).apply();
        refresh.set(true);rebuild();invalidate();redraw.run();
    }
    private TextView paragraph(String text,int color,int size){
        TextView label=new TextView(getContext());
        label.setTextSize(size);label.setTextColor(color);label.setText(text);
        label.setPadding(px(18),px(6),px(18),px(6));
        return label;
    }
    private LinearLayout panel(){
        LinearLayout p=new LinearLayout(getContext());
        p.setBackgroundColor(0xff12212b);p.setPadding(0,px(14),0,px(16));
        p.setOrientation(LinearLayout.VERTICAL);return p;
    }
    private ScrollView sheet(LinearLayout p){
        ScrollView wrap=new ScrollView(getContext());wrap.addView(p);return wrap;
    }
    private void detail(Town t,Column army){
        final long current=revision;
        Town king=map.realm(t);
        seat=t.capital;
        refresh.set(true);redraw.run();rebuild();invalidate();
        LinearLayout p=panel();
        String place=king==null?t.name:king.name;
        p.addView(paragraph(army!=null?"FIELD STANDARD":t.court()?"ROYAL SEAT":"PROVINCE OF "+place.toUpperCase(Locale.ROOT),GOLD,12));
        LinearLayout nameRow=new LinearLayout(getContext());
        nameRow.setGravity(Gravity.CENTER_VERTICAL);
        nameRow.setPadding(px(18),0,px(8),0);
        View crest=new View(getContext()){
            @Override protected void onDraw(Canvas c){flag(c,px(17),px(20),t,px(15));}
        };
        nameRow.addView(crest,px(34),px(42));
        nameRow.addView(paragraph(army!=null?t.name+" guard":t.court()?"Kingdom of "+t.name:t.name,PAPER,23));
        p.addView(nameRow);
        if(t.circle!=null){
            DominionChart.Circle f=t.circle;
            p.addView(paragraph(f.deity+" · "+f.domain+"\nSign of "+f.sign,hue(t),17));
            p.addView(paragraph("Led by "+f.speaker+" · "+f.size(),PAPER,15));
        }
        if(army!=null){
            Town target=map.cities.get(army.target);
            String rival=target==null?"":"\nOpposing town · "+target.name;
            p.addView(paragraph(army.state()+" · "+army.count+" in formation"+rival,GOLD,16));
            p.addView(paragraph(Column.CAUSE[army.cause]+"\nProvisions · "+army.food,PAPER,15));
        }
        if(king!=null){
            p.addView(paragraph(king.subjects+" people · "+king.towns+(king.towns==1?" settlement":" settlements")
                +(king.ruler.isEmpty()?"":"\nRuled by "+king.ruler),PAPER,16));
            String frontier="Realm · "+king.land+(king.land==1?" land tile":" land tiles");
            if(king.challenged>0)frontier+=" · "+king.challenged+" disputed";
            if(king.held>0)frontier+=" · "+king.held+" occupied";
            if(!king.recent().isEmpty())frontier+="\n"+king.recent();
            p.addView(paragraph(frontier,GOLD,14));
        }
        p.addView(paragraph(t.name+" · "+t.tradition,0xff99dcc8,15));
        p.addView(paragraph(t.people+" residents · "+t.homes+(t.homes==1?" home":" homes")+"\n"+t.food+" food in store"
            +(t.hungry>0?" · Hunger":"")+"\n"+t.area+" land tiles"
            +(t.disputed>0?" · "+t.disputed+" disputed":"")+(t.occupied>0?" · Occupied":""),PAPER,15));
        StringBuilder peoples=new StringBuilder();
        for(int i=0;i<t.census.length;i++)if(t.census[i]>0){
            if(peoples.length()>0)peoples.append("   ·   ");
            peoples.append(DominionChart.KIN[i]).append("  ").append(t.census[i]);
        }
        if(peoples.length()>0)p.addView(paragraph(peoples.toString(),PAPER,14));
        if(king!=null)p.addView(paragraph(king.forces>0?king.forces+" on campaign":"No deployed formations",GOLD,14));
        StringBuilder wars=new StringBuilder();
        for(Column a:map.troops){
            Town home=map.cities.get(a.origin),target=map.cities.get(a.target);
            if(target!=null&&home!=null&&(target.capital==t.capital||home.capital==t.capital))
                wars.append(home.name).append(a.returning()?" ← ":" → ").append(target.name)
                    .append(" · ").append(a.count).append(" · ").append(a.state()).append("\n");
            if(wars.length()>250)break;
        }
        if(wars.length()>0)p.addView(paragraph(wars.toString().trim(),0xffffae92,14));
        new AlertDialog.Builder(getContext()).setView(sheet(p)).setNegativeButton("Close",null)
            .setPositiveButton("Visit",(dialog,i)->visit.city(t.id,t.name,current))
            .setNeutralButton("Diplomacy",(dialog,i)->{if(revision==current)change(DIPLOMACY);}).show();
    }
    void choose(){
        LinearLayout p=panel();
        p.addView(paragraph("MAP · "+MODES[mode].toUpperCase(Locale.ROOT),GOLD,14));
        p.addView(paragraph(mode==RELIGIONS?"Choose Circles to find a speaker. Untinted towns have no active gathering.":mode==MIRE?"Open Legend to find active spills. Larger rings mark stronger charge.":mode==ECOLOGY?"Open Legend to see wildlife counts, movement and energy.":surfaceLayer()?"Open Legend to see coverage or highlight one biome."
            :"Choose a flag to open its court. Stripes mark disputed or occupied land.",PAPER,14));
        if(mode==AUTO||mode==KINGDOMS)p.addView(paragraph(
            "Arrows show the last gain or loss of land across the whole kingdom. When land stays level, they track towns. Open a court for the numbers.",0xffbed1d6,13));
        final AlertDialog dialog=new AlertDialog.Builder(getContext()).setView(sheet(p))
            .setNegativeButton("Close",null).setNeutralButton("Display",(a,b)->settings()).create();
        if(map!=null&&enabled()&&!map.courts.isEmpty()){
            TextView all=paragraph("♛   Royal courts · "+map.courts.size(),GOLD,16);
            all.setGravity(Gravity.CENTER_VERTICAL);all.setMinHeight(px(48));
            all.setOnClickListener(v->{dialog.dismiss();listCourts();});
            p.addView(all);
        }
        for(int i:MENU){
            final int choice=i;
            TextView cell=paragraph((i==mode?"◆  ":"    ")+MODES[i]+(KEY[i].isEmpty()?"":"\n     "+KEY[i]),
                i==mode?GOLD:PAPER,15);
            cell.setGravity(Gravity.CENTER_VERTICAL);cell.setMinHeight(px(48));
            if(i==mode)cell.setBackgroundColor(0xff253c43);
            cell.setOnClickListener(v->{change(choice);dialog.dismiss();});
            p.addView(cell);
        }
        dialog.show();
    }
    private void listCourts(){
        if(map==null)return;
        final long epoch=revision;
        ArrayList<Town> courts=new ArrayList<>(map.courts.values());
        Collections.sort(courts,(a,b)->Integer.compare(b.subjects,a.subjects));
        String[] labels=new String[courts.size()];
        for(int i=0;i<courts.size();i++){
            Town t=courts.get(i);
            labels[i]=t.name+" · "+t.species()+" · "+t.subjects;
        }
        new AlertDialog.Builder(getContext()).setTitle("Royal courts")
            .setItems(labels,(dialog,i)->{
                if(epoch!=revision||map==null)return;
                Town court=map.courts.get(courts.get(i).id);
                if(court!=null)detail(court,null);
            }).setNegativeButton("Close",null).show();
    }

    String legendTitle(){
        if(mode==ECOLOGY&&terrain!=null&&(wildlifeKind>=0||lowOnly||focus>=0))
            return "Wild · "+terrain.matches(focus,wildlifeKind,lowOnly);
        return mode==RELIGIONS?"Circles":focus<0?"Legend":bands()[focus].name;
    }

    private void circles(){
        final long epoch=revision;
        LinearLayout p=panel();
        p.addView(paragraph("PRAYER CIRCLES",GOLD,16));
        String hint;
        if(map==null)hint="Looking for speakers…";
        else if(map.listening==0)hint="The Pantheon is unavailable under these world laws.";
        else if(map.listening==1)hint="The gods are quiet. You can awaken them in The Pantheon for this session. They can bless settlements or summon dangerous creatures.";
        else if(map.gatherings.isEmpty())hint="The gods are listening. Let the world play until a speaker gathers followers.";
        else hint="Choose a speaker to open the town. Color shows the circle’s domain. Counts exclude the speaker.";
        p.addView(paragraph(hint,PAPER,15));
        final AlertDialog dialog=new AlertDialog.Builder(getContext()).setView(sheet(p)).setNegativeButton("Close",null).create();
        if(map!=null)for(Town t:map.gatherings){
            DominionChart.Circle f=t.circle;
            TextView row=paragraph(f.deity+" · "+f.domain+"\n"+f.speaker+" in "+t.name+" · "+f.size(),hue(t),15);
            row.setMinHeight(px(56));
            row.setOnClickListener(v->{
                dialog.dismiss();
                if(mode!=RELIGIONS||epoch!=revision||map==null)return;
                Town now=map.cities.get(t.id);
                if(now!=null&&now.circle!=null&&now.circle.speaker.equals(f.speaker)
                        &&now.circle.deity.equals(f.deity))detail(now,null);
                else circles();
            });
            p.addView(row);
        }
        p.addView(paragraph("Circles reset on load. This map never awakens the gods.",0xffbed1d6,13));
        dialog.show();
    }

    private void wildlifeLegend(LinearLayout p,AlertDialog dialog,long epoch,SurfaceChart survey){
        SurfaceChart.Wildlife w=survey.wildlife;
        String who=wildlifeKind<0?"All species":SurfaceChart.Wildlife.NAMES[wildlifeKind];
        String where=focus<0?"All habitats":SurfaceChart.HABITAT[focus].name;
        int count=survey.matches(focus,wildlifeKind,lowOnly);
        p.addView(paragraph(who+"  ·  "+where,PAPER,18));
        p.addView(paragraph(count+" of "+w.at.length+" animals match"+(lowOnly?"  ·  Low energy":""),GOLD,15));
        p.addView(paragraph("Dots can overlap. Rings mark energy below 200 of 1,000. Zoom in for hollow marks at earlier sightings.",PAPER,14));
        if(w.elapsed>0)p.addView(paragraph("Across the world in "+w.elapsed+(w.elapsed==1?" tick, ":" ticks, ")
            +w.moved+" changed tiles and "+w.lost+" were lost.",0xffbed1d6,14));
        CheckBox low=new CheckBox(getContext());
        low.setText("Low energy only");low.setTextColor(PAPER);low.setMinHeight(px(48));
        low.setChecked(lowOnly);
        low.setOnCheckedChangeListener((v,on)->{
            dialog.dismiss();
            if(epoch!=revision||mode!=ECOLOGY)return;
            lowOnly=on;invalidate();redraw.run();
        });
        p.addView(low);
        p.addView(paragraph("Tap a species to isolate it. Tap again to clear.",PAPER,14));
        p.addView(paragraph("World totals  ·  Alive  /  Low energy  /  Lost",GOLD,13));
        for(int i=0;i<w.totals.length;i++){
            final int code=i;
            boolean selected=code==wildlifeKind;
            if(w.totals[i]+w.losses[i]==0&&!selected)continue;
            String name=SurfaceChart.Wildlife.NAMES[i];
            TextView row=paragraph((selected?"✓  ":"")+name+"    "+w.totals[i]+"  /  "+w.low[i]+"  /  "+w.losses[i],
                selected?GOLD:PAPER,15);
            row.setMinHeight(px(48));row.setGravity(Gravity.CENTER_VERTICAL);
            row.setFocusable(true);row.setSelected(selected);
            if(selected)row.setBackgroundColor(0xff253c43);
            row.setContentDescription(name+". "+w.totals[i]+" alive, "+w.low[i]+" low energy, "+w.losses[i]+" lost."
                +(selected?" Show all species.":" Isolate species."));
            row.setOnClickListener(v->{
                dialog.dismiss();
                if(epoch!=revision||mode!=ECOLOGY)return;
                wildlifeKind=selected?-1:code;invalidate();redraw.run();
            });
            p.addView(row);
        }
    }

    void showLegend(){
        if(mode==RELIGIONS){circles();return;}
        if(!surfaceLayer())return;
        final long epoch=revision;
        LinearLayout p=panel();
        boolean mire=mode==MIRE;
        String summary=terrain==null?"Surveying…":mire
            ?terrain.active.length==0?"No active spills":terrain.active.length==1?"1 active tile":terrain.active.length+" active tiles"
            :"Whole map";
        if(mode==ECOLOGY&&terrain!=null)summary="Tick "+terrain.tick;
        p.addView(paragraph((mode==ECOLOGY?"ECOLOGY":mire?"AETHERMIRE":"BIOMES")+"  ·  "+summary,GOLD,16));
        final int layer=mode;
        final AlertDialog dialog=new AlertDialog.Builder(getContext()).setView(sheet(p))
            .setPositiveButton("Done",null).setNeutralButton("Display",(a,b)->settings())
            .setNegativeButton("Show all",(a,b)->{
                if(epoch!=revision||mode!=layer)return;
                wildlifeKind=-1;lowOnly=false;highlight(epoch,-1);
            }).create();
        if(mode==ECOLOGY&&terrain!=null)wildlifeLegend(p,dialog,epoch,terrain);
        p.addView(paragraph(mode==ECOLOGY?"Tap a habitat to narrow the search. Shares cover the whole world. Water takes priority over vegetation.":mire
            ?"Cast Aethermire from Weather on dry ground. Stronger spills have larger rings. Watch water weaken the mire in slow motion. Tap a strength to isolate it."
            :"Share of the whole map. Tap a biome to dim the rest and follow it as the world changes.",PAPER,14));
        for(int i=0;i<bands().length;i++){
            final int code=i;
            SurfaceChart.Band band=bands()[i];
            LinearLayout row=new LinearLayout(getContext());
            row.setPadding(px(18),px(4),px(18),px(4));row.setGravity(Gravity.CENTER_VERTICAL);
            row.setMinimumHeight(px(56));row.setFocusable(true);
            android.graphics.drawable.GradientDrawable chip=new android.graphics.drawable.GradientDrawable();
            chip.setColor(band.ink(has(SAFE_COLORS)));chip.setCornerRadius(px(5));
            chip.setStroke(px(1),0x90ffffff);
            View swatch=new View(getContext());swatch.setBackground(chip);
            row.addView(swatch,new LinearLayout.LayoutParams(px(24),px(24)));
            LinearLayout labels=new LinearLayout(getContext());labels.setOrientation(LinearLayout.VERTICAL);
            TextView name=paragraph(band.name,code==focus?GOLD:PAPER,16);
            TextView hint=paragraph(band.hint,0xffbed1d6,13);
            name.setPadding(px(12),0,px(8),0);hint.setPadding(px(12),0,px(8),0);
            labels.addView(name);labels.addView(hint);
            row.addView(labels,new LinearLayout.LayoutParams(0,-2,1));
            String share=terrain==null?"":mire?terrain.counts[code]+(terrain.counts[code]==1?" tile":" tiles"):terrain.share(code);
            TextView percent=paragraph(share,GOLD,15);percent.setPadding(0,0,0,0);
            row.addView(percent);
            if(code==focus)row.setBackgroundColor(0xff253c43);
            row.setSelected(code==focus);
            row.setContentDescription(band.name+". "+band.hint+". "+share
                +(terrain==null||mire?"":", "+terrain.counts[code]+" tiles.")
                +(code==focus?" Show all.":" Highlight this group."));
            row.setOnClickListener(v->{dialog.dismiss();if(layer==mode)highlight(epoch,code==focus?-1:code);});
            p.addView(row);
        }
        dialog.show();
    }
    private void highlight(long epoch,int code){
        if(epoch!=revision||!surfaceLayer()||code>=bands().length)return;
        focus=code;rebuild();invalidate();redraw.run();
    }

    private void settings(){
        LinearLayout p=panel();
        final boolean surface=surfaceLayer();
        String tint=surface?"Terrain tint · ":"Territory tint · ";
        int level=surface?surfaceOpacity:opacity;
        TextView title=paragraph(tint+level+"%",GOLD,17);
        p.addView(title);
        SeekBar bar=new SeekBar(getContext());bar.setMax(surface?100:85);bar.setProgress(level);
        bar.setContentDescription(surface?"Terrain opacity":"Territory opacity");p.addView(bar);
        bar.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener(){
            public void onProgressChanged(SeekBar s,int value,boolean user){
                if(surface)surfaceOpacity=value;else opacity=value;
                title.setText(tint+value+"%");invalidate();
            }
            public void onStartTrackingTouch(SeekBar s){}
            public void onStopTrackingTouch(SeekBar s){change(mode);}
        });
        for(int i=0;i<OPT.length;i++){
            int bit=1<<i;
            if(surface&&bit!=CONTRAST&&bit!=SAFE_COLORS)continue;
            CheckBox check=new CheckBox(getContext());
            check.setText(OPT[i]);check.setTextColor(PAPER);check.setMinHeight(px(44));
            check.setChecked(has(bit));check.setOnCheckedChangeListener((v,on)->{
                options=on?options|bit:options&~bit;change(mode);
            });
            p.addView(check);
        }
        if(surface){
            p.addView(paragraph("High contrast shows the exact legend colors at full opacity.",PAPER,14));
        }else{
            p.addView(paragraph("Gold hatching · disputed land\nViolet hatching · occupation\n↑ or ↓ · change in settlements\n! · hunger",GOLD,14));
            for(int i=0;i<DominionChart.TIES.length;i++){
                TextView tie=paragraph("◆   "+DominionChart.TIES[i],has(SAFE_COLORS)?SAFE[i]:TIES[i],14);
                p.addView(tie);
            }
        }
        new AlertDialog.Builder(getContext()).setView(sheet(p)).setPositiveButton("Done",null)
            .setNegativeButton("Map",(a,i)->choose()).show();
    }
}
