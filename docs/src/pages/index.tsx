import React from 'react';
import Layout from '@theme/Layout';
import Link from '@docusaurus/Link';
import useDocusaurusContext from '@docusaurus/useDocusaurusContext';
import styles from './index.module.css';

type IconName = 'search' | 'shield' | 'chart' | 'monitor' | 'globe' | 'laptop' | 'phone' | 'printer' | 'help';

function Icon({ name, size = 28 }: { name: IconName; size?: number }) {
  const icons: Record<IconName, React.ReactNode> = {
    search: (
      <>
        <circle cx="11" cy="11" r="8" />
        <path d="m21 21-4.3-4.3" />
      </>
    ),
    shield: (
      <>
        <path d="M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z" />
        <path d="m9 12 2 2 4-4" />
      </>
    ),
    chart: (
      <>
        <path d="M3 3v18h18" />
        <path d="M18 17V9" />
        <path d="M13 17V5" />
        <path d="M8 17v-3" />
      </>
    ),
    monitor: (
      <>
        <rect width="20" height="14" x="2" y="3" rx="2" />
        <line x1="8" x2="16" y1="21" y2="21" />
        <line x1="12" x2="12" y1="17" y2="21" />
      </>
    ),
    globe: (
      <>
        <circle cx="12" cy="12" r="10" />
        <path d="M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20" />
        <path d="M2 12h20" />
      </>
    ),
    laptop: (
      <>
        <path d="M20 16V7a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v9m16 0H4m16 0 1.28 2.55a1 1 0 0 1-.9 1.45H3.62a1 1 0 0 1-.9-1.45L4 16" />
      </>
    ),
    phone: (
      <>
        <rect width="14" height="20" x="5" y="2" rx="2" ry="2" />
        <path d="M12 18h.01" />
      </>
    ),
    printer: (
      <>
        <path d="M6 18H4a2 2 0 0 1-2-2v-5a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v5a2 2 0 0 1-2 2h-2" />
        <path d="M6 9V3a1 1 0 0 1 1-1h10a1 1 0 0 1 1 1v6" />
        <rect x="6" y="14" width="12" height="8" rx="1" />
      </>
    ),
    help: (
      <>
        <circle cx="12" cy="12" r="10" />
        <path d="M9.09 9a3 3 0 0 1 5.83 1c0 2-3 3-3 3" />
        <path d="M12 17h.01" />
      </>
    ),
  };
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      {icons[name]}
    </svg>
  );
}

function HomepageHeader() {
  const {siteConfig} = useDocusaurusContext();
  return (
    <header className={styles.hero}>
      <div className={styles.heroInner}>
        <h1 className={styles.heroTitle}>{siteConfig.title}</h1>
        <p className={styles.heroSubtitle}>{siteConfig.tagline}</p>
        <div className={styles.heroFeatures}>
          <div className={styles.feature}>
            <span className={styles.featureIcon}><Icon name="search" size={36} /></span>
            <h3>Device Discovery</h3>
            <p>ARP + ICMP scanning to find every device on your network</p>
          </div>
          <div className={styles.feature}>
            <span className={styles.featureIcon}><Icon name="shield" size={36} /></span>
            <h3>Security Scanning</h3>
            <p>Port scanning, TLS certificate fingerprints, camera detection, vulnerability assessment</p>
          </div>
          <div className={styles.feature}>
            <span className={styles.featureIcon}><Icon name="chart" size={36} /></span>
            <h3>Network Monitoring</h3>
            <p>Real-time presence tracking, health checks, ISP benchmarking</p>
          </div>
          <div className={styles.feature}>
            <span className={styles.featureIcon}><Icon name="monitor" size={36} /></span>
            <h3>Cross-Platform</h3>
            <p>Desktop + Android (Tauri v2) sharing one React UI and Rust core</p>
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
          <div className={styles.nodeCircle}><Icon name="globe" size={30} /></div>
          <span>Gateway</span>
        </div>
        <div className={`${styles.networkNode} ${styles.discovered}`} style={{'--delay': '0.5s'} as React.CSSProperties}>
          <div className={styles.nodeCircle}><Icon name="laptop" size={30} /></div>
          <span>Laptop</span>
        </div>
        <div className={`${styles.networkNode} ${styles.discovered}`} style={{'--delay': '1s'} as React.CSSProperties}>
          <div className={styles.nodeCircle}><Icon name="phone" size={30} /></div>
          <span>Phone</span>
        </div>
        <div className={`${styles.networkNode} ${styles.discovered}`} style={{'--delay': '1.5s'} as React.CSSProperties}>
          <div className={styles.nodeCircle}><Icon name="printer" size={30} /></div>
          <span>Printer</span>
        </div>
        <div className={`${styles.networkNode} ${styles.unknown}`} style={{'--delay': '2s'} as React.CSSProperties}>
          <div className={styles.nodeCircle}><Icon name="help" size={30} /></div>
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
