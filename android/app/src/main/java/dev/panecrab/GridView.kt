package dev.panecrab

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Typeface
import android.util.SparseArray
import android.view.GestureDetector
import android.view.HapticFeedbackConstants
import android.view.MotionEvent
import android.view.View
import android.widget.OverScroller
import kotlin.math.abs
import kotlin.math.min
import kotlin.math.roundToInt

/** Paints the character grid and turns touches into cells. Frames, bars and blocks are drawn by hand so they join up. */
@SuppressLint("ViewConstructor")
class GridView(context: Context, private val afterInput: () -> Unit) : View(context) {
    private class Glyph(val text: String, val size: Float, val cells: Int)

    private val dp = resources.displayMetrics.density
    private val faces = arrayOf(
        Typeface.createFromAsset(context.assets, "iosevka-regular.ttf"),
        Typeface.createFromAsset(context.assets, "iosevka-bold.ttf"),
    )
    private val ink = Paint(Paint.ANTI_ALIAS_FLAG).apply { textAlign = Paint.Align.CENTER }
    private val fill = Paint()
    private val line = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE }
    private val path = Path()
    private val glyphs = arrayOf(SparseArray<Glyph>(), SparseArray<Glyph>())

    private var cols = 0
    private var rows = 0
    private var cells = IntArray(0)
    private var left = 0f
    private var top = 0f
    private var cw = 1f
    private var ch = 1f
    private var font = 1f
    private var base = 0f
    private var imePx = 0

    private val wake = Runnable { invalidate() }
    private val pump = Runnable { afterInput() }

    /** Where the last tap landed, for the opening animation. */
    var touchY = 0f
        private set

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) = measureGrid()

    override fun setPadding(left: Int, top: Int, right: Int, bottom: Int) {
        if (left == paddingLeft && top == paddingTop && right == paddingRight && bottom == paddingBottom) return
        super.setPadding(left, top, right, bottom)
        measureGrid()
    }

    fun setIme(px: Int) {
        imePx = px
        if (rows > 0) Core.ime(if (px > 0) ((px - paddingBottom) / ch).roundToInt() else 0)
        invalidate()
    }

    private fun measureGrid() {
        val side = 6 * dp
        val w = width - paddingLeft - paddingRight - side * 2
        val h = height - paddingTop - paddingBottom.toFloat()
        if (w <= 0 || h <= 0) return
        cols = (w / (8.7f * dp)).roundToInt().coerceIn(36, 400)
        rows = (h / (24 * dp)).roundToInt().coerceIn(12, 400)
        cw = w / cols
        ch = h / rows
        left = paddingLeft + side
        top = paddingTop.toFloat()
        ink.typeface = faces[0]
        ink.textSize = 100f
        font = min(cw / (ink.measureText("0") / 100f), ch * 0.8f)
        ink.textSize = font
        val m = ink.fontMetrics
        base = (ch - m.ascent - m.descent) / 2
        glyphs.forEach { it.clear() }
        cells = IntArray(cols * rows * 3)
        Core.resize(cols, rows)
        setIme(imePx)
    }

    private fun glyph(cp: Int, bold: Int): Glyph = glyphs[bold][cp] ?: run {
        val s = String(Character.toChars(cp))
        ink.typeface = faces[bold]
        ink.textSize = font
        // letters outside the font come from the system and can be any width
        val w = ink.measureText(s)
        val n = if (w > cw * 1.35f) 2 else 1
        Glyph(s, if (w > cw * n * 1.05f) font * cw * n / w else font, n).also { glyphs[bold].put(cp, it) }
    }

    private fun gx(i: Int) = (left + i * cw).roundToInt().toFloat()
    private fun gy(i: Int) = (top + i * ch).roundToInt().toFloat()

    override fun onDraw(c: Canvas) {
        if (cells.isEmpty()) return
        val moving = Core.draw(System.currentTimeMillis(), cells)
        val bg = (Core.theme() shr 8).toInt()
        c.drawColor(bg)
        for (y in 0 until rows) {
            var x = 0
            while (x < cols) {
                val b = cells[(y * cols + x) * 3 + 2]
                val from = x
                while (x < cols && cells[(y * cols + x) * 3 + 2] == b) x++
                if (b != bg) {
                    fill.color = b
                    c.drawRect(gx(from), gy(y), gx(x), gy(y + 1), fill)
                }
            }
        }
        for (y in 0 until rows) for (x in 0 until cols) {
            val i = (y * cols + x) * 3
            val cp = cells[i] and 0xffffff
            if (cp != 32) cell(c, x, y, cp, cells[i] ushr 24, cells[i + 1])
        }
        removeCallbacks(wake)
        if (moving) {
            postInvalidateOnAnimation()
        } else {
            val next = Core.nextWake()
            if (next >= 0) postDelayed(wake, next + 10)
        }
        // drawing can finish an undo or ask for an icon
        removeCallbacks(pump)
        post(pump)
    }

    private fun cell(c: Canvas, x: Int, y: Int, cp: Int, bold: Int, color: Int) {
        val x0 = gx(x)
        val x1 = gx(x + 1)
        val y0 = gy(y)
        val y1 = gy(y + 1)
        val mx = (x0 + x1) / 2
        val my = (y0 + y1) / 2
        fill.color = color
        when (cp) {
            '█'.code -> c.drawRect(x0, y0, x1, y1, fill)
            '▀'.code -> c.drawRect(x0, y0, x1, my.toInt().toFloat(), fill)
            '▄'.code -> c.drawRect(x0, my.toInt().toFloat(), x1, y1, fill)
            '━'.code -> c.drawRect(x0, (my - 4 * dp).roundToInt().toFloat(), x1, (my + 4 * dp).roundToInt().toFloat(), fill)
            '┃'.code -> c.drawRect(mx - 2.2f * dp, y0, mx + 2.2f * dp, y1, fill)
            '─'.code, '│'.code, '╭'.code, '╮'.code, '╰'.code, '╯'.code -> {
                line.color = color
                line.strokeWidth = (if (bold == 1) 2f else 1.2f) * dp
                when (cp) {
                    '─'.code -> c.drawLine(x0, my, x1, my, line)
                    '│'.code -> c.drawLine(mx, y0, mx, y1, line)
                    else -> {
                        val down = cp == '╭'.code || cp == '╮'.code
                        val right = cp == '╭'.code || cp == '╰'.code
                        val ex = if (right) x1 else x0
                        val r = cw / 2
                        path.rewind()
                        path.moveTo(mx, if (down) y1 else y0)
                        path.lineTo(mx, if (down) my + r else my - r)
                        path.quadTo(mx, my, ex, my)
                        c.drawPath(path, line)
                    }
                }
            }
            in 0x2800..0x28ff -> {
                val bits = cp - 0x2800
                ink.color = color
                for (d in 0 until 8) if (bits shr d and 1 == 1) {
                    val col = if (d < 3 || d == 6) 0 else 1
                    val row = if (d > 5) 3 else d % 3
                    c.drawCircle(x0 + cw * (0.27f + 0.46f * col), y0 + ch * (0.14f + 0.24f * row), 1.4f * dp, ink)
                }
            }
            else -> {
                val g = glyph(cp, bold)
                ink.typeface = faces[bold]
                ink.textSize = g.size
                ink.color = color
                c.drawText(g.text, x0 + cw * g.cells / 2, y0 + base, ink)
            }
        }
    }

    // ------------------------------------------------------------------ touch

    private val scroller = OverScroller(context)
    private var downX = 0
    private var downY = 0
    private var axis = 0
    private var rest = 0f
    private var flingY = 0

    private val gestures = GestureDetector(context, object : GestureDetector.SimpleOnGestureListener() {
        override fun onDown(e: MotionEvent): Boolean {
            scroller.forceFinished(true)
            downX = ((e.x - left) / cw).toInt()
            downY = ((e.y - top) / ch).toInt()
            axis = 0
            rest = 0f
            return true
        }

        override fun onSingleTapUp(e: MotionEvent): Boolean {
            touchY = e.y
            performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP)
            Core.tap(downX, downY)
            done()
            return true
        }

        override fun onLongPress(e: MotionEvent) {
            if (axis != 0) return
            touchY = e.y
            performHapticFeedback(HapticFeedbackConstants.LONG_PRESS)
            Core.longPress(downX, downY)
            done()
        }

        override fun onScroll(a: MotionEvent?, b: MotionEvent, dx: Float, dy: Float): Boolean {
            if (axis == 0) axis = if (abs(dx) > abs(dy)) 1 else 2
            if (axis == 2) scrollBy(dy)
            return true
        }

        override fun onFling(a: MotionEvent?, b: MotionEvent, vx: Float, vy: Float): Boolean {
            if (axis != 2) return false
            flingY = 0
            scroller.fling(0, 0, 0, -vy.toInt(), 0, 0, -1_000_000, 1_000_000)
            postInvalidateOnAnimation()
            return true
        }
    })

    private fun scrollBy(dy: Float) {
        rest += dy
        val step = ch * 2
        val n = (rest / step).toInt()
        if (n != 0) {
            rest -= n * step
            Core.scroll(downX, downY, n)
            done()
        }
    }

    override fun computeScroll() {
        if (scroller.computeScrollOffset()) {
            val y = scroller.currY
            scrollBy((y - flingY).toFloat())
            flingY = y
            postInvalidateOnAnimation()
        }
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(e: MotionEvent): Boolean {
        gestures.onTouchEvent(e)
        if (e.actionMasked == MotionEvent.ACTION_UP && axis == 1) {
            val dx = e.x - (left + (downX + 0.5f) * cw)
            if (abs(dx) > 48 * dp) {
                performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
                Core.swipe(downX, downY, if (dx < 0) -1 else 1)
                done()
            }
        }
        return true
    }

    fun done() {
        afterInput()
        invalidate()
    }
}
