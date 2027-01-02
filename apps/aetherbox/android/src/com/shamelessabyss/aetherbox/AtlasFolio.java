// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.SharedPreferences;
import android.graphics.Bitmap;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.os.Handler;
import android.os.HandlerThread;
import android.text.InputType;
import android.view.Gravity;
import android.view.View;
import android.view.WindowInsets;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputMethodManager;
import android.widget.*;
import java.util.Collections;
import java.util.List;

/** Opaque foreground page. The game and the portable/private save rails stay independent. */
final class AtlasFolio extends FrameLayout {
    private static final int SEA=0xff081e2d,DEEP=0xff071724,BRASS=0xffe9bd78,INK=0xff102d3d,
            EDGE=0xff526575,IVORY=0xffffedce,ACCENT=0xff74efc5;
    private final WorldActivity host;
    private final SharedPreferences prefs;
    private final Handler main=new Handler(android.os.Looper.getMainLooper());
    private final HandlerThread forge=new HandlerThread("AetherChart");
    private final Handler survey;
    private final ForgeChart.History history=new ForgeChart.History();
    private Button compare;
    private boolean comparing;
    private final Bitmap[] samples=new Bitmap[ForgeChart.CANVAS+1];
    private final ImageView[] swatches=new ImageView[samples.length];
    private final AtlasMap map;
    private LinearLayout stack,top,sheet,controls;
    private FrameLayout window;
    private ScrollView pages;
    private TextView title,summary,notice;
    private Button back,shuffle,create,details;
    private LinearLayout families,scales,founders;
    private List<WorldCovers.Card> saved=Collections.emptyList();
    private ForgeChart.Request request;
    private ForgeChart shown;
    private volatile int serial;
    private boolean high,hasWorld,shelf,busy,expanded,pinFamily,pinSize=true,failed;
    private EditText seed;
    private TextView story,size,inhabitants;
    private static final int AUTO=LayoutParams.WRAP_CONTENT,FULL=LayoutParams.MATCH_PARENT;

    AtlasFolio(WorldActivity host){
        super(host);
        this.host=host;
        prefs=host.getSharedPreferences("atlas",Context.MODE_PRIVATE);
        high=prefs.getBoolean("contrast",false);
        forge.start();survey=new Handler(forge.getLooper());
        setClickable(true);
        setFocusableInTouchMode(true);
        setBackgroundColor(DEEP);
        setOnApplyWindowInsetsListener((view,insets)->{
            if(android.os.Build.VERSION.SDK_INT>=30){
                android.graphics.Insets safe=insets.getInsets(WindowInsets.Type.systemBars()
                        |WindowInsets.Type.displayCutout()|WindowInsets.Type.ime());
                setPadding(safe.left,safe.top,safe.right,host.controlBottom(insets,safe.bottom));
            }
            return insets;
        });
        map=new AtlasMap(host,this::visit);
        buildControls();
        setVisibility(GONE);
    }

