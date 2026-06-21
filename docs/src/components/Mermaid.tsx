import React, {useEffect, useRef} from 'react';

interface MermaidProps {
  chart: string;
}

export default function Mermaid({chart}: MermaidProps): React.JSX.Element {
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!ref.current) return;

    const renderMermaid = async () => {
      try {
        const mermaid = (await import('mermaid')).default;
        mermaid.initialize({
          startOnLoad: false,
          theme: document.documentElement.getAttribute('data-theme') === 'dark' ? 'dark' : 'neutral',
          securityLevel: 'loose',
        });

        const id = `mermaid-${Math.random().toString(36).slice(2, 9)}`;
        const {svg} = await mermaid.render(id, chart);
        if (ref.current) {
          ref.current.innerHTML = svg;
        }
      } catch (e) {
        console.error('Mermaid render error:', e);
        if (ref.current) {
          ref.current.innerHTML = `<pre style="color:red">Mermaid Error: ${e}</pre>`;
        }
      }
    };

    renderMermaid();
  }, [chart]);

  return <div ref={ref} className="mermaid-container" />;
}
