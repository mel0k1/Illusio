import 'package:flutter/material.dart';

import '../widgets/press_scale.dart';

import '../../l10n/strings.dart';
import '../../models/hub_server.dart';
import '../../state/app_controller.dart';
import '../theme.dart';

class ModsScreen extends StatefulWidget {
  const ModsScreen({super.key, required this.controller});

  final AppController controller;

  @override
  State<ModsScreen> createState() => _ModsScreenState();
}

class _ModsScreenState extends State<ModsScreen> {
  @override
  void initState() {
    super.initState();
    _initialLoad();
  }

  Future<void> _initialLoad() async {
    await widget.controller.ready;
    if (!mounted) {
      return;
    }
    await widget.controller.loadMods();
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    return ListenableBuilder(
      listenable: widget.controller,
      builder: (context, _) {
        final controller = widget.controller;
        final s = S.of(context);
        final zips = controller.mods.where((mod) => !mod.isDll).toList();
        final patchDlls = controller.mods
            .where((mod) => mod.isDll && !mod.isGameMod)
            .toList();
        final gameDlls = controller.mods.where((mod) => mod.isGameMod).toList();
        final packs = controller.resPacks;
        final enabled = controller.modsEnabled.length +
            controller.dllModsEnabled.length +
            controller.subverterEnabled.length +
            controller.resPacksEnabled.length;
        final empty = controller.mods.isEmpty && packs.isEmpty;
        return ListView(
          padding: EdgeInsets.fromLTRB(20, 4, 20, controller.listBottomPad),
          children: [
            Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(s.modsTitle, style: theme.textTheme.headlineLarge),
                const SizedBox(height: 4),
                Text(
                  empty
                      ? s.modsSubtitle
                      : s.modsCountLine(
                          controller.mods.length + packs.length,
                          enabled,
                        ),
                  style: theme.textTheme.bodyMedium?.copyWith(
                    color: scheme.onSurfaceVariant,
                  ),
                ),
              ],
            ),
            const SizedBox(height: 20),
            _HowItWorksCard(controller: controller),
            const SizedBox(height: 20),
            if (empty)
              Container(
                padding: const EdgeInsets.all(32),
                decoration: BoxDecoration(
                  color: scheme.surfaceContainerLow,
                  borderRadius: BorderRadius.circular(24),
                  border: Border.all(color: scheme.outlineVariant),
                ),
                child: Column(
                  children: [
                    Icon(
                      Icons.category_outlined,
                      size: 44,
                      color: scheme.onSurfaceVariant,
                    ),
                    const SizedBox(height: 16),
                    Text(s.modsEmptyTitle, style: theme.textTheme.titleMedium),
                    const SizedBox(height: 6),
                    Text(
                      s.modsEmptyHint,
                      style: theme.textTheme.bodyMedium?.copyWith(
                        color: scheme.onSurfaceVariant,
                      ),
                      textAlign: TextAlign.center,
                    ),
                  ],
                ),
              )
            else ...[
              if (zips.isNotEmpty) ...[
                _KindLabel(s.zipSection),
                const SizedBox(height: 10),
                for (final mod in zips) ...[
                  _ModTile(
                    mod: mod,
                    title: mod.name.isEmpty ? mod.fileName : mod.name,
                    subtitle: _zipSubtitle(
                      s,
                      mod,
                      controller.modsEnabled.contains(mod.fileName),
                    ),
                    enabled: controller.modsEnabled.contains(mod.fileName),
                    controller: controller,
                    onToggle: () => controller.toggleMod(mod.fileName),
                  ),
                  const SizedBox(height: 10),
                ],
              ],
              if (patchDlls.isNotEmpty) ...[
                _KindLabel(s.dllSection),
                const SizedBox(height: 10),
                for (final mod in patchDlls) ...[
                  _ModTile(
                    mod: mod,
                    title: mod.name.isEmpty ? mod.fileName : mod.name,
                    subtitle: _dllSubtitle(
                      s,
                      mod,
                      controller.dllModsEnabled.contains(mod.path),
                    ),
                    enabled: controller.dllModsEnabled.contains(mod.path),
                    controller: controller,
                    onToggle: () => controller.toggleDllMod(mod.path),
                    onMoveUp: () => controller.moveDllMod(mod.path, -1),
                    onMoveDown: () => controller.moveDllMod(mod.path, 1),
                  ),
                  const SizedBox(height: 10),
                ],
              ],
              if (gameDlls.isNotEmpty) ...[
                _KindLabel(s.subverterSection),
                const SizedBox(height: 10),
                for (final mod in gameDlls) ...[
                  _ModTile(
                    mod: mod,
                    title: mod.name.isEmpty ? mod.fileName : mod.name,
                    subtitle: _gameSubtitle(
                      s,
                      mod,
                      controller.subverterEnabled.contains(mod.path),
                    ),
                    enabled: controller.subverterEnabled.contains(mod.path),
                    controller: controller,
                    onToggle: () => controller.toggleSubverter(mod.path),
                  ),
                  const SizedBox(height: 10),
                ],
              ],
            ],
            _CatalogSection(controller: controller),
            const SizedBox(height: 20),
            if (packs.isNotEmpty) ...[
              _KindLabel(s.resPacksSection),
              const SizedBox(height: 10),
              for (final pack in packs) ...[
                _ResPackTile(
                  pack: pack,
                  enabled: controller.resPacksEnabled.contains(pack.dirName),
                  onToggle: () => controller.toggleResPack(pack.dirName),
                ),
                const SizedBox(height: 10),
              ],
            ],
            _DumperCard(controller: controller),
          ],
        );
      },
    );
  }

  String _dllSubtitle(S s, ModEntry mod, bool enabled) {
    final parts = <String?>[
      _manifestParts(s, mod),
      if (mod.preload) s.preloadBadge,
      if (mod.version.isNotEmpty) 'v${mod.version}',
      mod.sizeLabel(s),
      if (mod.name.isEmpty) s.dllNoMarker,
      enabled ? s.modEnabled : s.modDisabled,
    ];
    return parts
        .where((value) => value != null && value.isNotEmpty)
        .join(' · ');
  }

  String _gameSubtitle(S s, ModEntry mod, bool enabled) {
    final parts = <String?>[
      _manifestParts(s, mod),
      s.gameModLabel,
      if (mod.version.isNotEmpty) 'v${mod.version}',
      mod.sizeLabel(s),
      enabled ? s.modEnabled : s.modDisabled,
    ];
    return parts
        .where((value) => value != null && value.isNotEmpty)
        .join(' · ');
  }

  /// Автор, целевые форк/движок и отсутствие зависимостей из манифеста мода.
  String _manifestParts(S s, ModEntry mod) {
    final parts = <String>[];
    if (mod.author.isNotEmpty) {
      parts.add('@${mod.author}');
    }
    if (mod.engine.isNotEmpty) {
      parts.add('${s.engineWord} ${mod.engine}');
    }
    if (mod.fork.isNotEmpty) {
      parts.add('${s.forkWord} ${mod.fork}');
    }
    if (mod.missing.isNotEmpty) {
      parts.add(s.missingDeps(mod.missing.join(', ')));
    }
    return parts.join(' · ');
  }

  String _zipSubtitle(S s, ModEntry mod, bool enabled) {
    final parts = <String?>[
      if (mod.author.isNotEmpty) '@${mod.author}',
      if (mod.version.isNotEmpty) 'v${mod.version}',
      mod.sizeLabel(s),
      enabled ? s.modEnabled : s.modDisabled,
    ];
    return parts
        .where((value) => value != null && value.isNotEmpty)
        .join(' · ');
  }
}

