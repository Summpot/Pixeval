package io.github.pixeval.mobile;

import android.content.Context;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.os.Bundle;
import android.text.TextUtils;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.accessibility.AccessibilityNodeInfo;
import android.widget.AbsListView;
import android.widget.BaseAdapter;
import android.widget.Button;
import android.widget.ListView;
import android.widget.TextView;

/** A transient, platform-recycled chapter list inside the reader's existing contents overlay. */
public final class PixevalChapterList extends ListView {
    private static native void choose(long handle, String identity, int page);

    private long handle;
    private String identity = "";
    private String[] labels = new String[0];
    private int current = -1;
    private int foreground, selectedForeground, selectedBackground;
    private float fontScale = 1f;
    private final Rows rows = new Rows();

    public PixevalChapterList(Context context, long handle) {
        super(context);
        this.handle = handle;
        setDivider(null);
        setDividerHeight(0);
        setPadding(0, 0, 0, 0);
        setCacheColorHint(0);
        setChoiceMode(CHOICE_MODE_SINGLE);
        setItemsCanFocus(false);
        setFocusable(true);
        setDrawSelectorOnTop(true);
        setAdapter(rows);
        setOnItemClickListener((parent, row, page, id) -> {
            if (this.handle != 0 && page >= 0 && page < labels.length)
                choose(this.handle, identity, page);
        });
    }

    public void setChapters(String identity, String[] labels, int page) {
        int next = labels.length == 0 ? -1 : Math.max(0, Math.min(labels.length - 1, page));
        boolean navigate = !this.identity.equals(identity) || current != next;
        this.identity = identity;
        this.labels = labels;
        current = next;
        if (navigate) clearChoices();
        rows.notifyDataSetChanged();
        if (current >= 0) {
            setItemChecked(current, true);
            // A language change updates text while preserving the current scroll anchor.
            if (navigate) setSelectionFromTop(current, 0);
        }
    }

    public void setAppearance(int foreground, int selectedForeground, int selectedBackground, float fontScale) {
        this.foreground = foreground;
        this.selectedForeground = selectedForeground;
        this.selectedBackground = selectedBackground;
        this.fontScale = fontScale;
        int first = getFirstVisiblePosition();
        for (int i = 0; i < getChildCount(); i++) {
            View child = getChildAt(i);
            if (child instanceof Row && first + i < labels.length)
                ((Row) child).bind(first + i);
        }
    }

    public void release() {
        handle = 0;
        setOnItemClickListener(null);
        setAdapter(null);
        labels = new String[0];
        identity = "";
        current = -1;
    }

    private float px(float dp) {
        return dp * getResources().getDisplayMetrics().density;
    }

    private final class Rows extends BaseAdapter {
        @Override public int getCount() { return labels.length; }
        @Override public String getItem(int position) { return labels[position]; }
        @Override public long getItemId(int position) { return position; }
        @Override public boolean hasStableIds() { return true; }

        @Override public View getView(int position, View recycled, ViewGroup parent) {
            Row row = recycled instanceof Row ? (Row) recycled : new Row(parent.getContext());
            row.bind(position);
            return row;
        }
    }

    private final class Row extends TextView {
        private int page;
        private GradientDrawable selectedSurface;

        Row(Context context) {
            super(context);
            setLayoutParams(new AbsListView.LayoutParams(LayoutParams.MATCH_PARENT, Math.round(px(48))));
            setPaddingRelative(Math.round(px(8)), 0, Math.round(px(8)), 0);
            setGravity(Gravity.START | Gravity.CENTER_VERTICAL);
            setSingleLine(true);
            setEllipsize(TextUtils.TruncateAt.END);
            setIncludeFontPadding(false);
            setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_YES);
            setBackground(null);
        }

        void bind(int position) {
            page = position;
            boolean selected = page == current;
            setText(labels[page]);
            setContentDescription(labels[page]);
            setTypeface(Typeface.DEFAULT, selected ? Typeface.BOLD : Typeface.NORMAL);
            setTextSize(TypedValue.COMPLEX_UNIT_PX, px(14) * fontScale);
            setTextColor(selected ? selectedForeground : foreground);
            if (selected) {
                if (selectedSurface == null) {
                    selectedSurface = new GradientDrawable();
                    selectedSurface.setCornerRadius(px(12));
                }
                selectedSurface.setColor(selectedBackground);
                if (getBackground() != selectedSurface) setBackground(selectedSurface);
            } else if (getBackground() != null) {
                setBackground(null);
            }
        }

        @Override public CharSequence getAccessibilityClassName() { return Button.class.getName(); }

        @Override public void onInitializeAccessibilityNodeInfo(AccessibilityNodeInfo info) {
            super.onInitializeAccessibilityNodeInfo(info);
            info.setClassName(Button.class.getName());
            info.setSelected(page == current);
            info.setClickable(true);
            info.setFocusable(true);
            info.addAction(AccessibilityNodeInfo.AccessibilityAction.ACTION_CLICK);
        }

        @Override public boolean performAccessibilityAction(int action, Bundle arguments) {
            if (action == AccessibilityNodeInfo.ACTION_CLICK && handle != 0)
                return performItemClick(this, page, rows.getItemId(page));
            return super.performAccessibilityAction(action, arguments);
        }

        @Override protected void drawableStateChanged() {
            super.drawableStateChanged();
            setAlpha(isPressed() ? 0.75f : 1f);
        }
    }
}
