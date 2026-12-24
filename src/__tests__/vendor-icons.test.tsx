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

  it('renders Foxconn vector mark and Imilab raster mark', () => {
    const { container: fox } = render(<VendorLogo vendor="CLOUD NETWORK TECHNOLOGY SINGAPORE PTE. LTD." size={28} />);
    expect(fox.querySelector('svg path')).toBeTruthy();
    expect(fox.querySelector('svg')?.getAttribute('viewBox')).toBe('0 0 378 81');

    const { container: imilab } = render(<VendorLogo vendor="Shanghai Imilab Technology Co.Ltd" size={28} />);
    expect(imilab.querySelector('img')?.getAttribute('src')).toBe('/vendors/imilab.png');
  });

  it('renders official TP-Link wordmark logo and UGREEN app icon', () => {
    const { container: tp } = render(<VendorLogo vendor="TP-Link Systems Inc." size={28} />);
    expect(tp.querySelector('svg')?.getAttribute('viewBox')).toBe('0 0 105 40');
    expect(tp.querySelectorAll('path').length).toBeGreaterThanOrEqual(9);

    const { container: ug } = render(<VendorLogo vendor="Ugreen Group Limited" size={28} />);
    expect(ug.querySelector('rect')?.getAttribute('fill')).toBe('#007934');
    expect(ug.querySelector('svg path')?.getAttribute('fill')).toBe('#FFFFFF');
  });

  it('returns null for unknown vendors without a real logo', () => {
    expect(hasVendorLogo('Acme Unknown Devices')).toBe(false);
    const { container } = render(<VendorLogo vendor="Acme Unknown Devices" size={28} />);
    expect(container.innerHTML).toBe('');
  });
});
