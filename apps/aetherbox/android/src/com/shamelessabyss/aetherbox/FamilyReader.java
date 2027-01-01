// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import android.app.Activity;
import android.app.Dialog;
import android.content.res.ColorStateList;
import android.graphics.Typeface;
import android.graphics.drawable.ColorDrawable;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.RippleDrawable;
import android.text.SpannableString;
import android.text.Spanned;
import android.text.style.ForegroundColorSpan;
import android.text.style.RelativeSizeSpan;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.Window;
import android.widget.BaseAdapter;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.ListView;
import android.widget.TextView;
import com.shamelessabyss.aetherbox.FamilyBook.Person;
import com.shamelessabyss.aetherbox.FamilyBook.Memory;
import java.util.List;

/** One fixed snapshot. Moving between generations never stacks dialogs. */
final class FamilyReader {
    interface Follow { void resident(int id, String name); }

    private final Activity owner;
    private final FamilyBook book;
    private final int favorite;
    private final ListView list;
    private final TextView summary;
    private final Button lanterns;
    private final Button relatives, history, routes, everyone, follow;
    private PatternAtlas atlas;
    private final Dialog dialog;
    private Person focus;
    private List<Person> rows;
    private List<Memory> events;

    FamilyReader(Activity owner, FamilyBook book, int favorite, Follow navigate) {
        this.owner = owner;
        this.book = book;
        this.favorite = favorite;
        LinearLayout page = new LinearLayout(owner) {
            @Override protected void onMeasure(int width, int height) {
                // A single relative should not leave a screenful of empty
                // panel below the controls. Long lists scroll inside the cap.
                int available = owner.getWindow().getDecorView().getHeight();
                int max = Math.round(available * 0.88f);
                if (MeasureSpec.getMode(height) != MeasureSpec.UNSPECIFIED)
                    max = Math.min(max, MeasureSpec.getSize(height));
                super.onMeasure(width, MeasureSpec.makeMeasureSpec(max, MeasureSpec.AT_MOST));
            }
        };
        page.setOrientation(LinearLayout.VERTICAL);
        GradientDrawable panel = new GradientDrawable();
        panel.setCornerRadius(dp(14));
        panel.setColor(0xff101d22);
        panel.setStroke(dp(1), 0xff43615f);
        page.setBackground(panel);
        page.setClipToOutline(true);
        TextView title = label(20, 0xffefcb89);
        title.setText("Adoptive families · Year " + book.year);
        title.setTypeface(Typeface.SERIF, Typeface.BOLD);
        page.addView(title);
        LinearLayout tabs = new LinearLayout(owner);
        relatives = button(tabs, "Residents");
        history = button(tabs, "Town history");
        routes = button(tabs, "Routes");
        tabs.setVisibility(book.history.isEmpty() ? View.GONE : View.VISIBLE);
        page.addView(tabs);
        relatives.setOnClickListener(v -> select(focus));
        history.setOnClickListener(v -> showHistory());
        routes.setOnClickListener(v -> showRoutes());
        list = new ListView(owner);
        summary = label(15, 0xffaadec7);
        summary.setBackgroundColor(0xff1b3034);
        LinearLayout head=new LinearLayout(owner);
        head.setOrientation(LinearLayout.VERTICAL);
        head.addView(summary);
        lanterns=new Button(owner);
        lanterns.setText("Lantern Years   ›");
        lanterns.setAllCaps(false);
        lanterns.setBackgroundColor(0xff342e45);
        lanterns.setTextColor(0xffffd38d);
        lanterns.setMinHeight(dp(48));
        lanterns.setVisibility(View.GONE);
        lanterns.setOnClickListener(v -> {
            if(atlas==null)return;
            LanternYears clock=new LanternYears(book,atlas);
            if(!clock.changes.isEmpty())new LanternDialog(owner,clock,target->{
                select(target);
                showHistory();
            }).open();
        });
        head.addView(lanterns);
        list.addHeaderView(head, null, false);
        list.setOnItemClickListener((parent, view, position, id) -> {
            int i = position - list.getHeaderViewsCount();
            if (atlas != null) {
                if (i < 0 || i >= atlas.stops.size()) return;
                Person target = atlas.stops.get(i).witness();
                if (target != null) {
                    select(target);
                    if (target.lost != 0) showHistory();
                }
            } else if (events != null) {
                if (i < 0 || i >= events.size()) return;
                Person target = events.get(i).opens(focus);
                if (target != null) select(target);
            } else if (i >= 0 && i < rows.size()) select(rows.get(i));
        });
        page.addView(list, new LinearLayout.LayoutParams(-1, -2, 1));
        LinearLayout controls = new LinearLayout(owner);
        everyone = button(controls, "Everyone");
        follow = button(controls, "Follow");
        Button done = button(controls, "Done");
        page.addView(controls);
        dialog = new Dialog(owner);
        dialog.requestWindowFeature(Window.FEATURE_NO_TITLE);
        dialog.setContentView(page);
        dialog.getWindow().setBackgroundDrawableResource(android.R.color.transparent);
        everyone.setOnClickListener(v -> select(null));
        follow.setOnClickListener(v -> {
            if (focus != null && focus.lost == 0) {
                dialog.dismiss();
                navigate.resident(focus.id, focus.name);
            }
        });
        done.setOnClickListener(v -> dialog.dismiss());
    }

