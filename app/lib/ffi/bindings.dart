import 'dart:convert';
import 'dart:ffi';
import 'dart:io';

import 'package:ffi/ffi.dart';

typedef VersionNative = Pointer<Utf8> Function();
typedef TakeStringNative = Pointer<Utf8> Function(Pointer<Utf8>);
typedef FreeNative = Void Function(Pointer<Utf8>);

class Core {
  Core._();

  static const String defaultAuthUrl = 'https://auth.spacestation14.com/';

  static DynamicLibrary _open() {
    if (Platform.isWindows) {
      return DynamicLibrary.open('illusio.dll');
    }
    if (Platform.isMacOS) {
      return DynamicLibrary.open('libillusio.dylib');
    }
    return DynamicLibrary.open('libillusio.so');
  }

  static final DynamicLibrary _lib = _open();
  static final Pointer<Utf8> Function() _version = _lib
      .lookup<NativeFunction<VersionNative>>('illusio_version')
      .asFunction();
  static final Pointer<Utf8> Function() _configDir = _lib
      .lookup<NativeFunction<VersionNative>>('illusio_config_dir')
      .asFunction();
  static final Pointer<Utf8> Function() _loadConfig = _lib
      .lookup<NativeFunction<VersionNative>>('illusio_load_config')
      .asFunction();
  static final Pointer<Utf8> Function(Pointer<Utf8>) _saveConfig = _lib
      .lookup<NativeFunction<TakeStringNative>>('illusio_save_config')
      .asFunction();
  static final Pointer<Utf8> Function(Pointer<Utf8>) _fetchStatus = _lib
      .lookup<NativeFunction<TakeStringNative>>('illusio_fetch_status')
      .asFunction();
  static final Pointer<Utf8> Function(Pointer<Utf8>) _launch = _lib
      .lookup<NativeFunction<TakeStringNative>>('illusio_launch')
      .asFunction();
  static final Pointer<Utf8> Function(Pointer<Utf8>) _fetchInfo = _lib
      .lookup<NativeFunction<TakeStringNative>>('illusio_fetch_info')
      .asFunction();
  static final Pointer<Utf8> Function(Pointer<Utf8>) _startDownload = _lib
      .lookup<NativeFunction<TakeStringNative>>('illusio_start_download')
      .asFunction();
  static final Pointer<Utf8> Function() _downloadState = _lib
      .lookup<NativeFunction<VersionNative>>('illusio_download_state')
      .asFunction();
  static final Pointer<Utf8> Function() _downloadCancel = _lib
      .lookup<NativeFunction<VersionNative>>('illusio_download_cancel')
      .asFunction();
  static final Pointer<Utf8> Function(Pointer<Utf8>) _authenticate = _lib
      .lookup<NativeFunction<TakeStringNative>>('illusio_authenticate')
      .asFunction();
  static final Pointer<Utf8> Function(Pointer<Utf8>) _refreshLogin = _lib
      .lookup<NativeFunction<TakeStringNative>>('illusio_refresh_login')
      .asFunction();
  static final Pointer<Utf8> Function(Pointer<Utf8>) _checkToken = _lib
      .lookup<NativeFunction<TakeStringNative>>('illusio_check_token')
      .asFunction();
  static final Pointer<Utf8> Function(Pointer<Utf8>) _logout = _lib
      .lookup<NativeFunction<TakeStringNative>>('illusio_logout')
      .asFunction();
  static final Pointer<Utf8> Function(Pointer<Utf8>) _fetchServers = _lib
      .lookup<NativeFunction<TakeStringNative>>('illusio_fetch_servers')
      .asFunction();
  static final Pointer<Utf8> Function(Pointer<Utf8>) _openUrl = _lib
      .lookup<NativeFunction<TakeStringNative>>('illusio_open_url')
      .asFunction();
  static final Pointer<Utf8> Function(Pointer<Utf8>) _openPath = _lib
      .lookup<NativeFunction<TakeStringNative>>('illusio_open_path')
      .asFunction();
  static final Pointer<Utf8> Function(Pointer<Utf8>) _scanMods = _lib
      .lookup<NativeFunction<TakeStringNative>>('illusio_scan_mods')
      .asFunction();
  static final Pointer<Utf8> Function(Pointer<Utf8>) _catalogFetch = _lib
      .lookup<NativeFunction<TakeStringNative>>('illusio_catalog_fetch')
      .asFunction();
  static final Pointer<Utf8> Function(Pointer<Utf8>) _modDownload = _lib
      .lookup<NativeFunction<TakeStringNative>>('illusio_mod_download')
      .asFunction();
  static final Pointer<Utf8> Function(Pointer<Utf8>) _localList = _lib
      .lookup<NativeFunction<TakeStringNative>>('illusio_local_list')
      .asFunction();
  static final Pointer<Utf8> Function(Pointer<Utf8>) _localStart = _lib
      .lookup<NativeFunction<TakeStringNative>>('illusio_local_start')
      .asFunction();
  static final Pointer<Utf8> Function() _localStop = _lib
      .lookup<NativeFunction<VersionNative>>('illusio_local_stop')
      .asFunction();
  static final Pointer<Utf8> Function() _localStatus = _lib
      .lookup<NativeFunction<VersionNative>>('illusio_local_status')
      .asFunction();
  static final Pointer<Utf8> Function(Pointer<Utf8>) _profileExport = _lib
      .lookup<NativeFunction<TakeStringNative>>('illusio_profile_export')
      .asFunction();
  static final Pointer<Utf8> Function(Pointer<Utf8>) _profileImport = _lib
      .lookup<NativeFunction<TakeStringNative>>('illusio_profile_import')
      .asFunction();
  static final Pointer<Utf8> Function() _modsDir = _lib
      .lookup<NativeFunction<VersionNative>>('illusio_mods_dir')
      .asFunction();
  static final Pointer<Utf8> Function() _compatDir = _lib
      .lookup<NativeFunction<VersionNative>>('illusio_compat_dir')
      .asFunction();
  static final Pointer<Utf8> Function() _resPacksDir = _lib
      .lookup<NativeFunction<VersionNative>>('illusio_res_packs_dir')
      .asFunction();
  static final Pointer<Utf8> Function() _dumpsDir = _lib
      .lookup<NativeFunction<VersionNative>>('illusio_dumps_dir')
      .asFunction();
  static final Pointer<Utf8> Function(Pointer<Utf8>) _listPacks = _lib
      .lookup<NativeFunction<TakeStringNative>>('illusio_list_packs')
      .asFunction();
  static final Pointer<Utf8> Function() _clearCache = _lib
      .lookup<NativeFunction<VersionNative>>('illusio_clear_cache')
      .asFunction();
  static final Pointer<Utf8> Function(Pointer<Utf8>) _pingServers = _lib
      .lookup<NativeFunction<TakeStringNative>>('illusio_ping_servers')
      .asFunction();
  static final Pointer<Utf8> Function(Pointer<Utf8>) _proxyProbe = _lib
      .lookup<NativeFunction<TakeStringNative>>('illusio_proxy_probe')
      .asFunction();
  static final Pointer<Utf8> Function(Pointer<Utf8>) _proxySession = _lib
      .lookup<NativeFunction<TakeStringNative>>('illusio_proxy_session')
      .asFunction();
  static final Pointer<Utf8> Function(Pointer<Utf8>) _contentState = _lib
      .lookup<NativeFunction<TakeStringNative>>('illusio_content_state')
      .asFunction();
  static final Pointer<Utf8> Function(Pointer<Utf8>) _updateCheck = _lib
      .lookup<NativeFunction<TakeStringNative>>('illusio_update_check')
      .asFunction();
  static final Pointer<Utf8> Function(Pointer<Utf8>) _selfUpdate = _lib
      .lookup<NativeFunction<TakeStringNative>>('illusio_self_update')
      .asFunction();
  static final Pointer<Utf8> Function(Pointer<Utf8>) _releasesList = _lib
      .lookup<NativeFunction<TakeStringNative>>('illusio_releases_list')
      .asFunction();
  static final Pointer<Utf8> Function(Pointer<Utf8>) _releaseInstall = _lib
      .lookup<NativeFunction<TakeStringNative>>('illusio_release_install')
      .asFunction();
  static final Pointer<Utf8> Function() _releaseProgress = _lib
      .lookup<NativeFunction<VersionNative>>('illusio_release_progress')
      .asFunction();
  static final Pointer<Utf8> Function(Pointer<Utf8>) _startVerify = _lib
      .lookup<NativeFunction<TakeStringNative>>('illusio_start_verify')
      .asFunction();
  static final Pointer<Utf8> Function() _updateFinalize = _lib
      .lookup<NativeFunction<VersionNative>>('illusio_update_finalize')
      .asFunction();
  static final Pointer<Utf8> Function(Pointer<Utf8>) _enginesImport = _lib
      .lookup<NativeFunction<TakeStringNative>>('illusio_engines_import')
      .asFunction();
  static final Pointer<Utf8> Function() _enginesList = _lib
      .lookup<NativeFunction<VersionNative>>('illusio_engines_list')
      .asFunction();
  static final Pointer<Utf8> Function(Pointer<Utf8>) _enginesRemove = _lib
      .lookup<NativeFunction<TakeStringNative>>('illusio_engines_remove')
      .asFunction();
  static final Pointer<Utf8> Function() _cullContent = _lib
      .lookup<NativeFunction<VersionNative>>('illusio_cull_content')
      .asFunction();
  static final Pointer<Utf8> Function() _logsDir = _lib
      .lookup<NativeFunction<VersionNative>>('illusio_logs_dir')
      .asFunction();
  static final Pointer<Utf8> Function(Pointer<Utf8>) _ipcInit = _lib
      .lookup<NativeFunction<TakeStringNative>>('illusio_ipc_init')
      .asFunction();
  static final Pointer<Utf8> Function() _ipcPoll = _lib
      .lookup<NativeFunction<VersionNative>>('illusio_ipc_poll')
      .asFunction();
  static final Pointer<Utf8> Function() _launchStatus = _lib
      .lookup<NativeFunction<VersionNative>>('illusio_launch_status')
      .asFunction();
  static final Pointer<Utf8> Function() _health = _lib
      .lookup<NativeFunction<VersionNative>>('illusio_health')
      .asFunction();
  static final Pointer<Utf8> Function(Pointer<Utf8>) _engineModules = _lib
      .lookup<NativeFunction<TakeStringNative>>('illusio_engine_modules')
      .asFunction();
  static final void Function(Pointer<Utf8>) _free = _lib
      .lookup<NativeFunction<FreeNative>>('illusio_free')
      .asFunction();

