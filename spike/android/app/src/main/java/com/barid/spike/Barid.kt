package com.barid.spike

import android.content.ContentValues
import android.content.Context
import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo
import android.net.wifi.WifiManager
import android.os.Build
import android.os.Environment
import android.os.Handler
import android.os.Looper
import android.provider.MediaStore
import android.util.Log
import java.io.File
import java.io.FileOutputStream
import java.net.InetSocketAddress
import java.net.ServerSocket
import java.net.Socket
import java.util.concurrent.Executors
import java.util.concurrent.LinkedBlockingQueue

/**
 * The app as both ends of a transfer: it advertises itself, accepts one incoming
 * file at a time, and sends files to other phones running the app.
 *
 * Everything that outlives the screen lives here rather than in the activity, so a
 * transfer keeps going when the app goes to the background. The transfer itself is
 * in Transfer.kt, which has no Android types.
 */
object Barid {

    private const val TAG = "BaridSpike"
    private const val SERVICE_TYPE = "_barid._tcp"
    private const val SEND_BYTES = 100L * 1024 * 1024

    data class Peer(val name: String, val host: String, val port: Int)

    data class State(
        val deviceName: String = "",
        val listening: Boolean = false,
        val receive: String = "idle",
        val receiveDetail: String = "",
        val receivePath: String = "",
        val peers: List<Peer> = emptyList(),
        val searching: Boolean = false,
        val send: String = "idle",
        val sendDetail: String = "",
    )

    @Volatile
    var state = State()
        private set

    private val main = Handler(Looper.getMainLooper())
    private val listeners = mutableListOf<(State) -> Unit>()
    private val worker = Executors.newSingleThreadExecutor()
    private val resolves = LinkedBlockingQueue<NsdServiceInfo>()
    private var resolver: Thread? = null

    private var context: Context? = null
    private var nsd: NsdManager? = null
    private var server: ServerSocket? = null
    private var acceptThread: Thread? = null
    private var discovery: NsdManager.DiscoveryListener? = null
    private var registration: NsdManager.RegistrationListener? = null
    private var multicast: WifiManager.MulticastLock? = null
    private var registeredName: String = ""
    private var running = false

    // ------------------------------------------------------------------ lifecycle

    fun start(context: Context) {
        if (running) return
        val app = context.applicationContext
        this.context = app
        running = true
        state = state.copy(deviceName = deviceName(), receive = "waiting", receiveDetail = "advertising on this network")
        notifyState()

        TransferService.start(app)
        acquireMulticast(app)

        try {
            val socket = ServerSocket(0)
            server = socket
            register(socket.localPort)
            startAccepting(socket)
            Log.i(TAG, "listening on ${socket.localPort}")
        } catch (t: Throwable) {
            Log.e(TAG, "could not start listening", t)
            update { it.copy(listening = false, receive = "failed", receiveDetail = "could not listen: ${t.message}") }
        }

        startResolving()
        startDiscovery()
    }

    fun stop(context: Context) {
        if (!running) return
        running = false
        stopDiscovery()
        unregister()
        try {
            server?.close()
        } catch (t: Throwable) {
            Log.w(TAG, "closing the listener", t)
        }
        server = null
        acceptThread?.interrupt()
        acceptThread = null
        releaseMulticast()
        TransferService.stop(context.applicationContext)
        update { it.copy(listening = false, receive = "idle", receiveDetail = "not listening", peers = emptyList()) }
    }

    fun observe(listener: (State) -> Unit) {
        listeners.add(listener)
        listener(state)
    }

    fun removeObserver(listener: (State) -> Unit) {
        listeners.remove(listener)
    }

    private fun update(change: (State) -> State) {
        state = change(state)
        notifyState()
    }

    private fun notifyState() {
        val snapshot = state
        main.post { listeners.toList().forEach { it(snapshot) } }
    }

    private fun deviceName(): String {
        val model = (Build.MODEL ?: "phone").trim()
        return if (model.isEmpty()) "phone" else model
    }

    // ------------------------------------------------------------------ discovery