class _HowItWorksCard extends StatefulWidget {
  const _HowItWorksCard({required this.controller});

  final AppController controller;

  @override
  State<_HowItWorksCard> createState() => _HowItWorksCardState();
}

class _HowItWorksCardState extends State<_HowItWorksCard> {
  bool _expanded = false;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final s = S.of(context);
    final controller = widget.controller;
    return Container(
      decoration: BoxDecoration(
        color: scheme.primary.withValues(alpha: 0.06),
        borderRadius: BorderRadius.circular(28),
        border: Border.all(color: scheme.outlineVariant),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          InkWell(
            borderRadius: BorderRadius.circular(28),
            onTap: () => setState(() => _expanded = !_expanded),
            child: Padding(
              padding: const EdgeInsets.all(20),
              child: Row(
                children: [
                  Icon(Icons.extension, size: 20, color: scheme.primary),
                  const SizedBox(width: 8),
                  Expanded(
                    child: Text(s.howItWorks,
                        style: theme.textTheme.titleMedium),
                  ),
                  AnimatedRotation(
                    turns: _expanded ? 0.5 : 0,
                    duration: spatialDefault,
                    curve: springCurve,
                    child: Icon(
                      Icons.keyboard_arrow_down_rounded,
                      size: 22,
                      color: scheme.onSurfaceVariant,
                    ),
                  ),
                ],
              ),
            ),
          ),
          AnimatedCrossFade(
            duration: spatialFast,
            sizeCurve: expressCurve,
            crossFadeState: _expanded
                ? CrossFadeState.showSecond
                : CrossFadeState.showFirst,
            firstChild: const SizedBox(width: double.infinity),
            secondChild: Padding(
              padding: const EdgeInsets.fromLTRB(20, 0, 20, 20),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    s.zipHowText,
                    style: theme.textTheme.bodySmall?.copyWith(
                      color: scheme.onSurfaceVariant,
                    ),
                  ),
                  const SizedBox(height: 8),
                  Text(
                    s.dllHowText,
                    style: theme.textTheme.bodySmall?.copyWith(
                      color: scheme.onSurfaceVariant,
                    ),
                  ),
                  const SizedBox(height: 8),
                  Text(
                    s.subverterHowText,
                    style: theme.textTheme.bodySmall?.copyWith(
                      color: scheme.onSurfaceVariant,
                    ),
                  ),
                  const SizedBox(height: 8),
                  Text(
                    s.compatHowText,
                    style: theme.textTheme.bodySmall?.copyWith(
                      color: scheme.onSurfaceVariant,
                    ),
                  ),
                  const SizedBox(height: 8),
                  Text(
                    s.respackHowText,
                    style: theme.textTheme.bodySmall?.copyWith(
                      color: scheme.onSurfaceVariant,
                    ),
                  ),
                  const SizedBox(height: 8),
                  Text(
                    s.dumperHowText,
                    style: theme.textTheme.bodySmall?.copyWith(
                      color: scheme.onSurfaceVariant,
                    ),
                  ),
                  const SizedBox(height: 14),
                  SelectableText(
                    controller.modsPath.isEmpty ? '…' : controller.modsPath,
                    style: theme.textTheme.bodySmall,
                  ),
                  if (controller.resPacksPath.isNotEmpty) ...[
                    const SizedBox(height: 6),
                    SelectableText(
                      controller.resPacksPath,
                      style: theme.textTheme.bodySmall,
                    ),
                  ],
                  const SizedBox(height: 14),
                  Wrap(
                    spacing: 10,
                    runSpacing: 10,
                    children: [
                      FilledButton.tonalIcon(
                        onPressed: controller.modsPath.isEmpty
                            ? null
                            : () async {
                                final messenger =
                                    ScaffoldMessenger.of(context);
                                await controller.openModsDir();
                                messenger.showSnackBar(
                                    illusioSnackBar(s.folderOpened));
                              },
                        icon: const Icon(Icons.folder_open, size: 20),
                        label: Text(s.openFolder),
                      ),
                      OutlinedButton.icon(
                        onPressed: controller.resPacksPath.isEmpty
                            ? null
                            : () async {
                                final messenger =
                                    ScaffoldMessenger.of(context);
                                await controller.openResPacksDir();
                                messenger.showSnackBar(
                                    illusioSnackBar(s.folderOpened));
                              },
                        icon: const Icon(Icons.palette_outlined, size: 20),
                        label: Text(s.openResPacks),
                      ),
                      OutlinedButton.icon(
                        onPressed: () => controller.loadMods(),
                        icon: const Icon(Icons.refresh, size: 20),
                        label: Text(s.refresh),
                      ),
                    ],
                  ),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}

class _KindLabel extends StatelessWidget {
  const _KindLabel(this.text);

  final String text;

  @override
  Widget build(BuildContext context) {
    return Text(
      text,
      style: Theme.of(context).textTheme.labelLarge?.copyWith(
            color: Theme.of(context).colorScheme.primary,
            letterSpacing: 0.4,
          ),
    );
  }
}

class _ModTile extends StatelessWidget {
  const _ModTile({
    required this.mod,
    required this.title,
    required this.subtitle,
    required this.enabled,
    required this.controller,
    required this.onToggle,
    this.onMoveUp,
    this.onMoveDown,
  });

  final ModEntry mod;
  final String title;
  final String subtitle;
  final bool enabled;
  final AppController controller;
  final VoidCallback onToggle;
  final VoidCallback? onMoveUp;
  final VoidCallback? onMoveDown;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    return PressScale(
      child: Container(
        padding: const EdgeInsets.fromLTRB(16, 12, 8, 12),
        decoration: BoxDecoration(
          color: enabled
              ? scheme.secondaryContainer.withValues(alpha: 0.45)
              : scheme.surfaceContainerLow,
          borderRadius: BorderRadius.circular(20),
          border: Border.all(
            color: enabled ? scheme.secondary : scheme.outlineVariant,
          ),
        ),
        child: Row(
          children: [
            Container(
              width: 40,
              height: 40,
              decoration: BoxDecoration(
                color: enabled
                    ? scheme.secondaryContainer
                    : scheme.surfaceContainerHigh,
                borderRadius: BorderRadius.circular(14),
              ),
              child: Icon(
                mod.isGameMod
                    ? Icons.sports_esports_outlined
                    : mod.isDll
                        ? Icons.memory_outlined
                        : Icons.inventory_2_outlined,
                size: 20,
                color: enabled
                    ? scheme.onSecondaryContainer
                    : scheme.onSurfaceVariant,
              ),
            ),
            const SizedBox(width: 14),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    title,
                    style: theme.textTheme.titleMedium,
                    overflow: TextOverflow.ellipsis,
                  ),
                  Text(
                    subtitle,
                    style: theme.textTheme.bodySmall?.copyWith(
                      color: scheme.onSurfaceVariant,
                    ),
                  ),
                ],
              ),
            ),
            if (onMoveUp != null || onMoveDown != null) ...[
              Column(
                children: [
                  SizedBox(
                    height: 28,
                    width: 34,
                    child: IconButton(
                      padding: EdgeInsets.zero,
                      iconSize: 18,
                      visualDensity: VisualDensity.compact,
                      icon: const Icon(Icons.arrow_upward_outlined),
                      color: scheme.onSurfaceVariant,
                      onPressed: onMoveUp,
                    ),
                  ),
                  SizedBox(
                    height: 28,
                    width: 34,
                    child: IconButton(
                      padding: EdgeInsets.zero,
                      iconSize: 18,
                      visualDensity: VisualDensity.compact,
                      icon: const Icon(Icons.arrow_downward_outlined),
                      color: scheme.onSurfaceVariant,
                      onPressed: onMoveDown,
                    ),
                  ),
                ],
              ),
              const SizedBox(width: 4),
            ],
            Switch(value: enabled, onChanged: (_) => onToggle()),
          ],
        ),
      ),
    );
  }
}

