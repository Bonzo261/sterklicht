package nl.sterklicht.telefoon

import android.os.Handler
import android.os.Looper

/** De kern van Sterklicht (Rust, zie `crates/android`), en hoe het ermee staat. */
object Core {
    private const val PORT = "8497"
    const val HOST = "127.0.0.1"
    const val ORIGIN = "http://$HOST:$PORT"

    sealed interface State {
        data object Starting : State
        data object Running : State
        data class Failed(val message: String) : State
        data object Stopped : State
    }

    private val main = Handler(Looper.getMainLooper())

    /** Alleen op de hoofdthread. */
    var state: State = State.Stopped
        private set(value) {
            field = value
            listener?.invoke(value)
        }

    /** Het scherm, als dat er is. Alleen op de hoofdthread. */
    var listener: ((State) -> Unit)? = null

    fun launch(dir: String, english: Boolean) {
        if (state is State.Running || state is State.Starting) return
        state = State.Starting
        background {
            val error = start(dir, PORT, english)
            main.post { state = if (error == null) State.Running else State.Failed(error) }
        }
    }

    fun networkMoved() = background { networkChanged() }

    /** Bewaart de show en stopt met sturen; daarna `done` op de hoofdthread. */
    fun shutdown(done: () -> Unit) {
        background {
            stop()
            main.post {
                state = State.Stopped
                done()
            }
        }
    }

    /** Eén voor één en buiten het scherm om: starten en stoppen duren even. */
    private val worker = java.util.concurrent.Executors.newSingleThreadExecutor()

    private fun background(job: () -> Unit) {
        worker.execute(job)
    }

    init {
        System.loadLibrary("sterklicht_android")
    }

    @JvmStatic
    private external fun start(dir: String, port: String, english: Boolean): String?

    @JvmStatic
    private external fun networkChanged()

    @JvmStatic
    private external fun stop()
}
