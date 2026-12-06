using System;
using System.Collections;
using System.Collections.Generic;
using System.Diagnostics.CodeAnalysis;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Runtime.Loader;
using System.Text.Encodings.Web;
using System.Text.Json;
using System.Threading;
using HarmonyLib;
using NSec.Cryptography;
using Robust.LoaderApi;

namespace SS14.Loader;

internal sealed record ModInfo(
    string Path,
    Assembly Assembly,
    Type? Marker,
    string Name,
    string Description,
    bool Preload,
    string Id = "",
    IReadOnlyList<string>? Deps = null);

internal static class Subverters
{
    private const string EnvName = "SS14_LOADER_SUBVERTERS";

    private static List<string> _pending = new();
    private static MethodInfo? _initMod;

    public static void Apply(Harmony harmony)
    {
        _pending = ParsePaths(Envsey.Get(EnvName));
        if (_pending.Count == 0)
            return;

        var modLoader = AccessTools.TypeByName("Robust.Shared.ContentPack.ModLoader");
        var target = modLoader == null
            ? null
            : FindMethod(modLoader, "TryLoadModules") ?? FindMethod(modLoader, "LoadModules");
        if (target == null)
        {
            Console.WriteLine("[ILLUSIO-SUBVERT] Robust ModLoader не найден, сайдлоад отключён");
            _pending.Clear();
            return;
        }

        harmony.Patch(
            target,
            postfix: new HarmonyMethod(typeof(Subverters), nameof(TryLoadModulesPostfix)));
        Console.WriteLine($"[ILLUSIO-SUBVERT] сайдлоад {_pending.Count} мод(ей) через ModLoader");
    }

    private static void TryLoadModulesPostfix(object __instance)
    {
        if (_pending.Count == 0)
            return;

        var paths = _pending;
        _pending = new List<string>();

        if (_initMod == null)
        {
            var baseLoader = AccessTools.TypeByName("Robust.Shared.ContentPack.BaseModLoader");
            _initMod = baseLoader == null ? null : AccessTools.Method(baseLoader, "InitMod");
        }

        if (_initMod == null)
        {
            Console.WriteLine("[ILLUSIO-SUBVERT] BaseModLoader.InitMod не найден");
            return;
        }

        foreach (var path in paths)
        {
            Assembly? assembly = null;
            try
            {
                Hidesey.SuppressAssemblyLoadDuring(() => assembly = Assembly.LoadFrom(path));
                if (assembly == null)
                    continue;

                _initMod.Invoke(__instance, new object?[] { assembly });
                // Скрытие включаем после InitMod: поиск точек входа идёт через GetTypes,
                // спрятанные типы мод не даёт найти.
                Hidesey.TrackMod(assembly);
                Console.WriteLine($"[ILLUSIO-SUBVERT] загружен {Path.GetFileName(path)}");
                ModLog.Record($"subverter: {Path.GetFileName(path)}");
            }
            catch (Exception e)
            {
                Console.WriteLine(
                    $"[ILLUSIO-SUBVERT] {Path.GetFileName(path)}: {e.InnerException?.Message ?? e.Message}");
                ModLog.Record(
                    $"subverter failed: {Path.GetFileName(path)}: {e.InnerException?.Message ?? e.Message}");
                if (assembly != null
                    && !LegacyMods.TryInject(
                        assembly,
                        LegacyMods.SafeTypes(assembly),
                        Path.GetFileName(path)))
                {
                    Console.WriteLine($"[ILLUSIO-SUBVERT] {Path.GetFileName(path)}: legacy тоже не применился");
                }
                if (assembly != null)
                {
                    Hidesey.TrackMod(assembly);
                }
            }
        }
    }

    private static List<string> ParsePaths(string? raw)
    {
        if (string.IsNullOrWhiteSpace(raw))
            return new List<string>();

        return raw
            .Split(';', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries)
            .Where(File.Exists)
            .ToList();
    }

    private static MethodInfo? FindMethod(Type type, string name)
    {
        return AccessTools.GetDeclaredMethods(type)
            .FirstOrDefault(method => method.Name == name);
    }
}

internal static class ResourcePacks
{
    private const string PacksEnv = "SS14_LOADER_RES_PACKS";
    private const string DumpEnv = "ILLUSIO_DUMP";
    private const string DumpDirEnv = "SS14_LOADER_DUMP_DIR";
    private const string MetaFileName = "meta.json";

    private static readonly List<string> Replacements = new();

    private static Type? _resPath;
    private static ConstructorInfo? _resPathCtor;
    private static FieldInfo? _canonPath;
    private static MethodInfo? _findFiles;
    private static MethodInfo? _fileRead;
    private static string? _dumpDir;
    private static int _dumpStarted;

    public static void Apply(Harmony harmony)
    {
        var dumpFlag = Envsey.Get(DumpEnv) == "1";
        _dumpDir = Envsey.Get(DumpDirEnv);
        if (dumpFlag && !string.IsNullOrWhiteSpace(_dumpDir))
        {
            StartDumper(harmony);
            return;
        }

        foreach (var dir in ParseDirs(Envsey.Get(PacksEnv)))
        {
            try
            {
                CollectReplacements(dir);
            }
            catch (Exception e)
            {
                Console.WriteLine($"[ILLUSIO-RESPACK] {dir}: {e.Message}");
            }
        }

        if (Replacements.Count == 0)
            return;

        if (!PrepareTargets(harmony, nameof(FindFilesSwapPostfix)))
            return;

        Console.WriteLine($"[ILLUSIO-RESPACK] {Replacements.Count} подмен путей");
    }

    private static void CollectReplacements(string directory)
    {
        var absolute = Path.GetFullPath(directory);
        foreach (var file in Directory.GetFiles(absolute, "*", SearchOption.AllDirectories))
        {
            if (file.EndsWith(MetaFileName, StringComparison.OrdinalIgnoreCase))
                continue;

            Replacements.Add(file);
        }
    }

