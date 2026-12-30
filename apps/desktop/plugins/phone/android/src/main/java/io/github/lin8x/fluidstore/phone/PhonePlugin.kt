package io.github.lin8x.fluidstore.phone

import android.app.Activity
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ApplicationInfo
import android.content.pm.PackageInfo
import android.content.pm.PackageInstaller
import android.content.pm.PackageManager
import android.content.pm.ShortcutInfo
import android.content.pm.ShortcutManager
import android.content.res.Configuration
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.drawable.AdaptiveIconDrawable
import android.graphics.drawable.ColorDrawable
import android.graphics.drawable.Icon
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import android.util.Base64
import android.view.View
import android.view.ViewGroup
import android.webkit.WebView
import androidx.activity.ComponentActivity
import androidx.activity.OnBackPressedCallback
import androidx.activity.result.ActivityResult
import androidx.appcompat.app.AppCompatActivity
import androidx.core.content.ContextCompat
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSArray
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.InputStream
import java.security.MessageDigest
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.Executors
import kotlin.math.roundToInt

@InvokeArg class PathArgs { lateinit var path: String }
@InvokeArg class IdArgs { lateinit var id: String }
@InvokeArg class CancelArgs { var path: String = ""; var url: String = ""; var id: String = "" }
@InvokeArg class SiteArgs { lateinit var url: String; var name: String = ""; var icon: String = ""; var browser: String = "" }
@InvokeArg class UrlArgs { lateinit var url: String }
@InvokeArg class SaveArgs { lateinit var name: String; lateinit var text: String }
@InvokeArg class BarsArgs { lateinit var color: String; var dark: Boolean = true }

/** Android's own installer, app list and file picker, for the Rust side of FluidStore. */
@TauriPlugin
class PhonePlugin(private var activity: Activity) : Plugin(activity) {
    private val work = Executors.newFixedThreadPool(3)
    private val pm: PackageManager get() = activity.packageManager

    // ---- the window ----

    private var at: Activity? = null
    private var colors: BarsArgs? = null

    override fun load(webView: WebView) {
        // Answers must still arrive when the window is made again, so this belongs to the whole app.
        ContextCompat.registerReceiver(activity.applicationContext, results, IntentFilter(DONE), ContextCompat.RECEIVER_NOT_EXPORTED)
        attach(activity)
    }

    /** The page on screen. A new window comes with a new page, and Tauri only tells about the first one. */
    private fun page(v: View?): WebView? = when (v) {
        is WebView -> v
        is ViewGroup -> (v.childCount - 1 downTo 0).firstNotNullOfOrNull { page(v.getChildAt(it)) }
        else -> null
    }