    private fun register(port: Int) {
        val manager = context?.getSystemService(Context.NSD_SERVICE) as? NsdManager ?: return
        nsd = manager
        val info = NsdServiceInfo().apply {
            serviceName = "Barid-" + deviceName()
            serviceType = SERVICE_TYPE
            setPort(port)
            setAttribute("dev", "phone")
            setAttribute("name", deviceName())
        }
        // One listener per request: reusing a listener across requests is what the
        // platform's own notes warn about, and it fails in ways that look like a
        // network problem.
        val listener = object : NsdManager.RegistrationListener {
            override fun onServiceRegistered(info: NsdServiceInfo) {
                registeredName = info.serviceName ?: ""
                Log.i(TAG, "registered as $registeredName port=${info.port}")
                update { it.copy(listening = true, receive = "waiting", receiveDetail = "advertising as $registeredName") }
                // Registering a service of the type we are browsing has been seen to
                // stall an existing browse on some vendor builds, so browse again now.
                stopDiscovery()
                startDiscovery()
            }

            override fun onRegistrationFailed(info: NsdServiceInfo, errorCode: Int) {
                Log.w(TAG, "registration failed: $errorCode")
                update { it.copy(listening = false, receive = "failed", receiveDetail = "could not advertise (NSD error $errorCode)") }
            }

            override fun onServiceUnregistered(info: NsdServiceInfo) {
                Log.i(TAG, "unregistered")
            }

            override fun onUnregistrationFailed(info: NsdServiceInfo, errorCode: Int) {
                Log.w(TAG, "unregistration failed: $errorCode")
            }
        }
        registration = listener
        manager.registerService(info, NsdManager.PROTOCOL_DNS_SD, listener)
    }

    private fun unregister() {
        val listener = registration ?: return
        registration = null
        try {
            nsd?.unregisterService(listener)
        } catch (t: Throwable) {
            Log.w(TAG, "unregister", t)
        }
    }

    private fun startDiscovery() {
        val manager = nsd ?: return
        if (discovery != null) return
        val listener = object : NsdManager.DiscoveryListener {
            override fun onDiscoveryStarted(serviceType: String) {
                Log.i(TAG, "discovery started")
                update { it.copy(searching = true) }
            }

            override fun onServiceFound(info: NsdServiceInfo) {
                if (info.serviceType?.trimEnd('.') != SERVICE_TYPE) return
                if (info.serviceName == registeredName) return
                // Resolving is serialised on one worker: the platform handles one
                // resolve at a time, and firing them together loses services.
                resolves.offer(info)
            }

            override fun onServiceLost(info: NsdServiceInfo) {
                update { current ->
                    current.copy(peers = current.peers.filterNot { it.name == info.serviceName })
                }
            }

            override fun onDiscoveryStopped(serviceType: String) {
                Log.i(TAG, "discovery stopped")
                update { it.copy(searching = false) }
            }

            override fun onStartDiscoveryFailed(serviceType: String, errorCode: Int) {
                Log.w(TAG, "discovery start failed: $errorCode")
                discovery = null
                update { it.copy(searching = false) }
            }

            override fun onStopDiscoveryFailed(serviceType: String, errorCode: Int) {
                Log.w(TAG, "discovery stop failed: $errorCode")
            }
        }
        discovery = listener
        try {
            manager.discoverServices(SERVICE_TYPE, NsdManager.PROTOCOL_DNS_SD, listener)
        } catch (t: Throwable) {
            Log.e(TAG, "could not start discovery", t)
            discovery = null
        }
    }

    private fun stopDiscovery() {
        val listener = discovery ?: return
        discovery = null
        try {
            nsd?.stopServiceDiscovery(listener)
        } catch (t: Throwable) {
            Log.w(TAG, "stop discovery", t)
        }
        update { it.copy(searching = false) }
    }

    private fun startResolving() {
        if (resolver != null) return
        resolver = Thread {
            while (running) {
                val info = try {
                    resolves.take()
                } catch (t: InterruptedException) {
                    break
                }
                resolve(info)
            }
        }.also { it.isDaemon = true; it.start() }
    }

    private fun resolve(info: NsdServiceInfo) {
        val manager = nsd ?: return
        // A fresh listener per resolve, for the same reason as above.
        val listener = object : NsdManager.ResolveListener {
            override fun onResolveFailed(serviceInfo: NsdServiceInfo, errorCode: Int) {
                Log.w(TAG, "resolve failed for ${serviceInfo.serviceName}: $errorCode")
            }

            override fun onServiceResolved(serviceInfo: NsdServiceInfo) {
                val host = serviceInfo.host?.hostAddress ?: return
                val port = serviceInfo.port
                if (port <= 0) return
                val name = serviceInfo.serviceName ?: "$host:$port"
                if (name == registeredName) return
                val peer = Peer(name, host, port)
                Log.i(TAG, "peer $name at $host:$port")
                update { current ->
                    if (current.peers.any { it.name == peer.name && it.host == peer.host && it.port == peer.port }) {
                        current
                    } else {
                        current.copy(peers = current.peers + peer)
                    }
                }
            }
        }
        try {
            manager.resolveService(info, listener)
        } catch (t: Throwable) {
            Log.w(TAG, "resolve", t)
        }
    }