    private static bool PrepareTargets(Harmony harmony, string postfixName)
    {
        var resourceManager = AccessTools.TypeByName("Robust.Shared.ContentPack.ResourceManager");
        _resPath = AccessTools.TypeByName("Robust.Shared.Utility.ResPath");
        if (resourceManager == null || _resPath == null)
        {
            Console.WriteLine("[ILLUSIO-RESPACK] ResourceManager или ResPath не найдены");
            return false;
        }

        _resPathCtor = AccessTools.Constructor(_resPath, new[] { typeof(string) });
        _canonPath = AccessTools.Field(_resPath, "CanonPath");
        _findFiles = FindMethodWithParam(resourceManager, "ContentFindFiles", _resPath);
        _fileRead = FindMethodWithParam(resourceManager, "ContentFileRead", _resPath);
        if (_resPathCtor == null || _canonPath == null || _findFiles == null)
        {
            Console.WriteLine("[ILLUSIO-RESPACK] не удалось собрать точки патча");
            return false;
        }

        harmony.Patch(
            _findFiles,
            postfix: new HarmonyMethod(typeof(ResourcePacks), postfixName));
        return true;
    }

    private static void FindFilesSwapPostfix(ref object? __result)
    {
        if (_resPathCtor == null || _canonPath == null || Replacements.Count == 0)
            return;

        if (__result is not IEnumerable source)
            return;

        var listType = typeof(List<>).MakeGenericType(_resPath!);
        if (Activator.CreateInstance(listType) is not IList replaced)
            return;

        var pending = new List<string>(Replacements);
        foreach (var item in source)
        {
            var canonPath = _canonPath.GetValue(item) as string ?? string.Empty;
            var swapped = false;
            for (var index = 0; index < pending.Count; index++)
            {
                // ResPath канонический со слэшами, пути из Directory.GetFiles на Windows с обратными.
                var osPath = pending[index].Replace('\\', '/');
                if (canonPath.Length == 0 ||
                    !osPath.EndsWith(canonPath, StringComparison.OrdinalIgnoreCase))
                {
                    continue;
                }

                replaced.Add(_resPathCtor.Invoke(new object?[] { pending[index] }));
                pending.RemoveAt(index);
                swapped = true;
                break;
            }

            if (!swapped)
                replaced.Add(item);
        }

        __result = replaced;
    }

    private static void StartDumper(Harmony harmony)
    {
        if (!PrepareTargets(harmony, nameof(FindFilesDumpPostfix)))
            return;

        if (_fileRead == null)
        {
            Console.WriteLine("[ILLUSIO-DUMP] ContentFileRead не найден");
            return;
        }

        try
        {
            Directory.CreateDirectory(_dumpDir!);
        }
        catch (Exception e)
        {
            Console.WriteLine($"[ILLUSIO-DUMP] каталог недоступен: {e.Message}");
            return;
        }

        Console.WriteLine($"[ILLUSIO-DUMP] выгрузка ресурсов в {_dumpDir}");
    }

    private static void FindFilesDumpPostfix(object __instance)
    {
        if (Interlocked.Exchange(ref _dumpStarted, 1) == 1)
            return;

        var instance = __instance;
        var findFiles = _findFiles;
        var fileRead = _fileRead;
        var resPathCtor = _resPathCtor;
        var canonPath = _canonPath;
        var dumpDir = _dumpDir;
        if (findFiles == null || fileRead == null || resPathCtor == null || canonPath == null)
            return;

        new Thread(() => DumpAll(
                instance,
                findFiles,
                fileRead,
                resPathCtor,
                canonPath,
                dumpDir ?? "dump"))
        { IsBackground = true }.Start();
    }

    private static void DumpAll(
        object instance,
        MethodInfo findFiles,
        MethodInfo fileRead,
        ConstructorInfo resPathCtor,
        FieldInfo canonPath,
        string dumpDir)
    {
        try
        {
            var root = resPathCtor.Invoke(new object?[] { "/" });
            if (findFiles.Invoke(instance, new object?[] { root }) is not IEnumerable files)
                return;

            var count = 0;
            foreach (var item in files)
            {
                var canon = canonPath.GetValue(item) as string ?? string.Empty;
                if (canon.Length == 0)
                    continue;

                var relative = canon.StartsWith('/') ? canon[1..] : canon;
                var target = Path.Combine(dumpDir, relative);
                try
                {
                    if (fileRead.Invoke(instance, new object?[] { item }) is not Stream stream)
                        continue;

                    using (stream)
                    {
                        var parent = Path.GetDirectoryName(target);
                        if (!string.IsNullOrEmpty(parent))
                            Directory.CreateDirectory(parent);

                        using var output = File.Create(target);
                        stream.CopyTo(output);
                    }

                    count++;
                }
                catch (Exception e)
                {
                    Console.WriteLine($"[ILLUSIO-DUMP] {canon}: {e.Message}");
                }
            }

            Console.WriteLine($"[ILLUSIO-DUMP] выгружено {count} файлов в {dumpDir}");
        }
        catch (Exception e)
        {
            Console.WriteLine($"[ILLUSIO-DUMP] ошибка выгрузки: {e.Message}");
        }
    }

    private static List<string> ParseDirs(string? raw)
    {
        if (string.IsNullOrWhiteSpace(raw))
            return new List<string>();

        return raw
            .Split(';', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries)
            .Where(Directory.Exists)
            .ToList();
    }

    private static MethodInfo? FindMethodWithParam(Type type, string name, Type param)
    {
        var nullableParam = typeof(Nullable<>).MakeGenericType(param);
        return AccessTools.GetDeclaredMethods(type)
            .Where(method => method.Name == name && method.GetParameters().Length == 1)
            .OrderBy(method => method.GetParameters()[0].ParameterType == param
                ? 0
                : method.GetParameters()[0].ParameterType == nullableParam
                    ? 1
                    : 2)
            .FirstOrDefault();
    }
}

