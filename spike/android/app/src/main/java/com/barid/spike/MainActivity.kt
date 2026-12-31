package com.barid.spike

import android.app.Activity
import android.content.Intent
import android.graphics.Color
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.OpenableColumns
import android.util.Log
import android.util.TypedValue
import android.view.View
import android.view.ViewGroup
import android.widget.Button
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView

/**
 * One screen, both directions: what this phone is advertising, what it is
 * receiving, and what it can send. The transfer work lives in Barid.kt so it keeps
 * running when this screen goes away.
 *
 * The look is the identity kit: paper, ink, one red, hairline rules, square
 * corners, no shadows and no glass.
 */
class MainActivity : Activity() {

    private lateinit var device: TextView
    private lateinit var receiveTitle: TextView
    private lateinit var receiveDetail: TextView
    private lateinit var receivePath: TextView
    private lateinit var peersBox: LinearLayout
    private lateinit var sendState: TextView
    private lateinit var sendFileButton: Button
    private lateinit var sendTestButton: Button
    private lateinit var stopButton: Button

    private val observer: (Barid.State) -> Unit = { state -> render(state) }
    private var selected: Barid.Peer? = null

    private val paper = 0xFFF3ECE0.toInt()
    private val ink = 0xFF181310.toInt()
    private val red = 0xFFA33A2B.toInt()
    private val white = 0xFFFFFFFF.toInt()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        window.statusBarColor = paper
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M) {
            @Suppress("DEPRECATION")
            window.decorView.systemUiVisibility = View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR
        }

        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(paper)
            setPadding(dp(28), dp(40), dp(28), dp(40))
        }

        // The kit's own lockup: the mark and the Arabic wordmark as drawn, not typeset.
        root.addView(
            ImageView(this).apply {
                setImageResource(R.drawable.ic_barid_lockup)
                adjustViewBounds = true
                layoutParams = LinearLayout.LayoutParams(dp(128), ViewGroup.LayoutParams.WRAP_CONTENT)
            },
        )
        device = TextView(this).apply {
            textSize = 13f
            setTextColor(ink)
            setPadding(0, dp(12), 0, 0)
        }
        root.addView(device)
        root.addView(rule())

        root.addView(label("RECEIVE"))
        receiveTitle = TextView(this).apply { textSize = 20f; setTextColor(ink) }
        receiveDetail = TextView(this).apply { textSize = 14f; setTextColor(ink); setPadding(0, dp(4), 0, 0) }
        receivePath = TextView(this).apply { textSize = 13f; setTextColor(red); setPadding(0, dp(4), 0, 0) }
        root.addView(receiveTitle)
        root.addView(receiveDetail)
        root.addView(receivePath)

        root.addView(rule())
        root.addView(label("PHONES ON THIS NETWORK"))
        peersBox = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        root.addView(peersBox)

        root.addView(rule())
        root.addView(label("SEND"))
        sendFileButton = secondary("Send a file") { pickFile() }
        sendTestButton = secondary("Send a 100 MB test file") { sendTest() }
        sendState = TextView(this).apply { textSize = 13f; setTextColor(ink); setPadding(0, dp(10), 0, 0) }
        root.addView(sendFileButton)
        root.addView(sendTestButton)
        root.addView(sendState)

        root.addView(rule())
        stopButton = secondary("Stop listening") {
            Barid.stop(this@MainActivity)
            render(Barid.state)
        }
        root.addView(stopButton)

        val note = TextView(this).apply {
            textSize = 12f
            setTextColor(ink)
            setPadding(0, dp(18), 0, 0)
            setText(
                "Both phones must be on the same Wi-Fi network. Guest networks and " +
                    "networks with client isolation block phones from reaching each other, " +
                    "and nothing in the app can work around that.",
            )
        }
        root.addView(note)

        setContentView(ScrollView(this).apply { setBackgroundColor(paper); addView(root) })

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            requestPermissions(arrayOf(android.Manifest.permission.POST_NOTIFICATIONS), 1)
        }

        Barid.observe(observer)
        Barid.start(this)
    }

    override fun onDestroy() {
        Barid.removeObserver(observer)
        super.onDestroy()
    }

    private fun dp(value: Int): Int =
        TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_DIP, value.toFloat(), resources.displayMetrics).toInt()

    private fun rule(): View = View(this).apply {
        setBackgroundColor(ink)
        layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(1)).apply {
            topMargin = dp(18)
        }
    }

    private fun label(text: String): TextView = TextView(this).apply {
        this.text = text
        textSize = 11f
        letterSpacing = 0.12f
        setTextColor(ink)
        setPadding(0, dp(14), 0, dp(6))
    }

    private fun secondary(text: String, onClick: () -> Unit): Button = Button(this).apply {
        this.text = text
        isAllCaps = false
        letterSpacing = 0.02f
        setTextColor(ink)
        setBackgroundResource(R.drawable.button_secondary)
        stateListAnimator = null
        elevation = 0f
        layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(48)).apply {
            topMargin = dp(8)
        }
        setOnClickListener { onClick() }
    }

    private fun primary(text: String, onClick: () -> Unit): Button = Button(this).apply {
        this.text = text
        isAllCaps = false
        letterSpacing = 0.02f
        setTextColor(white)
        setBackgroundResource(R.drawable.button_primary)
        stateListAnimator = null
        elevation = 0f
        layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(48)).apply {
            topMargin = dp(8)
        }
        setOnClickListener { onClick() }
    }

    private fun render(state: Barid.State) {
        device.text = if (state.listening) {
            "advertising as ${state.deviceName}"
        } else {
            "not advertising yet"
        }

        receiveTitle.text = when (state.receive) {
            "waiting" -> "Waiting for a phone to send something"
            "receiving" -> "Receiving"
            "verifying" -> "Verifying the file"
            "unpacking" -> "Unpacking the file"
            "done" -> "Received and verified"
            "failed" -> "Failed"
            else -> "Idle"
        }
        receiveTitle.setTextColor(if (state.receive == "done") red else ink)
        receiveDetail.text = state.receiveDetail
        receiveDetail.setTextColor(if (state.receive == "failed") red else ink)
        receivePath.text = state.receivePath
        receivePath.visibility = if (state.receivePath.isBlank()) View.GONE else View.VISIBLE

        peersBox.removeAllViews()
        if (state.peers.isEmpty()) {
            peersBox.addView(
                TextView(this).apply {
                    text = if (state.searching) "searching ..." else "no phones found yet"
                    textSize = 14f
                    setTextColor(ink)
                },
            )
        } else {
            if (selected == null || state.peers.none { it.name == selected?.name }) {
                selected = state.peers.first()
            }
            state.peers.forEach { peer ->
                val chosen = peer.name == selected?.name
                val button = if (chosen) {
                    primary(peer.name) {
                        selected = peer
                        render(Barid.state)
                    }
                } else {
                    secondary(peer.name) {
                        selected = peer
                        render(Barid.state)
                    }
                }
                button.text = if (chosen) "${peer.name}   ${peer.host}" else "${peer.name}   ${peer.host}"
                peersBox.addView(button)
            }
        }

        sendState.text = when (state.send) {
            "idle" -> "pick a phone above, then send a file or the test file"
            else -> "${state.send}: ${state.sendDetail}"
        }
        sendState.setTextColor(if (state.send == "failed") red else ink)
        val busy = state.send == "sending" || state.send == "hashing" || state.send == "compressing"
        sendFileButton.isEnabled = !busy && state.peers.isNotEmpty()
        sendTestButton.isEnabled = !busy && state.peers.isNotEmpty()
        stopButton.isEnabled = state.listening
    }

    private fun sendTest() {
        val peer = selected ?: return
        sendTo(peer, Barid.testFile(this), "barid-test.bin")
    }

    private fun sendTo(peer: Barid.Peer, file: java.io.File, name: String) {
        Barid.sendFile(peer, file, name)
    }

    private fun pickFile() {
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
            addCategory(Intent.CATEGORY_OPENABLE)
            type = "*/*"
        }
        @Suppress("DEPRECATION")
        startActivityForResult(intent, PICK)
    }

    @Deprecated("startActivityForResult keeps this build free of AndroidX")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        if (requestCode != PICK || resultCode != RESULT_OK) return
        val uri: Uri = data?.data ?: return
        val name = displayName(uri) ?: "file.bin"
        val peer = selected
        if (peer == null) {
            sendState.text = "no phone found yet: wait for one to appear above"
            return
        }
        val staged = Barid.stage(this, name) { contentResolver.openInputStream(uri) }
        if (staged == null) {
            sendState.text = "could not read that file"
            return
        }
        sendTo(peer, staged, staged.name)
    }

    private fun displayName(uri: Uri): String? = try {
        contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { cursor ->
            if (cursor.moveToFirst()) cursor.getString(0) else null
        }
    } catch (t: Throwable) {
        Log.w("BaridSpike", "could not read the file name", t)
        null
    }

    companion object {
        private const val PICK = 42
    }
}
