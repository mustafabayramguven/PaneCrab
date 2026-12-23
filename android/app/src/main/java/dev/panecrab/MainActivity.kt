package dev.panecrab

import android.annotation.SuppressLint
import android.app.Activity
import android.content.Intent
import android.content.pm.LauncherApps
import android.graphics.Color
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.UserHandle
import android.text.Editable
import android.text.InputType
import android.text.TextWatcher
import android.view.KeyEvent
import android.view.View
import android.view.WindowInsets
import android.view.WindowInsetsController
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputMethodManager
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.Toast
import android.window.OnBackInvokedDispatcher
import java.util.concurrent.Executors

/** The home screen: hands events to the core and carries out what it asks for. */
class MainActivity : Activity() {
    private val main = Handler(Looper.getMainLooper())
    private val work = Executors.newSingleThreadExecutor()
    private lateinit var phone: Phone
    private lateinit var grid: GridView
    private lateinit var input: EditText
    private var typing = false
    private var shown = false
    private var look = -1L

    private val beat = object : Runnable {
        override fun run() {
            phone.sample()
            grid.invalidate()
            main.postDelayed(this, 2000)
        }
    }
    private val readNotifs = Runnable {
        Core.notifs(Notifs.read(this))
        grid.invalidate()
    }

    private val appsChanged = object : LauncherApps.Callback() {
        override fun onPackageRemoved(p: String?, u: UserHandle?) = loadApps()
        override fun onPackageAdded(p: String?, u: UserHandle?) = loadApps()
        override fun onPackageChanged(p: String?, u: UserHandle?) = loadApps()
        override fun onPackagesAvailable(p: Array<out String>?, u: UserHandle?, r: Boolean) = loadApps()
        override fun onPackagesUnavailable(p: Array<out String>?, u: UserHandle?, r: Boolean) = loadApps()
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        phone = Phone(applicationContext)
        Core.load(getPreferences(MODE_PRIVATE).getString("state", "").orEmpty())

        grid = GridView(this) { pump() }
        input = EditText(this).apply {
            alpha = 0f
            background = null
            isCursorVisible = false
            imeOptions = EditorInfo.IME_ACTION_GO or EditorInfo.IME_FLAG_NO_EXTRACT_UI or EditorInfo.IME_FLAG_NO_FULLSCREEN
            addTextChangedListener(object : TextWatcher {
                override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) = Unit
                override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) = Unit
                override fun afterTextChanged(s: Editable?) {
                    if (typing) {
                        Core.query(s.toString())
                        grid.done()
                    }
                }
            })
            setOnEditorActionListener { _, _, e ->
                // a hardware Enter arrives as a key press too; that one is handled in dispatchKeyEvent
                if (e == null) press("Enter")
                true
            }
        }
        val root = FrameLayout(this)
        root.addView(input, FrameLayout.LayoutParams(1, 1))
        root.addView(grid, FrameLayout.LayoutParams(-1, -1))
        root.setOnApplyWindowInsetsListener { _, w -> insets(w) }
        setContentView(root)
        edgeToEdge()
        paintBars()

        if (Build.VERSION.SDK_INT >= 33) {
            onBackInvokedDispatcher.registerOnBackInvokedCallback(OnBackInvokedDispatcher.PRIORITY_DEFAULT) { goBack() }
        }
        phone.launcher.registerCallback(appsChanged, main)
        phone.perms()
        phone.sample()
        loadApps()
    }

    override fun onDestroy() {
        phone.launcher.unregisterCallback(appsChanged)
        main.removeCallbacksAndMessages(null)
        work.shutdown()
        super.onDestroy()
    }

    override fun onStart() {
        super.onStart()
        shown = true
        phone.perms()
        Notifs.changed = {
            main.removeCallbacks(readNotifs)
            main.postDelayed(readNotifs, 80)
        }
        readNotifs.run()
        loadUsage()
    }

    override fun onResume() {
        super.onResume()
        // the role dialog does not stop this screen, so look again here
        phone.perms()
        main.removeCallbacks(beat)
        beat.run()
    }

    override fun onPause() {
        main.removeCallbacks(beat)
        phone.pause()
        super.onPause()
    }

    override fun onStop() {
        shown = false
        Notifs.changed = null
        main.removeCallbacks(readNotifs)
        Core.flush()
        pump()
        super.onStop()
    }

    override fun onNewIntent(i: Intent) {
        super.onNewIntent(i)
        if (i.hasCategory(Intent.CATEGORY_HOME)) {
            Core.home()
            grid.done()
        }
    }

    private fun goBack() {
        // on the bare home screen Back does nothing
        if (Core.back()) grid.done()
    }

    @Deprecated("Only called before Android 13")
    override fun onBackPressed() = goBack()

    // ------------------------------------------------------------------ data

    private fun loadApps() {
        if (work.isShutdown) return
        work.execute {
            val rows = phone.readApps()
            main.post {
                if (isDestroyed) return@post
                Core.apps(rows)
                grid.invalidate()
                loadUsage()
            }
        }
    }

    private fun loadUsage() {
        if (work.isShutdown || !phone.canReadUsage()) return
        work.execute {
            val rows = try {
                phone.readUsage()
            } catch (_: Exception) {
                ""
            }
            main.post {
                if (isDestroyed) return@post
                Core.usage(rows)
                grid.invalidate()
            }
        }
    }

    // ------------------------------------------------------------------ actions from the core

    private fun pump() {
        // carrying out one action can queue another
        while (true) {
            val batch = Core.actions() ?: break
            for (a in batch.split(Core.ACTIONS)) {
                val f = a.split(Core.FS, limit = 2)
                act(f[0], f.getOrElse(1) { "" })
            }
        }
        if (Core.theme() != look) paintBars()
    }

    private fun act(what: String, arg: String) {
        when (what) {
            "open" -> if (!phone.open(arg, grid)) toast("Uygulama açılamadı")
            "info" -> phone.info(arg)
            "uninstall" -> phone.uninstall(arg)
            "shortcuts" -> {
                Core.shortcuts(arg, phone.shortcuts(arg))
                grid.invalidate()
            }
            "shortcut" -> phone.openShortcut(arg.substringBefore(Core.FS), arg.substringAfter(Core.FS))
            "icon" -> if (!work.isShutdown) work.execute {
                val px = phone.icon(arg) ?: return@execute
                main.post {
                    Core.icon(arg, px)
                    grid.invalidate()
                }
            }
            "notif" -> Notifs.open(this, arg)
            "dismiss" -> Notifs.dismiss(arg)
            "notifs" -> readNotifs.run()
            "reply" -> if (!Notifs.reply(this, arg.substringBefore(Core.FS), arg.substringAfter(Core.FS))) toast("Yanıt gönderilemedi")
            "settings" -> phone.settings(arg)
            "kbd" -> keyboard(arg == "1")
            "save" -> getPreferences(MODE_PRIVATE).edit().putString("state", arg).apply()
        }
    }

    private fun toast(s: String) = Toast.makeText(this, s, Toast.LENGTH_SHORT).show()

    // ------------------------------------------------------------------ keyboard

    private fun keyboard(on: Boolean) {
        val imm = getSystemService(InputMethodManager::class.java)
        if (on) {
            if (!typing) {
                input.setText("")
                input.inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
                typing = true
            }
            input.requestFocus()
            input.post { imm.showSoftInput(input, 0) }
        } else {
            typing = false
            imm.hideSoftInputFromWindow(input.windowToken, 0)
            input.clearFocus()
        }
    }

    private fun press(k: String) {
        Core.key(k)
        grid.done()
    }

    override fun dispatchKeyEvent(e: KeyEvent): Boolean {
        val name = when (e.keyCode) {
            KeyEvent.KEYCODE_ENTER, KeyEvent.KEYCODE_NUMPAD_ENTER, KeyEvent.KEYCODE_DPAD_CENTER -> "Enter"
            KeyEvent.KEYCODE_ESCAPE -> "Esc"
            KeyEvent.KEYCODE_DPAD_UP -> "Up"
            KeyEvent.KEYCODE_DPAD_DOWN -> "Down"
            KeyEvent.KEYCODE_DPAD_LEFT -> if (typing) null else "Left"
            KeyEvent.KEYCODE_DPAD_RIGHT -> if (typing) null else "Right"
            KeyEvent.KEYCODE_TAB -> "Tab"
            else -> e.unicodeChar.takeIf { !typing && it > 32 && !e.isCtrlPressed && !e.isMetaPressed }?.toChar()?.toString()
        } ?: return super.dispatchKeyEvent(e)
        if (e.action == KeyEvent.ACTION_DOWN) press(name)
        return true
    }

    // ------------------------------------------------------------------ window

    @Suppress("DEPRECATION")
    private fun edgeToEdge() {
        window.statusBarColor = Color.TRANSPARENT
        window.navigationBarColor = Color.TRANSPARENT
        window.isNavigationBarContrastEnforced = false
        if (Build.VERSION.SDK_INT >= 30) {
            window.setDecorFitsSystemWindows(false)
        } else {
            window.decorView.systemUiVisibility = View.SYSTEM_UI_FLAG_LAYOUT_STABLE or
                View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION or View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
        }
    }

    @Suppress("DEPRECATION")
    private fun insets(w: WindowInsets): WindowInsets {
        if (Build.VERSION.SDK_INT >= 30) {
            val b = w.getInsets(WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout())
            grid.setPadding(b.left, b.top, b.right, b.bottom)
            grid.setIme(w.getInsets(WindowInsets.Type.ime()).bottom)
            return WindowInsets.CONSUMED
        }
        grid.setPadding(w.stableInsetLeft, w.stableInsetTop, w.stableInsetRight, w.stableInsetBottom)
        return w.consumeSystemWindowInsets()
    }

    @Suppress("DEPRECATION")
    private fun paintBars() {
        look = Core.theme()
        val light = look and 1L == 1L
        window.decorView.setBackgroundColor((look shr 8).toInt())
        if (Build.VERSION.SDK_INT >= 30) {
            val both = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS or WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS
            window.insetsController?.setSystemBarsAppearance(if (light) both else 0, both)
        } else {
            val both = View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR or View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR
            val v = window.decorView
            v.systemUiVisibility = if (light) v.systemUiVisibility or both else v.systemUiVisibility and both.inv()
        }
    }
}