    private int layoutDensity;
    private void buildControls(){
        layoutDensity=getResources().getConfiguration().densityDpi;
        LinearLayout page=column();
        addView(page,new FrameLayout.LayoutParams(FULL,FULL));
        top=rail(page);
        notice=text("",14,true);notice.setTextColor(ACCENT);
        notice.setVisibility(GONE);notice.setAccessibilityLiveRegion(ACCESSIBILITY_LIVE_REGION_POLITE);
        page.addView(notice);
        stack=column();page.addView(stack,new LinearLayout.LayoutParams(FULL,0,1));
        window=new FrameLayout(host);stack.addView(window);
        window.addView(map,new FrameLayout.LayoutParams(FULL,FULL));
        Button fit=action("Fit","Fit map",map::fit);
        FrameLayout.LayoutParams corner=new FrameLayout.LayoutParams(AUTO,AUTO,Gravity.END|Gravity.BOTTOM);
        corner.setMargins(dp(8),dp(8),dp(8),dp(8));window.addView(fit,corner);

        sheet=column();stack.addView(sheet);
        sheet.setPadding(dp(6),0,dp(6),dp(3));
        title=text("Charting…",19,true);
        title.setTypeface(Typeface.SERIF,Typeface.BOLD);
        title.setTextColor(BRASS);
        summary=text("",13,false);
        pages=new ScrollView(host);pages.setFillViewport(false);
        controls=column();pages.addView(controls);
        sheet.addView(pages,new LinearLayout.LayoutParams(FULL,0,1));
        LinearLayout footer=row();
        sheet.addView(footer);
        back=action("↶","Previous preview",this::backtrack);
        back.setOnLongClickListener(v->{if(!busy&&compare!=null&&compare.isEnabled())compare.performClick();return true;});
        shuffle=action("Shuffle","Shuffle",()->ask(request.shuffle(pinFamily,pinSize)));
        details=action("Options","World options",this::toggle);
        create=action("Create","Create",()->{
            if(busy||pendingSeed())return;
            if(failed){ask(request);return;}
            if(!ready())return;
            hideKeys();host.openFolioWorld(shown);
        });
        footer.addView(back);
        footer.addView(shuffle,weight(1));
        footer.addView(details,weight(1));
        footer.addView(create,weight(1.1f));
        families=row();scales=row();founders=row();
    }

    @Override protected void onConfigurationChanged(android.content.res.Configuration config){
        super.onConfigurationChanged(config);
        if(layoutDensity==config.densityDpi)return;
        // The Activity survives display switches. Reinflate the dp/sp controls
        // at their new density without generating another world, losing the
        // camera or overwriting an uncommitted seed in Options.
        String note=notice.getText().toString();
        String edit=expanded&&!shelf&&seed!=null?seed.getText().toString():null;
        int caret=edit==null?0:seed.getSelectionStart();
        window.removeView(map);
        removeAllViews();
        seed=null;compare=null;
        java.util.Arrays.fill(swatches,null);
        buildControls();
        if(getVisibility()==VISIBLE&&request!=null){
            details.setText(expanded||comparing?"Atlas":"Options");
            switchPage(shelf);
            if(edit!=null&&seed!=null){
                seed.setText(edit);
                seed.setSelection(Math.max(0,Math.min(caret,edit.length())));
            }
            notice(note);
        }
        requestApplyInsets();
    }

    @Override protected void onSizeChanged(int w,int h,int oldWidth,int oldHeight){
        super.onSizeChanged(w,h,oldWidth,oldHeight);
        if(ready()&&!shelf&&!expanded&&!comparing)revealChoices();
    }