  static String version() {
    final result = _run(_version);
    final value = result['version'];
    return value is String ? value : '0.0.0';
  }

  static Map<String, dynamic> configDir() => _run(_configDir);

  static Map<String, dynamic> loadConfig() => _run(_loadConfig);

  static Map<String, dynamic> saveConfig(String json) =>
      _withString(json, _saveConfig);

  static Map<String, dynamic> fetchStatus(String url) =>
      _withString(url, _fetchStatus);

  static Map<String, dynamic> launch(String spec) => _withString(spec, _launch);

  static Map<String, dynamic> fetchInfo(String url) =>
      _withString(url, _fetchInfo);

  static Map<String, dynamic> startDownload(String spec) =>
      _withString(spec, _startDownload);

  static Map<String, dynamic> downloadState() => _run(_downloadState);

  static Map<String, dynamic> downloadCancel() => _run(_downloadCancel);

  static Map<String, dynamic> authenticate(String json) =>
      _withString(json, _authenticate);

  static Map<String, dynamic> refreshLogin(String json) =>
      _withString(json, _refreshLogin);

  static Map<String, dynamic> checkToken(String json) =>
      _withString(json, _checkToken);

  static Map<String, dynamic> logout(String json) => _withString(json, _logout);

  static Map<String, dynamic> fetchServers(String url) =>
      _withString(url, _fetchServers);

