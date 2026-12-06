import '../l10n/strings.dart';

class HubServer {
  const HubServer({
    required this.address,
    required this.name,
    required this.players,
    required this.softMaxPlayers,
    required this.tags,
    required this.preset,
    required this.map,
    required this.runLevel,
    required this.roundId,
    required this.statusMessage,
    this.roundStartTime = '',
    this.panicBunker = false,
    this.babyJail = false,
    this.queue = 0,
    this.hub = '',
  });

  final String address;
  final String name;
  final int players;
  final int softMaxPlayers;
  final List<String> tags;
  final String preset;
  final String map;
  final int runLevel;
  final int roundId;
  final String statusMessage;
  final String roundStartTime;
  final bool panicBunker;
  final bool babyJail;
  final int queue;
  final String hub;

  static String _string(Object? value) => value?.toString() ?? '';

  static int _int(Object? value) {
    if (value is int) {
      return value;
    }
    return int.tryParse(value?.toString() ?? '') ?? 0;
  }

  static List<String> _strings(Object? value) =>
      ((value as List?) ?? const []).map(_string).toList();

  static HubServer fromMap(Object? raw) {
    if (raw is! Map) {
      return const HubServer(
        address: '',
        name: '',
        players: 0,
        softMaxPlayers: 0,
        tags: [],
        preset: '',
        map: '',
        runLevel: 0,
        roundId: 0,
        statusMessage: '',
      );
    }
    return HubServer(
      address: _string(raw['address']),
      name: _string(raw['name']),
      players: _int(raw['players']),
      softMaxPlayers: _int(raw['soft_max_players']),
      tags: _strings(raw['tags']),
      preset: _string(raw['preset']),
      map: _string(raw['map']),
      runLevel: _int(raw['run_level']),
      roundId: _int(raw['round_id']),
      statusMessage: _string(raw['status_message']),
      roundStartTime: _string(raw['roundStartTime'] ?? raw['round_start_time']),
      panicBunker: raw['panic_bunker'] == true,
      babyJail: raw['baby_jail'] == true,
      queue: _int(raw['queue']),
      hub: _string(raw['hub']),
    );
  }

  bool get empty => address.isEmpty;

  DateTime? get roundStartedAt {
    final raw = roundStartTime.trim();
    if (raw.isEmpty) {
      return null;
    }
    return DateTime.tryParse(raw)?.toUtc();
  }

  bool get full => softMaxPlayers > 0 && players >= softMaxPlayers;

  String hubLabel(S s) => hub.isEmpty ? '' : s.hubPrefix(hub);

  String get playersLabel {
    if (softMaxPlayers <= 0) {
      return '$players';
    }
    return '$players/$softMaxPlayers';
  }

  String runLevelLabel(S s) {
    switch (runLevel) {
      case 0:
        return s.lobby;
      case 1:
        return s.inRound;
      case 2:
        return s.afterRound;
      default:
        return '';
    }
  }
}

class ServerPing {
  const ServerPing({
    required this.url,
    required this.pingMs,
    required this.online,
  });

  final String url;
  final int pingMs;
  final bool online;

  static ServerPing? fromMap(Object? raw) {
    if (raw is! Map) {
      return null;
    }
    return ServerPing(
      url: raw['url']?.toString() ?? '',
      pingMs: (raw['ms'] as num?)?.toInt() ?? 0,
      online: raw['online'] == true,
    );
  }

  String label(S s) => online ? s.ms(pingMs) : '—';

  int get quality {
    if (!online) {
      return 3;
    }
    if (pingMs < 120) {
      return 0;
    }
    return pingMs < 220 ? 1 : 2;
  }
}

class ModEntry {
  const ModEntry({
    required this.fileName,
    required this.path,
    required this.size,
    required this.kind,
    required this.name,
    required this.description,
    required this.version,
    this.game = false,
    this.legacy = false,
    this.preload = false,
    this.modId = '',
    this.author = '',
    this.engine = '',
    this.fork = '',
    this.deps = const [],
    this.missing = const [],
  });

  final String fileName;
  final String path;
  final int size;
  final String kind;
  final String name;
  final String description;
  final String version;
  final bool game;
  final bool legacy;
  final bool preload;
  final String modId;
  final String author;
  final String engine;
  final String fork;
  final List<String> deps;
  final List<String> missing;

  bool get isDll => kind == 'dll';

  bool get isGameMod => isDll && game;

  bool get isLegacy => isDll && legacy;

  bool get hasMarker => isDll && !game && !legacy;

  bool get hasManifest => modId.isNotEmpty || author.isNotEmpty || engine.isNotEmpty || fork.isNotEmpty || deps.isNotEmpty;

  String get modeLabelKey {
    if (isGameMod) {
      return 'sideload';
    }
    if (isLegacy) {
      return 'legacy';
    }
    return 'illusioMod';
  }

  static ModEntry fromMap(Object? raw) {
    if (raw is! Map) {
      return const ModEntry(
        fileName: '',
        path: '',
        size: 0,
        kind: 'zip',
        name: '',
        description: '',
        version: '',
      );
    }
    return ModEntry(
      fileName: raw['file_name']?.toString() ?? '',
      path: raw['path']?.toString() ?? '',
      size: (raw['size'] as num?)?.toInt() ?? 0,
      kind: raw['kind']?.toString() ?? 'zip',
      name: raw['name']?.toString() ?? '',
      description: raw['description']?.toString() ?? '',
      version: raw['version']?.toString() ?? '',
      game: raw['game'] == true,
      legacy: raw['legacy'] == true,
      preload: raw['preload'] == true,
      modId: raw['id']?.toString() ?? '',
      author: raw['author']?.toString() ?? '',
      engine: raw['engine']?.toString() ?? '',
      fork: raw['fork']?.toString() ?? '',
      deps: (raw['deps'] as List?)?.map((value) => value.toString()).toList() ?? const [],
      missing:
          (raw['missing'] as List?)?.map((value) => value.toString()).toList() ?? const [],
    );
  }