internal static class BuiltInPatches
{
    private static readonly string[] BlackholeWhitelist =
        { "say", "whisper", "me", "ooc", "looc", "observe", "suicide" };

    /// <summary>Общие фиксы, которые реально применились; сводка уходит в журнал модов.</summary>
    private static readonly List<string> Applied = new();

    public static void Apply(Harmony harmony)
    {
        Applied.Clear();
        // Изолируем каждый фикс: неудача одного не должна ронять остальные.
        GuardPatch("hwid", () => PatchHwid(harmony));
        if (Flag("ILLUSIO_PATCH_RPC"))
            GuardPatch("rpc", () => PatchRpc(harmony));
        else if (Flag("ILLUSIO_RPC_FAKE"))
            GuardPatch("rpc fake", () => PatchRpcFake(harmony));
        if (Flag("ILLUSIO_PATCH_JAM_DIALS"))
            GuardPatch("jam dials", () => PatchJamDials(harmony));
        if (Flag("ILLUSIO_PATCH_BLACKHOLE"))
            GuardPatch("blackhole", () => PatchBlackhole(harmony));
        if (Flag("ILLUSIO_FLYI"))
            GuardPatch("flyi", () => PatchFlyi(harmony));

        if (Applied.Count > 0)
            ModLog.Record($"builtin: {string.Join(", ", Applied)}");
    }

    private static void GuardPatch(string name, Action apply)
    {
        try
        {
            apply();
        }
        catch (Exception e)
        {
            Console.WriteLine(
                $"[ILLUSIO] builtin {name}: {e.InnerException?.Message ?? e.Message}");
            ModLog.Record($"builtin failed: {name}: {e.InnerException?.Message ?? e.Message}");
        }
    }

    private static void Mark(string name)
    {
        Applied.Add(name);
    }

    private static bool Flag(string name)
    {
        return Envsey.Get(name) == "1";
    }

    private static void PatchHwid(Harmony harmony)
    {
        var mode = (Envsey.Get("ILLUSIO_HWID_MODE") ?? "").Trim().ToLowerInvariant();
        if (mode.Length == 0)
        {
            if (!Flag("ILLUSIO_PATCH_HWID"))
                return;

            mode = "random";
        }

        if (mode == "off")
            return;

        var patched = 0;
        foreach (var name in new[] { "Robust.Client.HWId.BasicHWId", "Robust.Client.Hwid.BasicHwid" })
        {
            var type = AccessTools.TypeByName(name);
            if (type == null)
                continue;

            var modern = AccessTools.Method(type, "GetModern");
            if (modern != null)
            {
                harmony.Patch(modern, postfix: new HarmonyMethod(typeof(BuiltInPatches), nameof(HwidPostfix)));
                patched++;
            }

            var legacy = AccessTools.Method(type, "GetLegacy");
            if (legacy != null)
            {
                harmony.Patch(legacy, postfix: new HarmonyMethod(typeof(BuiltInPatches), nameof(HwidPostfix)));
                patched++;
            }
        }

        var shared = AccessTools.TypeByName("Robust.Shared.Network.HWId");
        var calc = shared == null ? null : AccessTools.Method(shared, "Calc");
        if (calc != null)
        {
            harmony.Patch(calc, postfix: new HarmonyMethod(typeof(BuiltInPatches), nameof(HwidPostfix)));
            patched++;
        }

        Console.WriteLine($"[ILLUSIO-PATCH] HWID: режим {mode}, точек патча {patched}");
        if (patched > 0)
            Mark($"hwid: {mode}");
    }

    private static void PatchRpc(Harmony harmony)
    {
        var type = AccessTools.TypeByName("Robust.Client.Utility.DiscordRichPresence");
        if (type == null)
        {
            Console.WriteLine("[ILLUSIO-PATCH] RPC: тип не найден");
            return;
        }

        var initialize = AccessTools.Method(type, "Initialize");
        if (initialize != null)
            harmony.Patch(initialize, prefix: new HarmonyMethod(typeof(BuiltInPatches), nameof(ReturnFalse)));

        var update = AccessTools.Method(type, "Update");
        if (update != null)
            harmony.Patch(update, prefix: new HarmonyMethod(typeof(BuiltInPatches), nameof(ReturnFalse)));

        if (initialize == null && update == null)
        {
            Console.WriteLine("[ILLUSIO-PATCH] RPC: методы не найдены");
            return;
        }

        Console.WriteLine("[ILLUSIO-PATCH] RPC: Discord отключён");
        Mark("rpc: off");
    }

    private static void PatchRpcFake(Harmony harmony)
    {
        var type = AccessTools.TypeByName("Robust.Client.Utility.DiscordRichPresence");
        if (type == null)
        {
            Console.WriteLine("[ILLUSIO-PATCH] RPC: тип не найден");
            return;
        }

        var update = AccessTools.Method(type, "Update");
        if (update == null)
        {
            Console.WriteLine("[ILLUSIO-PATCH] RPC: метод Update не найден");
            return;
        }

        harmony.Patch(update, prefix: new HarmonyMethod(typeof(BuiltInPatches), nameof(RpcFakePrefix)));
        Console.WriteLine("[ILLUSIO-PATCH] RPC: ник в Discord подменяется");
        Mark("rpc: fake");
    }

    private static void RpcFakePrefix(ref string username)
    {
        var fake = (Envsey.Get("ILLUSIO_RPC_USERNAME") ?? "").Trim();
        if (fake.Length > 0)
            username = fake;
    }