class _CatalogSection extends StatelessWidget {
  const _CatalogSection({required this.controller});

  final AppController controller;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final s = S.of(context);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Row(
          children: [
            _KindLabel(s.catalogSection),
            const Spacer(),
            IconButton(
              tooltip: s.catalogRefresh,
              onPressed: controller.catalogBusy
                  ? null
                  : () => controller.fetchCatalog(),
              icon: controller.catalogBusy
                  ? const SizedBox(
                      width: 16,
                      height: 16,
                      child: CircularProgressIndicator(strokeWidth: 2),
                    )
                  : const Icon(Icons.sync_outlined),
            ),
          ],
        ),
        const SizedBox(height: 4),
        Text(
          controller.catalogUrl.isEmpty
              ? s.catalogNoUrl
              : controller.catalogUrl,
          style: theme.textTheme.bodySmall?.copyWith(
            color: scheme.onSurfaceVariant,
          ),
          overflow: TextOverflow.ellipsis,
        ),
        const SizedBox(height: 12),
        if (controller.catalogError.isNotEmpty)
          Padding(
            padding: const EdgeInsets.only(bottom: 10),
            child: Row(
              children: [
                Icon(Icons.error_outline,
                    size: 16, color: scheme.error),
                const SizedBox(width: 6),
                Expanded(
                  child: Text(
                    controller.catalogError,
                    style: theme.textTheme.bodySmall
                        ?.copyWith(color: scheme.error),
                  ),
                ),
              ],
            ),
          ),
        if (controller.catalogUrl.isEmpty)
          Container(
            width: double.infinity,
            padding: const EdgeInsets.all(16),
            decoration: BoxDecoration(
              color: scheme.surfaceContainerLow,
              borderRadius: BorderRadius.circular(20),
              border: Border.all(color: scheme.outlineVariant),
            ),
            child: Text(
              s.catalogEmptyHint,
              style: theme.textTheme.bodyMedium?.copyWith(
                color: scheme.onSurfaceVariant,
              ),
            ),
          )
        else if (controller.catalogMods.isEmpty && !controller.catalogBusy)
          Container(
            width: double.infinity,
            padding: const EdgeInsets.all(16),
            decoration: BoxDecoration(
              color: scheme.surfaceContainerLow,
              borderRadius: BorderRadius.circular(20),
              border: Border.all(color: scheme.outlineVariant),
            ),
            child: Text(
              s.catalogFetchHint,
              style: theme.textTheme.bodyMedium?.copyWith(
                color: scheme.onSurfaceVariant,
              ),
            ),
          )
        else
          for (final entry in controller.catalogMods) ...[
            _CatalogTile(
              entry: entry,
              status: entry.statusFor(controller.mods),
              busy: controller.catalogDownloading,
              controller: controller,
            ),
            const SizedBox(height: 10),
          ],
        if (controller.catalogStale && controller.catalogMods.isNotEmpty)
          Padding(
            padding: const EdgeInsets.only(top: 8),
            child: Row(
              children: [
                Icon(Icons.cloud_off_outlined,
                    size: 16, color: scheme.onSurfaceVariant),
                const SizedBox(width: 6),
                Expanded(
                  child: Text(
                    s.catalogStale,
                    style: theme.textTheme.bodySmall?.copyWith(
                      color: scheme.onSurfaceVariant,
                    ),
                  ),
                ),
              ],
            ),
          ),
      ],
    );
  }
}

