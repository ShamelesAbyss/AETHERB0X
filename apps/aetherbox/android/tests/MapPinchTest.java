// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

public final class MapPinchTest {
    private static void near(float actual,float expected){
        if(Math.abs(actual-expected)>0.0001f||!Float.isFinite(actual))
            throw new AssertionError(actual+" != "+expected);
    }
    public static void main(String[] args){
        final float[] point={100,80,1};
        MapPinch pinch=new MapPinch(10,(x,y,scale,dx,dy)->{
            point[0]=x+(point[0]-x)*scale+dx;
            point[1]=y+(point[1]-y)*scale+dy;
            point[2]*=scale;
        });
        pinch.sample(50,80,150,80);
        pinch.sample(50,80,250,80);
        near(point[0],150);near(point[1],80);near(point[2],2);
        pinch.sample(260,45,60,45); // reordered pointers and translation only
        near(point[0],160);near(point[1],45);near(point[2],2);
        pinch.sample(160,245,160,-155); // rotate and expand about midpoint
        near(point[0],160);near(point[1],45);near(point[2],4);
        pinch.reset();
        pinch.sample(2,2,2,2);
        pinch.sample(3,2,1,2);
        near(point[0],160);near(point[1],45);near(point[2],4);
        pinch.sample(Float.NaN,2,1,2);
        pinch.sample(50,50,90,90);
        near(point[0],160);near(point[1],45);near(point[2],4);
        System.out.println("MapPinch PASS");
    }
}