    private static void PatchJamDials(Harmony harmony)
    {
        var type = AccessTools.TypeByName("Robust.Client.GameController");
        if (type == null)
        {
            Console.WriteLine("[ILLUSIO-PATCH] JAM: тип не найден");
            return;
        }

        var redial = AccessTools.Method(type, "Redial");
        if (redial == null)
        {
            Console.WriteLine("[ILLUSIO-PATCH] JAM: метод Redial не найден");
            return;
        }

        harmony.Patch(redial, prefix: new HarmonyMethod(typeof(BuiltInPatches), nameof(ReturnFalse)));

        Console.WriteLine("[ILLUSIO-PATCH] JAM: редиал заблокирован");
        Mark("jam: redial");
    }

    private static void PatchBlackhole(Harmony harmony)
    {
        var type = AccessTools.TypeByName("Robust.Client.Console.ClientConsoleHost");
        if (type == null)
        {
            Console.WriteLine("[ILLUSIO-PATCH] BLACKHOLE: тип не найден");
            return;
        }

        var execute = AccessTools.Method(type, "RemoteExecuteCommand");
        if (execute == null)
        {
            Console.WriteLine("[ILLUSIO-PATCH] BLACKHOLE: метод RemoteExecuteCommand не найден");
            return;
        }

        harmony.Patch(execute, prefix: new HarmonyMethod(typeof(BuiltInPatches), nameof(BlackholePrefix)));

        Console.WriteLine("[ILLUSIO-PATCH] BLACKHOLE: удалённые команды фильтруются");
        Mark("blackhole: rec");
    }

    private static void PatchFlyi(Harmony harmony)
    {
        var flyi = AccessTools.TypeByName(
            "Content.Client.Administration.Systems.AdminInfoSystem");
        if (flyi == null)
        {
            Console.WriteLine("[ILLUSIO-PATCH] FLYI: тип не найден");
            return;
        }

        var guid = (Envsey.Get("ILLUSIO_FLYI_VALUE") ?? "").Trim();
        if (!Guid.TryParse(guid, out _))
        {
            Console.WriteLine("[ILLUSIO-PATCH] FLYI: GUID не задан или неверен");
            return;
        }

        var method = AccessTools.Method(flyi, "i");
        if (method == null)
        {
            Console.WriteLine("[ILLUSIO-PATCH] FLYI: метод не найден");
            return;
        }

        harmony.Patch(method, prefix: new HarmonyMethod(typeof(BuiltInPatches), nameof(FlyiPrefix)));
        Console.WriteLine("[ILLUSIO-PATCH] FLYI: admin GUID форсируется");
        Mark("flyi: guid");
    }

    public static void FlyiPrefix(ref Guid p)
    {
        var guid = (Envsey.Get("ILLUSIO_FLYI_VALUE") ?? "").Trim();
        if (Guid.TryParse(guid, out var spoofed) && spoofed != p)
        {
            Console.WriteLine($"[ILLUSIO-PATCH] FLYI: {p} -> {spoofed}");
            p = spoofed;
        }
    }

    private static byte[] RandomBytes(int length)
    {
        var bytes = new byte[length];
        using var rng = System.Security.Cryptography.RandomNumberGenerator.Create();
        rng.GetBytes(bytes);
        return bytes;
    }

    private static void HwidPostfix(ref byte[] __result)
    {
        if (__result == null || __result.Length <= 1)
            return;

        var mode = (Envsey.Get("ILLUSIO_HWID_MODE") ?? "").Trim().ToLowerInvariant();
        if (mode.Length == 0)
            mode = "random";

        if (mode == "fixed" && TryFillFixed(__result, (Envsey.Get("ILLUSIO_HWID_VALUE") ?? "").Trim()))
            return;

        var raw = RandomBytes(__result.Length - 1);
        Array.Copy(raw, 0, __result, 1, raw.Length);
    }

    private static bool TryFillFixed(byte[] result, string value)
    {
        if (value.Length == 0 || value.Length % 2 != 0 || value.Any(character => !Uri.IsHexDigit(character)))
            return false;

        var bytes = new byte[value.Length / 2];
        for (var index = 0; index < bytes.Length; index++)
            bytes[index] = Convert.ToByte(value.Substring(index * 2, 2), 16);

        for (var index = 1; index < result.Length; index++)
            result[index] = bytes[(index - 1) % bytes.Length];

        return true;
    }

    private static bool ReturnFalse()
    {
        return false;
    }

    private static bool BlackholePrefix(string command)
    {
        var trimmed = command.TrimStart().TrimStart('/').TrimStart();
        foreach (var allowed in BlackholeWhitelist)
        {
            if (trimmed.Equals(allowed, StringComparison.OrdinalIgnoreCase) ||
                trimmed.StartsWith(allowed + " ", StringComparison.OrdinalIgnoreCase))
                return true;
        }

        Console.WriteLine($"[ILLUSIO-PATCH] BLACKHOLE: заблокировано \"{trimmed}\"");
        ModLog.Record($"blackhole: заблокировано {trimmed}");
        return false;
    }
}

internal class Program
{
    private const string MarkerType = "IllusioMod";
    private const string HarmonyId = "io.github.mel0k1.illusio.mods";
    private const string ModsEnv = "SS14_LOADER_MOD_DLLS";

    private readonly string[] _engineArgs;
    private const string RobustAssemblyName = "Robust.Client";

    private readonly IFileApi _fileApi;

    private Program(string robustPath, string[] engineArgs)
    {
        _engineArgs = engineArgs;
        var zipArchive = new ZipArchive(File.OpenRead(robustPath), ZipArchiveMode.Read);

        AssemblyLoadContext.Default.Resolving += LoadContextOnResolving;
        AssemblyLoadContext.Default.ResolvingUnmanagedDll += LoadContextOnResolvingUnmanaged;

        var prefix = "";
        if (RuntimeInformation.IsOSPlatform(OSPlatform.OSX))
        {
            prefix = "Space Station 14.app/Contents/Resources/";
        }

        _fileApi = new ZipFileApi(zipArchive, prefix);
    }