    private void revealChoices(){
        reveal(families,request.family);
        for(int i=0;i<ForgeChart.SIZES.length;i++)if(request.side==ForgeChart.SIZES[i])reveal(scales,i);
    }
    private int dp(float n){return (int)(n*getResources().getDisplayMetrics().density+.5f);}
    private LinearLayout.LayoutParams weight(float f){
        LinearLayout.LayoutParams lp=new LinearLayout.LayoutParams(0,AUTO,f);
        lp.setMargins(dp(2),dp(2),dp(2),dp(2));return lp;
    }
    private LinearLayout row(){
        LinearLayout r=new LinearLayout(host);r.setGravity(Gravity.CENTER_VERTICAL);return r;
    }
    private LinearLayout column(){
        LinearLayout c=row();c.setOrientation(LinearLayout.VERTICAL);c.setGravity(Gravity.TOP);return c;
    }
    private LinearLayout rail(LinearLayout body){LinearLayout r=row();rail(body,r);return r;}
    private void rail(LinearLayout body,LinearLayout r){
        HorizontalScrollView track=new HorizontalScrollView(host);
        track.setHorizontalScrollBarEnabled(false);
        if(r==families)track.setContentDescription("Geography cards");
        track.addView(r);body.addView(track,new LinearLayout.LayoutParams(FULL,AUTO));
    }
    private TextView text(String label,int sp,boolean bold){
        TextView t=new TextView(host);t.setText(label);t.setTextSize(sp);t.setTextColor(high?0xffffffff:IVORY);
        t.setPadding(dp(8),dp(2),dp(8),dp(2));
        if(bold)t.setTypeface(Typeface.DEFAULT_BOLD);
        return t;
    }
    private void style(View b,boolean selected,boolean primary){
        b.setSelected(selected);
        GradientDrawable fill=new GradientDrawable();
        fill.setColor(primary?ACCENT:selected?(high?0xffffffff:BRASS):high?0xff000000:INK);
        fill.setCornerRadius(dp(7));
        fill.setStroke(dp(1),primary?ACCENT:selected?BRASS:high?0xffffffff:EDGE);
        b.setBackground(new android.graphics.drawable.RippleDrawable(
                android.content.res.ColorStateList.valueOf(0x5095dbea),fill,null));
        if(b instanceof TextView)((TextView)b).setTextColor(primary||selected?DEEP:high?0xffffffff:IVORY);
        b.setPadding(dp(6),dp(4),dp(6),dp(4));
    }
    private Button action(String label,String id,Runnable invoke){
        Button b=new Button(host);
        b.setText(label);b.setContentDescription(id);b.setAllCaps(false);b.setTextSize(14);
        b.setTypeface(Typeface.DEFAULT_BOLD);b.setMinHeight(dp(48));b.setMinWidth(dp(48));
        b.setMinimumWidth(dp(48));b.setMinimumHeight(dp(48));b.setStateListAnimator(null);
        b.setOnClickListener(v->{if(!busy)invoke.run();});
        style(b,false,false);
        LinearLayout.LayoutParams lp=new LinearLayout.LayoutParams(AUTO,AUTO);
        lp.setMargins(dp(2),dp(2),dp(2),dp(2));b.setLayoutParams(lp);
        return b;
    }
    private void enable(Button b,boolean enabled){b.setEnabled(enabled);b.setAlpha(enabled?1f:.52f);}
    private void hideKeys(){
        ((InputMethodManager)host.getSystemService(Context.INPUT_METHOD_SERVICE)).hideSoftInputFromWindow(getWindowToken(),0);
        requestFocus();
    }

    @Override protected void onMeasure(int width,int height){
        int w=MeasureSpec.getSize(width)-getPaddingLeft()-getPaddingRight();
        int h=MeasureSpec.getSize(height)-getPaddingTop()-getPaddingBottom();
        boolean wide=w>=dp(710)||w>h&&w>=dp(560);
        int orientation=wide?LinearLayout.HORIZONTAL:LinearLayout.VERTICAL;
        if(stack.getOrientation()!=orientation)stack.setOrientation(orientation);
        window.setVisibility(shelf?GONE:VISIBLE);
        int pane=shelf?w:Math.min(w*53/100,Math.max(dp(304),w*34/100));
        LinearLayout.LayoutParams a=(LinearLayout.LayoutParams)window.getLayoutParams();
        LinearLayout.LayoutParams b=(LinearLayout.LayoutParams)sheet.getLayoutParams();
        if(wide){
            a.width=0;a.height=FULL;a.weight=1;b.width=pane;b.height=FULL;b.weight=0;
        }else{
            // Reserve room for the first crest row on the cover. Smaller
            // displays and enlarged text still have the full scrollable sheet.
            boolean reading=expanded||comparing;
            a.width=FULL;a.height=0;a.weight=reading?.65f:.92f;
            b.width=FULL;b.height=0;b.weight=reading?1.25f:1;
        }
        super.onMeasure(width,height);
    }