    // ------------------------------------------------------------------ receiving

    private fun startAccepting(socket: ServerSocket) {
        acceptThread = Thread {
            while (running) {
                val incoming = try {
                    socket.accept()
                } catch (t: Throwable) {
                    if (running) Log.w(TAG, "accept", t)
                    break
                }
                worker.execute { handle(incoming) }
            }
        }.also { it.isDaemon = true; it.start() }
    }

    private fun handle(socket: Socket) {
        val app = context ?: return
        val partials = Transfer.PartialStore(File(app.filesDir, "partials"))
        val received = File(app.filesDir, "received")
        val remote = socket.inetAddress?.hostAddress ?: "a phone"
        update { it.copy(receive = "receiving", receiveDetail = "connected to $remote", receivePath = "") }
        try {
            val result = Transfer.receive(
                socket = socket,
                partials = partials,
                outDir = received,
                onState = { phase -> update { it.copy(receive = phase) } },
                onProgress = { done, total, resumedFrom ->
                    val resumed = if (resumedFrom > 0) " (resumed from ${Transfer.mib(resumedFrom)})" else ""
                    update {
                        it.copy(
                            receive = "receiving",
                            receiveDetail = "${Transfer.mib(done)} of ${Transfer.mib(total)}$resumed",
                        )
                    }
                },
            )
            if (result.ok && result.file != null) {
                val shown = publish(app, result.file, result.name)
                update {
                    it.copy(
                        receive = "done",
                        receiveDetail = "${Transfer.mib(result.size)} verified, sha256 matched",
                        receivePath = shown,
                    )
                }
            } else {
                update {
                    it.copy(
                        receive = "failed",
                        receiveDetail = result.reason.ifBlank { "the transfer did not finish" },
                        receivePath = "",
                    )
                }
            }
        } catch (t: Throwable) {
            Log.e(TAG, "receive failed", t)
            update { it.copy(receive = "failed", receiveDetail = t.message ?: t.javaClass.simpleName) }
        } finally {
            try {
                socket.close()
            } catch (t: Throwable) {
                // nothing useful to do
            }
            update { it.copy(receive = if (it.receive == "receiving" || it.receive == "verifying") "waiting" else it.receive) }
        }
    }

