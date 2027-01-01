package app.peervox.apkinstaller

import android.app.Activity
import android.content.Context
import android.media.AudioDeviceCallback
import android.media.AudioDeviceInfo
import android.media.AudioManager
import android.media.AudioPlaybackConfiguration
import android.os.Build
import android.os.Handler
import android.os.Looper

/**
 * Son des appels sur le haut-parleur.
 *
 * Dès que la WebView ouvre le micro, Android passe en mode communication : le son sort
 * alors par l'écouteur du haut (celui qu'on colle à l'oreille) au volume d'appel. Chrome
 * rebascule sur le haut-parleur, pas une WebView intégrée : les autres participants
 * restaient inaudibles, téléphone en main. Un casque (filaire, USB, Bluetooth) garde la main.
 */
internal class SpeakerRoute(private val activity: Activity) {
    private val audio = activity.getSystemService(Context.AUDIO_SERVICE) as AudioManager
    private val main = Handler(Looper.getMainLooper())

    fun start() {
        // Les boutons de volume règlent le volume d'appel, celui du mode communication.
        activity.volumeControlStream = AudioManager.STREAM_VOICE_CALL
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            audio.addOnModeChangedListener(activity.mainExecutor) { apply() }
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            // Avant Android 12, pas d'avis de changement de mode : la lecture du son des
            // autres démarre juste après, c'est elle qui déclenche le routage.
            audio.registerAudioPlaybackCallback(object : AudioManager.AudioPlaybackCallback() {
                override fun onPlaybackConfigChanged(configs: MutableList<AudioPlaybackConfiguration>) = apply()
            }, main)
        }
        audio.registerAudioDeviceCallback(object : AudioDeviceCallback() {
            override fun onAudioDevicesAdded(devices: Array<out AudioDeviceInfo>) = apply()
            override fun onAudioDevicesRemoved(devices: Array<out AudioDeviceInfo>) = apply()
        }, main)
    }

    private fun apply() {
        if (audio.mode != AudioManager.MODE_IN_COMMUNICATION || headsetConnected()) return
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            if (audio.communicationDevice?.type == AudioDeviceInfo.TYPE_BUILTIN_SPEAKER) return
            audio.availableCommunicationDevices
                .firstOrNull { it.type == AudioDeviceInfo.TYPE_BUILTIN_SPEAKER }
                ?.let { audio.setCommunicationDevice(it) }
        } else {
            @Suppress("DEPRECATION")
            if (!audio.isSpeakerphoneOn) audio.isSpeakerphoneOn = true
        }
    }

    private fun headsetConnected(): Boolean =
        audio.getDevices(AudioManager.GET_DEVICES_OUTPUTS).any { it.type in HEADSETS }

    private companion object {
        val HEADSETS = setOf(
            AudioDeviceInfo.TYPE_WIRED_HEADSET,
            AudioDeviceInfo.TYPE_WIRED_HEADPHONES,
            AudioDeviceInfo.TYPE_USB_HEADSET,
            AudioDeviceInfo.TYPE_BLUETOOTH_SCO,
            AudioDeviceInfo.TYPE_BLUETOOTH_A2DP,
            AudioDeviceInfo.TYPE_BLE_HEADSET,
        )
    }
}
