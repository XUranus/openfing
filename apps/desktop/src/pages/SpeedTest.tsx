import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Gauge, ArrowDown, ArrowUp, Clock, Activity } from "lucide-react";

interface SpeedTestResult {
  download_mbps: number;
  upload_mbps: number;
  ping_ms: number;
  jitter_ms: number;
  server: string;
}

export default function SpeedTest() {
  const [result, setResult] = useState<SpeedTestResult | null>(null);
  const [testing, setTesting] = useState(false);

  async function runTest() {
    setTesting(true);
    setResult(null);
    try {
      const r = await invoke<SpeedTestResult>("speed_test");
      setResult(r);
    } catch (e) {
      console.error("Speed test failed:", e);
    } finally {
      setTesting(false);
    }
  }

  return (
    <div className="speed-test">
      <header className="page-header">
        <h2>Speed Test</h2>
      </header>

      <div className="speed-hero">
        <button
          className={`btn btn-speed ${testing ? "testing" : ""}`}
          onClick={runTest}
          disabled={testing}
        >
          {testing ? (
            <>
              <Activity className="spin" size={32} />
              Testing...
            </>
          ) : (
            <>
              <Gauge size={32} />
              Start Test
            </>
          )}
        </button>
      </div>

      {result && (
        <div className="speed-results">
          <div className="speed-card main">
            <ArrowDown size={24} className="download-icon" />
            <div className="speed-value">{result.download_mbps.toFixed(1)}</div>
            <div className="speed-unit">Mbps Download</div>
          </div>
          <div className="speed-card main">
            <ArrowUp size={24} className="upload-icon" />
            <div className="speed-value">{result.upload_mbps.toFixed(1)}</div>
            <div className="speed-unit">Mbps Upload</div>
          </div>
          <div className="speed-card">
            <Clock size={20} />
            <div className="speed-value">{result.ping_ms.toFixed(1)}</div>
            <div className="speed-unit">ms Ping</div>
          </div>
          <div className="speed-card">
            <Activity size={20} />
            <div className="speed-value">{result.jitter_ms.toFixed(1)}</div>
            <div className="speed-unit">ms Jitter</div>
          </div>
          <div className="speed-server">
            Server: {result.server}
          </div>
        </div>
      )}
    </div>
  );
}