  static Map<String, dynamic> openUrl(String url) => _withString(url, _openUrl);

  static Map<String, dynamic> openPath(String path) =>
      _withString(path, _openPath);

  static Map<String, dynamic> scanMods(String dir) =>
      _withString(dir, _scanMods);

  static Map<String, dynamic> catalogFetch(String json) =>
      _withString(json, _catalogFetch);

  static Map<String, dynamic> modDownload(String json) =>
      _withString(json, _modDownload);

  static Map<String, dynamic> localList(String json) =>
      _withString(json, _localList);

  static Map<String, dynamic> localStart(String json) =>
      _withString(json, _localStart);

  static Map<String, dynamic> localStop() => _run(_localStop);

  static Map<String, dynamic> localStatus() => _run(_localStatus);

  static Map<String, dynamic> profileExport(String path) =>
      _withString(path, _profileExport);

  static Map<String, dynamic> profileImport(String path) =>
      _withString(path, _profileImport);

  static Map<String, dynamic> modsDir() => _run(_modsDir);

  static Map<String, dynamic> compatDir() => _run(_compatDir);

  static Map<String, dynamic> resPacksDir() => _run(_resPacksDir);

  static Map<String, dynamic> dumpsDir() => _run(_dumpsDir);

  static Map<String, dynamic> listPacks(String dir) =>
      _withString(dir, _listPacks);