    private IntPtr LoadContextOnResolvingUnmanaged(Assembly assembly, string unmanaged)
    {
        var ourDir = Path.GetDirectoryName(typeof(Program).Assembly.Location);
        var a = Path.Combine(ourDir!, unmanaged);
        if (NativeLibrary.TryLoad(a, out var handle))
            return handle;

        return IntPtr.Zero;
    }

    private bool Run()
    {
        ModDeps.Install();
        var opened = new HashSet<string>(StringComparer.Ordinal) { RobustAssemblyName };
        if (!TryOpenAssembly(RobustAssemblyName, out var clientAssembly))
        {
            Console.WriteLine("Unable to locate Robust.Client.dll in engine build!");
            return false;
        }

        if (!TryGetLoader(clientAssembly, out var loader))
            return false;

        var contentZip = Envsey.Get("SS14_LOADER_OVERLAY_ZIP");
        var modZips = Envsey.Get("SS14_LOADER_OVERLAY_ZIPS");
        var overlays = ParseOverlayZips(
            string.Join(';', new[] { contentZip, modZips }.Where(part => !string.IsNullOrWhiteSpace(part))));
        var extraMounts = new List<ApiMount>();
        try
        {
            foreach (var (api, archive) in overlays)
            {
                extraMounts.Add(new ApiMount(api, "/"));
                ModLog.Record($"overlay: {api}");
            }

            PreloadEngineModules(opened);

            if (Envsey.Get("ILLUSIO_PATCHLESS") == "1")
            {
                Console.WriteLine("[ILLUSIO-PATCH] patchless: все патчи отключены");
                ModLog.Record("patchless: патчи отключены");
            }
            else
            {
                ApplyBuiltInPatches(clientAssembly);
                ApplyMods(overlays);
                ApplyEnginePatches();
                ApplyBackports();
            }

            Registries.Apply();

            var args = new MainArgs(_engineArgs, _fileApi, null, extraMounts);

            ModLog.Flush();
            Envsey.Scrub();
            loader.Main(args);
        }
        finally
        {
            foreach (var (_, archive) in overlays)
            {
                archive.Dispose();
            }
        }
        return true;
    }

    private void PreloadEngineModules(HashSet<string> opened)
    {
        if (!TryOpenAssemblyOnce("Robust.Shared", opened, out _))
            Console.WriteLine("[ILLUSIO] Robust.Shared не найден в движке");

        foreach (var pair in Envsey.All())
        {
            if (!pair.Key.StartsWith("ROBUST_MODULE_", StringComparison.Ordinal))
                continue;

            var name = (pair.Value ?? "").Trim();
            if (name.Length == 0)
                continue;

            if (TryOpenAssemblyOnce(name, opened, out _))
                ModLog.Record($"module: {name}");
            else
                Console.WriteLine($"[ILLUSIO] модуль {name} не найден в движке");
        }
    }

    private bool TryOpenAssemblyOnce(string name, HashSet<string> opened, out Assembly? assembly)
    {
        assembly = null;
        if (opened.Contains(name))
            return true;

        if (!TryOpenAssembly(name, out assembly))
            return false;

        opened.Add(name);
        return true;
    }

    /// <summary>
    /// Общие фиксы (библиотека BuiltInPatches) и скрытие применяются до модов;
    /// моды ложатся поверх (ApplyMods / ApplyEnginePatches ниже).
    /// </summary>
    private void ApplyBuiltInPatches(Assembly clientAssembly)
    {
        var harmony = new Harmony(HarmonyId);
        try
        {
            BuiltInPatches.Apply(harmony);
        }
        catch (Exception e)
        {
            Fail("ILLUSIO-PATCH", e);
        }

        try
        {
            Hidesey.Apply(harmony);
        }
        catch (Exception e)
        {
            Fail("ILLUSIO-STEALTH", e);
        }
    }

    private void ApplyEnginePatches()
    {
        var harmony = new Harmony(HarmonyId);
        try
        {
            Subverters.Apply(harmony);
        }
        catch (Exception e)
        {
            Fail("ILLUSIO-SUBVERT", e);
        }

        try
        {
            ResourcePacks.Apply(harmony);
        }
        catch (Exception e)
        {
            Fail("ILLUSIO-RESPACK", e);
        }
    }

    private void Fail(string tag, Exception e)
    {
        Console.WriteLine($"[{tag}] ошибка: {e.Message}");
        if (Envsey.Get("ILLUSIO_THROW_ON_FAIL") == "1")
        {
            Console.WriteLine($"[{tag}] ILLUSIO_THROW_ON_FAIL включён — остановка запуска");
            Environment.Exit(87);
        }
    }

    private void ApplyBackports()
    {
        var harmony = new Harmony(HarmonyId);
        try
        {
            BackportMan.Setup();
            BackportMan.PatchBackports(harmony, false);
        }
        catch (Exception e)
        {
            Fail("ILLUSIO-BACKPORT", e);
            return;
        }

        StartContentBackportsThread(harmony);
    }

    private static void StartContentBackportsThread(Harmony harmony)
    {
        new Thread(() =>
        {
            var deadline = DateTime.UtcNow.AddSeconds(60);
            while (DateTime.UtcNow < deadline)
            {
                var loaded = AppDomain.CurrentDomain
                    .GetAssemblies()
                    .Select(assembly => assembly.GetName().Name ?? "")
                    .ToHashSet(StringComparer.Ordinal);
                if (loaded.Contains("Content.Client") && loaded.Contains("Content.Shared"))
                    break;

                Thread.Sleep(400);
            }

            try
            {
                BackportMan.PatchBackports(harmony, true);
            }
            catch (Exception e)
            {
                Console.WriteLine($"[ILLUSIO-BACKPORT] ошибка контентных бэкпортов: {e.Message}");
            }
        })
        {
            IsBackground = true,
        }.Start();
    }