    /** Android can make the window again, for example for another kind of navigation. The new one starts from nothing. */
    private fun attach(a: Activity) {
        activity = a
        if (at === a) return
        at = a
        // Keep the page clear of the status bar, the navigation bar, cutouts and the keyboard.
        val room = a.findViewById<View>(android.R.id.content)
        ViewCompat.setOnApplyWindowInsetsListener(room) { v, all ->
            val i = all.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout() or WindowInsetsCompat.Type.ime())
            v.setPadding(i.left, i.top, i.right, i.bottom)
            WindowInsetsCompat.CONSUMED
        }
        ViewCompat.requestApplyInsets(room)
        colors?.let { paint(it) }
        // Back goes back inside FluidStore first, and leaves it on the first page. FS is a const, so it is not on window.
        (a as? ComponentActivity)?.onBackPressedDispatcher?.addCallback(object : OnBackPressedCallback(true) {
            override fun handleOnBackPressed() {
                val w = page(room)
                if (w == null) a.moveTaskToBack(true)
                else w.evaluateJavascript("FS.phoneBack()") { if (it != "true") a.moveTaskToBack(true) }
            }
        })
    }

    /** The page of a window that is made again would run on unseen, next to the new one. */
    override fun onDestroy(activity: AppCompatActivity) {
        if (!activity.isChangingConfigurations) return
        val w = page(activity.findViewById(android.R.id.content)) ?: return
        (w.parent as? ViewGroup)?.removeView(w)
        w.destroy()
    }

    /** Another font size changes the text right away, and the person stays where they were. */
    override fun onConfigurationChanged(newConfig: Configuration) {
        page(activity.findViewById(android.R.id.content))?.settings?.textZoom = (newConfig.fontScale * 100).roundToInt()
    }

    private fun paint(a: BarsArgs) {
        runCatching {
            activity.window.setBackgroundDrawable(ColorDrawable(Color.parseColor(a.color)))
            activity.window.decorView.setBackgroundColor(Color.parseColor(a.color))
            WindowCompat.getInsetsController(activity.window, activity.window.decorView).apply {
                isAppearanceLightStatusBars = !a.dark
                isAppearanceLightNavigationBars = !a.dark
            }
        }
    }

    /** The bars around the page take the color of the theme. */
    @Command
    fun bars(invoke: Invoke) {
        val a = invoke.parseArgs(BarsArgs::class.java)
        activity.runOnUiThread {
            colors = a
            paint(a)
            invoke.resolve(JSObject())
        }
    }

    // ---- what is installed ----

    private fun number(p: PackageInfo) = if (Build.VERSION.SDK_INT >= 28) p.longVersionCode else @Suppress("DEPRECATION") p.versionCode.toLong()

    private fun signer(p: PackageInfo): String {
        val s = if (Build.VERSION.SDK_INT >= 28) p.signingInfo?.apkContentsSigners else @Suppress("DEPRECATION") p.signatures
        val b = s?.firstOrNull()?.toByteArray() ?: return ""
        return MessageDigest.getInstance("SHA-256").digest(b).joinToString("") { "%02x".format(it) }
    }

    private fun launcher(id: String): Intent? = pm.getLaunchIntentForPackage(id) ?: pm.getLeanbackLaunchIntentForPackage(id)

    /** The app that installed this one, such as Google Play. Empty when Android doesn't say. */
    private fun from(id: String) = runCatching {
        if (Build.VERSION.SDK_INT >= 30) pm.getInstallSourceInfo(id).installingPackageName
        else @Suppress("DEPRECATION") pm.getInstallerPackageName(id)
    }.getOrNull() ?: ""

    @Command
    fun list(invoke: Invoke) {
        work.execute {
            try {
                val flag = PackageManager.GET_PERMISSIONS or if (Build.VERSION.SDK_INT >= 28) PackageManager.GET_SIGNING_CERTIFICATES else @Suppress("DEPRECATION") PackageManager.GET_SIGNATURES
                val out = JSArray()
                for (p in pm.getInstalledPackages(flag)) {
                    // Web apps are listed as what they are, see sites.
                    if (p.packageName.startsWith(Maker.PREFIX) || p.packageName.startsWith(Sites.FULL)) continue
                    val a = p.applicationInfo ?: continue
                    val o = JSObject()
                    o.put("id", p.packageName)
                    o.put("name", pm.getApplicationLabel(a).toString())
                    o.put("version", p.versionName ?: "")
                    o.put("number", number(p))
                    o.put("signer", signer(p))
                    // A built-in app that got an update still counts as built in.
                    o.put("system", a.flags and ApplicationInfo.FLAG_SYSTEM != 0)
                    o.put("opens", p.packageName != activity.packageName && launcher(p.packageName) != null)
                    o.put("from", from(p.packageName))
                    o.put("target", a.targetSdkVersion)
                    val asks = p.requestedPermissions ?: emptyArray()
                    val has = p.requestedPermissionsFlags
                    o.put("asks", JSArray(asks.filter { it.startsWith("android.permission.") }))
                    o.put("granted", JSArray(asks.filterIndexed { i, _ -> has != null && has[i] and PackageInfo.REQUESTED_PERMISSION_GRANTED != 0 }))
                    out.put(o)
                }
                invoke.resolve(JSObject().put("apps", out))
            } catch (e: Exception) {
                invoke.reject(e.message ?: "Android didn't list its apps.")
            }
        }
    }

    @Command
    fun icon(invoke: Invoke) {
        val id = invoke.parseArgs(IdArgs::class.java).id
        work.execute {
            try {
                val d = pm.getApplicationIcon(id)
                val n = 192
                val b = Bitmap.createBitmap(n, n, Bitmap.Config.ARGB_8888)
                val c = Canvas(b)
                if (d is AdaptiveIconDrawable) {
                    // The whole square, without the shape this phone would cut out of it. FluidStore rounds
                    // every icon the same way. A layer is 108 wide, and 72 of that are meant to be seen.
                    val e = n / 4
                    for (l in listOf(d.background, d.foreground)) l?.run { setBounds(-e, -e, n + e, n + e); draw(c) }
                } else {
                    d.setBounds(0, 0, n, n)
                    d.draw(c)
                }
                val o = ByteArrayOutputStream()
                b.compress(Bitmap.CompressFormat.PNG, 100, o)
                invoke.resolve(JSObject().put("value", "data:image/png;base64," + Base64.encodeToString(o.toByteArray(), Base64.NO_WRAP)))
            } catch (e: Exception) {
                invoke.reject("not an icon")
            }
        }
    }

    // ---- changing ----

    /** Questions that wait for Android's answer, by session number or package name. */
    private val waiting = ConcurrentHashMap<String, Invoke>()
    /** Which question belongs to a file, so it can be taken back. */
    private val byFile = ConcurrentHashMap<String, String>()
    /** Android only lets an app show something while it is in front. Until then its questions wait here. */
    private val held = ConcurrentHashMap<String, Intent>()
    private val shown = ConcurrentHashMap.newKeySet<String>()
    private val clock = Handler(Looper.getMainLooper())
    private var front = true

    override fun onPause() { front = false; clock.removeCallbacksAndMessages(null) }

    override fun onResume(activity: AppCompatActivity) {
        attach(activity)
        front = true
        for (key in held.keys.toList()) held.remove(key)?.let { show(key, it) }
        // Back from a question that was closed without an answer. A big app can take a while to install.
        for (key in shown.toList()) clock.postDelayed({
            if (shown.remove(key)) { end(key)?.reject(if (key.startsWith(PIN)) "stopped" else "Android's question was closed without an answer. Try again."); drop(key) }
        }, if (key.startsWith(PIN)) 4_000L else PATIENCE)
    }

    private fun show(key: String, ask: Intent) {
        if (!front) { held[key] = ask; return }
        try {
            shown.add(key)
            activity.startActivity(ask)
        } catch (e: Exception) {
            end(key)?.reject("Android couldn't show its question.")
        }
    }

    /** Forgets a question and hands back who waits for it. */
    private fun end(key: String): Invoke? {
        held.remove(key); shown.remove(key); byFile.values.remove(key)
        return waiting.remove(key)
    }

    private fun drop(key: String) {
        key.removePrefix("session-").toIntOrNull()?.let { n -> runCatching { pm.packageInstaller.abandonSession(n) } }
    }

    @Command
    fun cancel(invoke: Invoke) {
        val a = invoke.parseArgs(CancelArgs::class.java)
        val key = if (a.path != "") byFile[a.path] else if (a.url != "") byFile[a.url] ?: (PIN + a.url) else "remove-${a.id}"
        if (key != null) { end(key)?.reject("stopped"); drop(key) }
        invoke.resolve(JSObject())
    }

    // ---- the switch that lets FluidStore install apps ----

    @Command
    fun allowed(invoke: Invoke) = invoke.resolve(JSObject().put("value", pm.canRequestPackageInstalls()))

    @Command
    fun allow(invoke: Invoke) {
        if (pm.canRequestPackageInstalls()) return allowed(invoke)
        try {
            startActivityForResult(invoke, Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:" + activity.packageName)), "switched")
        } catch (e: Exception) {
            invoke.reject("This phone doesn't have that page. Look in Android's settings for “Install unknown apps”.")
        }
    }

    @ActivityCallback
    fun switched(invoke: Invoke, r: ActivityResult) = allowed(invoke)

    private val results = object : BroadcastReceiver() {
        override fun onReceive(c: Context, i: Intent) {
            val key = i.getStringExtra(KEY) ?: return
            when (val s = i.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)) {
                PackageInstaller.STATUS_PENDING_USER_ACTION -> {
                    @Suppress("DEPRECATION")
                    val ask = i.getParcelableExtra<Intent>(Intent.EXTRA_INTENT)
                    if (ask == null) end(key)?.reject("Android didn't show its question.")
                    else if (waiting.containsKey(key)) show(key, ask)
                }
                PackageInstaller.STATUS_SUCCESS -> end(key)?.resolve(JSObject().put("value", i.getStringExtra(PackageInstaller.EXTRA_PACKAGE_NAME) ?: ""))
                PackageInstaller.STATUS_FAILURE_ABORTED -> end(key)?.reject("stopped")
                else -> end(key)?.reject(why(s, i.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE) ?: ""))
            }
        }
    }

    private fun why(status: Int, text: String) = when (status) {
        PackageInstaller.STATUS_FAILURE_STORAGE -> "There isn't enough space on this phone."
        PackageInstaller.STATUS_FAILURE_INCOMPATIBLE -> "This app doesn't run on this phone."
        PackageInstaller.STATUS_FAILURE_CONFLICT -> "The installed copy is signed by someone else, so Android refuses the update. Remove it first, then get this one. Its data goes with it."
        PackageInstaller.STATUS_FAILURE_BLOCKED -> "Android or Play Protect blocked this app. $text".trim()
        PackageInstaller.STATUS_FAILURE_INVALID -> "The file is damaged. $text".trim()
        else -> if ("VERIFICATION" in text.uppercase()) "Android couldn't confirm who made this app and refused it. $text" else "Android didn't install it. $text".trim()
    }

    private fun answer(key: String): PendingIntent {
        val i = Intent(DONE).setPackage(activity.packageName).putExtra(KEY, key)
        val f = PendingIntent.FLAG_UPDATE_CURRENT or if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0
        return PendingIntent.getBroadcast(activity, key.hashCode(), i, f)
    }

    @Command
    fun install(invoke: Invoke) {
        val file = File(invoke.parseArgs(PathArgs::class.java).path)
        if (!pm.canRequestPackageInstalls()) {
            invoke.reject("FluidStore isn't allowed to install apps yet.")
            return
        }
        work.execute { commit(invoke, file.path, file.length(), { pm.getPackageArchiveInfo(file.path, 0)?.packageName }) { file.inputStream() } }
    }

    /** Hands an app to Android and waits for its answer. `name` is what `cancel` knows it by. */
    private fun commit(invoke: Invoke, name: String, size: Long, pkg: () -> String?, data: () -> InputStream) {
        var key = ""
        try {
            val id = pkg()
            val params = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL)
            if (id != null) params.setAppPackageName(id)
            params.setInstallReason(PackageManager.INSTALL_REASON_USER)
            params.setSize(size)
            // Only counts for updates of apps FluidStore installed. Android asks for everything else.
            if (Build.VERSION.SDK_INT >= 31) params.setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED)
            val installer = pm.packageInstaller
            val n = installer.createSession(params)
            key = "session-$n"
            installer.openSession(n).use { s ->
                s.openWrite("base.apk", 0, size).use { o -> data().use { it.copyTo(o, 1 shl 17) }; s.fsync(o) }
                waiting[key] = invoke
                byFile[name] = key
                s.commit(answer(key).intentSender)
            }
        } catch (e: Exception) {
            end(key)
            invoke.reject(e.message ?: "Android didn't take the file.")
        }
    }

    @Command
    fun remove(invoke: Invoke) {
        val id = invoke.parseArgs(IdArgs::class.java).id
        val key = "remove-$id"
        waiting[key] = invoke
        try {
            pm.packageInstaller.uninstall(id, answer(key).intentSender)
        } catch (e: Exception) {
            end(key)
            invoke.reject(e.message ?: "Android didn't remove it.")
        }
    }

    // ---- opening ----

    @Command
    fun open(invoke: Invoke) {
        val i = launcher(invoke.parseArgs(IdArgs::class.java).id) ?: return invoke.reject("This app has nothing to open.")
        activity.startActivity(i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        invoke.resolve(JSObject())
    }

    /** Android's own page about an app, where the person switches its permissions. */
    @Command
    fun page(invoke: Invoke) {
        val id = invoke.parseArgs(IdArgs::class.java).id
        activity.startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:$id")).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        invoke.resolve(JSObject())
    }

    @Command
    fun view(invoke: Invoke) {
        val u = Uri.parse(invoke.parseArgs(UrlArgs::class.java).url)
        if (u.scheme !in listOf("https", "http", "market")) return invoke.reject("Only web links can be opened.")
        try {
            activity.startActivity(Intent(Intent.ACTION_VIEW, u).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
            invoke.resolve(JSObject())
        } catch (e: Exception) {
            invoke.reject(if (u.scheme == "market") "This phone has no Google Play or another store that takes this link." else "Nothing on this phone opens links.")
        }
    }

    // ---- web apps ----

    private val home: ShortcutManager? get() = activity.getSystemService(ShortcutManager::class.java)

    /** The browser web apps open in, the web apps that are apps, the ones that only have an icon, and whether this home screen takes icons. */
    @Command
    fun sites(invoke: Invoke) {
        val l = JSArray()
        runCatching { home?.pinnedShortcuts?.filter { it.isEnabled && it.id.startsWith("web:") }?.forEach { l.put(it.id.removePrefix("web:")) } }
        val apps = JSArray()
        for (a in pm.getInstalledApplications(PackageManager.GET_META_DATA)) if (a.packageName.startsWith(Maker.PREFIX))
            a.metaData?.getString("fluidstore.url")?.let { apps.put(JSObject().put("id", a.packageName).put("url", it).put("name", pm.getApplicationLabel(a).toString()).put("number", number(pm.getPackageInfo(a.packageName, 0))).put("browser", a.metaData.getString("fluidstore.browser") ?: "")) }
        for (a in pm.getInstalledApplications(PackageManager.GET_META_DATA)) if (a.packageName.startsWith(Sites.FULL))
            a.metaData?.getString("org.chromium.webapk.shell_apk.startUrl")?.let { apps.put(JSObject().put("id", a.packageName).put("url", it).put("name", pm.getApplicationLabel(a).toString()).put("number", 0).put("full", true)) }
        fun label(id: String) = runCatching { pm.getApplicationLabel(pm.getApplicationInfo(id, 0)).toString() }.getOrNull()
        val all = JSArray()
        for (id in Sites.all(activity)) all.put(JSObject().put("id", id).put("name", label(id) ?: id))
        val b = Sites.browser(activity)
        val name = b?.let { label(it) } ?: if (Sites.any(activity)) "your browser" else ""
        invoke.resolve(JSObject().put("apps", apps).put("pinned", l).put("browser", name).put("browsers", all).put("icons", runCatching { home?.isRequestPinShortcutSupported }.getOrNull() == true))
    }

    /** Makes an app of its own for a website and lets Android install it. */
    @Command
    fun make(invoke: Invoke) {
        val a = invoke.parseArgs(SiteArgs::class.java)
        if (!pm.canRequestPackageInstalls()) return invoke.reject("FluidStore isn't allowed to install apps yet.")
        work.execute {
            try {
                val app = Maker.make(activity, a.url, a.name, Sites.picture(a.icon, a.name), a.browser)
                commit(invoke, a.url, app.size.toLong(), { Maker.id(a.url) }) { app.inputStream() }
            } catch (e: Exception) {
                invoke.reject("The app couldn't be made. ${e.message ?: ""}".trim())
            }
        }
    }

    /** Android asks where the icon goes. It says when it was added, but not when someone declines. */
    @Command
    fun pin(invoke: Invoke) {
        val a = invoke.parseArgs(SiteArgs::class.java)
        val key = PIN + a.url
        work.execute {
            try {
                val h = home!!
                val s = ShortcutInfo.Builder(activity, Sites.id(a.url)).setShortLabel(a.name).setLongLabel(a.name)
                    .setIcon(Icon.createWithAdaptiveBitmap(Sites.picture(a.icon, a.name))).setIntent(Sites.intent(activity, a.url, a.name)).build()
                if (h.pinnedShortcuts.any { it.id == s.id }) {
                    // Its icon is still there from before. It only has to work again.
                    h.enableShortcuts(listOf(s.id)); h.updateShortcuts(listOf(s))
                    return@execute invoke.resolve(JSObject())
                }
                waiting[key] = invoke
                val done = Intent(DONE).setPackage(activity.packageName).putExtra(KEY, key).putExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_SUCCESS)
                val tell = PendingIntent.getBroadcast(activity, key.hashCode(), done, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
                shown.add(key)
                activity.runOnUiThread {
                    try { if (!h.requestPinShortcut(s, tell.intentSender)) end(key)?.reject("Your home screen doesn't take new icons from apps.") }
                    catch (e: Exception) { end(key)?.reject("Android couldn't show its question. Try again.") }
                }
            } catch (e: Exception) {
                end(key)
                invoke.reject(e.message ?: "The icon couldn't be added.")
            }
        }
    }

    /** No app may take an icon off the home screen. It turns gray and says why, until someone drags it away. */
    @Command
    fun unpin(invoke: Invoke) {
        val url = invoke.parseArgs(SiteArgs::class.java).url
        val there = runCatching {
            val h = home!!
            h.pinnedShortcuts.any { it.id == Sites.id(url) }.also { if (it) h.disableShortcuts(listOf(Sites.id(url)), "This icon isn't used any more. Drag it away.") }
        }.getOrDefault(false)
        invoke.resolve(JSObject().put("value", there))
    }

    @Command
    fun site(invoke: Invoke) {
        val a = invoke.parseArgs(SiteArgs::class.java)
        if (!Sites.any(activity)) return invoke.reject("This phone has no browser. Get one first, then try again.")
        val app = launcher(Maker.id(a.url))?.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        activity.startActivity(app ?: Sites.intent(activity, a.url, a.name))
        invoke.resolve(JSObject())
    }

    /** A normal page in one browser, where its menu can install the site. */
    @Command
    fun visit(invoke: Invoke) {
        val a = invoke.parseArgs(SiteArgs::class.java)
        val u = Uri.parse(a.url)
        if (u.scheme != "https") return invoke.reject("Only web links can be opened.")
        try {
            activity.startActivity(Intent(Intent.ACTION_VIEW, u).addCategory(Intent.CATEGORY_BROWSABLE).setPackage(a.browser).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
            invoke.resolve(JSObject())
        } catch (e: Exception) {
            invoke.reject("That browser isn't on this phone any more. Choose another one.")
        }
    }

    // ---- files the person picks ----

    @Command
    fun save(invoke: Invoke) {
        val a = invoke.parseArgs(SaveArgs::class.java)
        val i = Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("application/json").putExtra(Intent.EXTRA_TITLE, a.name)
        startActivityForResult(invoke, i, "saved")
    }

    @ActivityCallback
    fun saved(invoke: Invoke, r: ActivityResult) {
        val u = r.data?.data
        if (r.resultCode != Activity.RESULT_OK || u == null) return invoke.resolve(JSObject().put("value", ""))
        try {
            activity.contentResolver.openOutputStream(u, "wt")!!.use { it.write(invoke.parseArgs(SaveArgs::class.java).text.toByteArray()) }
            invoke.resolve(JSObject().put("value", "saved"))
        } catch (e: Exception) {
            invoke.reject("The file couldn't be saved.")
        }
    }

    @Command
    fun pick(invoke: Invoke) {
        startActivityForResult(invoke, Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*"), "picked")
    }

    @ActivityCallback
    fun picked(invoke: Invoke, r: ActivityResult) {
        val u = r.data?.data
        if (r.resultCode != Activity.RESULT_OK || u == null) return invoke.resolve(JSObject())
        try {
            val b = activity.contentResolver.openInputStream(u)!!.use { s ->
                val o = ByteArrayOutputStream(); val buf = ByteArray(1 shl 16)
                while (true) { val n = s.read(buf); if (n < 0) break; o.write(buf, 0, n); if (o.size() > 8 shl 20) throw IllegalStateException("big") }
                o.toByteArray()
            }
            invoke.resolve(JSObject().put("text", String(b)))
        } catch (e: Exception) {
            invoke.reject(if (e.message == "big") "That file is too big to be a setup or a catalog." else "That file couldn't be read.")
        }
    }

    companion object {
        private const val DONE = "io.github.lin8x.fluidstore.INSTALL_RESULT"
        private const val KEY = "fluidstore.key"
        private const val PIN = "pin-"
        private const val PATIENCE = 120_000L
    }
}
