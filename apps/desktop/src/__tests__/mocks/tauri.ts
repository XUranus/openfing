type Handler = (args?: any) => any;

// Store handlers on globalThis so vi.mock factory can access them
const g = globalThis as any;
if (!g.__tauriHandlers) {
  g.__tauriHandlers = new Map<string, Handler>();
}
const handlers: Map<string, Handler> = g.__tauriHandlers;

export function mockCommand(name: string, handler: Handler) {
  handlers.set(name, handler);
}

export function mockCommands(commands: Record<string, Handler>) {
  for (const [name, handler] of Object.entries(commands)) {
    handlers.set(name, handler);
  }
}

export function clearMocks() {
  handlers.clear();
}
