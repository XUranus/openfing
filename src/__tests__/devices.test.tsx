import { describe, it, expect } from 'vitest';
import { useEffect } from 'react';
import Devices from '../pages/Devices';
import { useScan } from '../context/ScanContext';
import { renderWithProviders, screen, waitFor } from './helpers';
import { mockDevices, mockGateway, mockDevice } from './mocks/fixtures';

// Devices page relies on ScanContext having loaded interfaces (via loadInterfaces)
// so that selectedInterface is set and startScan can work. Dashboard normally
// does this, but when testing Devices in isolation we need a wrapper.
function DevicesWithInit() {
  const { loadInterfaces } = useScan();
  useEffect(() => { loadInterfaces(); }, [loadInterfaces]);
  return <Devices />;
}

describe('Devices', () => {
  it('renders device list with device cards', async () => {
    renderWithProviders(<DevicesWithInit />, {
      overrides: {
        scan_network: () => mockDevices,
      },
    });

    // Trigger scan to populate devices
    const user = (await import('@testing-library/user-event')).default.setup();
    await waitFor(() => {
      expect(screen.getByRole('button', { name: /Scan/i })).not.toBeDisabled();
    });
    await user.click(screen.getByRole('button', { name: /Scan/i }));

    await waitFor(() => {
      // Device cards should render with device IPs
      expect(screen.getByTitle('192.168.1.100')).toBeTruthy();
      expect(screen.getByTitle('192.168.1.1')).toBeTruthy();
    });
  });

  it('shows device hostname, IP, MAC, vendor, status', async () => {
    renderWithProviders(<DevicesWithInit />, {
      overrides: {
        scan_network: () => [mockDevice],
      },
    });

    const user = (await import('@testing-library/user-event')).default.setup();
    await waitFor(() => {
      expect(screen.getByRole('button', { name: /Scan/i })).not.toBeDisabled();
    });
    await user.click(screen.getByRole('button', { name: /Scan/i }));

    await waitFor(() => {
      // Model shown as device name (falls back to hostname if no model)
      expect(screen.getByText('MacBook Pro (MacBookPro18,3)')).toBeTruthy();
      // IP shown in meta
      expect(screen.getByTitle('192.168.1.100')).toBeTruthy();
      // MAC shown in meta
      expect(screen.getByText('AA:BB:CC:DD:EE:FF')).toBeTruthy();
      // Vendor shown in meta
      expect(screen.getByText('Apple Inc.')).toBeTruthy();
    });
  });

  it('grays out offline device rows', async () => {
    renderWithProviders(<DevicesWithInit />, {
      overrides: {
        scan_network: () => mockDevices,
      },
    });

    const user = (await import('@testing-library/user-event')).default.setup();
    await waitFor(() => {
      expect(screen.getByRole('button', { name: /Scan/i })).not.toBeDisabled();
    });
    await user.click(screen.getByRole('button', { name: /Scan/i }));

    await waitFor(() => {
      expect(screen.getByText('old-phone')).toBeTruthy();
    });

    expect(screen.getByText('old-phone').closest('tr')).toHaveClass('device-row-offline');
    expect(screen.getByText('MacBook Pro (MacBookPro18,3)').closest('tr')).not.toHaveClass('device-row-offline');
  });

  it('shows gateway badge for gateway devices', async () => {
    renderWithProviders(<DevicesWithInit />, {
      overrides: {
        scan_network: () => [mockGateway],
      },
    });

    const user = (await import('@testing-library/user-event')).default.setup();
    await waitFor(() => {
      expect(screen.getByRole('button', { name: /Scan/i })).not.toBeDisabled();
    });
    await user.click(screen.getByRole('button', { name: /Scan/i }));

    await waitFor(() => {
      expect(screen.getByText('Gateway')).toBeTruthy();
    });
  });

  it('marks devices running OpenFing Agent', async () => {
    const agentDevice = [
      {
        ...mockDevice,
        ip: "192.168.1.50",
        hostname: "agent-box",
        is_openfing_agent: true,
        agent_id: "agent-12345678",
        agent_version: "0.1.0",
      },
    ];
    renderWithProviders(<DevicesWithInit />, {
      overrides: {
        scan_network: () => agentDevice,
      },
    });

    const user = (await import('@testing-library/user-event')).default.setup();
    await waitFor(() => {
      expect(screen.getByRole("button", { name: /Scan/i })).not.toBeDisabled();
    });
    await user.click(screen.getByRole("button", { name: /Scan/i }));

    await waitFor(() => {
      expect(screen.getByText("OpenFing Agent")).toBeTruthy();
    });
  });

  it('search filter works by IP, hostname, vendor', async () => {
    renderWithProviders(<DevicesWithInit />, {
      overrides: {
        scan_network: () => mockDevices,
      },
    });

    const user = (await import('@testing-library/user-event')).default.setup();
    await waitFor(() => {
      expect(screen.getByRole('button', { name: /Scan/i })).not.toBeDisabled();
    });
    await user.click(screen.getByRole('button', { name: /Scan/i }));

    // Wait for devices to appear
    await waitFor(() => {
      expect(screen.getByTitle('192.168.1.100')).toBeTruthy();
    });

    // Filter by hostname (search matches hostname even if model is displayed)
    const searchInput = screen.getByPlaceholderText('Search devices...');
    await user.clear(searchInput);
    await user.type(searchInput, 'router');

    await waitFor(() => {
      expect(screen.getByText('TP-Link Archer C7')).toBeTruthy();
      // Other devices should be filtered out
      expect(screen.queryByText('test-laptop')).toBeNull();
    });

    // Filter by vendor
    await user.clear(searchInput);
    await user.type(searchInput, 'Apple');

    await waitFor(() => {
      expect(screen.getByText('MacBook Pro (MacBookPro18,3)')).toBeTruthy();
      expect(screen.queryByText('TP-Link Archer C7')).toBeNull();
    });

    // Filter by IP
    await user.clear(searchInput);
    await user.type(searchInput, '192.168.1.101');

    await waitFor(() => {
      expect(screen.getByText('old-phone')).toBeTruthy();
      expect(screen.queryByText('MacBook Pro (MacBookPro18,3)')).toBeNull();
    });
  });

  it('shows empty state when no devices', async () => {
    renderWithProviders(<Devices />, {
      overrides: {
        scan_network: () => [],
      },
    });

    // Devices starts empty (no scan triggered), so empty state shows
    await waitFor(() => {
      expect(screen.getByText(/No devices found/i)).toBeTruthy();
    });
  });

  it('shows CSV and JSON export buttons when devices exist', async () => {
    renderWithProviders(<DevicesWithInit />, {
      overrides: {
        scan_network: () => mockDevices,
      },
    });

    const user = (await import('@testing-library/user-event')).default.setup();
    await waitFor(() => {
      expect(screen.getByRole('button', { name: /Scan/i })).not.toBeDisabled();
    });
    await user.click(screen.getByRole('button', { name: /Scan/i }));

    await waitFor(() => {
      expect(screen.getByText(/CSV/)).toBeTruthy();
      expect(screen.getByText(/JSON/)).toBeTruthy();
    });
  });

  it('shows scan button', async () => {
    renderWithProviders(<Devices />);

    await waitFor(() => {
      expect(screen.getByRole('button', { name: /Scan/i })).toBeTruthy();
    });
  });
});
