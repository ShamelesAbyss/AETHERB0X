// SPDX-License-Identifier: Apache-2.0
package com.shamelessabyss.aetherbox;

import android.app.Activity;
import android.app.AlertDialog;
import android.graphics.Typeface;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.widget.BaseAdapter;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.ListView;
import android.widget.TextView;
import com.shamelessabyss.aetherbox.FamilyBook.Person;
import java.util.List;

/** One fixed snapshot. Moving between generations never stacks dialogs. */
final class FamilyReader {
    interface Follow { void resident(int id, String name); }

    private final Activity owner;
    private final FamilyBook book;
    private final int favorite;
    private final ListView list;
    private final TextView summary;
    private final Button everyone, follow;
    private final AlertDialog dialog;
    private Person focus;
    private List<Person> rows;

    FamilyReader(Activity owner, FamilyBook book, int favorite, Follow navigate) {
        this.owner = owner;
        this.book = book;
        this.favorite = favorite;
        LinearLayout page = new LinearLayout(owner);
        page.setOrientation(LinearLayout.VERTICAL);
        page.setBackgroundColor(0xff101d22);
        TextView title = label(20, 0xffefcb89);
        title.setText("Adoptive families · Year " + book.year);
        title.setTypeface(Typeface.SERIF, Typeface.BOLD);
        page.addView(title);
        list = new ListView(owner);
        summary = label(16, 0xffaadec7);
        summary.setBackgroundColor(0xff1b3034);
        list.addHeaderView(summary, null, false);
        list.setOnItemClickListener((parent, view, position, id) -> {
            int i = position - list.getHeaderViewsCount();
            if (i >= 0 && i < rows.size()) select(rows.get(i));
        });
        page.addView(list, new LinearLayout.LayoutParams(-1, 0, 1));
        LinearLayout controls = new LinearLayout(owner);
        everyone = button(controls, "Everyone");
        follow = button(controls, "Follow");
        Button done = button(controls, "Done");
        page.addView(controls);
        dialog = new AlertDialog.Builder(owner).setView(page).create();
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
                Math.round(screen.getHeight() * 0.85f));
    }

    private void select(Person person) {
        focus = person;
        everyone.setVisibility(person == null ? View.GONE : View.VISIBLE);
        follow.setVisibility(person == null || person.lost != 0 ? View.GONE : View.VISIBLE);
        if (person == null) {
            rows = book.people;
            summary.setText("At birth, a resident can adopt a child. Select a name to trace the " +
                    "family through the years. The register keeps each person's original name and number.");
        } else {
            rows = person.relatives();
            String guardian = person.guardian == null ? "\nNo guardian recorded" : "";
            summary.setText(person.title() + "\n" + person.lifetime() + guardian + "\n" + person.counts());
        }
        list.setAdapter(new Relatives());
        list.setSelection(0);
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
            row.setText(text);
            return row;
        }
    }

    private int dp(int value) {
        return Math.round(owner.getResources().getDisplayMetrics().density * value);
    }

    private TextView label(int size, int color) {
        TextView text = new TextView(owner);
        text.setTextColor(color);
        text.setTextSize(size);
        text.setGravity(Gravity.CENTER_VERTICAL);
        text.setMinHeight(dp(48));
        text.setPadding(dp(18), dp(12), dp(18), dp(12));
        return text;
    }

    private Button button(LinearLayout bar, String title) {
        Button button = new Button(owner);
        button.setAllCaps(false);
        button.setText(title);
        button.setMinimumWidth(0);
        button.setMinimumHeight(dp(48));
        button.setPadding(dp(2), 0, dp(2), 0);
        bar.addView(button, new LinearLayout.LayoutParams(0, -2, 1));
        return button;
    }
}