    private void ApplyMods(IReadOnlyList<(ZipFileApi Api, ZipArchive Archive)> overlays)
    {
        LogSkippedMods();

        var paths = ParsePathList(Envsey.Get(ModsEnv));
        if (paths.Count == 0)
            return;

        var mods = OrderByDependencies(LoadModAssemblies(paths));
        if (mods.Count == 0)
            return;

        var harmony = new Harmony(HarmonyId);
        var preload = mods.Where(mod => mod.Preload).ToList();
        var rest = mods.Where(mod => !mod.Preload).ToList();
        ApplyModList(preload, harmony);
        var failed = ApplyModList(rest, harmony);
        if (failed.Count > 0)
            StartContentPatchThread(failed, harmony, overlays);
    }

    private const string SkippedEnv = "ILLUSIO_SKIPPED_MODS";

    /// <summary>Моды, отбракованные ядром по констрейнтам манифеста (движок/форк).</summary>
    private static void LogSkippedMods()
    {
        var raw = Envsey.Get(SkippedEnv);
        if (string.IsNullOrWhiteSpace(raw))
            return;

        foreach (var part in raw.Split(';', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries))
        {
            var cut = part.IndexOf('=');
            if (cut <= 0)
                continue;
            var file = part[..cut];
            var reason = part[(cut + 1)..];
            ModLog.Record($"skipped: {file} — несовместимо ({reason})");
        }
    }

    /// <summary>Стабильная сортировка: манифест-зависимости применяются раньше зависимых модов.</summary>
    private static List<ModInfo> OrderByDependencies(List<ModInfo> mods)
    {
        var known = mods
            .SelectMany(mod =>
            {
                var stem = ModManifest.DependencyKey(Path.GetFileName(mod.Path));
                var id = mod.Id.Trim().ToLowerInvariant();
                return new[] { stem, id };
            })
            .Where(key => key.Length > 0)
            .ToHashSet(StringComparer.Ordinal);

        var placed = new List<ModInfo>();
        var placedKeys = new HashSet<string>(StringComparer.Ordinal);
        var pending = new List<ModInfo>(mods);
        while (pending.Count > 0)
        {
            var index = pending.FindIndex(mod =>
                DepsOf(mod).All(dep => Satisfied(dep, known, placedKeys)));
            if (index < 0)
            {
                var stalled = pending[0];
                ModLog.Record($"deps: {stalled.Name}: цикл или ненайденная зависимость, порядок по умолчанию");
                index = 0;
            }

            var chosen = pending[index];
            pending.RemoveAt(index);
            placed.Add(chosen);
            placedKeys.Add(ModManifest.DependencyKey(Path.GetFileName(chosen.Path)));
            if (chosen.Id.Trim().Length > 0)
                placedKeys.Add(chosen.Id.Trim().ToLowerInvariant());
        }

        return placed;
    }

    private static IReadOnlyList<string> DepsOf(ModInfo mod)
    {
        return mod.Deps ?? Array.Empty<string>();
    }

    private static bool Satisfied(string dependency, HashSet<string> knownSet, HashSet<string> placedKeys)
    {
        var key = ModManifest.DependencyKey(dependency);
        if (key.Length == 0)
            return true;
        if (!knownSet.Contains(key))
            return true;
        return placedKeys.Contains(key);
    }

    private static List<string> ParsePathList(string? raw)
    {
        if (string.IsNullOrWhiteSpace(raw))
            return new List<string>();

        return raw
            .Split(';', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries)
            .Where(File.Exists)
            .ToList();
    }

    private static List<ModInfo> LoadModAssemblies(IReadOnlyList<string> paths)
    {
        var result = new List<ModInfo>();
        foreach (var path in paths)
        {
            try
            {
                var bytes = File.ReadAllBytes(path);
                Assembly? assembly = null;
                Hidesey.SuppressAssemblyLoadDuring(() => assembly = Assembly.Load(bytes));
                if (assembly == null)
                    continue;

                Hidesey.TrackMod(assembly);
                var marker = FindMarker(assembly);
                var manifest = ModManifest.Load(path);
                var name = Pick(manifest?.Name, ReadMarkerString(marker, "Name"));
                var description = Pick(manifest?.Description, ReadMarkerString(marker, "Description"));
                var preload = manifest?.Preload ?? ReadMarkerBool(marker, "Preload");
                var id = manifest?.Id.Trim() ?? "";
                var deps = manifest?.Dependencies ?? new List<string>();
                var displayName = string.IsNullOrWhiteSpace(name)
                    ? Path.GetFileNameWithoutExtension(path)
                    : name;
                Console.WriteLine($"[ILLUSIO-MODS] загружен {displayName} ({Path.GetFileName(path)})");
                ModLog.Record($"mod: {displayName} ({path})");
                result.Add(new ModInfo(path, assembly, marker, displayName, description ?? "", preload, id, deps));
            }
            catch (Exception e)
            {
                Console.WriteLine($"[ILLUSIO-MODS] не удалось загрузить {Path.GetFileName(path)}: {e.Message}");
            }
        }

        LogMissingDependencies(result);
        return result;
    }

    private static string? Pick(string? manifest, string? marker)
    {
        if (!string.IsNullOrWhiteSpace(manifest))
            return manifest;
        if (!string.IsNullOrWhiteSpace(marker))
            return marker;
        return null;
    }

