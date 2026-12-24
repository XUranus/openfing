package com.openfing.desktop

import android.Manifest
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.net.wifi.ScanResult
import android.net.wifi.WifiInfo
import android.net.wifi.WifiManager
import android.os.Build
import androidx.core.content.ContextCompat
import org.json.JSONArray
import org.json.JSONObject
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/**
 * Helper for WiFi scanning on Android using WifiManager API.
 * Called from Rust via JNI.
 */
object WifiHelper {

    @JvmStatic
    fun registerNative(activity: android.app.Activity) {
        nativeInit(activity)
    }

    @JvmStatic
    external fun nativeInit(activity: android.app.Activity)

    /**
     * Return the current WiFi access point BSSID (for gateway vendor OUI lookup).
     * Does not trigger a scan; returns an empty string when permission is missing.
     */
    @JvmStatic
    fun connectedBssid(context: Context): String {
        val hasFineLocation = ContextCompat.checkSelfPermission(
            context, Manifest.permission.ACCESS_FINE_LOCATION
        ) == PackageManager.PERMISSION_GRANTED
        val hasCoarseLocation = ContextCompat.checkSelfPermission(
            context, Manifest.permission.ACCESS_COARSE_LOCATION
        ) == PackageManager.PERMISSION_GRANTED
        if (!hasFineLocation && !hasCoarseLocation) return ""

        val wifiManager = context.applicationContext
            .getSystemService(Context.WIFI_SERVICE) as? WifiManager
            ?: return ""
        return try {
            @Suppress("DEPRECATION")
            val bssid = wifiManager.connectionInfo?.bssid ?: return ""
            when {
                bssid.isBlank() -> ""
                bssid == "02:00:00:00:00:00" -> ""
                bssid == "00:00:00:00:00:00" -> ""
                else -> bssid
            }
        } catch (_: SecurityException) {
            ""
        } catch (_: Exception) {
            ""
        }
    }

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
                    val permissions = if (Build.VERSION.SDK_INT >= 33) {
                        arrayOf(
                            Manifest.permission.ACCESS_FINE_LOCATION,
                            Manifest.permission.ACCESS_COARSE_LOCATION,
                            "android.permission.NEARBY_WIFI_DEVICES"
                        )
                    } else {
                        arrayOf(
                            Manifest.permission.ACCESS_FINE_LOCATION,
                            Manifest.permission.ACCESS_COARSE_LOCATION
                        )
                    }
                    activity.requestPermissions(permissions, 1001)
                }
            }
            return "{\"networks\":[],\"error\":\"Location permission required for WiFi scanning. Please grant permission and try again.\"}"
        }

        // startScan() is asynchronous: register for the results broadcast and
        // wait briefly before reading scanResults.
        val latch = CountDownLatch(1)
        val receiver = object : BroadcastReceiver() {
            override fun onReceive(ctx: Context?, intent: Intent?) {
                latch.countDown()
            }
        }
        val filter = IntentFilter(WifiManager.SCAN_RESULTS_AVAILABLE_ACTION)
        var receiverRegistered = false
        try {
            ContextCompat.registerReceiver(
                context,
                receiver,
                filter,
                ContextCompat.RECEIVER_NOT_EXPORTED
            )
            receiverRegistered = true
        } catch (_: Exception) {
            // Fall through and allow cached results.
        }
        val results: List<ScanResult> = try {
            wifiManager.startScan()
            latch.await(3, TimeUnit.SECONDS)
            wifiManager.scanResults ?: emptyList()
        } catch (e: SecurityException) {
            return "{\"networks\":[],\"error\":\"Permission denied: ${e.message}\"}"
        } catch (e: Exception) {
            return "{\"networks\":[],\"error\":\"Scan failed: ${e.message}\"}"
        } finally {
            if (receiverRegistered) {
                try {
                    context.unregisterReceiver(receiver)
                } catch (_: Exception) {
                }
            }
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
