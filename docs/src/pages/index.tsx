import React from 'react';
import Layout from '@theme/Layout';
import Link from '@docusaurus/Link';
import useDocusaurusContext from '@docusaurus/useDocusaurusContext';
import styles from './index.module.css';

function HomepageHeader() {
  const {siteConfig} = useDocusaurusContext();
  return (
    <header className={styles.hero}>
      <div className={styles.heroInner}>
        <h1 className={styles.heroTitle}>{siteConfig.title}</h1>
        <p className={styles.heroSubtitle}>{siteConfig.tagline}</p>
        <div className={styles.heroFeatures}>
          <div className={styles.feature}>
            <span className={styles.featureIcon}>🔍</span>
            <h3>Device Discovery</h3>
            <p>ARP + ICMP scanning to find every device on your network</p>
          </div>
          <div className={styles.feature}>
            <span className={styles.featureIcon}>🛡️</span>
            <h3>Security Scanning</h3>
            <p>Port scanning, camera detection, vulnerability assessment</p>
          </div>
          <div className={styles.feature}>
            <span className={styles.featureIcon}>📊</span>
            <h3>Network Monitoring</h3>
            <p>Real-time presence tracking, health checks, ISP benchmarking</p>
          </div>
          <div className={styles.feature}>
            <span className={styles.featureIcon}>🖥️</span>
            <h3>Cross-Platform</h3>
            <p>Desktop (Tauri) + Mobile (Flutter) with shared Rust core</p>
          </div>
        </div>
        <div className={styles.buttons}>
          <Link className={styles.ctaButton} to="/docs/getting-started/installation">
            Get Started
          </Link>
          <Link className={styles.secondaryButton} to="/docs/architecture/overview">
            Architecture →
          </Link>
        </div>
      </div>
    </header>
  );
}

function ScanAnimation() {
  return (
    <div className={styles.scanDemo}>
      <h2>How Network Scanning Works</h2>
      <div className={styles.scanGrid}>
        <div className={styles.networkNode} style={{'--delay': '0s'} as React.CSSProperties}>
          <div className={styles.nodeCircle}>🌐</div>
          <span>Gateway</span>
        </div>
        <div className={`${styles.networkNode} ${styles.discovered}`} style={{'--delay': '0.5s'} as React.CSSProperties}>
          <div className={styles.nodeCircle}>💻</div>
          <span>Laptop</span>
        </div>
        <div className={`${styles.networkNode} ${styles.discovered}`} style={{'--delay': '1s'} as React.CSSProperties}>
          <div className={styles.nodeCircle}>📱</div>
          <span>Phone</span>
        </div>
        <div className={`${styles.networkNode} ${styles.discovered}`} style={{'--delay': '1.5s'} as React.CSSProperties}>
          <div className={styles.nodeCircle}>🖨️</div>
          <span>Printer</span>
        </div>
        <div className={`${styles.networkNode} ${styles.unknown}`} style={{'--delay': '2s'} as React.CSSProperties}>
          <div className={styles.nodeCircle}>❓</div>
          <span>Unknown</span>
        </div>
      </div>
      <p className={styles.scanCaption}>
        ARP broadcast → ICMP ping sweep → mDNS discovery → Port fingerprinting
      </p>
    </div>
  );
}

export default function Home(): React.JSX.Element {
  const {siteConfig} = useDocusaurusContext();
  return (
    <Layout title="Home" description={siteConfig.tagline}>
      <HomepageHeader />
      <main>
        <ScanAnimation />
      </main>
    </Layout>
  );
}