    void begin(boolean inGame,boolean library){
        hasWorld=inGame;busy=false;expanded=false;details.setText("Options");failed=false;
        saved=Collections.emptyList();history.clear();shown=null;comparing=false;
        request=ForgeChart.Request.fresh();
        setVisibility(VISIBLE);requestApplyInsets();
        switchPage(library);
        ask(request);
    }
    void covers(List<WorldCovers.Card> list){
        saved=list;navigation();
        if(shelf)library();
    }
    void close(){
        serial++;survey.removeCallbacksAndMessages(null);
        hideKeys();setVisibility(GONE);history.clear();shown=null;comparing=false;
        map.display(null,high);saved=Collections.emptyList();
        controls.removeAllViews();top.removeAllViews();
    }
    void dispose(){serial++;survey.removeCallbacksAndMessages(null);forge.quitSafely();main.removeCallbacksAndMessages(null);}
    boolean goBack(){
        if(busy)return true;
        if(shelf){switchPage(false);return true;}
        if(expanded||comparing){toggle();return true;}
        if(hasWorld){host.closeFolio();return true;}
        return false;
    }
    private void navigation(){
        top.removeAllViews();
        if(hasWorld)top.addView(action("‹ Back","Return to game",host::closeFolio));
        if(!shelf&&!hasWorld){
            for(WorldCovers.Card c:saved){
                if(!c.checked||c.entry.recover)continue;
                Button resume=action("Continue","Continue",()->host.loadFolioSlot(c));
                if(c.cover!=null){
                    android.graphics.drawable.BitmapDrawable icon=new android.graphics.drawable.BitmapDrawable(getResources(),c.cover);
                    icon.setFilterBitmap(false);
                    icon.setBounds(0,0,dp(34),dp(34));resume.setCompoundDrawables(icon,null,null,null);
                    resume.setCompoundDrawablePadding(dp(6));
                }
                top.addView(resume);break;
            }
        }
        if(saved.isEmpty()&&!shelf&&!hasWorld){
            TextView word=text("WORLDFORGE",14,true);word.setLetterSpacing(.09f);word.setTextColor(BRASS);
            top.addView(word);
        }else{
            Button fresh=action("New World","New World",()->{
                if(shelf)switchPage(false);else ask(ForgeChart.Request.fresh());
            });
            style(fresh,!shelf,false);top.addView(fresh);
        }
        Button archive=action("My Worlds","My Worlds",()->switchPage(true));
        style(archive,shelf,false);top.addView(archive);
        compare=null;
        if(!shelf){
            compare=action("Compare","Compare charts",this::compareCharts);
            style(compare,comparing,false);top.addView(compare);
            buttons();
        }
        Button contrast=action("◐","High contrast",()->{
            high=!high;prefs.edit().putBoolean("contrast",high).apply();
            switchPage(shelf);
        });
        style(contrast,high,false);
        top.addView(contrast);
    }
    private void switchPage(boolean archive){
        shelf=archive;
        if(shelf&&comparing){comparing=false;details.setText("Options");}
        notice("");hideKeys();
        sheet.setBackgroundColor(high?0xff000000:SEA);
        style(back,false,false);style(shuffle,false,false);style(details,expanded||comparing,false);style(create,false,true);
        ((View)create.getParent()).setVisibility(shelf?GONE:VISIBLE);
        navigation();
        if(shelf)library();else panel();
        pages.scrollTo(0,0);
        requestLayout();
    }
    private void library(){
        controls.removeAllViews();
        controls.addView(text("My Worlds",21,true));
        LinearLayout transfers=rail(controls);
        transfers.addView(action("Import backup","Import world backup",host::chooseWorldBackup));
        if(hasWorld)transfers.addView(action("Export backup","Export world backup",host::exportWorldBackup));
        transfers.addView(action("Private worlds","Load private world",host::listPrivateWorlds));
        if(saved.isEmpty())controls.addView(text("No portable saves here yet. Choose World → Save current world during play.",15,false));
        for(WorldCovers.Card c:saved){
            LinearLayout tile=row();style(tile,false,false);
            LinearLayout.LayoutParams space=new LinearLayout.LayoutParams(FULL,AUTO);
            space.setMargins(dp(3),dp(5),dp(3),dp(5));
            controls.addView(tile,space);
            if(c.cover!=null){
                ImageView image=new ImageView(host);cardImage(image,c.cover);
                tile.addView(image,new LinearLayout.LayoutParams(dp(72),dp(72)));
            }
            LinearLayout copy=column();
            tile.addView(copy,weight(1));
            TextView t=text(c.name,17,true);t.setTextColor(BRASS);copy.addView(t);
            if(c.entry.recover){
                copy.addView(text(c.entry.status==WorldSlots.CheckpointStatus.NEWER_FORMAT?
                        "Update AETHERB0X to open this save.":"Recovery needed. Your files are untouched.",14,false));
            }else{
                copy.addView(text(c.caption(),14,false));
                Button load=action("Load","Load saved world",()->host.loadFolioSlot(c));
                copy.addView(load);tile.setOnClickListener(v->load.performClick());
            }
        }
    }
    void waiting(String message){busy=true;notice(message);refresh();}
    void available(String message){busy=false;notice(message);refresh();}
    void notice(String message){notice.setText(message);notice.setVisibility(message.isEmpty()?GONE:VISIBLE);}
    private void toggle(){
        if(comparing){compareCharts();return;}
        hideKeys();expanded=!expanded;
        details.setText(expanded?"Atlas":"Options");
        style(details,expanded,false);panel();pages.scrollTo(0,0);requestLayout();
    }
    private void compareCharts(){
        if(busy||shelf)return;
        hideKeys();notice("");
        expanded=false;comparing=!comparing;
        details.setText(comparing?"Atlas":"Options");
        style(details,comparing,false);
        if(compare!=null)style(compare,comparing,false);
        panel();pages.scrollTo(0,0);requestLayout();
    }

