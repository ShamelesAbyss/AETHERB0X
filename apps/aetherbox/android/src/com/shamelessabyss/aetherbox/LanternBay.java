// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

/** A miniature stage for a register, ordered by town number. This is a
 * symbolic view of the household, independent of the geographic map. */
final class LanternBay {
    static final int W=216, H=76;
    final int[] pixels=new int[W*H];
    private final int[] background=new int[W*H];
    private final LanternYears years;
    private static final int INK=0xff10192c, PINE=0xff183346, HONEY=0xffffbb52, FIRE=0xffffedac;
    private static int noise(int x) {
        x^=x>>>16;x*=0x7feb352d;x^=x>>>15;return x&0x7fffffff;
    }
    private void put(int x,int y,int c) {
        if(x>=0&&y>=0&&x<W&&y<H)pixels[y*W+x]=c;
    }
    private void rect(int x,int y,int w,int h,int c) {
        for(int j=0;j<h;j++)for(int i=0;i<w;i++)put(x+i,y+j,c);
    }
    private static int mix(int a,int b,int t) {
        int rb=((a&0xff00ff)*(256-t)+(b&0xff00ff)*t)>>>8;
        int g=((a&0xff00)*(256-t)+(b&0xff00)*t)>>>8;
        return 0xff000000|(rb&0xff00ff)|(g&0xff00);
    }
    private void pine(int x,int y,int h,int c) {
        rect(x,y-h,1,h,c);
        for(int i=0;i<h-2;i++){
            int w=i/5+i%5/3;
            rect(x-w,y-h+i,1+w*2,1,c);
        }
    }
    LanternBay(LanternYears years) {
        this.years=years;
        int seed=noise(years.root.id);
        int moon=33+seed%151;
        for(int x=0;x<W;x++) {
            for(int y=0;y<54;y++) {
                int c=y<20?mix(INK,0xff51477a,12*y):mix(0xff51477a,0xffff986d,(y-20)*8);
                int d=(x-moon)*(x-moon)+(y-15)*(y-15);
                if(d<400)c=mix(c,0xfff49971,(400-d)/3);
                if(d<=52)c=FIRE;
                else if(y<=25 && noise(seed+x+W*y)%101==0)c=0xfff9d8cb;
                put(x,y,c);
            }
            int far=18+Math.abs((x+seed%19)%58-29)*3/4+noise(x/3)%3;
            int near=32+Math.abs((x+13)%75-37)/3;
            for(int y=far;y<52;y++) {
                int c=(x+seed%19)%58<29?0xff605476:0xff403e63;
                if(y-far<4 && y<25 && noise(x/2)%4!=0)c=0xffc6909a;
                if(y>=near)c=0xff26374e;
                put(x,y,c);
            }
        }
        for(int i=0;i<69;i++)pine(noise(seed+i)%W,53,6+noise(i+47)%13,PINE);
        rect(0,52,W,4,INK);
        rect(0,56,W,1,0xff48717d);
        for(int y=57;y<H;y++)rect(0,y,W,1,mix(0xff23506a,INK,(y-57)*13));
        for(int i=0;i<9;i++) {
            int x=i*3;
            pine(x,55,10+noise(i)%23,INK);
            pine(W-x,55,10+noise(i+15)%23,INK);
        }
        System.arraycopy(pixels,0,background,0,pixels.length);
    }

    private void lodge(int x,int y,int size,int id,int people,boolean selected,int clock) {
        boolean lit=people>0;
        int wall=lit?0xff9a5340:0xff414055;
        int roof=lit?0xffb94844:0xff35445b;
        int edge=lit?0xffff9b59:0xff798396;
        int wide=size-2;
        rect(x-wide-1,y-size,2*wide+3,size+1,INK);
        rect(x-wide,y-size+1,2*wide+1,size-1,wall);
        rect(x+wide/2,y-2*size+1,3,size,INK);
        if(lit){
            for(int i=0;i<3;i++){
                int dy=(clock/2+4*i+id)%12;
                int sx=x+wide/2+(dy/3)+(noise(i+id)%2);
                rect(sx,y-2*size-dy,2+dy/4,2,mix(0xffc3978f,0xff584f74,dy*19));
            }
        }
        for(int k=-size;k<=size;k++){
            int top=y-2*size+Math.abs(k);
            rect(x+k,top,1,size-Math.abs(k)+2,INK);
            if(Math.abs(k)<size) {
                rect(x+k,top+1,1,size-Math.abs(k),k<0?roof:mix(roof,INK,71));
                put(x+k,top+1,edge);
            }
        }
        int glow=(clock+id)%7>1?FIRE:HONEY;
        rect(x-1,y-size-3,3,3,INK);
        put(x,y-size-2,lit?glow:0xff718295);
        rect(x-1,y-5,3,5,INK);
        if(lit)rect(x,y-4,1,4,HONEY);
        for(int side=-1;side<=1;side+=2){
            int wx=x+side*(wide-1);
            rect(wx-1,y-5,3,4,INK);
            if(lit)rect(wx,y-4,1,2,glow);
        }
        if(lit){
            for(int i=0;i<Math.min(people,5);i++){
                int xx=x+(2*i-Math.min(people,5)+1)*2;
                rect(xx-1,y+1,3,2,0xffc96236);
                put(xx,y+1,glow);
            }
        }
        if(selected) {
            int b=y-2*size-6+(clock/6%2);
            for(int i=-2;i<=2;i++)for(int j=-2;j<=2;j++)
                if(Math.abs(i)+Math.abs(j)<=2)put(x+i,b+j,FIRE);
            put(x,b,0xff85486d);
        }
    }

    int[] render(int clock) {
        System.arraycopy(background,0,pixels,0,pixels.length);
        int n=years.towns.size(), i=0, from=-1, to=-1;
        FamilyBook.Memory event=years.event();
        for(PatternAtlas.Town t:years.towns){
            int x=9+(2*i+1)*(W-18)/(2*n);
            int size=Math.max(4,Math.min(12,(W-18)/(n*2)-1));
            boolean selected=event!=null&&event.townId==t.id;
            if(selected)to=x;
            if(event!=null&&event.fromId==t.id)from=x;
            lodge(x,52,size,t.id,years.present[t.id],selected,clock);
            i++;
        }
        if(to>=0 && from>=0) {
            // A thread travels along the recorded link, even when the
            // destination sits to the left of the origin in this view.
            int phase=clock%28;
            for(int k=0;k<=20;k++){
                int x=from+(to-from)*k/20, y=21-k*(20-k)/8;
                if(k%2==0)put(x,y,0xffb8d8d5);
                if(k==phase){
                    rect(x-1,y-1,3,3,HONEY);
                    put(x,y,0xffffffff);
                }
            }
        } else if(to>=0 && event.kind==FamilyBook.Memory.LOSS) {
            int v=clock%30;
            rect(to-1,25-v,3,3,0xff8fcbd6);
            put(to,26-v,FIRE);
        }
        for(int y=57;y<H;y++) {
            int dy=y-57;
            for(int x=0;x<W;x++){
                int ripple=noise(x/5+dy*251+clock/2);
                int u=x+(ripple%5-2)*(1+dy/7);
                if(u<0||u>=W)continue;
                int source=pixels[(54-dy)*W+u];
                int blend=(source==FIRE||source==HONEY)?175:86;
                int c=mix(pixels[y*W+x],source,blend-dy*3);
                put(x,y,ripple%31==0?mix(c,0xff73b6b1,75):c);
            }
        }
        return pixels;
    }
}
