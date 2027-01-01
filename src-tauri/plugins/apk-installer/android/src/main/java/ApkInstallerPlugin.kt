package app.peervox.apkinstaller

import android.app.Activity
import android.content.Intent
import android.webkit.WebView
import androidx.core.content.FileProvider
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.Plugin
import java.io.File
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import kotlin.concurrent.thread

class ApkFileProvider : FileProvider()

@InvokeArg
class DownloadArgs {
    lateinit var url: String
    lateinit var path: String
}

@InvokeArg
class InstallArgs {
    lateinit var path: String
}

@TauriPlugin
class ApkInstallerPlugin(private val activity: Activity) : Plugin(activity) {
    /**
     * Seul plugin natif Android de l'application : il règle aussi le son des appels.
     * - La WebView refuse par défaut toute lecture média qui ne suit pas un toucher ; or
     *   le son des autres participants démarre quand leur piste arrive, après coup.
     * - Le son des appels part sur le haut-parleur, pas sur l'écouteur (SpeakerRoute).
     */
    override fun load(webView: WebView) {
        webView.settings.mediaPlaybackRequiresUserGesture = false
        SpeakerRoute(activity).start()
    }

    /** Télécharge en HTTPS dans un fichier temporaire, renommé une fois complet. */
    @Command
    fun download(invoke: Invoke) {
        val args = invoke.parseArgs(DownloadArgs::class.java)
        // Pas de réseau sur le thread UI (NetworkOnMainThreadException).
        thread(name = "apk-installer-download") {
            try {
                val url = URL(args.url)
                if (url.protocol != "https") throw IOException("HTTPS requis : ${args.url}")
                val target = File(args.path)
                target.parentFile?.mkdirs()
                val part = File(target.path + ".part")
                val connection = url.openConnection() as HttpURLConnection
                try {
                    connection.connectTimeout = 15_000
                    connection.readTimeout = 30_000
                    val code = connection.responseCode
                    if (code !in 200..299) throw IOException("HTTP $code : ${args.url}")
                    connection.inputStream.use { input ->
                        part.outputStream().use { output -> input.copyTo(output) }
                    }
                } finally {
                    connection.disconnect()
                }
                if (!part.renameTo(target)) throw IOException("impossible d'écrire ${target.path}")
                invoke.resolve()
            } catch (ex: Exception) {
                invoke.reject(ex.message ?: ex.toString())
            }
        }
    }

    /** Ouvre l'installeur d'Android ; l'utilisateur confirme dans la fenêtre du système. */
    @Command
    fun install(invoke: Invoke) {
        try {
            val args = invoke.parseArgs(InstallArgs::class.java)
            val uri = FileProvider.getUriForFile(
                activity,
                "${activity.packageName}.apkinstaller",
                File(args.path),
            )
            val intent = Intent(Intent.ACTION_VIEW)
                .setDataAndType(uri, "application/vnd.android.package-archive")
                .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
            activity.startActivity(intent)
            invoke.resolve()
        } catch (ex: Exception) {
            invoke.reject(ex.message ?: ex.toString())
        }
    }
}