    // Use the already admitted map pixels and exact request, including all
    // founding laws. Nothing here enters the simulation or touches a save.
    private void recentCharts(){
        controls.removeAllViews();
        if(!ready()){
            controls.addView(text(failed?"No chart yet. Retry or go back.":"Charting…",17,true));
            return;
        }
        TextView heading=text(shown.name+"  ·  "+request.label(),18,true);
        heading.setTextColor(high?IVORY:BRASS);controls.addView(heading);
        controls.addView(text("On the map   ·   "+request.side+" × "+request.side+"   ·   "
                +shown.sites.length+" sites   ·   "+shown.wildlife+" wildlife",14,false));
        if(hasWorld)controls.addView(text("Create replaces unsaved play.",13,false));
        controls.addView(text("Tap a chart to return to it. These previews last until you leave the atlas.",13,false));
        for(int i=0;i<history.size();i++){
            ForgeChart chart=history.at(i);
            if(chart==shown)continue;
            ForgeChart.Request r=chart.request;
            LinearLayout card=row();style(card,false,false);
            card.setFocusable(true);card.setClickable(true);
            ImageView coast=new ImageView(host);
            cardImage(coast,bitmap(chart));
            card.addView(coast,new LinearLayout.LayoutParams(dp(84),dp(84)));
            LinearLayout info=column();
            card.addView(info,weight(1));
            TextView headingName=text(chart.name,16,true);
            headingName.setTextColor(high?IVORY:BRASS);
            info.addView(headingName);
            String label=r.label()+"  ·  "+r.side+" × "+r.side;
            String life=chart.sites.length+" sites  ·  "+chart.wildlife+" wildlife";
            String rules=(r.peaceful?"Peaceful":"War possible")+(r.independent?"  ·  Independent":"  ·  Integration");
            info.addView(text(label,14,false));
            info.addView(text(r.inhabited()?life:"Empty terrain",13,false));
            info.addView(text(rules,13,false));
            info.addView(text(r.number(),13,false));
            card.setContentDescription("Revisit "+r.number()+" · "+chart.name+" · "+label+" · "+life+" · "+rules);
            final int ticket=serial;
            card.setOnClickListener(v->{
                if(busy||shelf||!comparing||ticket!=serial||!ready())return;
                history.remember(chart);
                restore(chart,true);
            });
            LinearLayout.LayoutParams space=new LinearLayout.LayoutParams(FULL,AUTO);
            space.setMargins(dp(3),dp(4),dp(3),dp(4));
            controls.addView(card,space);
        }
    }

