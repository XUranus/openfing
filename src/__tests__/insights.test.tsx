import { describe, it, expect } from 'vitest';
import Insights from '../pages/Insights';
import { renderWithProviders, screen, waitFor } from './helpers';

describe('Insights', () => {
  it('renders the page heading', async () => {
    renderWithProviders(<Insights />, { route: '/insights' });

    await waitFor(() => {
      expect(screen.getByText('Network Insights')).toBeTruthy();
    });
  });

  it('shows insight cards with titles and descriptions', async () => {
    renderWithProviders(<Insights />, { route: '/insights' });

    await waitFor(() => {
      // Titles from mock data
      expect(screen.getByText('High latency detected')).toBeTruthy();
      expect(screen.getByText('Unknown device on network')).toBeTruthy();
      expect(screen.getByText('DNS resolution slow')).toBeTruthy();

      // Descriptions
      expect(screen.getByText('Router latency exceeds 100ms')).toBeTruthy();
      expect(screen.getByText('A device without vendor info was detected')).toBeTruthy();
      expect(screen.getByText('Average DNS response time is above 50ms')).toBeTruthy();
    });
  });

  it('displays severity and category badges', async () => {
    renderWithProviders(<Insights />, { route: '/insights' });

    await waitFor(() => {
      // Severity badges appear in both stat labels and badge elements
      expect(screen.getAllByText('Warning').length).toBeGreaterThanOrEqual(1);
      expect(screen.getAllByText('Critical').length).toBeGreaterThanOrEqual(1);
      expect(screen.getAllByText('Suggestion').length).toBeGreaterThanOrEqual(1);

      // Category badges
      expect(screen.getAllByText('Performance').length).toBeGreaterThanOrEqual(1);
      expect(screen.getAllByText('Security').length).toBeGreaterThanOrEqual(1);
    });
  });

  it('shows recommendations for each insight', async () => {
    renderWithProviders(<Insights />, { route: '/insights' });

    await waitFor(() => {
      expect(screen.getByText(/Restart your router or contact your ISP/)).toBeTruthy();
      expect(screen.getByText(/Verify this device is authorized/)).toBeTruthy();
      expect(screen.getByText(/Consider switching to a faster DNS provider/)).toBeTruthy();
    });
  });

  it('renders stats grid with insight counts', async () => {
    renderWithProviders(<Insights />, { route: '/insights' });

    await waitFor(() => {
      expect(screen.getByText('Total Insights')).toBeTruthy();
      expect(screen.getAllByText('Critical').length).toBeGreaterThanOrEqual(1);
      expect(screen.getByText('Warnings')).toBeTruthy();
      expect(screen.getByText('Suggestions')).toBeTruthy();

      // Total count is 3
      expect(screen.getAllByText('3').length).toBeGreaterThanOrEqual(1);
    });
  });

  it('renders category filter buttons', async () => {
    renderWithProviders(<Insights />, { route: '/insights' });

    await waitFor(() => {
      expect(screen.getByRole('button', { name: 'All' })).toBeTruthy();
      expect(screen.getByRole('button', { name: 'Security' })).toBeTruthy();
      expect(screen.getByRole('button', { name: 'Performance' })).toBeTruthy();
      expect(screen.getByRole('button', { name: 'Reliability' })).toBeTruthy();
      expect(screen.getByRole('button', { name: 'Optimization' })).toBeTruthy();
    });
  });

  it('shows empty state when no insights exist', async () => {
    renderWithProviders(<Insights />, {
      route: '/insights',
      overrides: {
        get_network_insights: () => [],
      },
    });

    // When get_network_insights returns [] after a successful call,
    // hasScanned is set to true, so the empty state shows the "healthy" message
    await waitFor(() => {
      expect(screen.getByText('Your network looks healthy!')).toBeTruthy();
      expect(screen.getByText(/No issues were detected/)).toBeTruthy();
    });
  });

  it('localizes backend insight copy using code and params', async () => {
    localStorage.setItem('openfing-locale', 'zh-CN');
    try {
      renderWithProviders(<Insights />, {
        route: '/insights',
        overrides: {
          get_network_insights: () => [{
            category: 'Performance',
            severity: 'Warning',
            code: 'high_latency_devices',
            params: { count: '2' },
            title: '2 device(s) have high latency',
            description: 'English description',
            recommendation: 'English recommendation',
          }],
        },
      });

      await waitFor(() => {
        expect(screen.getByText('2 台设备延迟较高')).toBeTruthy();
        expect(screen.getByText('高延迟设备可能存在网络问题或 WiFi 信号较差。')).toBeTruthy();
        expect(screen.getByText(/检查 WiFi 信号强度/)).toBeTruthy();
        expect(screen.getAllByText('性能').length).toBeGreaterThanOrEqual(1);
      });
    } finally {
      localStorage.removeItem('openfing-locale');
    }
  });

  it('has a refresh button', async () => {
    renderWithProviders(<Insights />, { route: '/insights' });

    await waitFor(() => {
      const refreshBtn = screen.getByRole('button', { name: /Refresh/i });
      expect(refreshBtn).toBeTruthy();
      expect(refreshBtn).not.toBeDisabled();
    });
  });
});
