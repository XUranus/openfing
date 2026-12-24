import { describe, it, expect } from 'vitest';
import { useEffect } from 'react';
import { Routes, Route } from 'react-router-dom';
import DeviceDetail from '../pages/DeviceDetail';
import { useScan } from '../context/ScanContext';
import { renderWithProviders, screen, waitFor } from './helpers';
import { mockDevice } from './mocks/fixtures';
import type { Device } from '../types';

const deviceWithPortsAndServices: Device = {
  ...mockDevice,
  mac: 'AA:BB:CC:DD:EE:FF',
  hostname: 'test-laptop',
  vendor: 'Apple Inc.',
  device_type: 'laptop',
  os_guess: 'macOS',
  open_ports: [
    { number: 22, protocol: 'tcp', state: 'open', service: 'ssh', banner: 'OpenSSH_8.9' },
    { number: 80, protocol: 'tcp', state: 'open', service: 'http', banner: 'nginx' },
  ],
  services: [
    { name: 'ssh', port: 22, protocol: 'tcp', version: '8.9', extra_info: null },
    { name: 'http', port: 80, protocol: 'tcp', version: '1.21', extra_info: null },
  ],
};

// DeviceDetail uses useParams() to get `:ip` from the route, and scanHost()
// from ScanContext which requires selectedInterface. This wrapper loads
// interfaces, waits for selectedInterface, and wraps DeviceDetail in a Route.
function DeviceDetailWithInit() {
  const { loadInterfaces, selectedInterface } = useScan();
  useEffect(() => { loadInterfaces(); }, [loadInterfaces]);
  if (!selectedInterface) return null;
  return (
    <Routes>
      <Route path="/devices/:ip" element={<DeviceDetail />} />
    </Routes>
  );
}

function renderDeviceDetail(device: Device = deviceWithPortsAndServices) {
  return renderWithProviders(<DeviceDetailWithInit />, {
    route: `/devices/${device.ip}`,
    overrides: {
      scan_host: () => device,
    },
  });
}

describe('DeviceDetail', () => {
  it('renders device info (IP, MAC, hostname, vendor, type, OS)', async () => {
    renderDeviceDetail();

    await waitFor(() => {
      // IP appears in header h2 and in the Network card dd
      expect(screen.getAllByTitle('192.168.1.100').length).toBeGreaterThanOrEqual(1);
      expect(screen.getByText('AA:BB:CC:DD:EE:FF')).toBeTruthy();
      // hostname appears in header h2 and in the Network card dd
      expect(screen.getAllByText('test-laptop').length).toBeGreaterThanOrEqual(2);
      // Device card
      expect(screen.getByText('Apple Inc.')).toBeTruthy();
      expect(screen.getByText('Laptop')).toBeTruthy();
      expect(screen.getByText('macOS')).toBeTruthy();
      // Section headers
      expect(screen.getByText('Network')).toBeTruthy();
      expect(screen.getByText('Device')).toBeTruthy();
    });
  });

  it('shows open ports table', async () => {
    renderDeviceDetail();

    await waitFor(() => {
      expect(screen.getByText(/Open Ports/)).toBeTruthy();
      // Table headers
      expect(screen.getByText('Protocol')).toBeTruthy();
      expect(screen.getByText('State')).toBeTruthy();
      expect(screen.getByText('Service')).toBeTruthy();
      expect(screen.getByText('Banner')).toBeTruthy();
      // Port numbers in the ports table (exact text)
      expect(screen.getByText('22')).toBeTruthy();
      expect(screen.getByText('80')).toBeTruthy();
      // "ssh" appears in both ports table and services section
      expect(screen.getAllByText('ssh').length).toBeGreaterThanOrEqual(2);
      expect(screen.getByText('OpenSSH_8.9')).toBeTruthy();
    });
  });

  it('shows services section', async () => {
    renderDeviceDetail();

    await waitFor(() => {
      expect(screen.getByText(/Services/)).toBeTruthy();
      expect(screen.getByText('8.9')).toBeTruthy();
      expect(screen.getByText('1.21')).toBeTruthy();
      expect(screen.getByText('22/tcp')).toBeTruthy();
      expect(screen.getByText('80/tcp')).toBeTruthy();
    });
  });

  it('shows custom port scan section', async () => {
    renderDeviceDetail();

    await waitFor(() => {
      expect(screen.getByText('Custom Port Scan')).toBeTruthy();
      expect(screen.getByPlaceholderText('e.g. 80,443,3306,8080')).toBeTruthy();
      expect(screen.getByRole('button', { name: 'Scan TCP' })).toBeTruthy();
      expect(screen.getByRole('button', { name: 'Scan UDP' })).toBeTruthy();
    });
  });

  it('shows Wake on LAN button when device has MAC', async () => {
    renderDeviceDetail();

    await waitFor(() => {
      expect(screen.getByRole('button', { name: /Wake on LAN/i })).toBeTruthy();
    });
  });

  it('shows back button', async () => {
    renderDeviceDetail();

    await waitFor(() => {
      expect(screen.getByRole('button', { name: /Back/i })).toBeTruthy();
    });
  });
});