    private void panel(){
        controls.removeAllViews();
        if(comparing){refresh();return;}
        if(expanded){
            advanced();
        }else{
            controls.addView(title);controls.addView(summary);
            if(hasWorld)controls.addView(text("Create replaces unsaved play.",13,false));
            addRail(families);
            story=text("",14,false);controls.addView(story);
            addRail(scales);size=text("",13,false);controls.addView(size);
            inhabitants=text("",15,true);controls.addView(inhabitants);addRail(founders);
            controls.addView(text("Tap a flag to visit its founding site. Pinch to zoom or drag to pan.",13,false));
            controls.addView(text("Living World   ·   Growth, diplomacy, trade and wildlife",13,false));
            geography();
        }
        refresh();
    }
    private void addRail(LinearLayout row){
        if(row.getParent()!=null)((HorizontalScrollView)row.getParent()).removeView(row);
        rail(controls,row);
    }
    private void cardImage(ImageView v,Bitmap picture){
        if(picture==null){v.setImageDrawable(null);return;}
        android.graphics.drawable.BitmapDrawable chart=
                new android.graphics.drawable.BitmapDrawable(getResources(),picture);
        chart.setFilterBitmap(false);
        v.setImageDrawable(chart);
    }
    private void geography(){
        families.removeAllViews();scales.removeAllViews();
        for(int i=0;i<samples.length;i++){
            final int f=i;
            LinearLayout card=row();
            card.setMinimumHeight(dp(58));card.setFocusable(true);
            String label=WorldSlots.PRESETS[7+i];
            card.setContentDescription(label);
            card.setOnClickListener(v->{if(!busy)ask(request.geography(f,request.side));});
            swatches[i]=new ImageView(host);cardImage(swatches[i],samples[i]);
            card.addView(swatches[i],new LinearLayout.LayoutParams(dp(44),dp(44)));
            card.addView(text(label,14,true));
            LinearLayout.LayoutParams lp=new LinearLayout.LayoutParams(AUTO,AUTO);lp.setMargins(dp(2),dp(3),dp(2),dp(3));
            families.addView(card,lp);
        }
        for(int n:ForgeChart.SIZES){
            Button scale=action(n+" × "+n,n+" tiles",()->ask(request.geography(request.family,n)));
            scales.addView(scale);
        }
    }
    private void reveal(LinearLayout row,int index){
        // A shuffled choice can be outside the card rail, especially on a cover display.
        View item=row.getChildAt(index);
        if(item==null)return;
        row.post(()->{
            if(!(row.getParent() instanceof HorizontalScrollView)||item.getParent()!=row)return;
            HorizontalScrollView rail=(HorizontalScrollView)row.getParent();
            if(item.getLeft()<rail.getScrollX())rail.scrollTo(item.getLeft(),0);
            else if(item.getRight()>rail.getScrollX()+rail.getWidth())
                rail.scrollTo(item.getRight()-rail.getWidth(),0);
        });
    }
    private void visit(ForgeChart.Site s){
        if(busy||!ready())return;
        map.focus(s);notice(s.town+"  ·  "+s.species+"  ·  "+s.people+" people");
    }
    private Button option(String id,boolean selected,Runnable change){
        Button b=action((selected?"✓  ":"")+id,id,change);style(b,selected,false);controls.addView(b);return b;
    }
    private void advanced(){
        controls.addView(text("World options",19,true));
        seed=new EditText(host);
        seed.setTextColor(IVORY);seed.setTextSize(17);seed.setSingleLine(true);
        seed.setInputType(InputType.TYPE_CLASS_NUMBER);seed.setImeOptions(EditorInfo.IME_ACTION_DONE);
        seed.setHint("Unsigned world seed");seed.setContentDescription("World seed");
        seed.setText(request.number());seed.setMinHeight(dp(48));
        controls.addView(seed);
        seed.setOnEditorActionListener((v,id,event)->{if(id!=EditorInfo.IME_ACTION_DONE)return false;apply();return true;});
        LinearLayout buttons=rail(controls);
        buttons.addView(action("Apply","Apply seed",this::apply));
        buttons.addView(action("Copy","Copy seed",()->{
            String selected=seed.getText().toString();
            try{WorldSlots.parseSeed(selected);}
            catch(NumberFormatException bad){seed.setError("Use a number up to 18446744073709551615");return;}
            clipboard().setPrimaryClip(ClipData.newPlainText("World seed",selected));
            notice("Seed copied");
        }));
        buttons.addView(action("Paste","Paste seed",()->{
            ClipData data=clipboard().getPrimaryClip();
            CharSequence value=data==null||data.getItemCount()==0?null:data.getItemAt(0).getText();
            try{
                if(value==null||value.length()>64)throw new NumberFormatException();
                seed.setText(Long.toUnsignedString(WorldSlots.parseSeed(value.toString())));
                apply();
            }catch(NumberFormatException bad){seed.setError("Copy a whole number up to 18446744073709551615");}
        }));
        controls.addView(text("Pin a choice to keep it when you shuffle. The largest scale and blank canvas are manual choices.",14,false));
        option("Pin geography",pinFamily,()->{pinFamily=!pinFamily;panel();});
        option("Pin scale",pinSize,()->{pinSize=!pinSize;panel();});
        controls.addView(text("Founders",17,true));
        option("Peaceful councils",request.peaceful,()->rules(request.settled,!request.peaceful,request.independent));
        controls.addView(text("Councils can grow and trade without declaring war.",14,false));
        Button empty=option("Empty terrain",!request.inhabited(),()->rules(!request.settled,request.peaceful,request.independent));
        enable(empty,request.family!=ForgeChart.CANVAS);
        controls.addView(text("Leave out the starting kingdoms and wildlife.",14,false));
        option("Independent civilizations",request.independent,()->rules(request.settled,request.peaceful,!request.independent));
        controls.addView(text("Turn off to allow integration. Discover humans, elves, dwarves, orcs and goblins in play.",14,false));
        seed.addTextChangedListener(new android.text.TextWatcher(){
            public void afterTextChanged(android.text.Editable s){buttons();}
            public void beforeTextChanged(CharSequence s,int a,int b,int c){}
            public void onTextChanged(CharSequence s,int a,int b,int c){}
        });
    }
    private ClipboardManager clipboard(){return (ClipboardManager)host.getSystemService(Context.CLIPBOARD_SERVICE);}
    private void apply(){rules(request.settled,request.peaceful,request.independent);}
    private void rules(boolean settled,boolean peace,boolean sovereign){
        if(busy)return;
        try{
            long number=WorldSlots.parseSeed(seed.getText().toString());
            hideKeys();
            ask(new ForgeChart.Request(number,request.family,request.side,settled,peace,sovereign));
            panel();
        }catch(NumberFormatException bad){seed.setError("Use a number up to 18446744073709551615");}
    }
    private boolean ready(){return !failed&&shown!=null&&shown.request==request;}
    private boolean pendingSeed(){
        return expanded&&seed!=null&&!request.number().contentEquals(seed.getText());
    }
    private void buttons(){
        boolean edits=pendingSeed();
        enable(back,!busy&&(history.canGoBack()||shown!=null&&!ready()));
        if(compare!=null)enable(compare,!busy&&(comparing||!edits&&ready()&&history.size()>1));
        enable(shuffle,!busy);enable(details,!busy);
        create.setText(failed?"Retry":"Create");
        enable(create,!busy&&!edits&&(ready()||failed));
    }
    private void refresh(){
        buttons();
        if(shelf)return;
        map.display(ready()?shown:null,high);
        if(comparing){recentCharts();return;}
        if(!expanded&&ready())revealChoices();
        if(expanded)return;
        int n=request.side;
        title.setText(ready()?shown.name:failed?"Chart unavailable":"Charting…");
        summary.setText(ready()?shown.detail:request.label());
        summary.setAccessibilityLiveRegion(ACCESSIBILITY_LIVE_REGION_POLITE);
        story.setText(ForgeChart.STORIES[request.family]);
        int years=Math.min(2048,536870912/(n*n*32));
        size.setText("Portable save   ·   Up to "+years+" civic years"+
                (n>=128?"\nLarge worlds take longer to run and reopen.":"")+
                "\nPrivate copies can continue on this device.");
        for(int i=0;i<families.getChildCount();i++){
            LinearLayout card=(LinearLayout)families.getChildAt(i);
            style(card,request.family==i,false);
            ((TextView)card.getChildAt(1)).setTextColor(request.family==i?DEEP:IVORY);
        }
        for(int i=0;i<scales.getChildCount();i++)style(scales.getChildAt(i),ForgeChart.SIZES[i]==n,false);
        founders.removeAllViews();
        inhabitants.setText(ready()?shown.sites.length+" founding sites   ·   "+shown.wildlife+" wildlife":"");
        if(ready()){
            cardImage(swatches[request.family],bitmap(shown));
            for(ForgeChart.Site s:shown.sites){
                Button b=action(s.town+"\n"+s.species,s.town+" · "+s.species,()->visit(s));
                android.graphics.drawable.GradientDrawable crest=new GradientDrawable();
                crest.setColor(s.color|0xff000000);crest.setStroke(dp(1),IVORY);
                crest.setCornerRadii(new float[]{2,2,2,2,dp(9),dp(9),dp(9),dp(9)});
                crest.setBounds(0,0,dp(16),dp(20));b.setCompoundDrawables(crest,null,null,null);
                b.setCompoundDrawablePadding(dp(6));founders.addView(b);
            }
        }
    }
    private static Bitmap bitmap(ForgeChart chart){
        int n=chart.request.side;
        return Bitmap.createBitmap(chart.pixels,n,n,Bitmap.Config.ARGB_8888);
    }
    private void backtrack(){
        if(busy)return;
        ForgeChart old=ready()?history.back():shown;
        if(old!=null)restore(old,false);
    }
    private void restore(ForgeChart old,boolean finishComparison){
        ++serial;survey.removeCallbacksAndMessages(null);
        request=old.request;shown=old;failed=false;notice("");
        if(finishComparison)compareCharts();
        else if(expanded)panel();else refresh();
        samples(serial,request);
    }
    private ForgeChart generate(ForgeChart.Request r){
        try{return ForgeChart.read(r,WorldActivity.forgePreview(r.seed,r.selector(),r.side));}
        catch(RuntimeException|OutOfMemoryError unavailable){return null;}
    }
    private void ask(ForgeChart.Request next){
        if(busy)return;
        int ticket=++serial;
        survey.removeCallbacksAndMessages(null);
        request=next;failed=false;notice("");
        if(expanded&&!shelf)seed.setText(next.number());
        refresh();
        survey.post(()->{
            ForgeChart result=generate(next);
            main.post(()->{
                if(serial!=ticket)return;
                failed=result==null;
                if(failed){
                    if(!shelf)notice("Couldn’t chart this world. Retry or shuffle to explore another.");
                }else{
                    history.remember(result);
                    shown=result;
                    samples(ticket,next);
                }
                refresh();
            });
        });
    }

    // One low-priority family illustration at a time. The newest full request
    // jumps ahead of any remaining work. Keep at most one 64-square sample per family.
    private void samples(int ticket,ForgeChart.Request r){
        for(int i=0;i<samples.length;i++){
            if(samples[i]!=null)continue;
            final int f=i;
            survey.post(()->{
                if(ticket!=serial)return;
                ForgeChart c=generate(r.geography(f,64));
                if(c==null||ticket!=serial)return;
                Bitmap image=bitmap(c);
                main.post(()->{
                    if(ticket!=serial)return;
                    samples[f]=image;
                    if(swatches[f]!=null&&f!=request.family)cardImage(swatches[f],image);
                });
            });
        }
    }
}