class _CatalogTile extends StatelessWidget {
  const _CatalogTile({
    required this.entry,
    required this.status,
    required this.busy,
    required this.controller,
  });

  final CatalogEntry entry;
  final int status;
  final bool busy;
  final AppController controller;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final s = S.of(context);
    final meta = <String>[
      if (entry.author.isNotEmpty) '@${entry.author}',
      if (entry.version.isNotEmpty) 'v${entry.version}',
      if (entry.engine.isNotEmpty) '${s.engineWord} ${entry.engine}',
      if (entry.fork.isNotEmpty) '${s.forkWord} ${entry.fork}',
    ];
    return Container(
      padding: const EdgeInsets.fromLTRB(16, 12, 12, 12),
      decoration: BoxDecoration(
        color: scheme.surfaceContainerLow,
        borderRadius: BorderRadius.circular(20),
        border: Border.all(color: scheme.outlineVariant),
      ),
      child: Row(
        children: [
          Container(
            width: 40,
            height: 40,
            decoration: BoxDecoration(
              color: scheme.surfaceContainerHigh,
              borderRadius: BorderRadius.circular(14),
            ),
            child: Icon(
              entry.isZip
                  ? Icons.inventory_2_outlined
                  : Icons.memory_outlined,
              size: 20,
              color: scheme.onSurfaceVariant,
            ),
          ),
          const SizedBox(width: 14),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  entry.title,
                  style: theme.textTheme.titleMedium,
                  overflow: TextOverflow.ellipsis,
                ),
                Text(
                  meta.join(' · '),
                  style: theme.textTheme.bodySmall?.copyWith(
                    color: scheme.onSurfaceVariant,
                  ),
                ),
                if (entry.description.isNotEmpty)
                  Text(
                    entry.description,
                    style: theme.textTheme.bodySmall?.copyWith(
                      color: scheme.onSurfaceVariant,
                    ),
                    maxLines: 2,
                    overflow: TextOverflow.ellipsis,
                  ),
              ],
            ),
          ),
          const SizedBox(width: 8),
          _CatalogActionButton(
            entry: entry,
            status: status,
            busy: busy,
            controller: controller,
            s: s,
          ),
        ],
      ),
    );
  }
}

