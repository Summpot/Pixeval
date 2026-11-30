package io.github.pixeval.tests.accessibility;

import android.accessibilityservice.AccessibilityService;
import android.app.Activity;
import android.app.Instrumentation;
import android.app.UiAutomation;
import android.content.ComponentName;
import android.content.Intent;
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
    private static final String APP = "io.github.pixeval.nativeshell";

    @Override public void onCreate(Bundle arguments) {
        super.onCreate(arguments);
        labels = arguments.getString("labels");
        start();
    }

    private AccessibilityNodeInfo waitFor(String label) throws Exception {
        JSONArray choices = new JSONObject(new String(Base64.decode(labels, Base64.DEFAULT),
                StandardCharsets.UTF_8)).getJSONArray(label);
        long limit = SystemClock.uptimeMillis() + 25000;
        String last = "no window";
        while (SystemClock.uptimeMillis() < limit) {
            AccessibilityNodeInfo root = ui.getRootInActiveWindow();
            if (root != null) last = String.valueOf(root.getPackageName());
            if (root != null && APP.equals(last)) {
                ArrayDeque<AccessibilityNodeInfo> stack = new ArrayDeque<>();
                stack.add(root);
                StringBuilder labels = new StringBuilder();
                while (!stack.isEmpty()) {
                    AccessibilityNodeInfo n = stack.removeFirst();
                    if (n.isVisibleToUser()) {
                        for (int i = 0; i < choices.length(); ++i) {
                            String expected = choices.getString(i);
                            if (expected.equals(String.valueOf(n.getText())) ||
                                    expected.equals(String.valueOf(n.getContentDescription()))) return n;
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

    @Override public void onStart() {
        Bundle result = new Bundle();
        try {
            ui = getUiAutomation(UiAutomation.FLAG_DONT_SUPPRESS_ACCESSIBILITY_SERVICES);
            Intent open = new Intent(Intent.ACTION_MAIN).setComponent(new ComponentName(APP, "com.longbridge.nsh.AppActivity"));
            getContext().startActivity(open.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
            AccessibilityNodeInfo button = waitFor("shell.Queue");
            while (button != null && !button.isClickable()) button = button.getParent();
            if (button == null) throw new AssertionError("Queue action is missing");
            if (!button.isAccessibilityFocused() &&
                    !button.performAction(AccessibilityNodeInfo.ACTION_ACCESSIBILITY_FOCUS))
                throw new AssertionError("Queue did not take accessibility focus");
            if (!button.refresh() || !button.isAccessibilityFocused())
                throw new AssertionError("Queue lost accessibility focus");
            if (!button.performAction(AccessibilityNodeInfo.ACTION_CLICK))
                throw new AssertionError("Queue refused activation");
            waitFor("shell.DownloadSettings");
            if (!ui.performGlobalAction(AccessibilityService.GLOBAL_ACTION_BACK))
                throw new AssertionError("System Back failed");
            waitFor("shell.DownloadedWorks");
            result.putString("verification", "queue accessibility focus, activation and return passed");
            finish(Activity.RESULT_OK, result);
        } catch (Throwable error) {
            result.putString("error", error.toString());
            finish(Activity.RESULT_CANCELED, result);
        }
    }
}
