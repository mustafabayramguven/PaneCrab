package dev.panecrab

/** The Rust side (core/src/lib.rs). All calls on the main thread. Lists are text: fields split by [FS], records by [RS]. */
object Core {
    const val FS = '\u001f'
    const val RS = '\u001e'
    const val ACTIONS = '\u001d'

    init {
        System.loadLibrary("panecrab_core")
    }

    @JvmStatic external fun load(state: String)
    /** id, name, category, system (0/1) */
    @JvmStatic external fun apps(rows: String)
    /** key, package, app name, text, time, can reply (0/1) */
    @JvmStatic external fun notifs(rows: String)
    /** package, ms today, last used */
    @JvmStatic external fun usage(rows: String)
    @JvmStatic external fun sys(time: String, date: String, alarm: String, net: String, battery: Int, charging: Boolean, ramUsed: Float, ramTotal: Float)
    @JvmStatic external fun net(bytesPerSecond: Long)
    @JvmStatic external fun perms(home: Boolean, notif: Boolean, usage: Boolean)
    /** 32×32 ARGB */
    @JvmStatic external fun icon(id: String, px: IntArray)
    /** shortcut id, label */
    @JvmStatic external fun shortcuts(id: String, rows: String)

    @JvmStatic external fun query(text: String)
    @JvmStatic external fun key(name: String)
    @JvmStatic external fun tap(x: Int, y: Int)
    @JvmStatic external fun longPress(x: Int, y: Int)
    @JvmStatic external fun scroll(x: Int, y: Int, items: Int)
    @JvmStatic external fun swipe(x: Int, y: Int, dir: Int)
    @JvmStatic external fun back(): Boolean
    @JvmStatic external fun home()
    @JvmStatic external fun flush()

    @JvmStatic external fun resize(cols: Int, rows: Int)
    /** Rows covered by the on-screen keyboard. */
    @JvmStatic external fun ime(rows: Int)
    /** Three ints per cell: code point | bold << 24, foreground, background. True while something moves. */
    @JvmStatic external fun draw(now: Long, out: IntArray): Boolean
    /** ms until the screen changes on its own, or -1. */
    @JvmStatic external fun nextWake(): Long
    /** What to do on the Android side, split by [ACTIONS], or null. */
    @JvmStatic external fun actions(): String?
    /** background << 8 | 1 for a light theme */
    @JvmStatic external fun theme(): Long
}
