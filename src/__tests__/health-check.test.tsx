import { describe, it, expect } from 'vitest';
import HealthCheck from '../pages/HealthCheck';
import { renderWithProviders, screen, waitFor, userEvent } from './helpers';

// The mockHealthReport fixture does not match the actual NetworkHealthReport type,
// so we define correct test data inline.
const healthReport = {
  overall_score: 82,
  dns_leak_detected: false,
  dns_latency_ms: 18.5,
  mtu_bytes: 1500,
  packet_loss_pct: 0.5,
  internet_latency_ms: 15.2,
  internet_jitter_ms: 3.1,
  gateway_reachable: true,
  gateway_latency_ms: 1.2,
  recommendations: [
    'Consider updating router firmware',
    '2 devices have been offline for over 24 hours',
  ],
};

describe('HealthCheck', () => {
  it('shows loading state', async () => {
    let resolveCheck!: (value: any) => void;
    renderWithProviders(<HealthCheck />, {
      route: '/health',
      overrides: {
        network_health_check: () => new Promise((resolve) => { resolveCheck = resolve; }),
      },
    });

    const user = userEvent.setup();

    await waitFor(() => {
      expect(screen.getByRole('button', { name: /Run Health Check/i })).not.toBeDisabled();
    });

    await user.click(screen.getByRole('button', { name: /Run Health Check/i }));

    await waitFor(() => {
      expect(screen.getByText('Checking...')).toBeTruthy();
    });

    // Resolve so cleanup doesn't hang
    resolveCheck(healthReport);
  });

  it('renders health score', async () => {
    renderWithProviders(<HealthCheck />, {
      route: '/health',
      overrides: {
        network_health_check: () => healthReport,
      },
    });

    const user = userEvent.setup();

    await waitFor(() => {
      expect(screen.getByRole('button', { name: /Run Health Check/i })).not.toBeDisabled();
    });

    await user.click(screen.getByRole('button', { name: /Run Health Check/i }));

    await waitFor(() => {
      // The score number appears in the SVG gauge
      expect(screen.getByText('82')).toBeTruthy();
      // The label "Good" for score >= 80
      expect(screen.getByText('Good')).toBeTruthy();
      // The section heading
      expect(screen.getByText('Overall Health Score')).toBeTruthy();
    });
  });

  it('shows metrics (internet, DNS, latency, packet loss)', async () => {
    renderWithProviders(<HealthCheck />, {
      route: '/health',
      overrides: {
        network_health_check: () => healthReport,
      },
    });

    const user = userEvent.setup();

    await waitFor(() => {
      expect(screen.getByRole('button', { name: /Run Health Check/i })).not.toBeDisabled();
    });

    await user.click(screen.getByRole('button', { name: /Run Health Check/i }));

    await waitFor(() => {
      // Gateway status
      expect(screen.getByText('Reachable')).toBeTruthy();
      expect(screen.getByText(/Gateway/)).toBeTruthy();

      // Internet latency
      expect(screen.getByText('15.2 ms')).toBeTruthy();
      expect(screen.getByText('Internet Latency')).toBeTruthy();

      // Jitter
      expect(screen.getByText('3.1 ms')).toBeTruthy();
      expect(screen.getByText('Jitter')).toBeTruthy();

      // Packet loss
      expect(screen.getByText('0.5%')).toBeTruthy();
      expect(screen.getByText('Packet Loss')).toBeTruthy();

      // DNS latency
      expect(screen.getByText('18.5 ms')).toBeTruthy();
      expect(screen.getByText('DNS Latency')).toBeTruthy();

      // MTU
      expect(screen.getByText('1500')).toBeTruthy();
      expect(screen.getByText('MTU (bytes)')).toBeTruthy();
    });
  });

  it('shows recommendations', async () => {
    renderWithProviders(<HealthCheck />, {
      route: '/health',
      overrides: {
        network_health_check: () => healthReport,
      },
    });

    const user = userEvent.setup();

    await waitFor(() => {
      expect(screen.getByRole('button', { name: /Run Health Check/i })).not.toBeDisabled();
    });

    await user.click(screen.getByRole('button', { name: /Run Health Check/i }));

    await waitFor(() => {
      expect(screen.getByText('Recommendations')).toBeTruthy();
      expect(screen.getByText('Consider updating router firmware')).toBeTruthy();
      expect(screen.getByText('2 devices have been offline for over 24 hours')).toBeTruthy();
    });
  });
});
