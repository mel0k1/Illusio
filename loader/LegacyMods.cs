using System;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Reflection.Metadata;
using System.Reflection.PortableExecutable;
using HarmonyLib;

namespace SS14.Loader;

internal static class LegacyMods
{
    private static readonly string[] EntryTypeNames = ["Bootstrap", "EntryPoint", "Loader", "Plugin"];
    private static readonly string[] EntryMethodNames = ["Attach", "Load", "Init", "Initialize", "Start", "Main"];
    private const string HarmonyId = "io.github.mel0k1.illusio.legacy";

    public static bool NeedsHarmony(string path)
    {
        try
        {
            var dir = Path.GetDirectoryName(Path.GetFullPath(path));
            if (!string.IsNullOrEmpty(dir)
                && (File.Exists(Path.Combine(dir, "0Harmony.dll"))
                    || File.Exists(Path.Combine(dir, "HarmonyLib.dll"))))
                return true;

            return References(path, "0Harmony") || References(path, "HarmonyLib");
        }
        catch
        {
            return false;
        }
    }

    public static bool TryInject(Assembly assembly, Type[] types, string label)
    {
        var patched = 0;
        try
        {
            patched = PatchAll(assembly, types, label);
        }
        catch (Exception ex)
        {
            Log(label, $"Harmony не применился: {Short(ex)}");
        }

        var entry = false;
        try
        {
            entry = InvokeEntry(types, label);
        }
        catch (Exception ex)
        {
            Log(label, $"entry error: {Short(ex)}");
        }

        if (patched == 0 && !entry)
            return false;

        Log(label, $"legacy — Harmony {patched}, entry {(entry ? "вызван" : "нет")}");
        return true;
    }

    public static Type[] SafeTypes(Assembly assembly)
    {
        try
        {
            return assembly.GetTypes();
        }
        catch (ReflectionTypeLoadException ex)
        {
            return ex.Types.Where(type => type is not null).Cast<Type>().ToArray();
        }
        catch
        {
            return Array.Empty<Type>();
        }
    }

    private static int PatchAll(Assembly assembly, Type[] types, string label)
    {
        var patchCount = types.Count(type => type.GetCustomAttributes(inherit: false)
            .Any(attribute => attribute.GetType().Name is "HarmonyPatch" or "HarmonyPatchAll"));
        if (patchCount == 0)
            return 0;

        var harmony = new Harmony(HarmonyId);
        harmony.PatchAll(assembly);
        Console.WriteLine($"[ILLUSIO-MODS] {label}: PatchAll ({patchCount} типов с [HarmonyPatch])");
        return patchCount;
    }

    private static bool InvokeEntry(Type[] types, string label)
    {
        foreach (var typeName in EntryTypeNames)
        {
            foreach (var type in types.Where(type => string.Equals(type.Name, typeName, StringComparison.Ordinal)))
            {
                foreach (var method in type.GetMethods(BindingFlags.Static | BindingFlags.Public | BindingFlags.NonPublic))
                {
                    if (!EntryMethodNames.Contains(method.Name, StringComparer.Ordinal)
                        || method.GetParameters().Length != 0)
                        continue;

                    method.Invoke(null, null);
                    Console.WriteLine($"[ILLUSIO-MODS] {label}: {type.Name}.{method.Name}()");
                    return true;
                }
            }
        }

        return false;
    }

    private static bool References(string path, string name)
    {
        try
        {
            using var stream = File.OpenRead(path);
            using var pe = new PEReader(stream);
            if (!pe.HasMetadata)
                return false;

            var reader = pe.GetMetadataReader();
            foreach (var handle in reader.AssemblyReferences)
            {
                var reference = reader.GetAssemblyReference(handle);
                if (string.Equals(reader.GetString(reference.Name), name, StringComparison.OrdinalIgnoreCase))
                    return true;
            }
        }
        catch
        {
        }

        return false;
    }

    private static void Log(string label, string message)
    {
        Console.WriteLine($"[ILLUSIO-MODS] {label}: {message}");
        ModLog.Record($"legacy {label}: {message}");
    }

    private static string Short(Exception ex)
    {
        var message = ex.GetBaseException().Message;
        return message.Length > 240 ? message[..240] : message;
    }
}