class _CatalogActionButton extends StatelessWidget {
  const _CatalogActionButton({
    required this.entry,
    required this.status,
    required this.busy,
    required this.controller,
    required this.s,
  });

  final CatalogEntry entry;
  final int status;
  final bool busy;
  final AppController controller;
  final S s;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    if (status == CatalogEntry.statusSame) {
      return Container(
        padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 6),
        decoration: BoxDecoration(
          color: scheme.secondaryContainer,
          borderRadius: BorderRadius.circular(12),
        ),
        child: Text(
          s.catalogInstalled,
          style: Theme.of(context).textTheme.labelMedium?.copyWith(
                color: scheme.onSecondaryContainer,
              ),
        ),
      );
    }
    final label = status == CatalogEntry.statusUpdate
        ? s.catalogUpdate(entry.version)
        : s.catalogDownload;
    return busy
        ? const SizedBox(
            width: 18,
            height: 18,
            child: CircularProgressIndicator(strokeWidth: 2),
          )
        : FilledButton.tonal(
            onPressed: () => controller.downloadCatalogMod(entry),
            style: FilledButton.styleFrom(
              visualDensity: VisualDensity.compact,
              padding:
                  const EdgeInsets.symmetric(horizontal: 14, vertical: 8),
            ),
            child: Text(label),
          );
  }
}