    void show() {
        select(null);
        dialog.show();
        View screen = owner.getWindow().getDecorView();
        dialog.getWindow().setLayout(Math.min(dp(560), Math.round(screen.getWidth() * 0.96f)),
                ViewGroup.LayoutParams.WRAP_CONTENT);
    }

    private void tab(Button button, boolean selected) {
        button.setSelected(selected);
        button.setTextColor(selected ? 0xff102327 : 0xffaadec7);
        background(button, selected ? 0xffaadec7 : 0xff20393d);
    }

    private void showHistory() {
        lanterns.setVisibility(View.GONE);
        atlas = null;
        tab(routes, false);
        tab(history, true);
        tab(relatives, false);
        events = book.story(focus);
        String heading = focus == null ? "All towns · Newest first" :
                focus.title() + "\nLife and immediate family · Newest first";
        if (book.omitted > 0) heading += "\n" + book.omitted + " earlier town events omitted";
        if (events.isEmpty()) heading += "\nNo events in this period";
        summary.setText(heading);
        list.setAdapter(new History());
        list.setSelection(0);
    }

    private void select(Person person) {
        lanterns.setVisibility(View.GONE);
        focus = person;
        atlas = null;
        routes.setVisibility(person == null ? View.GONE : View.VISIBLE);
        tab(routes, false);
        events = null;
        tab(history, false);
        tab(relatives, true);
        relatives.setText(person == null ? "Residents" : "Relatives");
        history.setText(person == null ? "Town history" : "Life story");
        everyone.setVisibility(person == null ? View.GONE : View.VISIBLE);
        follow.setVisibility(person == null || person.lost != 0 ? View.GONE : View.VISIBLE);
        if (person == null) {
            rows = book.people;
            summary.setText("Choose a resident to trace their family. Names and numbers stay with people who move.");
        } else {
            rows = person.relatives();
            String guardian = person.guardian == null ? "\nNo guardian recorded" : "";
            summary.setText(person.title() + "\n" + person.lifetime() + guardian + "\n" + person.counts());
        }
        list.setAdapter(new Relatives());
        list.setSelection(0);
    }

    private void showRoutes() {
        if (focus == null) return;
        tab(relatives, false);
        tab(history, false);
        tab(routes, true);
        events = null;
        atlas = new PatternAtlas(book, focus);
        lanterns.setVisibility(new LanternYears(book,atlas).changes.isEmpty()?View.GONE:View.VISIBLE);
        summary.setText(atlas.heading());
        list.setAdapter(new Routes(atlas));
        list.setSelection(0);
    }

