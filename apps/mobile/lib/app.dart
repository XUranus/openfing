import 'package:flutter/material.dart';
import 'package:go_router/go_router.dart';
import 'pages/dashboard_page.dart';
import 'pages/devices_page.dart';
import 'pages/device_detail_page.dart';
import 'pages/speed_test_page.dart';
import 'pages/settings_page.dart';

class OpenFingApp extends StatelessWidget {
  const OpenFingApp({super.key});

  @override
  Widget build(BuildContext context) {
    final router = GoRouter(
      initialLocation: '/',
      routes: [
        ShellRoute(
          builder: (context, state, child) => MainScaffold(child: child),
          routes: [
            GoRoute(path: '/', builder: (c, s) => const DashboardPage()),
            GoRoute(path: '/devices', builder: (c, s) => const DevicesPage()),
            GoRoute(
              path: '/devices/:ip',
              builder: (c, s) => DeviceDetailPage(ip: s.pathParameters['ip']!),
            ),
            GoRoute(path: '/speed', builder: (c, s) => const SpeedTestPage()),
            GoRoute(path: '/settings', builder: (c, s) => const SettingsPage()),
          ],
        ),
      ],
    );

    return MaterialApp.router(
      title: 'OpenFing',
      theme: ThemeData(
        useMaterial3: true,
        colorSchemeSeed: const Color(0xFF6366F1),
        brightness: Brightness.dark,
        scaffoldBackgroundColor: const Color(0xFF0F0F14),
      ),
      routerConfig: router,
    );
  }
}

class MainScaffold extends StatelessWidget {
  final Widget child;
  const MainScaffold({super.key, required this.child});

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      body: child,
      bottomNavigationBar: NavigationBar(
        selectedIndex: _currentIndex(context),
        onDestinationSelected: (i) => _onNavigate(context, i),
        destinations: const [
          NavigationDestination(
            icon: Icon(Icons.dashboard_outlined),
            selectedIcon: Icon(Icons.dashboard),
            label: 'Dashboard',
          ),
          NavigationDestination(
            icon: Icon(Icons.devices_outlined),
            selectedIcon: Icon(Icons.devices),
            label: 'Devices',
          ),
          NavigationDestination(
            icon: Icon(Icons.speed_outlined),
            selectedIcon: Icon(Icons.speed),
            label: 'Speed',
          ),
          NavigationDestination(
            icon: Icon(Icons.settings_outlined),
            selectedIcon: Icon(Icons.settings),
            label: 'Settings',
          ),
        ],
      ),
    );
  }

  int _currentIndex(BuildContext context) {
    final location = GoRouterState.of(context).uri.path;
    if (location == '/') return 0;
    if (location.startsWith('/devices')) return 1;
    if (location == '/speed') return 2;
    if (location == '/settings') return 3;
    return 0;
  }

  void _onNavigate(BuildContext context, int index) {
    switch (index) {
      case 0: context.go('/');
      case 1: context.go('/devices');
      case 2: context.go('/speed');
      case 3: context.go('/settings');
    }
  }
}