    /// <summary>Зависимости, которых нет ни среди модов запуска, ни в каталогах поиска.</summary>
    private static void LogMissingDependencies(List<ModInfo> mods)
    {
        var known = mods
            .SelectMany(mod =>
            {
                var stem = ModManifest.DependencyKey(Path.GetFileName(mod.Path));
                var id = mod.Id.Trim().ToLowerInvariant();
                return new[] { stem, id };
            })
            .Where(key => key.Length > 0)
            .ToHashSet(StringComparer.Ordinal);

        foreach (var mod in mods)
        {
            foreach (var dep in DepsOf(mod))
            {
                var key = ModManifest.DependencyKey(dep);
                if (key.Length == 0 || known.Contains(key))
                    continue;
                var file = ModManifest.DependencyFile(dep);
                if (file.Length > 0 && ModDeps.KnowsFile(file))
                    continue;
                ModLog.Record($"deps: {mod.Name}: нет зависимости {dep}");
            }
        }
    }

    private static string? ReadMarkerString(Type? marker, string field)
    {
        return marker
            ?.GetField(field, BindingFlags.Public | BindingFlags.Static)
            ?.GetValue(null) as string;
    }

    private static bool ReadMarkerBool(Type? marker, string field)
    {
        return marker
            ?.GetField(field, BindingFlags.Public | BindingFlags.Static)
            ?.GetValue(null) is true;
    }

    private static Type? FindMarker(Assembly assembly)
    {
        try
        {
            return assembly.GetTypes().FirstOrDefault(type => type.Name == MarkerType)
                ?? assembly.GetType(MarkerType);
        }
        catch
        {
            return assembly.GetType(MarkerType);
        }
    }

    private static MethodInfo? FindPatchMethod(Type marker)
    {
        var candidates = marker.GetMethods(BindingFlags.Public | BindingFlags.Static)
            .Where(method => method.Name == "Patch" && !method.IsGenericMethod)
            .ToList();
        return candidates.FirstOrDefault(method => method.GetParameters().Length == 1)
            ?? candidates.FirstOrDefault(method => method.GetParameters().Length == 0);
    }

    private static List<ModInfo> ApplyModList(IReadOnlyList<ModInfo> mods, Harmony harmony)
    {
        var failed = new List<ModInfo>();
        foreach (var mod in mods)
        {
            if (mod.Marker == null)
            {
                if (LegacyMods.TryInject(mod.Assembly, LegacyMods.SafeTypes(mod.Assembly), mod.Name))
                {
                    ModLog.Record($"patch legacy: {mod.Name}");
                }
                else if (LegacyMods.NeedsHarmony(mod.Path))
                {
                    Console.WriteLine(
                        $"[ILLUSIO-MODS] {mod.Name}: legacy не применился, повтор после загрузки контента");
                    failed.Add(mod);
                }
                else
                {
                    Console.WriteLine($"[ILLUSIO-MODS] {mod.Name}: нет ни Harmony-патчей, ни точки входа");
                    ModLog.Record($"legacy skipped: {mod.Name}");
                }
                continue;
            }

            var method = FindPatchMethod(mod.Marker);
            if (method == null)
            {
                Console.WriteLine($"[ILLUSIO-MODS] {mod.Name}: не найден публичный статический метод Patch");
                continue;
            }

            try
            {
                var parameters = method.GetParameters();
                method.Invoke(
                    null,
                    parameters.Length == 1 ? new object[] { harmony } : Array.Empty<object>());
                Console.WriteLine($"[ILLUSIO-MODS] {mod.Name}: патчи применены");
                ModLog.Record($"patch: {mod.Name}");
            }
            catch (Exception e)
            {
                Console.WriteLine($"[ILLUSIO-MODS] {mod.Name}: {e.InnerException?.Message ?? e.Message}");
                ModLog.Record($"failed: {mod.Name}: {e.InnerException?.Message ?? e.Message}");
                failed.Add(mod);
            }
        }

        return failed;
    }

    private static void StartContentPatchThread(
        IReadOnlyList<ModInfo> failed,
        Harmony harmony,
        IReadOnlyList<(ZipFileApi Api, ZipArchive Archive)> overlays)
    {
        var pending = failed.ToList();
        var hasContent = overlays.Count > 0;
        new Thread(() =>
        {
            var deadline = DateTime.UtcNow.AddSeconds(60);
            if (hasContent)
            {
                while (DateTime.UtcNow < deadline)
                {
                    var loaded = AppDomain.CurrentDomain
                        .GetAssemblies()
                        .Select(assembly => assembly.GetName().Name ?? "")
                        .ToHashSet(StringComparer.Ordinal);
                    if (loaded.Contains("Content.Client") && loaded.Contains("Content.Shared"))
                        break;

                    Thread.Sleep(400);
                }
            }

            var retried = ApplyModList(pending, harmony);
            foreach (var mod in retried)
            {
                Console.WriteLine($"[ILLUSIO-MODS] {mod.Name}: патчи не применились");
            }
        })
        {
            IsBackground = true,
        }.Start();
    }

    private static int RunScanMods(string dir)
    {
        if (!Directory.Exists(dir))
        {
            Console.Error.WriteLine("scan-mods: каталог не найден");
            return 1;
        }

        var dlls = Directory.GetFiles(dir, "*.dll")
            .OrderBy(path => path, StringComparer.OrdinalIgnoreCase)
            .ToList();
        if (dlls.Count == 0)
        {
            Console.WriteLine("[]");
            return 0;
        }

        var results = new List<object>();
        foreach (var dll in dlls)
        {
            var context = new AssemblyLoadContext(
                $"illusio-scan-{Path.GetFileName(dll)}",
                isCollectible: true);
            try
            {
                using var stream = File.OpenRead(dll);
                var assembly = context.LoadFromStream(stream);
                var type = FindMarker(assembly);
                var version = assembly.GetName().Version?.ToString() ?? "";
                var manifest = ModManifest.Load(dll);
                if (type == null)
                {
                    var legacy = LegacyMods.NeedsHarmony(dll);
                    results.Add(Row(
                        Path.GetFileName(dll),
                        Pick(manifest?.Name, assembly.GetName().Name) ?? "",
                        manifest?.Description ?? "",
                        Pick(manifest?.Version, version) ?? "",
                        manifest?.Preload ?? false,
                        !legacy,
                        legacy,
                        manifest,
                        manifest?.Author ?? ""));
                    continue;
                }

                results.Add(Row(
                    Path.GetFileName(dll),
                    Pick(manifest?.Name, ReadMarkerString(type, "Name")) ?? "",
                    Pick(manifest?.Description, ReadMarkerString(type, "Description")) ?? "",
                    Pick(manifest?.Version, version) ?? "",
                    manifest?.Preload ?? ReadMarkerBool(type, "Preload"),
                    game: false,
                    legacy: false,
                    manifest,
                    Pick(manifest?.Author, ReadMarkerString(type, "Author")) ?? ""));
            }
            catch (Exception e)
            {
                Console.Error.WriteLine($"scan-mods: {Path.GetFileName(dll)}: {e.Message}");
            }
            finally
            {
                context.Unload();
            }
        }

        Console.WriteLine(JsonSerializer.Serialize(
            results,
            new JsonSerializerOptions { Encoder = JavaScriptEncoder.UnsafeRelaxedJsonEscaping }));
        return 0;
    }

