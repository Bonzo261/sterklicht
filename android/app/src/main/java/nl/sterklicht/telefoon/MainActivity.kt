package nl.sterklicht.telefoon

import android.Manifest
import android.annotation.SuppressLint
import android.app.Activity
import android.app.AlertDialog
import android.content.ActivityNotFoundException
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.view.View
import android.view.WindowInsets
import android.view.WindowManager
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import android.widget.Toast

/** Eén venster met de schermen van Sterklicht. Het werk zelf doet [CoreService]. */
class MainActivity : Activity() {
    private lateinit var web: WebView
    private var chooser: ValueCallback<Array<Uri>>? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        web = createWebView()
        val frame = FrameLayout(this)
        frame.addView(web)
        frame.setBackgroundColor(getColor(R.color.background))
        frame.setOnApplyWindowInsetsListener { view, insets -> keepClear(view, insets) }
        setContentView(frame)
        if (savedInstanceState != null) web.restoreState(savedInstanceState)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        ) {
            requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), 0)
        }
    }

    override fun onStart() {
        super.onStart()
        Core.listener = ::show
        if (Core.state is Core.State.Stopped) startCore()
        show(Core.state)
    }

    override fun onStop() {
        Core.listener = null
        super.onStop()
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        web.saveState(outState)
    }

    override fun onDestroy() {
        web.destroy()
        super.onDestroy()
    }

    private fun startCore() {
        startForegroundService(Intent(this, CoreService::class.java))
    }

    private fun show(state: Core.State) {
        when (state) {
            Core.State.Starting -> Unit
            Core.State.Running -> if (web.url?.startsWith(Core.ORIGIN) != true) web.loadUrl(HOME)
            is Core.State.Failed -> AlertDialog.Builder(this)
                .setTitle(R.string.failed)
                .setMessage(state.message)
                .setCancelable(false)
                .setPositiveButton(R.string.retry) { _, _ ->
                    Core.launch(filesDir.absolutePath, resources.configuration.locales[0].language != "nl")
                }
                .setNegativeButton(R.string.close) { _, _ -> stopAll() }
                .show()
            // Gestopt vanuit de melding: dan ook het venster dicht.
            Core.State.Stopped -> if (web.url != null) finishAndRemoveTask()
        }
    }

    private fun stopAll() {
        startService(Intent(this, CoreService::class.java).setAction(CoreService.ACTION_STOP))
        finishAndRemoveTask()
    }

    @SuppressLint("SetJavaScriptEnabled")
    private fun createWebView() = WebView(this).apply {
        setBackgroundColor(getColor(R.color.background))
        settings.javaScriptEnabled = true
        settings.domStorageEnabled = true
        settings.allowFileAccess = false
        // Grote letters in Android mogen de knoppen niet uit het scherm duwen.
        settings.textZoom = 100
        webViewClient = object : WebViewClient() {
            override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean =
                !request.url.toString().startsWith(Core.ORIGIN + "/")
        }
        webChromeClient = object : WebChromeClient() {
            override fun onShowFileChooser(
                view: WebView,
                callback: ValueCallback<Array<Uri>>,
                params: FileChooserParams,
            ): Boolean {
                chooser?.onReceiveValue(null)
                chooser = callback
                val pick = Intent(Intent.ACTION_GET_CONTENT)
                    .addCategory(Intent.CATEGORY_OPENABLE)
                    .setType("*/*")
                try {
                    @Suppress("DEPRECATION")
                    startActivityForResult(pick, PICK_FILE)
                } catch (e: ActivityNotFoundException) {
                    chooser = null
                    callback.onReceiveValue(null)
                    Toast.makeText(context, R.string.no_files, Toast.LENGTH_LONG).show()
                }
                return true
            }
        }
    }

    @Deprecated("Deprecated in Java")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        if (requestCode != PICK_FILE) return
        val file = data?.data?.takeIf { resultCode == RESULT_OK }
        chooser?.onReceiveValue(if (file == null) null else arrayOf(file))
        chooser = null
    }

    /** Terug vanaf Cues gaat naar het beginscherm; daar naar de achtergrond. De show loopt door. */
    @Deprecated("Deprecated in Java")
    @SuppressLint("GestureBackNavigation")
    override fun onBackPressed() {
        if (web.url != null && web.url != HOME) web.loadUrl(HOME) else moveTaskToBack(true)
    }

    /** Ruimte voor de statusbalk, de camera en het toetsenbord. */
    private fun keepClear(view: View, insets: WindowInsets): WindowInsets {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            val i = insets.getInsets(
                WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout() or WindowInsets.Type.ime(),
            )
            view.setPadding(i.left, i.top, i.right, i.bottom)
            return WindowInsets.CONSUMED
        }
        @Suppress("DEPRECATION")
        view.setPadding(
            insets.systemWindowInsetLeft,
            insets.systemWindowInsetTop,
            insets.systemWindowInsetRight,
            insets.systemWindowInsetBottom,
        )
        @Suppress("DEPRECATION")
        return insets.consumeSystemWindowInsets()
    }

    private companion object {
        const val HOME = Core.ORIGIN + "/telefoon"
        const val PICK_FILE = 1
    }
}
