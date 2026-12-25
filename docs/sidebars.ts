import type {SidebarsConfig} from '@docusaurus/plugin-content-docs';

const sidebars: SidebarsConfig = {
  tutorialSidebar: [
    'intro',
    {
      type: 'category',
      label: 'Getting Started',
      items: [
        'getting-started/installation',
        'getting-started/quick-start',
        'getting-started/configuration',
      ],
    },
    {
      type: 'category',
      label: 'Architecture',
      items: [
        'architecture/overview',
        'architecture/monorepo',
        'architecture/data-flow',
        'architecture/cross-platform',
      ],
    },
    {
      type: 'category',
      label: 'Core Library',
      items: [
        'core/overview',
        'core/scanner',
        'core/fingerprint',
        'core/network',
        'core/storage',
        'core/platform',
      ],
    },
    {
      type: 'category',
      label: 'Desktop App',
      items: [
        'desktop/overview',
        'desktop/tauri-bridge',
        'desktop/pages',
        'desktop/rpc-server',
      ],
    },
    {
      type: 'category',
      label: 'Android App',
      items: [
        'mobile/overview',
        'mobile/ffi-bridge',
      ],
    },
    {
      type: 'category',
      label: 'Headless Agent',
      items: ['agent/overview', 'agent/hub'],
    },
    {
      type: 'category',
      label: 'API Reference',
      items: [
        'api/rpc-endpoints',
        'api/tauri-commands',
        'api/data-models',
      ],
    },
    {
      type: 'category',
      label: 'Advanced Topics',
      items: [
        'advanced/raw-sockets',
        'advanced/arp-blocking',
        'advanced/device-fingerprinting',
        'advanced/performance',
      ],
    },
    'contributing',
  ],
};

export default sidebars;
