// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

/** Compute an incremental map transform without Android gesture hysteresis. */
final class MapPinch {
    interface Motion {
        void move(float anchorX,float anchorY,float scale,float dx,float dy);
    }
    private final Motion motion;
    private final float minimum;
    private float x,y,span;

    MapPinch(float minimum,Motion motion) {
        this.minimum=Math.max(1f,minimum);
        this.motion=motion;
    }

    void reset(){span=0f;}

    void sample(float ax,float ay,float bx,float by) {
        float cx=(ax+bx)*0.5f,cy=(ay+by)*0.5f;
        float length=Math.max(minimum,(float)Math.hypot(ax-bx,ay-by));
        if(!Float.isFinite(cx)||!Float.isFinite(cy)||!Float.isFinite(length)){
            reset();
            return;
        }
        // Zoom about the previous midpoint, then carry that exact point
        // to the new midpoint. Crossing fingers cannot divide by zero.
        if(span>0f&&(length!=span||cx!=x||cy!=y))
            motion.move(x,y,length/span,cx-x,cy-y);
        x=cx;y=cy;span=length;
    }
}
