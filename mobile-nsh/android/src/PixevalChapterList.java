package io.github.pixeval.mobile;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.ColorDrawable;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.LayerDrawable;
import android.graphics.drawable.StateListDrawable;
import android.os.Bundle;
import android.text.TextUtils;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.InputDevice;
import android.view.MotionEvent;
import android.view.ViewConfiguration;
import android.view.View;
import android.view.ViewGroup;
import android.view.accessibility.AccessibilityNodeInfo;
import android.widget.AbsListView;
import android.widget.BaseAdapter;
import android.widget.Button;
import android.widget.ListView;
import android.widget.TextView;

/** A transient, platform-recycled chapter list inside the reader's existing contents overlay. */
public final class PixevalChapterList extends ListView implements AbsListView.OnScrollListener {
    private static native void choose(long handle, String identity, int page);

    private long handle;
    private String identity = "";
    private String[] labels = new String[0];
    private int current = -1;
    private int foreground, selectedForeground, selectedBackground;
    private float fontScale = 1f;
    private final Rows rows = new Rows();
    private final GradientDrawable holdFill = new GradientDrawable();
    private Drawable stockPressedFill;
    private int heldPage = INVALID_POSITION;
    private float downX, downY;
    private boolean scrolling;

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
        setScrollbarFadingEnabled(false);
        setAdapter(rows);
        setOnScrollListener(this);
        setOnItemClickListener((parent, row, page, id) -> {
            if (this.handle != 0 && page >= 0 && page < labels.length)
                choose(this.handle, identity, page);
        });
    }

    public void setChapters(String identity, String[] labels, int page) {
        int next = labels.length == 0 ? -1 : Math.max(0, Math.min(labels.length - 1, page));
        boolean navigate = !this.identity.equals(identity) || current != next;
        if (navigate) clearHold();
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
        if (this.foreground != foreground || this.selectedForeground != selectedForeground) {
            setSelector(chapterIndicator(foreground, selectedForeground));
        }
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

    private Drawable chapterIndicator(int normalInk, int selectedInk) {
        GradientDrawable pressed = new GradientDrawable();
        pressed.setCornerRadius(px(12));
        pressed.setColor((normalInk & 0x00ffffff) | 0x26000000);
        stockPressedFill = pressed;
        holdFill.setCornerRadius(px(12));
        holdFill.setColor((normalInk & 0x00ffffff) | 0x26000000);
        int stroke = Math.max(1, Math.round(px(2)));
        // Both inks remain visible against the surfaces they label, even when custom themes invert them.
        LayerDrawable focused = new LayerDrawable(new Drawable[]{
                outline(normalInk, stroke, px(12)), outline(selectedInk, stroke, px(10))});
        focused.setLayerInset(1, stroke, stroke, stroke, stroke);
        StateListDrawable indicator = new StateListDrawable();
        indicator.addState(new int[]{android.R.attr.state_pressed}, pressed);
        indicator.addState(new int[]{android.R.attr.state_focused}, focused);
        indicator.addState(new int[0], new ColorDrawable(Color.TRANSPARENT));
        return indicator;
    }

    private static GradientDrawable outline(int color, int stroke, float radius) {
        GradientDrawable edge = new GradientDrawable();
        edge.setColor(Color.TRANSPARENT);
        edge.setCornerRadius(radius);
        edge.setStroke(stroke, color);
        return edge;
    }

    private void clearHold() {
        if (heldPage == INVALID_POSITION) return;
        heldPage = INVALID_POSITION;
        invalidate(holdFill.getBounds());
    }

    @Override public boolean onTouchEvent(MotionEvent event) {
        int action = event.getActionMasked();
        float x = event.getX(), y = event.getY();
        if (heldPage != INVALID_POSITION) {
            float slop = ViewConfiguration.get(getContext()).getScaledTouchSlop();
            if (action != MotionEvent.ACTION_MOVE || Math.hypot(x - downX, y - downY) > slop)
                clearHold();
        }
        if (action == MotionEvent.ACTION_DOWN && !scrolling && stockPressedFill != null
                && event.isFromSource(InputDevice.SOURCE_TOUCHSCREEN)
                && event.getToolType(0) == MotionEvent.TOOL_TYPE_FINGER) {
            int page = pointToPosition((int) x, (int) y);
            View row = getChildAt(page - getFirstVisiblePosition());
            if (row instanceof Row && ((Row) row).page == page) {
                heldPage = page;
                downX = x;
                downY = y;
                holdFill.setBounds(row.getLeft(), row.getTop(), row.getRight(), row.getBottom());
                invalidate(holdFill.getBounds());
            }
        }
        boolean handled = super.onTouchEvent(event);
        if (!handled) clearHold();
        return handled;
    }

    @Override protected void dispatchDraw(Canvas canvas) {
        super.dispatchDraw(canvas);
        if (heldPage == INVALID_POSITION) return;
        View row = getChildAt(heldPage - getFirstVisiblePosition());
        if (!(row instanceof Row) || ((Row) row).page != heldPage || row.getTop() != holdFill.getBounds().top
                || pointToPosition((int) downX, (int) downY) != heldPage) {
            heldPage = INVALID_POSITION;
            return;
        }
        // AbsListView draws its selector above the children. Use exactly one layer of the same ink.
        Drawable selector = getSelector();
        if (selector.getCurrent() != stockPressedFill || !selector.getBounds().contains((int) downX, (int) downY))
            holdFill.draw(canvas);
    }

    @Override public void onScrollStateChanged(AbsListView list, int state) {
        scrolling = state != SCROLL_STATE_IDLE;
        if (scrolling) clearHold();
    }

    @Override public void onScroll(AbsListView list, int first, int visible, int total) {}

    @Override protected void onDetachedFromWindow() {
        clearHold();
        super.onDetachedFromWindow();
    }

    public void release() {
        clearHold();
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
            setAlpha(isPressed() && page != current ? 0.75f : 1f);
        }
    }
}
