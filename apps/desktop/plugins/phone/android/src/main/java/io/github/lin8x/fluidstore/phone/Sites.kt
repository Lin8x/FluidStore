package io.github.lin8x.fluidstore.phone

import android.app.Activity
import android.app.ActivityManager
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Rect
import android.net.Uri
import android.os.Bundle
import android.util.Base64

/**
 * Web apps on Android where Android refuses the real app that Maker makes, and the ones from before 0.9. Each has an
 * icon on the home screen and its own place in the list of recent apps.
 * The site itself runs in the person's browser, in a window without tabs, so sign-ins, uploads and
 * notifications work the way they do there. A window drawn by FluidStore would be refused by Google's sign-in.
 */
internal object Sites {
    const val NAME = "fluidstore.name"
    private const val SERVICE = "android.support.customtabs.action.CustomTabsService"

    fun id(url: String) = "web:$url"

    /** The browser that opens web apps: the one the person chose, if it has such windows, or another that does. */
    fun browser(c: Context): String? {
        val pm = c.packageManager
        val web = Intent(Intent.ACTION_VIEW, Uri.parse("https://example.org/")).addCategory(Intent.CATEGORY_BROWSABLE)
        val can = pm.queryIntentServices(Intent(SERVICE), 0).mapNotNull { it.serviceInfo?.packageName }.distinct()
        val first = pm.resolveActivity(web, PackageManager.MATCH_DEFAULT_ONLY)?.activityInfo?.packageName
        return first?.takeIf { it in can } ?: can.firstOrNull { web.setPackage(it).resolveActivity(pm) != null }
    }

    /** The apps that browsers make for websites themselves. Only their browser can open them without its bar. */
    const val FULL = "org.chromium.webapk."

    /** Every browser, the phone's default one first. */
    fun all(c: Context): List<String> {
        val pm = c.packageManager
        // Only browsers take a page of a site that nobody has an app for.
        val web = Intent(Intent.ACTION_VIEW, Uri.parse("https://example.org/")).addCategory(Intent.CATEGORY_BROWSABLE)
        val first = pm.resolveActivity(web, PackageManager.MATCH_DEFAULT_ONLY)?.activityInfo?.packageName
        return pm.queryIntentActivities(web, PackageManager.MATCH_ALL).mapNotNull { it.activityInfo?.packageName }.distinct()
            .filter { !it.startsWith(FULL) && !it.startsWith(Maker.PREFIX) }.sortedByDescending { it == first }
    }

    /** Any browser at all. Without the special window a site still opens, as a normal page. */
    fun any(c: Context) = Intent(Intent.ACTION_VIEW, Uri.parse("https://example.org/")).addCategory(Intent.CATEGORY_BROWSABLE).resolveActivity(c.packageManager) != null

    fun intent(c: Context, url: String, name: String): Intent =
        Intent(Intent.ACTION_VIEW, Uri.parse(url), c, SiteOpener::class.java).putExtra(NAME, name).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)

    /** The icon as Android wants it: 108 wide, of which the 72 in the middle are seen. */
    fun picture(png: String, name: String): Bitmap {
        val n = 432
        val out = Bitmap.createBitmap(n, n, Bitmap.Config.ARGB_8888)
        val c = Canvas(out)
        val b = runCatching { Base64.decode(png.substringAfter("base64,", ""), Base64.DEFAULT).let { BitmapFactory.decodeByteArray(it, 0, it.size) } }.getOrNull()
        if (b != null) {
            // Around the middle goes the icon's own edge color, in case the phone's shape shows some of it.
            val edge = b.getPixel(b.width / 2, minOf(2, b.height - 1))
            c.drawColor(if (Color.alpha(edge) > 200) edge else Color.WHITE)
            c.drawBitmap(b, null, Rect(n / 6, n / 6, n * 5 / 6, n * 5 / 6), Paint(Paint.FILTER_BITMAP_FLAG))
        } else {
            c.drawColor(Color.rgb(10, 100, 220))
            val p = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.WHITE; textSize = n * .36f; textAlign = Paint.Align.CENTER; isFakeBoldText = true }
            c.drawText(name.take(1).uppercase(), n / 2f, n / 2f - (p.ascent() + p.descent()) / 2, p)
        }
        return out
    }
}

/** What an icon starts. A web app that is still open comes back as it was, everything else opens new. */
class SiteOpener : Activity() {
    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        val url = intent.data
        if (url?.scheme == "https") {
            val tasks = (getSystemService(Context.ACTIVITY_SERVICE) as ActivityManager).appTasks
            val open = tasks.firstOrNull { t ->
                val i = runCatching { t.taskInfo }.getOrNull()
                i?.baseIntent?.data == url && i?.baseIntent?.component?.className == SiteActivity::class.java.name && i.numActivities > 1
            }
            if (open != null) open.moveToFront()
            else startActivity(Intent(Intent.ACTION_VIEW, url, this, SiteActivity::class.java).putExtras(intent).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_NEW_DOCUMENT))
        }
        finish()
    }
}

/** The bottom of a web app's own window. The browser goes on top of it, and when that closes, so does this. */
class SiteActivity : Activity() {
    private var away = false

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        val name = intent.getStringExtra(Sites.NAME) ?: intent.data?.host ?: ""
        @Suppress("DEPRECATION")
        setTaskDescription(ActivityManager.TaskDescription(name))
        if (state != null) return
        val i = Intent(Intent.ACTION_VIEW, intent.data).addCategory(Intent.CATEGORY_BROWSABLE)
        val b = Sites.browser(this)
        if (b != null) {
            // These ask for a window without tabs. The address bar hides while scrolling.
            i.setPackage(b)
            i.putExtras(Bundle().apply { putBinder("android.support.customtabs.extra.SESSION", null) })
            i.putExtra("android.support.customtabs.extra.TITLE_VISIBILITY", 1)
            i.putExtra("android.support.customtabs.extra.ENABLE_URLBAR_HIDING", true)
        } else {
            i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        try { startActivity(i) } catch (e: Exception) { return finishAndRemoveTask() }
        // A browser without such windows opens the site as a normal page of its own, so nothing stays here.
        if (b == null) finishAndRemoveTask()
    }

    override fun onStop() { super.onStop(); away = true }
    override fun onSaveInstanceState(out: Bundle) { super.onSaveInstanceState(out); out.putBoolean("away", true) }
    override fun onRestoreInstanceState(state: Bundle) { super.onRestoreInstanceState(state); away = true }
    override fun onResume() { super.onResume(); if (away) finishAndRemoveTask() }
}
