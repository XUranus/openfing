import { describe, it, expect } from 'vitest';
import { render } from '@testing-library/react';
import { VendorLogo, hasVendorLogo } from '../components/icons';

describe('vendor logos', () => {
  const vendors = [
    'Zhejiang Dahua Technology Co., Ltd.',
    'CLOUD NETWORK TECHNOLOGY SINGAPORE PTE. LTD.',
    'Ugreen Group Limited',
    'Shanghai Imilab Technology Co.Ltd',
    'CHINA DRAGON TECHNOLOGY LIMITED',
    'Hikvision Digital Technology Co., Ltd.',
    'Reolink Innovation Limited',
    'Tenda Technology',
    'ZTE Corporation',
    'Seiko Epson Corporation',
    'TP-Link Systems Inc.',
  ];

  it.each(vendors)('recognizes %s', (vendor) => {
    expect(hasVendorLogo(vendor)).toBe(true);
  });

  it('renders theme-aware Dahua image marks', () => {
    const { container } = render(<VendorLogo vendor="Zhejiang Dahua Technology Co., Ltd." size={28} />);
    const imgs = container.querySelectorAll('img');
    expect(imgs.length).toBe(2);
    expect(imgs[0].getAttribute('src')).toBe('/vendors/dahua-light.png');
    expect(imgs[1].getAttribute('src')).toBe('/vendors/dahua-dark.png');
  });

  it('renders Foxconn and Imilab raster marks', () => {
    const { container: fox } = render(<VendorLogo vendor="CLOUD NETWORK TECHNOLOGY SINGAPORE PTE. LTD." size={28} />);
    expect(fox.querySelector('img')?.getAttribute('src')).toBe('/vendors/foxconn.png');

    const { container: imilab } = render(<VendorLogo vendor="Shanghai Imilab Technology Co.Ltd" size={28} />);
    expect(imilab.querySelector('img')?.getAttribute('src')).toBe('/vendors/imilab.png');
  });

  it('returns null for unknown vendors without a real logo', () => {
    expect(hasVendorLogo('Acme Unknown Devices')).toBe(false);
    const { container } = render(<VendorLogo vendor="Acme Unknown Devices" size={28} />);
    expect(container.innerHTML).toBe('');
  });
});
