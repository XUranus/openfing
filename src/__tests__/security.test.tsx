import { describe, it, expect } from 'vitest';
import Security from '../pages/Security';
import { renderWithProviders, screen, waitFor } from './helpers';

describe('Security', () => {
  it('renders security findings with severity badges', async () => {
    renderWithProviders(<Security />, { route: '/security' });

    await waitFor(() => {
      // The page heading
      expect(screen.getByText('Security Analysis')).toBeTruthy();

      // The mocked finding from getDefaultMocks has title "SSH service exposed"
      expect(screen.getByText('SSH service exposed')).toBeTruthy();

      // Severity badge text (the default mock has "medium" severity)
      expect(screen.getByText('medium')).toBeTruthy();

      // Recommendation text
      expect(screen.getByText(/Disable SSH if not needed/)).toBeTruthy();

      // Stats grid should show total findings
      expect(screen.getByText('Total Findings')).toBeTruthy();
    });
  });

  it('shows camera findings section', async () => {
    renderWithProviders(<Security />, { route: '/security' });

    await waitFor(() => {
      // Section heading for cameras
      expect(screen.getByText('Potential Hidden Cameras')).toBeTruthy();

      // Default fixture camera hostname
      expect(screen.getByText('camera-01')).toBeTruthy();

      // Camera vendor badge
      expect(screen.getByText('Hikvision')).toBeTruthy();

      // Surveillance device text
      expect(screen.getByText('Possible surveillance device detected')).toBeTruthy();

      // Camera reasons
      expect(screen.getByText(/OUI vendor matches known camera manufacturer/)).toBeTruthy();
    });
  });

  it('shows router vulns section', async () => {
    renderWithProviders(<Security />, { route: '/security' });

    await waitFor(() => {
      // Section heading
      expect(screen.getByText('Router Vulnerabilities')).toBeTruthy();

      // Default fixture router vuln title
      expect(screen.getByText('Default credentials')).toBeTruthy();

      // The IP with (Gateway) suffix
      expect(screen.getByText('192.168.1.1 (Gateway)')).toBeTruthy();

      // High severity badge
      expect(screen.getByText('high')).toBeTruthy();

      // Recommendation
      expect(screen.getByText(/Change the default admin password/)).toBeTruthy();
    });
  });

  it('shows empty state when no findings', async () => {
    renderWithProviders(<Security />, {
      route: '/security',
      overrides: {
        get_security_findings: () => [],
        get_router_vulns: () => [],
        get_camera_findings: () => [],
      },
    });

    await waitFor(() => {
      expect(screen.getByText('No security issues found')).toBeTruthy();
      expect(screen.getByText(/Run a network scan first/)).toBeTruthy();
    });
  });
});
