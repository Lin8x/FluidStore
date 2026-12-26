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
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.drawable.ColorDrawable
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.util.Base64
import android.webkit.WebView
import androidx.activity.ComponentActivity
import androidx.activity.OnBackPressedCallback
import androidx.activity.result.ActivityResult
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
import java.security.MessageDigest
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.Executors

@InvokeArg class PathArgs { lateinit var path: String }
@InvokeArg class IdArgs { lateinit var id: String }
@InvokeArg class UrlArgs { lateinit var url: String }
@InvokeArg class SaveArgs { lateinit var name: String; lateinit var text: String }
@InvokeArg class BarsArgs { lateinit var color: String; var dark: Boolean = true }

/** Android's own installer, app list and file picker, for the Rust side of FluidStore. */
@TauriPlugin
class PhonePlugin(private val activity: Activity) : Plugin(activity) {
    private val work = Executors.newFixedThreadPool(3)
    private val pm: PackageManager get() = activity.packageManager

    // ---- the window ----

    override fun load(webView: WebView) {
        val filter = IntentFilter(DONE)
        ContextCompat.registerReceiver(activity, results, filter, ContextCompat.RECEIVER_NOT_EXPORTED)
        // Keep the page clear of the status bar, the navigation bar, cutouts and the keyboard.
        ViewCompat.setOnApplyWindowInsetsListener(webView) { v, all ->
            val i = all.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout() or WindowInsetsCompat.Type.ime())
            (v.layoutParams as? android.view.ViewGroup.MarginLayoutParams)?.let {
                it.setMargins(i.left, i.top, i.right, i.bottom)
                v.layoutParams = it
            }
            WindowInsetsCompat.CONSUMED
        }
        // Back goes back inside FluidStore first, and leaves it on the first page.
        (activity as? ComponentActivity)?.onBackPressedDispatcher?.addCallback(object : OnBackPressedCallback(true) {
            override fun handleOnBackPressed() {
                webView.evaluateJavascript("window.FS && FS.phoneBack ? FS.phoneBack() : false") { if (it != "true") activity.moveTaskToBack(true) }
            }
        })
    }

    /** The bars around the page take the color of the theme. */
    @Command
    fun bars(invoke: Invoke) {
        val a = invoke.parseArgs(BarsArgs::class.java)
        activity.runOnUiThread {
            runCatching {
                activity.window.setBackgroundDrawable(ColorDrawable(Color.parseColor(a.color)))
                activity.window.decorView.setBackgroundColor(Color.parseColor(a.color))
                WindowCompat.getInsetsController(activity.window, activity.window.decorView).apply {
                    isAppearanceLightStatusBars = !a.dark
                    isAppearanceLightNavigationBars = !a.dark
                }
            }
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

    @Command
    fun list(invoke: Invoke) {
        work.execute {
            try {
                val flag = if (Build.VERSION.SDK_INT >= 28) PackageManager.GET_SIGNING_CERTIFICATES else @Suppress("DEPRECATION") PackageManager.GET_SIGNATURES
                val out = JSArray()
                for (p in pm.getInstalledPackages(flag)) {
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
                val b = Bitmap.createBitmap(144, 144, Bitmap.Config.ARGB_8888)
                d.setBounds(0, 0, 144, 144)
                d.draw(Canvas(b))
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

    private val results = object : BroadcastReceiver() {
        override fun onReceive(c: Context, i: Intent) {
            val key = i.getStringExtra(KEY) ?: return
            when (val s = i.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)) {
                PackageInstaller.STATUS_PENDING_USER_ACTION -> {
                    @Suppress("DEPRECATION")
                    val ask = i.getParcelableExtra<Intent>(Intent.EXTRA_INTENT)
                    if (ask == null) waiting.remove(key)?.reject("Android didn't show its question.")
                    else activity.startActivity(ask.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
                }
                PackageInstaller.STATUS_SUCCESS -> waiting.remove(key)?.resolve(JSObject().put("value", i.getStringExtra(PackageInstaller.EXTRA_PACKAGE_NAME) ?: ""))
                PackageInstaller.STATUS_FAILURE_ABORTED -> waiting.remove(key)?.reject("stopped")
                else -> waiting.remove(key)?.reject(why(s, i.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE) ?: ""))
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
            activity.startActivity(Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:" + activity.packageName)))
            invoke.reject("Allow FluidStore to install apps on the page that just opened, then come back and try again.")
            return
        }
        work.execute {
            var key = ""
            try {
                val id = pm.getPackageArchiveInfo(file.path, 0)?.packageName
                val params = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL)
                if (id != null) params.setAppPackageName(id)
                params.setInstallReason(PackageManager.INSTALL_REASON_USER)
                params.setSize(file.length())
                // Only counts for updates of apps FluidStore installed. Android asks for everything else.
                if (Build.VERSION.SDK_INT >= 31) params.setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED)
                val installer = pm.packageInstaller
                val n = installer.createSession(params)
                key = "session-$n"
                installer.openSession(n).use { s ->
                    s.openWrite("base.apk", 0, file.length()).use { o -> file.inputStream().use { it.copyTo(o, 1 shl 17) }; s.fsync(o) }
                    waiting[key] = invoke
                    s.commit(answer(key).intentSender)
                }
            } catch (e: Exception) {
                waiting.remove(key)
                invoke.reject(e.message ?: "Android didn't take the file.")
            }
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
            waiting.remove(key)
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
    }
}