  String sizeLabel(S s) => s.formatBytes(size);
}

/// Запись каталога модов: манифест плюс ссылка для скачивания.
class CatalogEntry {
  const CatalogEntry({
    required this.id,
    required this.name,
    required this.version,
    required this.author,
    required this.description,
    required this.url,
    required this.file,
    required this.kind,
    required this.engine,
    required this.fork,
    required this.deps,
  });

  final String id;
  final String name;
  final String version;
  final String author;
  final String description;
  final String url;
  final String file;
  final String kind;
  final String engine;
  final String fork;
  final List<String> deps;

  String get title => name.isNotEmpty ? name : (id.isNotEmpty ? id : file);

  bool get isZip => kind == 'zip';

  Map<String, dynamic> toDownloadJson() => {
        'id': id,
        'name': name,
        'version': version,
        'author': author,
        'description': description,
        'url': url,
        'file': file,
        'kind': kind,
        'engine': engine,
        'fork': fork,
        'dependencies': deps,
      };

  static CatalogEntry fromMap(Object? raw) {
    if (raw is! Map) {
      return const CatalogEntry(
        id: '',
        name: '',
        version: '',
        author: '',
        description: '',
        url: '',
        file: '',
        kind: '',
        engine: '',
        fork: '',
        deps: [],
      );
    }
    return CatalogEntry(
      id: raw['id']?.toString() ?? '',
      name: raw['name']?.toString() ?? '',
      version: raw['version']?.toString() ?? '',
      author: raw['author']?.toString() ?? '',
      description: raw['description']?.toString() ?? '',
      url: raw['url']?.toString() ?? '',
      file: raw['file']?.toString() ?? '',
      kind: raw['kind']?.toString() ?? '',
      engine: raw['engine']?.toString() ?? '',
      fork: raw['fork']?.toString() ?? '',
      deps:
          (raw['dependencies'] as List?)?.map((value) => value.toString()).toList() ?? const [],
    );
  }

  /// Числовое сравнение версий по сегментам: «1.10» старше «1.9».
  static int compareVersions(String left, String right) {
    final a = _segments(left);
    final b = _segments(right);
    for (var i = 0; i < a.length && i < b.length; i++) {
      final cmp = a[i].compareTo(b[i]);
      if (cmp != 0) {
        return cmp;
      }
    }
    return a.length.compareTo(b.length);
  }

  static List<int> _segments(String version) {
    final result = <int>[];
    for (final part in version.split(RegExp(r'[.\-+~ ]'))) {
      final digits = RegExp(r'^\d+').firstMatch(part)?.group(0);
      if (digits == null) {
        continue;
      }
      result.add(int.tryParse(digits) ?? 0);
    }
    return result;
  }

  /// Статус относительно установленных модов: нет / та же версия / доступно обновление.
  static const int statusMissing = 0;
  static const int statusSame = 1;
  static const int statusUpdate = 2;

  int statusFor(List<ModEntry> installed) {
    final file = fileNameFor();
    bool match(ModEntry mod) {
      if (id.isNotEmpty && mod.modId == id) {
        return true;
      }
      return file.isNotEmpty && mod.fileName == file;
    }

    final matches = installed.where(match).toList();
    if (matches.isEmpty) {
      return statusMissing;
    }
    if (version.isEmpty) {
      return statusSame;
    }
    final best = matches.map((mod) => mod.version).reduce(_newer);
    return compareVersions(version, best) > 0 ? statusUpdate : statusSame;
  }

  static String _newer(String left, String right) => left.isEmpty
      ? right
      : (right.isEmpty ? left : (compareVersions(left, right) >= 0 ? left : right));

  String fileNameFor() {
    if (file.trim().isNotEmpty) {
      return file.trim().split('/').last;
    }
    final cleaned = url.trim().split(RegExp(r'[?#]')).first;
    if (cleaned.isEmpty) {
      return '';
    }
    final marker = cleaned.indexOf('://');
    final withoutScheme = marker >= 0 ? cleaned.substring(marker + 3) : cleaned;
    final slash = withoutScheme.indexOf('/');
    if (slash < 0) {
      return '';
    }
    final path = withoutScheme.substring(slash + 1);
    if (path.isEmpty || path.endsWith('/')) {
      return '';
    }
    return path.split('/').last;
  }
}

class ResPackEntry {
  const ResPackEntry({
    required this.dirName,
    required this.path,
    required this.name,
    required this.description,
    required this.target,
    required this.files,
    required this.size,
    required this.valid,
  });

  final String dirName;
  final String path;
  final String name;
  final String description;
  final String target;
  final int files;
  final int size;
  final bool valid;

  static ResPackEntry fromMap(Object? raw) {
    if (raw is! Map) {
      return const ResPackEntry(
        dirName: '',
        path: '',
        name: '',
        description: '',
        target: '',
        files: 0,
        size: 0,
        valid: false,
      );
    }
    return ResPackEntry(
      dirName: raw['dir_name']?.toString() ?? '',
      path: raw['path']?.toString() ?? '',
      name: raw['name']?.toString() ?? '',
      description: raw['description']?.toString() ?? '',
      target: raw['target']?.toString() ?? '',
      files: (raw['files'] as num?)?.toInt() ?? 0,
      size: (raw['size'] as num?)?.toInt() ?? 0,
      valid: raw['valid'] == true,
    );
  }

  String sizeLabel(S s) => s.formatBytes(size);
}