    private static object Row(
        string file,
        string name,
        string description,
        string version,
        bool preload,
        bool game,
        bool legacy,
        ModManifest? manifest,
        string author)
    {
        return new
        {
            file,
            name,
            description,
            version,
            preload,
            game,
            legacy,
            id = manifest?.Id ?? "",
            author,
            engine = manifest?.Engine ?? "",
            fork = manifest?.Fork ?? "",
            dependencies = manifest?.Dependencies ?? new List<string>(),
            manifest = manifest != null,
        };
    }

    private static List<(ZipFileApi Api, ZipArchive Archive)> ParseOverlayZips(string raw)
    {
        var result = new List<(ZipFileApi, ZipArchive)>();
        foreach (var part in raw.Split(';', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries))
        {
            if (!File.Exists(part))
            {
                continue;
            }

            var archive = new ZipArchive(File.OpenRead(part), ZipArchiveMode.Read);
            result.Add((new ZipFileApi(archive, ""), archive));
        }
        return result;
    }

    private static bool TryGetLoader(Assembly clientAssembly, [NotNullWhen(true)] out ILoaderEntryPoint? loader)
    {
        loader = null;
        var attrib = clientAssembly.GetCustomAttribute<LoaderEntryPointAttribute>();
        if (attrib == null)
        {
            Console.WriteLine("No LoaderEntryPointAttribute found on Robust.Client assembly!");
            return false;
        }

        var type = attrib.LoaderEntryPointType;
        if (!type.IsAssignableTo(typeof(ILoaderEntryPoint)))
        {
            Console.WriteLine("Loader type '{0}' does not implement ILoaderEntryPoint!", type);
            return false;
        }

        loader = (ILoaderEntryPoint)Activator.CreateInstance(type)!;
        return true;
    }

    private Assembly? LoadContextOnResolving(AssemblyLoadContext arg1, AssemblyName arg2)
    {
        return TryOpenAssembly(arg2.Name!, out var assembly) ? assembly : null;
    }

    private bool TryOpenAssembly(string name, [NotNullWhen(true)] out Assembly? assembly)
    {
        if (!TryOpenAssemblyStream(name, out var asm, out var pdb))
        {
            assembly = null;
            return false;
        }

        assembly = AssemblyLoadContext.Default.LoadFromStream(asm, pdb);
        return true;
    }

    private bool TryOpenAssemblyStream(string name, [NotNullWhen(true)] out Stream? asm, out Stream? pdb)
    {
        asm = null;
        pdb = null;

        if (!_fileApi.TryOpen($"{name}.dll", out asm))
            return false;

        _fileApi.TryOpen($"{name}.pdb", out pdb);
        return true;
    }

    [STAThread]
    internal static int Main(string[] args)
    {
        Envsey.Capture();
        // Записи в журнал идут всё время работы игры, дописываем при выходе.
        AppDomain.CurrentDomain.ProcessExit += (_, _) => ModLog.Flush();

        if (args.Length >= 2 && args[0] == "scan-mods")
        {
            return RunScanMods(args[1]);
        }

        if (args.Length < 3)
        {
            Console.WriteLine("Usage: illusio-loader <robustPath> <signature> <public key> [engineArg [engineArg...]]");
            return 1;
        }

        var robustPath = args[0];
        byte[] sig;
        try
        {
            sig = Convert.FromHexString(args[1]);
        }
        catch (Exception ex) when (ex is FormatException or ArgumentException)
        {
            Console.Error.WriteLine("Invalid signature hex '{0}': {1}", args[1], ex.Message);
            return 2;
        }
        var keyPath = args[2];

        var pubKey = PublicKey.Import(
            SignatureAlgorithm.Ed25519,
            File.ReadAllBytes(keyPath),
            KeyBlobFormat.PkixPublicKeyText);

        var robustBytes = File.ReadAllBytes(robustPath);

        if (!SignatureAlgorithm.Ed25519.Verify(pubKey, robustBytes, sig))
        {
            var disableVar = Environment.GetEnvironmentVariable("SS14_DISABLE_SIGNING");
            var disableSigning = false;
            if (!string.IsNullOrEmpty(disableVar) && !bool.TryParse(disableVar, out disableSigning))
            {
                Console.Error.WriteLine(
                    "Invalid value '{0}' for SS14_DISABLE_SIGNING, expected 'true' or 'false'; treating as false.",
                    disableVar);
            }
            if (disableSigning)
            {
                Console.WriteLine("Failed to verify engine signature, ignoring because signing is disabled.");
            }
            else
            {
                Console.WriteLine("Failed to verify engine signature!");
                return 2;
            }
        }

        var program = new Program(robustPath, args[3..]);
        if (!program.Run())
        {
            return 3;
        }

        return 0;
    }
}
