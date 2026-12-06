using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;

namespace SS14.Loader;

internal static class ModDeps
{
    private const string SearchEnv = "SS14_LOADER_SEARCH_DIRS";
    private const int MaxDepth = 3;

    private static readonly object Gate = new();
    private static Dictionary<string, string>? _index;
    private static bool _installed;

    public static void Install()
    {
        lock (Gate)
        {
            if (_installed)
                return;

            _installed = true;
        }

        AppDomain.CurrentDomain.AssemblyResolve += OnResolve;
    }

    private static Assembly? OnResolve(object? sender, ResolveEventArgs args)
    {
        var name = new AssemblyName(args.Name).Name;
        if (string.IsNullOrWhiteSpace(name))
            return null;

        var path = Find($"{name}.dll");
        if (path == null)
            return null;

        try
        {
            var assembly = Assembly.LoadFrom(path);
            // Зависимость принадлежит моду, прячем вместе с ним.
            Hidesey.TrackMod(assembly);
            Console.WriteLine($"[ILLUSIO-MODS] зависимость {name} ← {path}");
            return assembly;
        }
        catch (Exception e)
        {
            Console.WriteLine($"[ILLUSIO-MODS] {name}: {e.InnerException?.Message ?? e.Message}");
            return null;
        }
    }

    private static string? Find(string file)
    {
        lock (Gate)
        {
            _index ??= BuildIndex();
            return _index.TryGetValue(file, out var path) ? path : null;
        }
    }

    /// <summary>Есть ли DLL с таким именем в каталогах поиска (mods + compat).</summary>
    public static bool KnowsFile(string file)
    {
        return Find(file) != null;
    }

    private static Dictionary<string, string> BuildIndex()
    {
        var index = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
        foreach (var dir in ParseDirs(Envsey.Get(SearchEnv)))
        {
            foreach (var file in EnumerateDlls(dir, depth: 1))
            {
                var key = Path.GetFileName(file);
                if (!index.ContainsKey(key))
                    index[key] = file;
            }
        }

        return index;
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

    private static IEnumerable<string> EnumerateDlls(string dir, int depth)
    {
        string[] files;
        try
        {
            files = Directory.GetFiles(dir, "*.dll");
        }
        catch
        {
            yield break;
        }

        foreach (var file in files)
            yield return file;

        if (depth >= MaxDepth)
            yield break;

        string[] subDirs;
        try
        {
            subDirs = Directory.GetDirectories(dir);
        }
        catch
        {
            yield break;
        }

        foreach (var sub in subDirs)
        {
            foreach (var file in EnumerateDlls(sub, depth + 1))
                yield return file;
        }
    }
}