    /** Puts the finished file where the user can find it and returns what to show. */
    private fun publish(context: Context, file: File, name: String): String {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) {
            val dir = File(context.getExternalFilesDir(Environment.DIRECTORY_DOWNLOADS) ?: context.filesDir, "Barid")
            dir.mkdirs()
            val target = File(dir, name)
            file.copyTo(target, overwrite = true)
            return target.absolutePath
        }
        return try {
            val resolver = context.contentResolver
            val values = ContentValues().apply {
                put(MediaStore.Downloads.DISPLAY_NAME, name)
                put(MediaStore.Downloads.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS + "/Barid")
                put(MediaStore.Downloads.IS_PENDING, 1)
            }
            val uri = resolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values)
                ?: return file.absolutePath
            resolver.openOutputStream(uri)?.use { out -> file.inputStream().use { it.copyTo(out) } }
            values.clear()
            values.put(MediaStore.Downloads.IS_PENDING, 0)
            resolver.update(uri, values, null, null)
            var shown = name
            resolver.query(uri, arrayOf(MediaStore.Downloads.DISPLAY_NAME), null, null, null)?.use { cursor ->
                if (cursor.moveToFirst()) shown = cursor.getString(0)
            }
            "Downloads/Barid/$shown"
        } catch (t: Throwable) {
            Log.e(TAG, "could not publish to Downloads", t)
            file.absolutePath
        }
    }

    // ------------------------------------------------------------------ sending

    fun sendFile(peer: Peer, file: File, name: String) {
        val cache = context?.cacheDir ?: file.parentFile
        update { it.copy(send = "hashing", sendDetail = name) }
        worker.execute {
            try {
                val originalSha = Transfer.sha256(file) { done, total ->
                    update { it.copy(send = "hashing", sendDetail = "${Transfer.mib(done)} of ${Transfer.mib(total)}") }
                }

                // Compress to a temporary file, never into the stream: the bytes on the
                // wire have to be identical between attempts or resume breaks.
                var payload = file
                var payloadName = name
                var payloadSha = originalSha
                var compressed = false
                var gain = 0.0
                val decision = Compress.sample(file)
                if (decision.compress) {
                    update {
                        it.copy(
                            send = "compressing",
                            sendDetail = "the sample packs ${Compress.percent(decision.gain)} smaller",
                        )
                    }
                    val packed = File(cache, "barid-$name.gz")
                    Compress.gzip(file, packed)
                    val realGain = 1.0 - packed.length().toDouble() / file.length().coerceAtLeast(1)
                    if (realGain >= Compress.MIN_GAIN) {
                        payload = packed
                        payloadName = "$name.gz"
                        payloadSha = Transfer.sha256(packed)
                        compressed = true
                        gain = realGain
                    } else {
                        // The sample flattered it; the whole file does not gain enough.
                        packed.delete()
                    }
                }

                update {
                    it.copy(
                        send = "sending",
                        sendDetail = if (compressed) {
                            "to ${peer.name}, compressed ${Compress.percent(gain)} smaller"
                        } else {
                            "to ${peer.name}, no gain from compression"
                        },
                    )
                }
                val started = System.currentTimeMillis()
                val result = Transfer.send(
                    connect = {
                        Socket().apply { connect(InetSocketAddress(peer.host, peer.port), 10_000) }
                    },
                    file = payload,
                    name = payloadName,
                    sha = payloadSha,
                    originalName = name,
                    originalSha = originalSha,
                    originalSize = file.length(),
                    compressed = compressed,
                ) { done, total, resumedFrom ->
                    val seconds = (System.currentTimeMillis() - started) / 1000.0
                    val moved = (done - resumedFrom).coerceAtLeast(0)
                    val rate = if (seconds > 0.3) moved / (1024.0 * 1024.0) / seconds else 0.0
                    val resumed = if (resumedFrom > 0) ", resumed from ${Transfer.mib(resumedFrom)}" else ""
                    val packed = if (compressed) ", compressed ${Compress.percent(gain)} smaller" else ""
                    update {
                        it.copy(
                            send = "sending",
                            sendDetail = String.format(
                                java.util.Locale.US,
                                "%s of %s, %.1f MiB/s%s%s",
                                Transfer.mib(done), Transfer.mib(total), rate, packed, resumed,
                            ),
                        )
                    }
                }
                if (result.ok) {
                    // Only now is the compressed copy safe to remove: the other side
                    // has the recovered file and says it matches the original hash.
                    if (compressed) payload.delete()
                    update {
                        it.copy(
                            send = "done",
                            sendDetail = buildString {
                                append("${Transfer.mib(file.length())} verified by ${peer.name}")
                                if (compressed) append(", compressed ${Compress.percent(gain)} smaller")
                                if (result.attempts > 1) append(" after one retry")
                            },
                        )
                    }
                } else {
                    update {
                        it.copy(
                            send = "failed",
                            sendDetail = "${peer.name} did not accept the file; the compressed copy is kept",
                        )
                    }
                }
            } catch (t: Throwable) {
                Log.e(TAG, "send failed", t)
                update { it.copy(send = "failed", sendDetail = t.message ?: t.javaClass.simpleName) }
            }
        }
    }

    /** A file the app makes itself, for testing a link without picking anything. */
    fun testFile(context: Context): File {
        val file = File(context.cacheDir, "barid-test.bin")
        if (file.length() == SEND_BYTES) return file
        var state = 0x2545F4914F6CDD1DL
        val buffer = ByteArray(Wire.CHUNK_SIZE)
        var written = 0L
        FileOutputStream(file).use { out ->
            while (written < SEND_BYTES) {
                val n = minOf(buffer.size.toLong(), SEND_BYTES - written).toInt()
                for (i in 0 until n) {
                    state = state xor (state shl 13)
                    state = state xor (state ushr 7)
                    state = state xor (state shl 17)
                    buffer[i] = (state and 0xff).toByte()
                }
                out.write(buffer, 0, n)
                written += n
            }
        }
        return file
    }

    /** Copies a picked document into app storage so the sender can resume on a plain file. */
    fun stage(context: Context, name: String, open: () -> java.io.InputStream?): File? {
        val dir = File(context.cacheDir, "send")
        dir.mkdirs()
        val safe = File(name).name.ifBlank { "file.bin" }
        val target = File(dir, safe)
        val input = open() ?: return null
        input.use { source ->
            FileOutputStream(target).use { out -> source.copyTo(out) }
        }
        return target
    }

    // ------------------------------------------------------------------ locks

    private fun acquireMulticast(context: Context) {
        try {
            val wifi = context.getSystemService(Context.WIFI_SERVICE) as WifiManager
            multicast = wifi.createMulticastLock("barid-discovery").apply {
                setReferenceCounted(false)
                acquire()
            }
        } catch (t: Throwable) {
            Log.w(TAG, "could not take the multicast lock", t)
        }
    }

    private fun releaseMulticast() {
        multicast?.let { if (it.isHeld) it.release() }
        multicast = null
    }
}
