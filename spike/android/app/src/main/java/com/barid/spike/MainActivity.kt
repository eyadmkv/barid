package com.barid.spike

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.OpenableColumns
import android.util.Log
import android.view.ViewGroup
import android.widget.Button
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView

/**
 * One screen, both directions: what this phone is advertising, what it is
 * receiving, and what it can send. The transfer work lives in Barid.kt so it keeps
 * running when this screen goes away.
 */
class MainActivity : Activity() {

    private lateinit var status: TextView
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

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(40, 56, 40, 40)
        }

        status = TextView(this).apply { textSize = 20f }
        root.addView(status)

        root.addView(sectionLabel("Receive"))
        receiveTitle = TextView(this).apply { textSize = 18f }
        receiveDetail = TextView(this).apply { textSize = 14f }
        receivePath = TextView(this).apply { textSize = 13f }
        root.addView(receiveTitle)
        root.addView(receiveDetail)
        root.addView(receivePath)

        root.addView(sectionLabel("Phones on this network"))
        peersBox = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        root.addView(peersBox)

        root.addView(sectionLabel("Send"))
        sendFileButton = Button(this).apply {
            text = "Send a file"
            setOnClickListener { pickFile() }
        }
        sendTestButton = Button(this).apply {
            text = "Send a 100 MB test file"
            setOnClickListener { sendTest() }
        }
        sendState = TextView(this).apply { textSize = 14f }
        root.addView(sendFileButton)
        root.addView(sendTestButton)
        root.addView(sendState)

        root.addView(sectionLabel("This phone"))
        stopButton = Button(this).apply {
            text = "Stop listening"
            setOnClickListener {
                Barid.stop(this@MainActivity)
                render(Barid.state)
            }
        }
        root.addView(stopButton)

        val note = TextView(this).apply {
            textSize = 12f
            setText(
                "Both phones must be on the same Wi-Fi network. Guest networks and " +
                    "networks with client isolation block phones from reaching each other, " +
                    "and nothing in the app can work around that.",
            )
        }
        root.addView(note)

        setContentView(ScrollView(this).apply { addView(root) })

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

    private fun sectionLabel(text: String): TextView = TextView(this).apply {
        this.text = text.uppercase()
        textSize = 12f
        setPadding(0, 36, 0, 8)
    }

    private fun render(state: Barid.State) {
        val listening = if (state.listening) {
            "listening as ${state.deviceName}"
        } else {
            "not advertising yet"
        }
        status.text = "Barid\n$listening"

        receiveTitle.text = when (state.receive) {
            "waiting" -> "Waiting for a phone to send something"
            "receiving" -> "Receiving"
            "verifying" -> "Verifying the file"
            "done" -> "Received and verified"
            "failed" -> "Failed"
            else -> "Idle"
        }
        receiveDetail.text = state.receiveDetail
        receivePath.text = state.receivePath

        peersBox.removeAllViews()
        if (state.peers.isEmpty()) {
            peersBox.addView(
                TextView(this).apply {
                    text = if (state.searching) "searching ..." else "no phones found yet"
                    textSize = 14f
                },
            )
        } else {
            if (selected == null || state.peers.none { it.name == selected?.name }) {
                selected = state.peers.first()
            }
            state.peers.forEach { peer ->
                peersBox.addView(
                    Button(this).apply {
                        text = (if (peer.name == selected?.name) "> " else "") + "${peer.name}  (${peer.host})"
                        setOnClickListener {
                            selected = peer
                            render(Barid.state)
                        }
                    },
                )
            }
        }

        sendState.text = when (state.send) {
            "idle" -> "tap a phone above, then send a file or the test file"
            else -> "${state.send}: ${state.sendDetail}"
        }
        val busy = state.send == "sending" || state.send == "hashing"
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
