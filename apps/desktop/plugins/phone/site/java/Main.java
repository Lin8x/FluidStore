package io.github.lin8x.fluidstore.site;

import android.app.Activity;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.pm.ResolveInfo;
import android.net.Uri;
import android.os.Bundle;
import java.util.ArrayList;
import java.util.List;

/**
 * A web app. It is an app like any other for Android, and its site runs in the person's browser, in a window
 * without tabs that belongs to this app. When that window closes, so does the app.
 */
public class Main extends Activity {
    private boolean away;

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        if (state != null) { away = state.getBoolean("away"); return; }
        PackageManager pm = getPackageManager();
        Uri url;
        try {
            url = Uri.parse(pm.getApplicationInfo(getPackageName(), PackageManager.GET_META_DATA).metaData.getString("fluidstore.url"));
        } catch (Exception e) { finishAndRemoveTask(); return; }
        Intent i = new Intent(Intent.ACTION_VIEW, url).addCategory(Intent.CATEGORY_BROWSABLE);
        String b = browser(pm);
        if (b != null) {
            i.setPackage(b);
            Bundle x = new Bundle();
            x.putBinder("android.support.customtabs.extra.SESSION", null);
            i.putExtras(x);
            // Only what an app would show: the name of the page, and a bar that hides while scrolling.
            i.putExtra("android.support.customtabs.extra.TITLE_VISIBILITY", 1);
            i.putExtra("android.support.customtabs.extra.ENABLE_URLBAR_HIDING", true);
            i.putExtra("androidx.browser.customtabs.extra.CLOSE_BUTTON_ENABLED", false);
            i.putExtra("androidx.browser.customtabs.extra.SHARE_STATE", 2);
            i.putExtra("org.chromium.chrome.browser.customtabs.EXTRA_DISABLE_STAR_BUTTON", true);
        } else {
            i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        }
        try { startActivity(i); } catch (Exception e) { finishAndRemoveTask(); return; }
        // A browser without such windows opens the site as a normal page of its own.
        if (b == null) finishAndRemoveTask();
    }

    /** The browser the person chose, if it has such windows, or another that does. */
    private static String browser(PackageManager pm) {
        Intent web = new Intent(Intent.ACTION_VIEW, Uri.parse("https://example.org/")).addCategory(Intent.CATEGORY_BROWSABLE);
        List<String> can = new ArrayList<>();
        for (ResolveInfo r : pm.queryIntentServices(new Intent("android.support.customtabs.action.CustomTabsService"), 0)) can.add(r.serviceInfo.packageName);
        ResolveInfo first = pm.resolveActivity(web, PackageManager.MATCH_DEFAULT_ONLY);
        if (first != null && can.contains(first.activityInfo.packageName)) return first.activityInfo.packageName;
        for (String p : can) if (web.setPackage(p).resolveActivity(pm) != null) return p;
        return null;
    }

    @Override protected void onStop() { super.onStop(); away = true; }
    @Override protected void onSaveInstanceState(Bundle out) { super.onSaveInstanceState(out); out.putBoolean("away", true); }
    @Override protected void onResume() { super.onResume(); if (away) finishAndRemoveTask(); }
}