class _ResPackTile extends StatelessWidget {
  const _ResPackTile({
    required this.pack,
    required this.enabled,
    required this.onToggle,
  });

  final ResPackEntry pack;
  final bool enabled;
  final VoidCallback onToggle;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final s = S.of(context);
    final subtitle = <String>[
      if (pack.valid && pack.target.isNotEmpty) s.resPackTarget(pack.target),
      if (pack.valid) s.resPackFiles(pack.files),
      pack.sizeLabel(s),
      if (!pack.valid) s.resPackInvalid,
      enabled ? s.modEnabled : s.modDisabled,
    ].join(' · ');
    return PressScale(
      child: Container(
        padding: const EdgeInsets.fromLTRB(16, 12, 8, 12),
        decoration: BoxDecoration(
          color: enabled
              ? scheme.tertiaryContainer.withValues(alpha: 0.45)
              : scheme.surfaceContainerLow,
          borderRadius: BorderRadius.circular(20),
          border: Border.all(
            color: enabled ? scheme.tertiary : scheme.outlineVariant,
          ),
        ),
        child: Row(
          children: [
            Container(
              width: 40,
              height: 40,
              decoration: BoxDecoration(
                color: enabled
                    ? scheme.tertiaryContainer
                    : scheme.surfaceContainerHigh,
                borderRadius: BorderRadius.circular(14),
              ),
              child: Icon(
                pack.valid
                    ? Icons.texture_outlined
                    : Icons.warning_amber_outlined,
                size: 20,
                color: enabled
                    ? scheme.onTertiaryContainer
                    : scheme.onSurfaceVariant,
              ),
            ),
            const SizedBox(width: 14),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    pack.valid && pack.name.isNotEmpty
                        ? pack.name
                        : pack.dirName,
                    style: theme.textTheme.titleMedium,
                    overflow: TextOverflow.ellipsis,
                  ),
                  if (pack.description.isNotEmpty)
                    Text(
                      pack.description,
                      style: theme.textTheme.bodySmall?.copyWith(
                        color: scheme.onSurfaceVariant,
                      ),
                      maxLines: 2,
                      overflow: TextOverflow.ellipsis,
                    ),
                  Text(
                    subtitle,
                    style: theme.textTheme.bodySmall?.copyWith(
                      color: scheme.onSurfaceVariant,
                    ),
                  ),
                ],
              ),
            ),
            Switch(
              value: enabled,
              onChanged: pack.valid ? (_) => onToggle() : null,
            ),
          ],
        ),
      ),
    );
  }
}

class _DumperCard extends StatelessWidget {
  const _DumperCard({required this.controller});

  final AppController controller;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final s = S.of(context);
    return Container(
      padding: const EdgeInsets.fromLTRB(16, 12, 8, 12),
      decoration: BoxDecoration(
        color: controller.dumpResources
            ? scheme.errorContainer.withValues(alpha: 0.4)
            : scheme.surfaceContainerLow,
        borderRadius: BorderRadius.circular(20),
        border: Border.all(
          color:
              controller.dumpResources ? scheme.error : scheme.outlineVariant,
        ),
      ),
      child: Row(
        children: [
          Container(
            width: 40,
            height: 40,
            decoration: BoxDecoration(
              color: controller.dumpResources
                  ? scheme.errorContainer
                  : scheme.surfaceContainerHigh,
              borderRadius: BorderRadius.circular(14),
            ),
            child: Icon(
              Icons.unarchive_outlined,
              size: 20,
              color: controller.dumpResources
                  ? scheme.onErrorContainer
                  : scheme.onSurfaceVariant,
            ),
          ),
          const SizedBox(width: 14),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(s.dumperSection, style: theme.textTheme.titleMedium),
                Text(
                  controller.dumpResources ? s.dumperOn : s.dumperOff,
                  style: theme.textTheme.bodySmall?.copyWith(
                    color: scheme.onSurfaceVariant,
                  ),
                ),
              ],
            ),
          ),
          IconButton(
            tooltip: s.openDumps,
            onPressed: controller.dumpsPath.isEmpty
                ? null
                : () => controller.openDumpsDir(),
            icon: const Icon(Icons.folder_open, size: 20),
          ),
          Switch(
            value: controller.dumpResources,
            onChanged: (value) => controller.setDumpResources(value),
          ),
        ],
      ),
    );
  }
}
