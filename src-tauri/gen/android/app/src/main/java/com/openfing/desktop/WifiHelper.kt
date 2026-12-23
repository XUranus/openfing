package com.openfing.desktop

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.net.wifi.ScanResult
import android.net.wifi.WifiInfo
import android.net.wifi.WifiManager
import android.os.Build
import androidx.core.content.ContextCompat
import org.json.JSONArray
import org.json.JSONObject

/**
 * Helper for WiFi scanning on Android using WifiManager API.
 * Called from Rust via JNI.
 */
object WifiHelper {

    @JvmStatic
    fun scan(context: Context): String {
        val wifiManager = context.applicationContext
            .getSystemService(Context.WIFI_SERVICE) as? WifiManager
            ?: return "{\"networks\":[],\"error\":\"WifiManager unavailable\"}"

        // Check location permission (required for WiFi scan on Android 6+)
        val hasFineLocation = ContextCompat.checkSelfPermission(
            context, Manifest.permission.ACCESS_FINE_LOCATION
        ) == PackageManager.PERMISSION_GRANTED
        val hasCoarseLocation = ContextCompat.checkSelfPermission(
            context, Manifest.permission.ACCESS_COARSE_LOCATION
        ) == PackageManager.PERMISSION_GRANTED

        if (!hasFineLocation && !hasCoarseLocation) {
            // Request permission via the Activity (must run on UI thread)
            val activity = context as? android.app.Activity
            if (activity != null && Build.VERSION.SDK_INT >= Build.VERSION_CODES.M) {
                activity.runOnUiThread {
                    activity.requestPermissions(
                        arrayOf(
                            Manifest.permission.ACCESS_FINE_LOCATION,
                            Manifest.permission.ACCESS_COARSE_LOCATION
                        ),
                        1001
                    )
                }
            }
            return "{\"networks\":[],\"error\":\"Location permission required for WiFi scanning. Please grant permission and try again.\"}"
        }

        @Suppress("DEPRECATION")
        val results: List<ScanResult> = try {
            wifiManager.startScan()
            wifiManager.scanResults ?: emptyList()
        } catch (e: SecurityException) {
            return "{\"networks\":[],\"error\":\"Permission denied: ${e.message}\"}"
        } catch (e: Exception) {
            return "{\"networks\":[],\"error\":\"Scan failed: ${e.message}\"}"
        }

        val networks = JSONArray()
        for (sr in results) {
            val obj = JSONObject()
            obj.put("ssid", sr.SSID ?: "")
            obj.put("bssid", sr.BSSID ?: "")
            obj.put("signal_dbm", sr.level)
            obj.put("frequency_mhz", sr.frequency)
            obj.put("channel", freqToChannel(sr.frequency))
            obj.put("encryption", getSecurityType(sr))
            obj.put("is_connected", false)
            networks.put(obj)
        }

        // Mark connected network
        @Suppress("DEPRECATION")
        val connectionInfo: WifiInfo? = try {
            wifiManager.connectionInfo
        } catch (e: Exception) {
            null
        }
        if (connectionInfo != null) {
            val connectedBssid = connectionInfo.bssid
            if (connectedBssid != null) {
                for (i in 0 until networks.length()) {
                    val net = networks.getJSONObject(i)
                    if (net.getString("bssid") == connectedBssid) {
                        net.put("is_connected", true)
                        break
                    }
                }
            }
        }

        val result = JSONObject()
        result.put("networks", networks)
        return result.toString()
    }

    private fun freqToChannel(freq: Int): Int = when {
        freq in 2412..2484 -> if (freq == 2484) 14 else (freq - 2412) / 5 + 1
        freq in 5170..5825 -> (freq - 5000) / 5
        freq in 5955..7115 -> (freq - 5955) / 5 + 1
        else -> 0
    }

    private fun getSecurityType(sr: ScanResult): String {
        val cap = sr.capabilities ?: return "Open"
        return when {
            cap.contains("WPA3") -> "WPA3"
            cap.contains("WPA2") && cap.contains("WPA") -> "WPA2/WPA3"
            cap.contains("WPA2") -> "WPA2"
            cap.contains("WPA") -> "WPA"
            cap.contains("WEP") -> "WEP"
            else -> "Open"
        }
    }
}
