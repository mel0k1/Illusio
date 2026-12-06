using System;
using System.Collections.Generic;
using System.IO;
using System.Text.Json;

namespace SS14.Loader;

/// <summary>
/// Декларативный манифест мода <c>illusio.json</c>: имя, версия, автор,
/// целевой форк/версия движка, зависимости, preload.
/// Поиск для DLL (по убыванию приоритета): <c>&lt;stem&gt;.illusio.json</c> рядом,
/// затем <c>illusio.json</c> в папке — с полем <c>main</c>, называющим эту DLL,
/// или если DLL в папке одна. Для zip-оверлея — <c>illusio.json</c> в корне архива.
/// </summary>
internal sealed class ModManifest
{
    private static readonly JsonSerializerOptions JsonOptions = new()
    {
        PropertyNameCaseInsensitive = true,
        ReadCommentHandling = JsonCommentHandling.Skip,
        AllowTrailingCommas = true,
    };

    public string Id { get; set; } = "";
    public string Name { get; set; } = "";
    public string Version { get; set; } = "";
    public string Author { get; set; } = "";
    public string Description { get; set; } = "";
    public string Main { get; set; } = "";
    public string Engine { get; set; } = "";
    public string Fork { get; set; } = "";
    public List<string> Dependencies { get; set; } = new();
    public bool? Preload { get; set; }

    public static ModManifest? Load(string dllPath)
    {
        try
        {
            var dir = Path.GetDirectoryName(Path.GetFullPath(dllPath));
            if (string.IsNullOrEmpty(dir))
                return null;

            var stem = Path.GetFileNameWithoutExtension(dllPath);
            var byStem = Path.Combine(dir, $"{stem}.illusio.json");
            if (File.Exists(byStem))
                return Parse(File.ReadAllText(byStem));

            var folder = Path.Combine(dir, "illusio.json");
            if (!File.Exists(folder))
                return null;

            var manifest = Parse(File.ReadAllText(folder));
            if (manifest == null)
                return null;

            var main = manifest.Main.Trim();
            if (main.Length > 0)
                return string.Equals(main, Path.GetFileName(dllPath), StringComparison.OrdinalIgnoreCase)
                    ? manifest
                    : null;

            var dlls = Directory.GetFiles(dir, "*.dll");
            return dlls.Length == 1
                && string.Equals(
                    Path.GetFullPath(dlls[0]),
                    Path.GetFullPath(dllPath),
                    StringComparison.OrdinalIgnoreCase)
                ? manifest
                : null;
        }
        catch
        {
            return null;
        }
    }

    public static ModManifest? Parse(string raw)
    {
        try
        {
            var trimmed = raw.Trim();
            if (trimmed.Length == 0 || !trimmed.StartsWith('{'))
                return null;
            return JsonSerializer.Deserialize<ModManifest>(trimmed, JsonOptions);
        }
        catch
        {
            return null;
        }
    }

    /// <summary>Имя зависимости в виде файла: без пути, с расширением .dll при его отсутствии.</summary>
    public static string DependencyFile(string dependency)
    {
        var trimmed = dependency.Trim();
        if (string.IsNullOrEmpty(trimmed))
            return "";
        var name = Path.GetFileName(trimmed);
        return name.EndsWith(".dll", StringComparison.OrdinalIgnoreCase)
            ? name
            : $"{name}.dll";
    }

    /// <summary>Нормализованный ключ зависимости: без пути и расширения, в нижнем регистре.</summary>
    public static string DependencyKey(string dependency)
    {
        var file = DependencyFile(dependency);
        return Path.GetFileNameWithoutExtension(file).ToLowerInvariant();
    }
}