  static Map<String, dynamic> clearCache() => _run(_clearCache);

  static Map<String, dynamic> pingServers(String json) =>
      _withString(json, _pingServers);

  static Map<String, dynamic> logsDir() => _run(_logsDir);

  static Map<String, dynamic> proxyProbe(String json) =>
      _withString(json, _proxyProbe);

  static Map<String, dynamic> proxySession(String json) =>
      _withString(json, _proxySession);

  static Map<String, dynamic> contentState(String json) =>
      _withString(json, _contentState);

  static Map<String, dynamic> updateCheck(String json) =>
      _withString(json, _updateCheck);

  static Map<String, dynamic> selfUpdate(String json) =>
      _withString(json, _selfUpdate);

  static Map<String, dynamic> releasesList(String json) =>
      _withString(json, _releasesList);

  static Map<String, dynamic> releaseInstall(String json) =>
      _withString(json, _releaseInstall);

  static Map<String, dynamic> releaseProgress() => _run(_releaseProgress);

  static Map<String, dynamic> startVerify(String json) =>
      _withString(json, _startVerify);

  static Map<String, dynamic> updateFinalize() => _run(_updateFinalize);

  static Map<String, dynamic> enginesImport(String json) =>
      _withString(json, _enginesImport);

  static Map<String, dynamic> enginesList() => _run(_enginesList);

  static Map<String, dynamic> enginesRemove(String json) =>
      _withString(json, _enginesRemove);

  static Map<String, dynamic> cullContent() => _run(_cullContent);

  static Map<String, dynamic> ipcInit(String json) => _withString(json, _ipcInit);

  static Map<String, dynamic> ipcPoll() => _run(_ipcPoll);

  static Map<String, dynamic> launchStatus() => _run(_launchStatus);

  static Map<String, dynamic> health() => _run(_health);

  static Map<String, dynamic> engineModules(String json) =>
      _withString(json, _engineModules);

  static const String registerUrl =
      'https://account.spacestation14.com/Register';
  static const String forgotPasswordUrl =
      'https://account.spacestation14.com/ForgotPassword';
  static const String resendConfirmationUrl =
      'https://account.spacestation14.com/ResendEmailConfirmation';
  static const String manageAccountUrl =
      'https://account.spacestation14.com/Manage';

  static Map<String, dynamic> _withString(
    String value,
    Pointer<Utf8> Function(Pointer<Utf8>) call,
  ) {
    final native = value.toNativeUtf8(allocator: malloc);
    try {
      return _run(() => call(native));
    } finally {
      malloc.free(native);
    }
  }

  static Map<String, dynamic> _run(Pointer<Utf8> Function() call) {
    Pointer<Utf8>? pointer;
    try {
      pointer = call();
      if (pointer == nullptr) {
        return {'ok': false, 'error': 'core empty reply'};
      }
      return _decode(pointer.toDartString());
    } catch (error) {
      return {'ok': false, 'error': error.toString()};
    } finally {
      if (pointer != null && pointer != nullptr) {
        _free(pointer);
      }
    }
  }

  static Map<String, dynamic> _decode(String raw) {
    final decoded = _tryDecode(raw);
    return decoded ?? {'ok': false, 'error': 'core invalid reply'};
  }

  static Map<String, dynamic>? _tryDecode(String raw) {
    try {
      final decoded = jsonDecode(raw);
      if (decoded is Map<String, dynamic>) {
        return decoded;
      }
    } catch (_) {
      return null;
    }
    return null;
  }
}
