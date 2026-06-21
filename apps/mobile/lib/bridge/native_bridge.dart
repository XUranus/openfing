import 'dart:convert';
import 'dart:ffi';
import 'dart:io';
import 'package:ffi/ffi.dart';

// ── C function signatures ──────────────────────────────

// void openfing_init()
typedef OpenFingInitNative = Void Function();
typedef OpenFingInitDart = void Function();

// char* openfing_get_interfaces()
typedef OpenFingGetInterfacesNative = Pointer<Utf8> Function();
typedef OpenFingGetInterfacesDart = Pointer<Utf8> Function();

// char* openfing_scan(const char* interface_json)
typedef OpenFingScanNative = Pointer<Utf8> Function(Pointer<Utf8> interfaceJson);
typedef OpenFingScanDart = Pointer<Utf8> Function(Pointer<Utf8> interfaceJson);

// char* openfing_scan_host(const char* interface_json, const char* ip_str)
typedef OpenFingScanHostNative = Pointer<Utf8> Function(Pointer<Utf8> interfaceJson, Pointer<Utf8> ipStr);
typedef OpenFingScanHostDart = Pointer<Utf8> Function(Pointer<Utf8> interfaceJson, Pointer<Utf8> ipStr);

// char* openfing_speed_test()
typedef OpenFingSpeedTestNative = Pointer<Utf8> Function();
typedef OpenFingSpeedTestDart = Pointer<Utf8> Function();

// void openfing_free_string(char* s)
typedef OpenFingFreeStringNative = Void Function(Pointer<Utf8> s);
typedef OpenFingFreeStringDart = void Function(Pointer<Utf8> s);

/// Bridge to the OpenFing Rust native library.
/// All methods are synchronous (run on background isolate via compute).
class NativeBridge {
  late final DynamicLibrary _lib;

  late final OpenFingInitDart _init;
  late final OpenFingGetInterfacesDart _getInterfaces;
  late final OpenFingScanDart _scan;
  late final OpenFingScanHostDart _scanHost;
  late final OpenFingSpeedTestDart _speedTest;
  late final OpenFingFreeStringDart _freeString;

  static NativeBridge? _instance;
  static NativeBridge get instance => _instance ??= NativeBridge._();

  NativeBridge._() {
    _lib = _loadLibrary();
    _init = _lib.lookupFunction<OpenFingInitNative, OpenFingInitDart>('openfing_init');
    _getInterfaces = _lib.lookupFunction<OpenFingGetInterfacesNative, OpenFingGetInterfacesDart>('openfing_get_interfaces');
    _scan = _lib.lookupFunction<OpenFingScanNative, OpenFingScanDart>('openfing_scan');
    _scanHost = _lib.lookupFunction<OpenFingScanHostNative, OpenFingScanHostDart>('openfing_scan_host');
    _speedTest = _lib.lookupFunction<OpenFingSpeedTestNative, OpenFingSpeedTestDart>('openfing_speed_test');
    _freeString = _lib.lookupFunction<OpenFingFreeStringNative, OpenFingFreeStringDart>('openfing_free_string');
  }

  DynamicLibrary _loadLibrary() {
    if (Platform.isAndroid) {
      return DynamicLibrary.open('libopenfing_ffi.so');
    } else if (Platform.isIOS) {
      return DynamicLibrary.open('openfing_ffi.framework/openfing_ffi');
    } else if (Platform.isLinux) {
      return DynamicLibrary.open('libopenfing_ffi.so');
    } else if (Platform.isMacOS) {
      return DynamicLibrary.open('libopenfing_ffi.dylib');
    } else if (Platform.isWindows) {
      return DynamicLibrary.open('openfing_ffi.dll');
    }
    throw UnsupportedError('Platform ${Platform.operatingSystem} not supported');
  }

  /// Initialize the Rust logging/tracing system.
  /// Call once at app startup.
  void init() {
    _init();
  }

  /// Get network interfaces as a JSON string.
  String? getInterfaces() {
    final ptr = _getInterfaces();
    return _readAndFree(ptr);
  }

  /// Perform a full network scan on the given interface.
  /// [interfaceJson] is a JSON-serialized NetworkInterface.
  /// Returns JSON array of Device objects, or null on error.
  String? scan(String interfaceJson) {
    final input = interfaceJson.toNativeUtf8();
    try {
      final ptr = _scan(input);
      return _readAndFree(ptr);
    } finally {
      calloc.free(input);
    }
  }

  /// Scan a single host.
  /// [interfaceJson] is a JSON-serialized NetworkInterface.
  /// [ip] is the target IP address string.
  /// Returns JSON Device object, or null on error.
  String? scanHost(String interfaceJson, String ip) {
    final ifacePtr = interfaceJson.toNativeUtf8();
    final ipPtr = ip.toNativeUtf8();
    try {
      final ptr = _scanHost(ifacePtr, ipPtr);
      return _readAndFree(ptr);
    } finally {
      calloc.free(ifacePtr);
      calloc.free(ipPtr);
    }
  }

  /// Run a speed test.
  /// Returns JSON SpeedTestResult, or null on error.
  String? speedTest() {
    final ptr = _speedTest();
    return _readAndFree(ptr);
  }

  /// Read a C string returned by Rust and free it.
  String? _readAndFree(Pointer<Utf8> ptr) {
    if (ptr == nullptr) return null;
    try {
      return ptr.toDartString();
    } finally {
      _freeString(ptr);
    }
  }
}
