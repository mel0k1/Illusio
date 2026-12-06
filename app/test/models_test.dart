import 'package:flutter_test/flutter_test.dart';

import 'package:illusio/models/hub_server.dart';
import 'package:illusio/models/server.dart';
import 'package:illusio/l10n/strings.dart';
import 'package:illusio/models/tags.dart';

void main() {
  test('hub server parses core payload', () {
    final server = HubServer.fromMap({
      'address': 'ss14s://erida.example.net',
      'name': 'Эрида',
      'players': 25,
      'soft_max_players': 100,
      'tags': ['lang:ru', 'region:eu_e', '18+'],
      'preset': 'Выживание+',
      'map': 'Box Station',
      'run_level': 1,
      'round_id': 5591,
      'status_message': 'привет',
    });
    expect(server.address, 'ss14s://erida.example.net');
    expect(server.name, 'Эрида');
    expect(server.playersLabel, '25/100');
    expect(server.runLevelLabel(const S('ru')), 'В раунде');
    expect(server.empty, isFalse);
  });

  test('hub server tolerates missing fields', () {
    final server = HubServer.fromMap({
      'address': 'ss14://example.com',
      'name': 'Test',
      'players': 4,
    });
    expect(server.softMaxPlayers, 0);
    expect(server.playersLabel, '4');
    expect(server.tags, isEmpty);
    expect(server.runLevelLabel(const S('ru')), 'Лобби');
  });

  test('empty hub server is marked empty', () {
    final server = HubServer.fromMap(null);
    expect(server.empty, isTrue);
  });

  test('round start time parses and tolerates junk', () {
    final server = HubServer.fromMap({
      'address': 'ss14://example.com',
      'round_start_time': '2026-01-01T10:00:00Z',
    });
    final started = server.roundStartedAt;
    expect(started, isNotNull);
    expect(started!.isUtc, isTrue);
    expect(
      server.roundStartedAt!.toIso8601String(),
      '2026-01-01T10:00:00.000Z',
    );

    final camel = HubServer.fromMap({
      'address': 'ss14://example.com',
      'roundStartTime': '2026-01-01T10:00:00Z',
    });
    expect(camel.roundStartedAt, isNotNull);

    final broken = HubServer.fromMap({
      'address': 'ss14://example.com',
      'round_start_time': 'not-a-date',
    });
    expect(broken.roundStartedAt, isNull);

    final missing = HubServer.fromMap({'address': 'ss14://example.com'});
    expect(missing.roundStartTime, isEmpty);
    expect(missing.roundStartedAt, isNull);
  });

  test('round clock formats hours and minutes', () {
    const ru = S('ru');
    const en = S('en');
    expect(ru.roundClock(0, 5), '5 м');
    expect(ru.roundClock(1, 23), '1 ч 23 м');
    expect(en.roundClock(0, 5), '5m');
    expect(en.roundClock(2, 7), '2h 7m');
  });

  test('mod entry parses and formats size', () {
    final mod = ModEntry.fromMap({
      'file_name': 'pack_a.zip',
      'path': '/data/mods/pack_a.zip',
      'size': 1048576,
    });
    expect(mod.fileName, 'pack_a.zip');
    expect(mod.sizeLabel(const S('ru')), '1.00 МБ');
    expect(ModEntry.fromMap(null).fileName, isEmpty);
  });

  test('mod entry resolves load mode', () {
    final marked = ModEntry.fromMap({
      'file_name': 'cool.dll',
      'path': '/data/mods/cool.dll',
      'kind': 'dll',
    });
    expect(marked.modeLabelKey, 'illusioMod');
    expect(marked.hasMarker, isTrue);

    final legacy = ModEntry.fromMap({
      'file_name': 'marsey.dll',
      'path': '/data/compat/marsey.dll',
      'kind': 'dll',
      'legacy': true,
    });
    expect(legacy.modeLabelKey, 'legacy');
    expect(legacy.isLegacy, isTrue);
    expect(legacy.isGameMod, isFalse);

    final game = ModEntry.fromMap({
      'file_name': 'cypher.dll',
      'path': '/data/compat/cypher/cypher.dll',
      'kind': 'dll',
      'game': true,
    });
    expect(game.modeLabelKey, 'sideload');
    expect(game.isGameMod, isTrue);
  });

  test('mod entry carries manifest metadata', () {
    final mod = ModEntry.fromMap({
      'file_name': 'full.dll',
      'path': '/data/compat/full/full.dll',
      'kind': 'dll',
      'id': 'full-mod',
      'author': 'nick',
      'engine': '>=250.0',
      'fork': 'wizards-den',
      'deps': ['Dep.dll'],
      'missing': ['Ghost.dll'],
    });
    expect(mod.modId, 'full-mod');
    expect(mod.author, 'nick');
    expect(mod.engine, '>=250.0');
    expect(mod.fork, 'wizards-den');
    expect(mod.deps, ['Dep.dll']);
    expect(mod.missing, ['Ghost.dll']);
    expect(mod.hasManifest, isTrue);

    final plain = ModEntry.fromMap({
      'file_name': 'plain.dll',
      'path': '/data/mods/plain.dll',
      'kind': 'dll',
    });
    expect(plain.hasManifest, isFalse);
    expect(plain.missing, isEmpty);
  });

  test('catalog entry compares versions and resolves files', () {
    expect(CatalogEntry.compareVersions('1.10', '1.9'), greaterThan(0));
    expect(CatalogEntry.compareVersions('1.0', '1.0'), 0);
    expect(CatalogEntry.compareVersions('250.4', '250'), greaterThan(0));
    final entry = CatalogEntry.fromMap({
      'id': 'marsey-name',
      'name': 'Marsey Name',
      'version': '1.4.2',
      'author': 'marsey',
      'url': 'https://host/files/Marsey.Name.dll?token=1',
      'kind': 'dll',
    });
    expect(entry.fileNameFor(), 'Marsey.Name.dll');
    expect(CatalogEntry.fromMap({
      'url': 'https://host/Pack.zip',
      'file': 'Explicit.zip',
    }).fileNameFor(), 'Explicit.zip');

    const installed = [
      ModEntry(
        fileName: 'Marsey.Name.dll',
        path: '/mods/Marsey.Name.dll',
        size: 1,
        kind: 'dll',
        name: 'Marsey Name',
        description: '',
        version: '1.4.0',
        modId: 'marsey-name',
      ),
    ];
    expect(entry.statusFor(installed), CatalogEntry.statusUpdate);
    expect(entry.statusFor(const []), CatalogEntry.statusMissing);
    final same = CatalogEntry.fromMap({
      'id': 'marsey-name',
      'version': '1.4.0',
      'url': 'https://host/files/Marsey.Name.dll',
    });
    expect(same.statusFor(installed), CatalogEntry.statusSame);
  });

  test('server tags infer from name', () {
    final server = HubServer.fromMap({
      'address': 'ss14://example.com',
      'name': '[RU] [18+] [LRP] Example',
      'players': 10,
    });
    final tags = ServerTagInfo.infer(server);
    expect(tags, contains('lang:ru'));
    expect(tags, contains('18+'));
    expect(tags, contains('rp:low'));
  });

  test('server tags respect explicit values and no_tag_infer', () {
    final explicit = HubServer.fromMap({
      'address': 'ss14://a.example',
      'name': '[EN] Server',
      'tags': ['lang:ru', 'region:eu_e'],
    });
    expect(ServerTagInfo.infer(explicit), contains('lang:ru'));
    expect(ServerTagInfo.infer(explicit), contains('region:eu_e'));
    expect(ServerTagInfo.infer(explicit), isNot(contains('lang:en')));
    final hidden = HubServer.fromMap({
      'address': 'ss14://b.example',
      'name': '[EN] [18+] Server',
      'tags': ['no_tag_infer'],
    });
    expect(ServerTagInfo.infer(hidden), isEmpty);
  });

  test('filter categories split correctly', () {
    expect(ServerTagInfo.categoryOf('lang:ru'), 'lang');
    expect(ServerTagInfo.categoryOf('region:eu'), 'region');
    expect(ServerTagInfo.categoryOf('rp:mrp'), 'rp');
    expect(ServerTagInfo.categoryOf('18+'), '18+');
    expect(ServerTagInfo.categoryOf('wl'), 'wl');
    final s = const S('ru');
    expect(ServerTagInfo.filterLabel('lang:ru', s), 'Язык: RU');
    expect(ServerTagInfo.filterLabel('rp:low', s), 'ЛРП');
    expect(ServerTagInfo.filterLabel('rp:med', s), 'МРП');
    expect(ServerTagInfo.filterLabel('rp:high', const S('en')), 'HRP');
    expect(ServerTagInfo.filterLabel('wl', s), 'Вайтлист');
    expect(ServerTagInfo.filterLabel('wl', const S('en')), 'Whitelist');
    expect(const S('en').playersOf(5, 0), '5 players');
    expect(const S('ru').playersOf(5, 0), '5 игроков');
  });

  test('ping quality maps to colors', () {
    expect(
      ServerPing.fromMap({'url': 'a', 'ms': 42, 'online': true})!.quality,
      0,
    );
    expect(
      ServerPing.fromMap({'url': 'a', 'ms': 150, 'online': true})!.quality,
      1,
    );
    expect(
      ServerPing.fromMap({'url': 'a', 'ms': 400, 'online': true})!.quality,
      2,
    );
    expect(
      ServerPing.fromMap({'url': 'a', 'ms': 0, 'online': false})!.quality,
      3,
    );
    expect(ServerPing.fromMap(null), isNull);
  });

  test('game server keeps raised time', () {
    final server = GameServer.fromJson({
      'name': 'A',
      'url': 'ss14://a.example',
      'raised': 12345,
    });
    expect(server.raised, 12345);
    final copy = server.copyWith(raised: 999);
    expect(copy.raised, 999);
    expect(copy.url, 'ss14://a.example');
  });

  test('strings switch language', () {
    const ru = S('ru');
    const en = S('en');
    expect(ru.servers, 'Сервера');
    expect(en.servers, 'Servers');
    expect(ru.serversCount(1, 2, 3), contains('онлайн'));
    expect(en.serversCount(1, 2, 3), contains('online'));
    expect(ru.proxyOk(42), contains('мс'));
    expect(en.proxyOk(42), contains('ms'));
    expect(en.formatBytes(1048576), '1.00 MB');
    expect(ru.formatBytes(1048576), '1.00 МБ');
  });
}