    private class Routes extends BaseAdapter {
        private final PatternAtlas trace;
        Routes(PatternAtlas trace) { this.trace = trace; }
        @Override public int getCount() { return trace.stops.size(); }
        @Override public PatternAtlas.Town getItem(int i) { return trace.stops.get(i); }
        @Override public long getItemId(int i) { return getItem(i).id; }
        @Override public View getView(int i, View recycled, ViewGroup parent) {
            TextView row = recycled == null ? label(16, 0xffefe4ce) : (TextView) recycled;
            PatternAtlas.Town stop = getItem(i);
            Person witness = stop.witness();
            String title = stop.title();
            String action = witness == null ? "" : "\n" + (witness.lost == 0 ? "Meet " : "Remember ")
                    + witness.title() + "  ›";
            SpannableString text = new SpannableString(title + "\n" + stop.detail() + action);
            accent(text, 0, title.length(), stop.living.isEmpty() ? 0xffe2a492 : 0xffefcb89);
            if (witness != null) accent(text, text.length()-action.length(), text.length(), 0xffaadec7);
            row.setText(text);
            return row;
        }
    }

    private class History extends BaseAdapter {
        private final List<Memory> page = events;
        @Override public int getCount() { return page.size(); }
        @Override public Memory getItem(int i) { return page.get(i); }
        @Override public long getItemId(int i) { return i; }
        @Override public boolean areAllItemsEnabled() { return false; }
        @Override public boolean isEnabled(int i) { return getItem(i).opens(focus) != null; }
        @Override public View getView(int i, View recycled, ViewGroup parent) {
            TextView row = recycled == null ? label(16, 0xffefe4ce) : (TextView) recycled;
            Memory e = getItem(i);
            String date = e.date();
            Person open = e.opens(focus);
            String action = open == null ? "" : "\nOpen " + open.title() + "  ›";
            SpannableString text = new SpannableString(date + "\n" + e.account() + action);
            int tint = e.kind == Memory.LOSS ? 0xffe2a492 : 0xffefcb89;
            accent(text, 0, date.length(), tint);
            if (open != null) accent(text, text.length() - action.length(), text.length(), 0xffaadec7);
            row.setText(text);
            return row;
        }
    }

    private static void accent(SpannableString text, int start, int end, int color) {
        text.setSpan(new ForegroundColorSpan(color), start, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
        text.setSpan(new RelativeSizeSpan(0.88f), start, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
    }

    private class Relatives extends BaseAdapter {
        @Override public int getCount() { return rows.size(); }
        @Override public Person getItem(int i) { return rows.get(i); }
        @Override public long getItemId(int i) { return getItem(i).id; }
        @Override public View getView(int i, View recycled, ViewGroup parent) {
            TextView row = recycled == null ? label(16, 0xffefe4ce) : (TextView) recycled;
            Person p = getItem(i);
            String badge = p.id == favorite ? "★  " : "";
            String text = badge + p.title() + "\n" + p.lifetime();
            if (focus != null) text = focus.relation(p) + "\n" + text;
            else if (p.descendants > 0) text += "\n" + p.counts();
            SpannableString styled = new SpannableString(text);
            int newline = text.indexOf('\n');
            if (focus != null) accent(styled, 0, newline, 0xffefcb89);
            accent(styled, text.indexOf('\n', focus == null ? 0 : newline + 1), text.length(), 0xffaed1c9);
            row.setText(styled);
            return row;
        }
    }

    private int dp(int value) {
        return Math.round(owner.getResources().getDisplayMetrics().density * value);
    }

    private static void background(Button button, int color) {
        button.setBackground(new RippleDrawable(ColorStateList.valueOf(0x449ee7c4),
                new ColorDrawable(color), null));
    }

    private TextView label(int size, int color) {
        TextView text = new TextView(owner);
        text.setTextColor(color);
        text.setTextSize(size);
        text.setGravity(Gravity.CENTER_VERTICAL);
        text.setMinHeight(dp(48));
        text.setPadding(dp(16), dp(9), dp(16), dp(9));
        return text;
    }

    private Button button(LinearLayout bar, String title) {
        Button button = new Button(owner);
        button.setAllCaps(false);
        button.setTextColor(0xffefcb89);
        background(button, 0xff18292d);
        button.setTextSize(15);
        button.setText(title);
        button.setMinimumWidth(0);
        button.setMinimumHeight(dp(48));
        button.setPadding(dp(2), 0, dp(2), 0);
        bar.addView(button, new LinearLayout.LayoutParams(0, -2, 1));
        return button;
    }
}
