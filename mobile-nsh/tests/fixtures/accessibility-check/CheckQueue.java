package io.github.pixeval.tests.accessibility;

import android.accessibilityservice.AccessibilityService;
import android.app.Activity;
import android.app.Instrumentation;
import android.app.UiAutomation;
import android.content.ComponentName;
import android.content.Intent;
import android.graphics.Rect;
import android.os.Bundle;
import android.os.SystemClock;
import android.util.Base64;
import java.nio.charset.StandardCharsets;
import org.json.JSONArray;
import org.json.JSONObject;
import android.view.accessibility.AccessibilityNodeInfo;
import java.util.ArrayDeque;

public final class CheckQueue extends Instrumentation {
    private UiAutomation ui;
    private String labels;
    private String scenario;
    private String app;

    @Override public void onCreate(Bundle arguments) {
        super.onCreate(arguments);
        labels = arguments.getString("labels");
        scenario = arguments.getString("scenario", "queue");
        app = arguments.getString("app", "io.github.pixeval.nativeshell");
        start();
    }

    private AccessibilityNodeInfo waitFor(String label) throws Exception {
        return waitFor(label, false);
    }

    private AccessibilityNodeInfo waitFor(String label, boolean clickable) throws Exception {
        JSONArray choices = new JSONObject(new String(Base64.decode(labels, Base64.DEFAULT),
                StandardCharsets.UTF_8)).getJSONArray(label);
        long limit = SystemClock.uptimeMillis() + 25000;
        String last = "no window";
        while (SystemClock.uptimeMillis() < limit) {
            AccessibilityNodeInfo root = ui.getRootInActiveWindow();
            if (root != null) last = String.valueOf(root.getPackageName());
            if (root != null && app.equals(last)) {
                ArrayDeque<AccessibilityNodeInfo> stack = new ArrayDeque<>();
                stack.add(root);
                StringBuilder labels = new StringBuilder();
                while (!stack.isEmpty()) {
                    AccessibilityNodeInfo n = stack.removeFirst();
                    if (n.isVisibleToUser()) {
                        for (int i = 0; i < choices.length(); ++i) {
                            String expected = choices.getString(i);
                            if (expected.equals(String.valueOf(n.getText())) ||
                                    expected.equals(String.valueOf(n.getContentDescription()))) {
                                AccessibilityNodeInfo match = n;
                                while (clickable && match != null && !match.isClickable()) match = match.getParent();
                                if (match != null) return match;
                            }
                        }
                    }
                    if (labels.length() < 240 && n.getText() != null) labels.append(" ").append(n.getText());
                    for (int i = 0; i < n.getChildCount(); ++i) {
                        AccessibilityNodeInfo c = n.getChild(i);
                        if (c != null) stack.add(c);
                    }
                }
                last += labels.toString();
            }
            SystemClock.sleep(150);
        }
        throw new AssertionError("Cannot find " + label + " in " + last);
    }

    private AccessibilityNodeInfo action(String label) throws Exception {
        // TalkBack may restore its previous focus after a native window transition.
        long deadline = SystemClock.uptimeMillis() + 4000;
        do {
            AccessibilityNodeInfo node = waitFor(label, true);
            if (!node.isAccessibilityFocused()) node.performAction(AccessibilityNodeInfo.ACTION_ACCESSIBILITY_FOCUS);
            SystemClock.sleep(120);
            if (node.refresh() && node.isAccessibilityFocused()) return node;
        } while (SystemClock.uptimeMillis() < deadline);
        throw new AssertionError("Could not retain focus on " + label);
    }

    private void activate(String label) throws Exception {
        if (!action(label).performAction(AccessibilityNodeInfo.ACTION_CLICK))
            throw new AssertionError("Cannot activate " + label);
    }

    private void back() {
        if (!ui.performGlobalAction(AccessibilityService.GLOBAL_ACTION_BACK))
            throw new AssertionError("System Back failed");
    }

    private int rowTop() throws Exception {
        Rect bounds = new Rect();
        waitFor("recommendedRow").getBoundsInScreen(bounds);
        return bounds.top;
    }

    @Override public void onStart() {
        Bundle result = new Bundle();
        try {
            ui = getUiAutomation(UiAutomation.FLAG_DONT_SUPPRESS_ACCESSIBILITY_SERVICES);
            Intent open = new Intent(Intent.ACTION_MAIN).setComponent(new ComponentName(app, "com.longbridge.nsh.AppActivity"));
            getContext().startActivity(open.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
            if ("editor".equals(scenario)) {
                int before = rowTop();
                activate("recommendedRow");
                activate("navigation.Down");
                long end = SystemClock.uptimeMillis() + 5000;
                while (rowTop() == before && SystemClock.uptimeMillis() < end) SystemClock.sleep(100);
                if (rowTop() == before) throw new AssertionError("The draft row did not move");
                back();
                activate("navigation.Edit");
                if (rowTop() != before) throw new AssertionError("Leaving the draft persisted its move");
            } else if ("search".equals(scenario)) {
                activate("search.Filters");
                activate("search.Oldest");
                if (!action("search.Oldest").isSelected())
                    throw new AssertionError("Oldest sort chip was not selected");
                activate("search.Newest");
                if (!action("search.Newest").isSelected())
                    throw new AssertionError("Newest sort chip was not selected");
                activate("search.ApplyFilters");
                action("search.Filters");
                back();
                waitFor("homeUi.Welcome");
            } else if ("comments".equals(scenario)) {
                activate("links.Comments");
                waitFor("thread");
                activate("comments.ViewReplies");
                waitFor("reply");
                back();
                waitFor("thread");
                back();
                action("links.Comments");
            } else if ("reader".equals(scenario)) {
                waitFor("chapter1");
                activate("reader.NextPage");
                waitFor("chapter2");
                activate("reader.PrevPage");
                waitFor("chapter1");
                activate("reader.OpenContents");
                activate("secondRow");
                waitFor("chapter2");
                activate("reader.PrevPage");
                waitFor("chapter1");
                activate("reader.OpenContents");
                action("secondRow");
                back();
                waitFor("chapter1");
            } else if ("detail".equals(scenario)) {
                activate("detailUi.More");
                activate("links.CopyLink");
                waitFor("copyFeedback");
                activate("detailUi.More");
                action("links.ShareLink");
                back();
                activate("links.SignIn");
                waitFor("account.Browser");
                back();
                waitFor("seriesId");
                action("links.SignIn");
            } else {
                activate("shell.Queue");
                activate("shell.DownloadSettings");
                waitFor("settingsUi.Formats");
                back();
                action("shell.DownloadSettings");
                back();
                action("shell.Subscriptions");
            }
            result.putString("verification", scenario + " accessibility focus, activation and return passed");
            finish(Activity.RESULT_OK, result);
        } catch (Throwable error) {
            result.putString("error", error.toString());
            finish(Activity.RESULT_CANCELED, result);
        }
    }
}
