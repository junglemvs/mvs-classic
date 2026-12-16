using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.IO.Compression;
using System.Net;
using System.Security.Cryptography;
using System.Web.Script.Serialization;

// Keeps the add-on and the Marceline bundle at their newest GitHub release. Every failure leaves what is
// installed as it is and lets the launch go on: playing never depends on GitHub being reachable.
internal static class Update
{
    private const string AddonRepo = "sycaustik/classic-mod-installer";
    private const string MarcelineRepo = "sycaustik/mvs-classic-marceline";
    private const string AddonZip = "MVS-Classic-Official-Drop-Addon.zip";
    private const string Bundle = "Marceline-with-Marshall-Lee.mvschar";

    private sealed class Asset { public string Tag, Url, Digest; }

    // True when the add-on replaced itself and the caller should start again.
    public static bool Addon(string root)
    {
        var temp = Path.Combine(root, "addon-update");
        try
        {
            var stamp = Path.Combine(root, "mod-runtime", "addon-version.txt");
            var asset = Newest(AddonRepo, AddonZip);
            if (asset == null || (File.Exists(stamp) && File.ReadAllText(stamp).Trim() == asset.Tag)) return false;
            if (Directory.Exists(temp)) Directory.Delete(temp, true);
            Directory.CreateDirectory(temp);
            var zip = Path.Combine(temp, AddonZip);
            Download(asset, zip);
            var files = Path.Combine(temp, "files");
            ZipFile.ExtractToDirectory(zip, files);
            Install(files, root);
            File.WriteAllText(stamp, asset.Tag);
            return true;
        }
        catch (Exception error) { Log(root, error); return false; }
        finally
        {
            try { if (Directory.Exists(temp)) Directory.Delete(temp, true); }
            catch (IOException) { }
            catch (UnauthorizedAccessException) { }
        }
    }

    // Replaces an installed Marceline bundle when the release holds different bytes. Never adds one.
    public static void Mods(string root)
    {
        try
        {
            var folder = Path.Combine(root, "Mod Playtest", "data", "mods");
            if (!Directory.Exists(folder)) return;
            var installed = new List<string>(Directory.GetFiles(folder, "Marceline*.mvschar"));
            if (installed.Count != 1) return;
            var asset = Newest(MarcelineRepo, Bundle);
            if (asset == null || Sha256(installed[0]) == asset.Digest) return;
            var part = installed[0] + ".part";
            Download(asset, part);
            File.Replace(part, installed[0], null);
        }
        catch (Exception error) { Log(root, error); }
    }

    private static Asset Newest(string repo, string name)
    {
        var releases = (object[])new JavaScriptSerializer { MaxJsonLength = int.MaxValue }.DeserializeObject(
            Fetch("https://api.github.com/repos/" + repo + "/releases?per_page=10"));
        // GitHub lists releases newest first. Previews count: every release so far is one.
        foreach (Dictionary<string, object> release in releases)
        {
            if ((bool)release["draft"]) continue;
            foreach (Dictionary<string, object> asset in (object[])release["assets"])
            {
                object digest;
                if ((string)asset["name"] != name || !asset.TryGetValue("digest", out digest)) continue;
                var value = digest as string;
                if (value == null || !value.StartsWith("sha256:")) continue;
                return new Asset {
                    Tag = (string)release["tag_name"], Url = (string)asset["browser_download_url"],
                    Digest = value.Substring(7)
                };
            }
        }
        return null;
    }

    // Moves each new file into place. A running exe cannot be overwritten but can be renamed aside.
    private static void Install(string from, string root)
    {
        var done = new List<string>();
        try
        {
            foreach (var file in Directory.GetFiles(from, "*", SearchOption.AllDirectories))
            {
                var target = Path.Combine(root, file.Substring(from.Length + 1));
                Directory.CreateDirectory(Path.GetDirectoryName(target));
                if (File.Exists(target))
                {
                    if (File.Exists(target + ".old")) File.Delete(target + ".old");
                    File.Move(target, target + ".old");
                }
                done.Add(target);
                File.Move(file, target);
            }
        }
        catch
        {
            foreach (var target in done)
            {
                if (!File.Exists(target + ".old")) continue;
                if (File.Exists(target)) File.Delete(target);
                File.Move(target + ".old", target);
            }
            throw;
        }
    }

    private static HttpWebRequest Request(string url)
    {
        ServicePointManager.SecurityProtocol |= SecurityProtocolType.Tls12;
        var request = (HttpWebRequest)WebRequest.Create(url);
        request.UserAgent = "classic-mod-installer";
        request.Timeout = 8000;
        return request;
    }

    private static string Fetch(string url)
    {
        using (var response = Request(url).GetResponse())
        using (var reader = new StreamReader(response.GetResponseStream()))
            return reader.ReadToEnd();
    }

    private static void Download(Asset asset, string path)
    {
        var request = Request(asset.Url);
        request.ReadWriteTimeout = 30000;
        using (var response = request.GetResponse())
        using (var input = response.GetResponseStream())
        using (var output = File.Create(path))
            input.CopyTo(output);
        if (Sha256(path) != asset.Digest)
        {
            File.Delete(path);
            throw new InvalidOperationException("A download did not match its SHA-256.");
        }
    }

    public static string Sha256(string path)
    {
        using (var sha = SHA256.Create())
        using (var stream = File.OpenRead(path))
            return BitConverter.ToString(sha.ComputeHash(stream)).Replace("-", "").ToLowerInvariant();
    }

    private static void Log(string root, Exception error)
    {
        try { File.AppendAllText(Path.Combine(root, "addon-update.log"), DateTime.Now + " " + error.Message + "\r\n"); }
        catch (IOException) { }
        catch (UnauthorizedAccessException) { }
    }
}
