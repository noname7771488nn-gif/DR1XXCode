// DR1XXCode installer / uninstaller.
//
// A single WinForms source file compiled twice with the .NET Framework 4.x
// csc.exe that ships with Windows:
//   * DR1XXCode-Setup.exe      - installs DR1XXCode for the current user
//                                (no administrator rights needed). The
//                                application files travel inside the exe as
//                                the embedded "payload.zip" resource.
//   * DR1XXCode-Uninstall.exe  - compiled with /define:UNINSTALLER; removes
//                                the app, shortcuts and registry entries.
//
// Command line (both modes):
//   --silent          no UI, exit code only (0 = ok, 1 = error, 2 = cancelled)
//   --no-launch       installer only: do not offer to start DR1XXCode
//   --dir <folder>    override the install folder
//   --keep-data       uninstaller only: keep %APPDATA%\DR1XXCode even with --silent

using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.IO;
using System.IO.Compression;
using System.Net;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Text;
using System.Threading;
using System.Windows.Forms;
using Microsoft.Win32;

[assembly: AssemblyTitle("DR1XXCode")]
[assembly: AssemblyProduct("DR1XXCode")]
[assembly: AssemblyCompany("DR1XXCode")]
[assembly: AssemblyDescription("DR1XXCode installer")]
[assembly: AssemblyVersion("1.0.1.0")]
[assembly: AssemblyFileVersion("1.0.1.0")]
[assembly: AssemblyInformationalVersion("1.0.1")]

namespace DR1XXCodeSetup
{
    internal static class Core
    {
        public const string Product = "DR1XXCode";
        public const string Version = "1.0.1";
        public const string UninstallKey = @"Software\Microsoft\Windows\CurrentVersion\Uninstall\DR1XXCode";
        public const string AppKey = @"Software\DR1XXCode";
        public const string PayloadResource = "payload.zip";
        public const string MainExe = "DR1XXCode.exe";
        public const string UninstallExe = "DR1XXCode-Uninstall.exe";
        public const string IconFile = "DR1XXCode.ico";

        private static readonly string[] AppProcesses = new string[] { "DR1XXCode", "opencode-cli", "wireproxy" };

        public static string DefaultInstallDir()
        {
            return Path.Combine(
                Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
                "Programs",
                Product);
        }

        public static string NormalizeDir(string dir)
        {
            return Path.GetFullPath(dir).TrimEnd('\\', '/');
        }

        public static string LogPath()
        {
            return Path.Combine(Path.GetTempPath(), "DR1XXCode-Setup.log");
        }

        public static void Log(string line)
        {
            try
            {
                string text = DateTime.Now.ToString("yyyy-MM-dd HH:mm:ss") + "  " + line + Environment.NewLine;
                File.AppendAllText(LogPath(), text, Encoding.UTF8);
            }
            catch
            {
                // Logging must never break setup.
            }
        }

        // ------------------------------------------------------------------
        // Running processes
        // ------------------------------------------------------------------

        private static bool ProcessIsInside(Process p, string dir)
        {
            try
            {
                string file = p.MainModule.FileName;
                if (string.IsNullOrEmpty(file)) return false;
                file = Path.GetFullPath(file);
                return file.StartsWith(dir + "\\", StringComparison.OrdinalIgnoreCase) ||
                       file.Equals(dir, StringComparison.OrdinalIgnoreCase);
            }
            catch
            {
                return false;
            }
        }

        public static bool IsRunningFrom(string dir)
        {
            dir = NormalizeDir(dir);
            foreach (string name in AppProcesses)
            {
                Process[] all;
                try { all = Process.GetProcessesByName(name); }
                catch { continue; }
                foreach (Process p in all)
                {
                    bool ours = ProcessIsInside(p, dir);
                    p.Dispose();
                    if (ours) return true;
                }
            }
            return false;
        }

        /// <summary>Closes DR1XXCode (and its helper processes) started from dir.</summary>
        public static void CloseRunning(string dir, bool force, Action<string> progress)
        {
            dir = NormalizeDir(dir);
            List<Process> main = new List<Process>();
            List<Process> helpers = new List<Process>();
            foreach (string name in AppProcesses)
            {
                Process[] all;
                try { all = Process.GetProcessesByName(name); }
                catch { continue; }
                foreach (Process p in all)
                {
                    if (ProcessIsInside(p, dir))
                    {
                        if (string.Equals(name, "DR1XXCode", StringComparison.OrdinalIgnoreCase)) main.Add(p);
                        else helpers.Add(p);
                    }
                    else
                    {
                        p.Dispose();
                    }
                }
            }

            if (main.Count > 0 && progress != null) progress("Закрываю DR1XXCode…");
            foreach (Process p in main)
            {
                try { p.CloseMainWindow(); }
                catch { }
            }
            // Wait up to 6 seconds for a graceful exit (it stops our tunnels and
            // the engine it spawned on its own).
            for (int i = 0; i < 30; i++)
            {
                bool any = false;
                foreach (Process p in main)
                {
                    try { if (!p.HasExited) any = true; }
                    catch { }
                }
                if (!any) break;
                Thread.Sleep(200);
            }
            foreach (Process p in main)
            {
                try
                {
                    if (!p.HasExited && force) p.Kill();
                }
                catch { }
            }
            if (main.Count > 0) Thread.Sleep(400);

            // Helper processes started from our folder (bundled engine/wireproxy).
            List<Process> leftHelpers = new List<Process>();
            foreach (Process p in helpers)
            {
                try { if (!p.HasExited) leftHelpers.Add(p); }
                catch { }
            }
            // Re-scan: the engine may have been spawned/killed by the app itself.
            foreach (string name in new string[] { "opencode-cli", "wireproxy" })
            {
                Process[] all;
                try { all = Process.GetProcessesByName(name); }
                catch { continue; }
                foreach (Process p in all)
                {
                    if (ProcessIsInside(p, dir)) leftHelpers.Add(p);
                    else p.Dispose();
                }
            }
            foreach (Process p in leftHelpers)
            {
                try
                {
                    if (!p.HasExited && force)
                    {
                        if (progress != null) progress("Закрываю вспомогательный процесс…");
                        p.Kill();
                    }
                }
                catch { }
            }
            Thread.Sleep(300);
            foreach (Process p in main) p.Dispose();
            foreach (Process p in helpers) { try { p.Dispose(); } catch { } }
        }

        // ------------------------------------------------------------------
        // Payload
        // ------------------------------------------------------------------

        public static string ExtractPayload()
        {
            string folder = Path.Combine(
                Path.GetTempPath(),
                Product + "-setup-" + Guid.NewGuid().ToString("N").Substring(0, 10));
            Directory.CreateDirectory(folder);
            using (Stream stream = Assembly.GetExecutingAssembly().GetManifestResourceStream(PayloadResource))
            {
                if (stream == null)
                    throw new InvalidOperationException("В файл установки не встроен пакет (payload.zip).");
                using (ZipArchive archive = new ZipArchive(stream, ZipArchiveMode.Read))
                {
                    foreach (ZipArchiveEntry entry in archive.Entries)
                    {
                        string rel = entry.FullName.Replace('/', Path.DirectorySeparatorChar);
                        if (rel.EndsWith("\\", StringComparison.Ordinal) || rel.EndsWith("/", StringComparison.Ordinal))
                        {
                            Directory.CreateDirectory(Path.Combine(folder, rel));
                            continue;
                        }
                        string dest = Path.Combine(folder, rel);
                        Directory.CreateDirectory(Path.GetDirectoryName(dest));
                        entry.ExtractToFile(dest, true);
                    }
                }
            }
            return folder;
        }

        private static string HashFile(string file)
        {
            using (SHA256 sha = SHA256.Create())
            using (FileStream fs = File.OpenRead(file))
            {
                byte[] hash = sha.ComputeHash(fs);
                StringBuilder sb = new StringBuilder(hash.Length * 2);
                foreach (byte b in hash) sb.Append(b.ToString("x2"));
                return sb.ToString();
            }
        }

        public static void VerifyManifest(string folder)
        {
            string manifest = Path.Combine(folder, "manifest.sha256");
            if (!File.Exists(manifest)) return;
            int count = 0;
            foreach (string raw in File.ReadAllLines(manifest))
            {
                string line = raw.Trim();
                if (line.Length == 0) continue;
                int split = line.IndexOf("  ", StringComparison.Ordinal);
                if (split != 64) continue;
                string expected = line.Substring(0, 64);
                string rel = line.Substring(split + 2).Replace('/', '\\');
                string file = Path.Combine(folder, rel);
                if (!File.Exists(file))
                    throw new InvalidOperationException("В пакете отсутствует файл: " + rel);
                if (!string.Equals(HashFile(file), expected, StringComparison.OrdinalIgnoreCase))
                    throw new InvalidOperationException("Пакет повреждён: " + rel);
                count++;
            }
            if (count > 0) Log("manifest verified (" + count + " files)");
        }

        /// <summary>Copies every file from payloadFolder to dir; returns total bytes.</summary>
        public static long CopyPayload(string payloadFolder, string dir, Action<int, int, string> progress)
        {
            Directory.CreateDirectory(dir);
            string root = Path.GetFullPath(payloadFolder).TrimEnd('\\') + "\\";
            string[] files = Directory.GetFiles(payloadFolder, "*", SearchOption.AllDirectories);
            Array.Sort(files, StringComparer.OrdinalIgnoreCase);
            int done = 0;
            long totalBytes = 0;
            foreach (string src in files)
            {
                string rel = src.Substring(root.Length);
                if (string.Equals(rel, "manifest.sha256", StringComparison.OrdinalIgnoreCase)) continue;
                string dst = Path.Combine(dir, rel);
                string dstDir = Path.GetDirectoryName(dst);
                if (!string.IsNullOrEmpty(dstDir)) Directory.CreateDirectory(dstDir);
                File.Copy(src, dst, true);
                totalBytes += new FileInfo(dst).Length;
                done++;
                if (progress != null) progress(done, files.Length, rel);
            }
            return totalBytes;
        }

        // ------------------------------------------------------------------
        // Rust toolchain (installed on demand through rustup)
        // ------------------------------------------------------------------

        public static string FindCargo()
        {
            List<string> candidates = new List<string>();
            string cargoHome = Environment.GetEnvironmentVariable("CARGO_HOME");
            if (!string.IsNullOrEmpty(cargoHome))
                candidates.Add(Path.Combine(cargoHome, "bin", "cargo.exe"));
            string profile = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
            if (!string.IsNullOrEmpty(profile))
                candidates.Add(Path.Combine(profile, ".cargo", "bin", "cargo.exe"));
            string path = Environment.GetEnvironmentVariable("PATH") ?? "";
            foreach (string raw in path.Split(';'))
            {
                string dir = raw.Trim().Trim('"');
                if (dir.Length == 0) continue;
                try { candidates.Add(Path.Combine(dir, "cargo.exe")); }
                catch { }
            }
            foreach (string cand in candidates)
            {
                try { if (File.Exists(cand)) return cand; }
                catch { }
            }
            return null;
        }

        /// <summary>
        /// Makes sure a Rust toolchain is available. When cargo.exe is missing
        /// the installer downloads rustup-init.exe and installs the minimal
        /// stable toolchain for the current user (no administrator rights).
        /// Returns false when Rust could not be installed (offline, etc.);
        /// the application itself still works without Rust.
        /// </summary>
        public static bool EnsureRust(Action<string> status)
        {
            string cargo = FindCargo();
            if (cargo != null)
            {
                Log("rust: found " + cargo);
                if (status != null) status("Rust уже установлен.");
                return true;
            }
            string dir = Path.Combine(Path.GetTempPath(), "DR1XXCode-rustup-" + Guid.NewGuid().ToString("N").Substring(0, 10));
            string installer = Path.Combine(dir, "rustup-init.exe");
            try
            {
                Directory.CreateDirectory(dir);
                if (status != null) status("Rust не найден — загрузка rustup-init.exe…");
                ServicePointManager.SecurityProtocol = (SecurityProtocolType)3072; // TLS 1.2 on .NET 4.x
                using (WebClient wc = new WebClient())
                {
                    wc.Headers.Add("User-Agent", "DR1XXCode-Setup/" + Version);
                    wc.DownloadFile("https://win.rustup.rs/x86_64", installer);
                }
                Log("rust: downloaded rustup-init.exe (" + new FileInfo(installer).Length + " bytes)");
                if (status != null) status("Установка Rust (rustup, минимальный профиль)…");
                ProcessStartInfo psi = new ProcessStartInfo();
                psi.FileName = installer;
                psi.Arguments = "-y --profile minimal --default-toolchain stable";
                psi.WorkingDirectory = dir;
                psi.UseShellExecute = false;
                psi.CreateNoWindow = true;
                psi.RedirectStandardOutput = true;
                psi.RedirectStandardError = true;
                StringBuilder output = new StringBuilder();
                using (Process p = new Process())
                {
                    p.StartInfo = psi;
                    p.OutputDataReceived += delegate(object s, DataReceivedEventArgs e)
                    {
                        if (e.Data != null) lock (output) { output.AppendLine(e.Data); }
                    };
                    p.ErrorDataReceived += delegate(object s, DataReceivedEventArgs e)
                    {
                        if (e.Data != null) lock (output) { output.AppendLine(e.Data); }
                    };
                    p.Start();
                    p.BeginOutputReadLine();
                    p.BeginErrorReadLine();
                    if (!p.WaitForExit(900000))
                    {
                        try { p.Kill(); } catch { }
                        Log("rust: rustup-init timed out");
                    }
                    else
                    {
                        p.WaitForExit();
                        int code = p.ExitCode;
                        string text;
                        lock (output) { text = output.ToString(); }
                        try { File.WriteAllText(Path.Combine(dir, "rustup.log"), text, Encoding.UTF8); }
                        catch { }
                        Log("rust: rustup-init exit " + code + ": " + Truncate(text, 1200));
                        if (code != 0)
                        {
                            if (status != null) status("Rust не установлен — подробности в журнале.");
                            return false;
                        }
                    }
                }
                cargo = FindCargo();
                if (cargo != null)
                {
                    Log("rust: installed " + cargo);
                    if (status != null) status("Rust установлен.");
                    return true;
                }
                Log("rust: rustup-init completed but cargo.exe was not found");
                if (status != null) status("Rust не установлен — cargo.exe не найден.");
                return false;
            }
            catch (Exception ex)
            {
                Log("rust: install failed: " + ex.Message);
                if (status != null) status("Rust не установлен — подробности в журнале.");
                return false;
            }
            finally
            {
                try { if (Directory.Exists(dir)) Directory.Delete(dir, true); }
                catch { }
            }
        }

        private static string Truncate(string text, int max)
        {
            if (string.IsNullOrEmpty(text)) return "";
            string oneLine = text.Replace("\r", " ").Replace("\n", " ").Trim();
            return oneLine.Length <= max ? oneLine : oneLine.Substring(0, max);
        }

        // ------------------------------------------------------------------
        // Shortcuts and registry
        // ------------------------------------------------------------------

        public static string StartMenuShortcut()
        {
            return Path.Combine(
                Environment.GetFolderPath(Environment.SpecialFolder.Programs),
                Product + ".lnk");
        }

        public static string DesktopShortcut()
        {
            return Path.Combine(
                Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory),
                Product + ".lnk");
        }

        public static void CreateShortcut(string lnk, string target, string args, string workDir, string icon, string desc)
        {
            Type shellType = Type.GetTypeFromProgID("WScript.Shell");
            if (shellType == null) throw new InvalidOperationException("WScript.Shell недоступен в системе.");
            object shell = Activator.CreateInstance(shellType);
            object sc = shellType.InvokeMember("CreateShortcut", BindingFlags.InvokeMethod, null, shell, new object[] { lnk });
            Type scType = sc.GetType();
            scType.InvokeMember("TargetPath", BindingFlags.SetProperty, null, sc, new object[] { target });
            scType.InvokeMember("Arguments", BindingFlags.SetProperty, null, sc, new object[] { args ?? "" });
            scType.InvokeMember("WorkingDirectory", BindingFlags.SetProperty, null, sc, new object[] { workDir });
            scType.InvokeMember("IconLocation", BindingFlags.SetProperty, null, sc, new object[] { icon });
            scType.InvokeMember("Description", BindingFlags.SetProperty, null, sc, new object[] { desc });
            scType.InvokeMember("Save", BindingFlags.InvokeMethod, null, sc, null);
        }

        [DllImport("shell32.dll")]
        private static extern void SHChangeNotify(int wEventId, uint uFlags, IntPtr dwItem1, IntPtr dwItem2);

        private const int SHCNE_ASSOCCHANGED = 0x08000000;
        private const int SHCNE_UPDATEITEM = 0x00002000;
        private const uint SHCNF_IDLIST = 0x0000;
        private const uint SHCNF_PATHW = 0x0005;

        private static void RunHidden(string file, string args, int waitMs)
        {
            try
            {
                ProcessStartInfo psi = new ProcessStartInfo(file, args);
                psi.UseShellExecute = false;
                psi.CreateNoWindow = true;
                psi.WindowStyle = ProcessWindowStyle.Hidden;
                using (Process p = Process.Start(psi))
                {
                    if (p != null) p.WaitForExit(waitMs);
                }
            }
            catch (Exception e) { Log("icon cache helper failed: " + file + " " + args + ": " + e.Message); }
        }

        /// <summary>
        /// Force Windows Explorer to drop stale shortcut icons after an upgrade:
        /// touch the new .ico/.exe, notify the shell for associations and both
        /// shortcuts, then ask ie4uinit to rebuild the icon cache.
        /// </summary>
        public static void RefreshShellIcons(string dir)
        {
            string iconPath = Path.Combine(dir, IconFile);
            string exePath = Path.Combine(dir, MainExe);
            string[] touched = new string[] { iconPath, exePath, StartMenuShortcut(), DesktopShortcut() };
            DateTime stamp = DateTime.UtcNow.AddSeconds(2);
            foreach (string path in touched)
            {
                try
                {
                    if (File.Exists(path)) File.SetLastWriteTimeUtc(path, stamp);
                }
                catch (Exception e) { Log("icon touch failed: " + path + ": " + e.Message); }
            }
            // Best-effort Windows 10/11 icon cache rebuild. Both commands are
            // harmless when the build does not implement one of the switches.
            RunHidden("ie4uinit.exe", "-show", 3500);
            RunHidden("ie4uinit.exe", "-ClearIconCache", 3500);
            try
            {
                SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, IntPtr.Zero, IntPtr.Zero);
                foreach (string lnk in new string[] { StartMenuShortcut(), DesktopShortcut() })
                {
                    if (!File.Exists(lnk)) continue;
                    IntPtr p = Marshal.StringToHGlobalUni(lnk);
                    try { SHChangeNotify(SHCNE_UPDATEITEM, SHCNF_PATHW, p, IntPtr.Zero); }
                    finally { Marshal.FreeHGlobal(p); }
                }
                Log("shell icon cache refresh requested");
            }
            catch (Exception e) { Log("SHChangeNotify failed: " + e.Message); }
        }

        public static void CreateShortcuts(string dir)
        {
            string target = Path.Combine(dir, MainExe);
            string iconPath = Path.Combine(dir, IconFile);
            string icon = (File.Exists(iconPath) ? iconPath : target) + ",0";
            try
            {
                if (File.Exists(iconPath)) File.SetLastWriteTimeUtc(iconPath, DateTime.UtcNow.AddSeconds(1));
            }
            catch { }
            CreateShortcut(StartMenuShortcut(), target, "", dir, icon, Product);
            CreateShortcut(DesktopShortcut(), target, "", dir, icon, Product);
            RefreshShellIcons(dir);
        }

        public static void DeleteShortcuts()
        {
            string[] lnks = new string[] { StartMenuShortcut(), DesktopShortcut() };
            foreach (string lnk in lnks)
            {
                try { if (File.Exists(lnk)) File.Delete(lnk); }
                catch (Exception e) { Log("shortcut delete failed: " + lnk + ": " + e.Message); }
            }
        }

        public static void RegisterInstall(string dir, long totalBytes)
        {
            int sizeKb = (int)Math.Min(Int32.MaxValue, Math.Max(1L, totalBytes / 1024L));
            string uninstaller = Path.Combine(dir, UninstallExe);
            using (RegistryKey key = Registry.CurrentUser.CreateSubKey(UninstallKey))
            {
                key.SetValue("DisplayName", Product);
                key.SetValue("DisplayVersion", Version);
                key.SetValue("Publisher", Product);
                string iconPath = Path.Combine(dir, IconFile);
                key.SetValue("DisplayIcon", (File.Exists(iconPath) ? iconPath : Path.Combine(dir, MainExe)) + ",0");
                key.SetValue("InstallLocation", dir);
                key.SetValue("UninstallString", "\"" + uninstaller + "\"");
                key.SetValue("QuietUninstallString", "\"" + uninstaller + "\" --silent");
                key.SetValue("NoModify", 1, RegistryValueKind.DWord);
                key.SetValue("NoRepair", 1, RegistryValueKind.DWord);
                key.SetValue("EstimatedSize", sizeKb, RegistryValueKind.DWord);
            }
            using (RegistryKey key = Registry.CurrentUser.CreateSubKey(AppKey))
            {
                key.SetValue("InstallDir", dir);
                key.SetValue("Version", Version);
            }
        }

        public static void DeleteRegistry()
        {
            try { Registry.CurrentUser.DeleteSubKeyTree(UninstallKey, false); }
            catch (Exception e) { Log("registry delete failed: " + e.Message); }
            try { Registry.CurrentUser.DeleteSubKeyTree(AppKey, false); }
            catch (Exception e) { Log("registry delete failed: " + e.Message); }
        }

        public static string RegistryInstallDir()
        {
            try
            {
                using (RegistryKey key = Registry.CurrentUser.OpenSubKey(AppKey))
                {
                    if (key != null)
                    {
                        string dir = key.GetValue("InstallDir") as string;
                        if (!string.IsNullOrEmpty(dir)) return NormalizeDir(dir);
                    }
                }
            }
            catch { }
            return null;
        }

        // ------------------------------------------------------------------
        // Uninstall helpers
        // ------------------------------------------------------------------

        public static void DeleteAppFiles(string dir, string keepExe)
        {
            string keep = keepExe == null ? null : Path.GetFullPath(keepExe);
            if (!Directory.Exists(dir)) return;
            foreach (string file in Directory.GetFiles(dir, "*", SearchOption.AllDirectories))
            {
                try
                {
                    if (keep != null && string.Equals(Path.GetFullPath(file), keep, StringComparison.OrdinalIgnoreCase))
                        continue;
                    File.SetAttributes(file, FileAttributes.Normal);
                    File.Delete(file);
                }
                catch (Exception e) { Log("file delete failed: " + file + ": " + e.Message); }
            }
            // Remove empty directories (deepest first).
            string[] dirs = Directory.GetDirectories(dir, "*", SearchOption.AllDirectories);
            Array.Sort(dirs, delegate(string a, string b) { return b.Length.CompareTo(a.Length); });
            foreach (string sub in dirs)
            {
                try { Directory.Delete(sub, false); }
                catch { }
            }
            try { Directory.Delete(dir, false); }
            catch { }
        }

        public static void DeleteTree(string path)
        {
            try
            {
                if (Directory.Exists(path))
                {
                    foreach (string file in Directory.GetFiles(path, "*", SearchOption.AllDirectories))
                    {
                        try { File.SetAttributes(file, FileAttributes.Normal); }
                        catch { }
                    }
                    Directory.Delete(path, true);
                }
            }
            catch (Exception e)
            {
                Log("delete tree failed: " + path + ": " + e.Message);
            }
        }

        /// <summary>Removes the install folder after this uninstaller exits.</summary>
        public static void ScheduleSelfDelete(string dir, string selfExe)
        {
            try
            {
                ProcessStartInfo psi = new ProcessStartInfo(
                    "cmd.exe",
                    "/c ping -n 3 127.0.0.1 >nul & del /f /q \"" + selfExe + "\" & rmdir /s /q \"" + dir + "\"");
                psi.CreateNoWindow = true;
                psi.UseShellExecute = false;
                psi.WindowStyle = ProcessWindowStyle.Hidden;
                psi.WorkingDirectory = Path.GetTempPath();
                Process.Start(psi);
            }
            catch (Exception e)
            {
                Log("self delete failed: " + e.Message);
            }
        }

        public static void StartApp(string dir)
        {
            string exe = Path.Combine(dir, MainExe);
            if (!File.Exists(exe)) return;
            ProcessStartInfo psi = new ProcessStartInfo(exe);
            psi.WorkingDirectory = dir;
            psi.UseShellExecute = true;
            Process.Start(psi);
        }
    }

    // ======================================================================
    //  Shared window chrome
    // ======================================================================

    internal sealed class SlimProgress : Control
    {
        private int _value;
        public Color TrackColor = Color.FromArgb(224, 232, 236);
        public Color FillColor = Color.FromArgb(72, 186, 168);

        public int Value
        {
            get { return _value; }
            set
            {
                int v = Math.Max(0, Math.Min(100, value));
                if (v != _value)
                {
                    _value = v;
                    Invalidate();
                }
            }
        }

        public SlimProgress()
        {
            SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint
                | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw
                | ControlStyles.SupportsTransparentBackColor, true);
            BackColor = Color.Transparent;
            TabStop = false;
        }

        protected override void OnPaint(PaintEventArgs e)
        {
            Graphics g = e.Graphics;
            g.SmoothingMode = System.Drawing.Drawing2D.SmoothingMode.AntiAlias;
            int w = Width;
            int h = Height;
            if (w <= 1 || h <= 1) return;
            using (GraphicsPath track = Ui.RoundRect(new Rectangle(0, 0, w - 1, h - 1), h / 2))
            using (SolidBrush tb = new SolidBrush(TrackColor))
            {
                g.FillPath(tb, track);
            }
            if (_value > 0)
            {
                int fw = (int)Math.Round((w - 1) * (_value / 100.0));
                fw = Math.Max(fw, h);
                fw = Math.Min(fw, w - 1);
                using (GraphicsPath fill = Ui.RoundRect(new Rectangle(0, 0, fw, h - 1), h / 2))
                using (SolidBrush fb = new SolidBrush(FillColor))
                {
                    g.FillPath(fb, fill);
                }
            }
        }
    }

    internal static class Ui
    {
        public static readonly Color HeaderBack = Color.FromArgb(9, 21, 33);
        public static readonly Color HeaderLine = Color.FromArgb(35, 66, 78);
        public static readonly Color HeaderSub = Color.FromArgb(173, 201, 209);
        public static readonly Color Accent = Color.FromArgb(110, 231, 205);
        public static readonly Color AccentDeep = Color.FromArgb(64, 178, 162);
        public static readonly Color Ink = Color.FromArgb(27, 36, 43);
        public static readonly Color Body = Color.FromArgb(68, 82, 92);
        public static readonly Color Muted = Color.FromArgb(110, 124, 134);
        public static readonly Color FooterBack = Color.FromArgb(245, 247, 249);
        public static readonly Color CardBack = Color.FromArgb(243, 246, 248);
        public static readonly Color CardBorder = Color.FromArgb(220, 228, 233);

        public static GraphicsPath RoundRect(Rectangle r, int radius)
        {
            GraphicsPath path = new GraphicsPath();
            if (r.Width <= 0 || r.Height <= 0) return path;
            int d = Math.Max(1, Math.Min(radius * 2, Math.Min(r.Width, r.Height)));
            if (d <= 2)
            {
                path.AddRectangle(r);
                return path;
            }
            path.AddArc(r.X, r.Y, d, d, 180, 90);
            path.AddArc(r.Right - d, r.Y, d, d, 270, 90);
            path.AddArc(r.Right - d, r.Bottom - d, d, d, 0, 90);
            path.AddArc(r.X, r.Bottom - d, d, d, 90, 90);
            path.CloseFigure();
            return path;
        }

        public static float Dpi(Control c)
        {
            try
            {
                using (Graphics g = c.CreateGraphics())
                {
                    float d = g.DpiX / 96f;
                    if (d < 1f) d = 1f;
                    return d;
                }
            }
            catch
            {
                return 1f;
            }
        }

        public static int Px(float v, float s)
        {
            return (int)Math.Round(v * s);
        }

        public static int TextHeight(string text, Font font, int width)
        {
            int total = 0;
            string[] lines = text.Replace("\r\n", "\n").Split('\n');
            foreach (string line in lines)
            {
                Size sz = TextRenderer.MeasureText(
                    line.Length == 0 ? " " : line,
                    font,
                    new Size(Math.Max(20, width), 4000),
                    TextFormatFlags.WordBreak | TextFormatFlags.TextBoxControl | TextFormatFlags.NoPadding);
                total += sz.Height;
            }
            return total + 4;
        }

        public static Label MakeLabel(string text, Font font, Color color, Rectangle bounds)
        {
            Label l = new Label();
            l.Text = text;
            l.Font = font;
            l.ForeColor = color;
            l.BackColor = Color.Transparent;
            l.AutoSize = false;
            l.UseMnemonic = false;
            l.Bounds = bounds;
            return l;
        }

        private sealed class HeaderPanel : Panel
        {
            public HeaderPanel()
            {
                DoubleBuffered = true;
                SetStyle(ControlStyles.OptimizedDoubleBuffer | ControlStyles.AllPaintingInWmPaint |
                         ControlStyles.UserPaint | ControlStyles.ResizeRedraw, true);
            }
        }

        private static Image LoadArtwork(string name)
        {
            try
            {
                using (Stream stream = Assembly.GetExecutingAssembly().GetManifestResourceStream(name))
                {
                    if (stream == null) return null;
                    using (Image loaded = Image.FromStream(stream))
                    {
                        return new Bitmap(loaded);
                    }
                }
            }
            catch
            {
                return null;
            }
        }

        private static void DrawCover(Graphics g, Image image, Rectangle area)
        {
            float scale = Math.Max((float)area.Width / image.Width, (float)area.Height / image.Height);
            float sw = area.Width / scale;
            float sh = area.Height / scale;
            float sx = (image.Width - sw) / 2f;
            float sy = (image.Height - sh) / 2f;
            g.DrawImage(image, area, sx, sy, sw, sh, GraphicsUnit.Pixel);
        }

        public static Panel BuildHeader(string subtitle, float s, out int height)
        {
            int hh = Px(132, s);
            height = hh;
            Panel header = new HeaderPanel();
            header.Dock = DockStyle.Top;
            header.Height = hh;
            header.BackColor = HeaderBack;

            Image sky = LoadArtwork("setup-sky.png");
            Image app = LoadArtwork("DR1XXCode.png");
            header.Paint += delegate(object sender, PaintEventArgs e)
            {
                Graphics g = e.Graphics;
                Rectangle area = new Rectangle(0, 0, header.ClientSize.Width, header.ClientSize.Height);
                g.SmoothingMode = SmoothingMode.AntiAlias;
                g.InterpolationMode = InterpolationMode.HighQualityBicubic;
                g.PixelOffsetMode = PixelOffsetMode.HighQuality;
                if (sky != null)
                {
                    DrawCover(g, sky, area);
                }
                int scrimW = Math.Max(2, (int)(header.ClientSize.Width * 0.64f));
                using (LinearGradientBrush scrim = new LinearGradientBrush(
                    new Point(0, 0), new Point(scrimW, 0),
                    Color.FromArgb(238, 9, 21, 33), Color.FromArgb(0, 9, 21, 33)))
                {
                    g.FillRectangle(scrim, new Rectangle(0, 0, scrimW, header.ClientSize.Height));
                }
                using (Pen pen = new Pen(HeaderLine))
                {
                    g.DrawLine(pen, 0, header.ClientSize.Height - 1, header.ClientSize.Width, header.ClientSize.Height - 1);
                }

                int left = Px(26, s);
                int iconSize = Px(60, s);
                int iconY = (header.ClientSize.Height - iconSize) / 2;
                if (app != null)
                {
                    g.DrawImage(app, new Rectangle(left, iconY, iconSize, iconSize));
                }
                int tx = left + iconSize + Px(17, s);
                int tw = Math.Max(Px(60, s), header.ClientSize.Width - tx - Px(22, s));
                Rectangle titleRect = new Rectangle(tx, Px(31, s), tw, Px(42, s));
                Rectangle subRect = new Rectangle(tx + Px(1, s), Px(72, s), tw, Px(26, s));
                TextFormatFlags flags = TextFormatFlags.Left | TextFormatFlags.VerticalCenter |
                    TextFormatFlags.EndEllipsis | TextFormatFlags.NoPadding | TextFormatFlags.NoPrefix;
                using (Font titleFont = new Font("Segoe UI", 21f, FontStyle.Bold))
                using (Font subFont = new Font("Segoe UI", 10f))
                {
                    TextRenderer.DrawText(g, Core.Product, titleFont, titleRect, Color.FromArgb(244, 248, 249), flags);
                    TextRenderer.DrawText(g, subtitle, subFont, subRect, HeaderSub, flags);
                }
            };
            return header;
        }

        public static Panel BuildFooter(out Button primary, out Button secondary, string primaryText, string secondaryText, float s)
        {
            int fh = Px(66, s);
            Panel footer = new Panel();
            footer.Dock = DockStyle.Bottom;
            footer.Height = fh;
            footer.BackColor = FooterBack;
            footer.Paint += delegate(object sender, PaintEventArgs e)
            {
                using (Pen pen = new Pen(Color.FromArgb(220, 226, 231)))
                {
                    e.Graphics.DrawLine(pen, 0, 0, footer.Width, 0);
                }
            };

            int bh = Px(36, s);
            int by = (fh - bh) / 2;
            Button sec = new Button();
            sec.Text = secondaryText;
            sec.Font = new Font("Segoe UI", 9.5f);
            sec.FlatStyle = FlatStyle.System;
            sec.Size = new Size(Px(112, s), bh);
            sec.Anchor = AnchorStyles.Top | AnchorStyles.Right;
            footer.Controls.Add(sec);

            Button pri = new Button();
            pri.Text = primaryText;
            pri.Font = new Font("Segoe UI", 9.5f, FontStyle.Bold);
            pri.FlatStyle = FlatStyle.System;
            pri.Size = new Size(Px(170, s), bh);
            pri.Anchor = AnchorStyles.Top | AnchorStyles.Right;
            footer.Controls.Add(pri);

            int pad = Px(24, s);
            int gap = Px(10, s);
            EventHandler layout = delegate(object sender, EventArgs e)
            {
                sec.Location = new Point(footer.ClientSize.Width - pad - sec.Width, by);
                pri.Location = new Point(sec.Left - gap - pri.Width, by);
            };
            footer.Resize += layout;
            layout(footer, EventArgs.Empty);

            primary = pri;
            secondary = sec;
            return footer;
        }

        public static Icon LoadAppIcon()
        {
            try { return Icon.ExtractAssociatedIcon(Application.ExecutablePath); }
            catch { return null; }
        }
    }

    // ======================================================================
    //  Installer UI
    // ======================================================================

    internal sealed class SetupForm : Form
    {
        private readonly string _dir;
        private readonly bool _noLaunch;
        private readonly bool _skipRust;
        private Panel _body;
        private Label _lblPath;
        private Label _lblStatus;
        private SlimProgress _bar;
        private CheckBox _chkLaunch;
        private Button _btnMain;
        private Button _btnClose;
        private int _state; // 0 = ready, 1 = working, 2 = done, 3 = failed
        private int _percent;

        public SetupForm(string dir, bool noLaunch, bool skipRust)
        {
            _dir = dir;
            _noLaunch = noLaunch;
            _skipRust = skipRust;
            float s = Ui.Dpi(this);
            AutoScaleMode = AutoScaleMode.None;
            Text = "Установка " + Core.Product;
            Font = new Font("Segoe UI", 9.75f);
            FormBorderStyle = FormBorderStyle.FixedSingle;
            MaximizeBox = false;
            MinimizeBox = false;
            StartPosition = FormStartPosition.CenterScreen;
            BackColor = Color.White;
            try { Icon = Ui.LoadAppIcon(); }
            catch { }

            int W = Ui.Px(600, s);
            int pad = Ui.Px(28, s);
            int innerW = W - pad * 2;

            int headerH;
            Panel header = Ui.BuildHeader("Установка для Windows  ·  " + Core.Version, s, out headerH);
            Controls.Add(header);

            Button pri;
            Button sec;
            Panel footer = Ui.BuildFooter(out pri, out sec, "Установить", "Отмена", s);
            Controls.Add(footer);
            _btnMain = pri;
            _btnClose = sec;
            AcceptButton = _btnMain;
            CancelButton = _btnClose;

            Panel body = new Panel();
            body.Dock = DockStyle.Fill;
            body.BackColor = Color.White;
            Controls.Add(body);
            body.BringToFront();

            int y = Ui.Px(22, s);
            Font fLead = new Font("Segoe UI", 11.5f, FontStyle.Bold);
            Label lead = Ui.MakeLabel(
                Core.Product + " — лёгкий нативный клиент для OpenCode.",
                fLead, Ui.Ink, new Rectangle(pad, y, innerW, Ui.Px(28, s)));
            body.Controls.Add(lead);
            y += Ui.Px(32, s);

            Font fBody = new Font("Segoe UI", 9.75f);
            string noteText = "Установка выполняется для текущего пользователя и не требует прав администратора. Будут добавлены ярлыки в меню «Пуск» и на рабочем столе; если Rust ещё не установлен, установщик поставит его через rustup.";
            int noteH = Ui.TextHeight(noteText, fBody, innerW);
            Label note = Ui.MakeLabel(noteText, fBody, Ui.Body, new Rectangle(pad, y, innerW, noteH));
            body.Controls.Add(note);
            y += noteH + Ui.Px(14, s);

            // Rounded info card with the install folder.
            int cardH = Ui.Px(64, s);
            Panel card = new Panel();
            card.Location = new Point(pad, y);
            card.Size = new Size(innerW, cardH);
            card.BackColor = Color.White;
            card.Paint += delegate(object sender, PaintEventArgs e)
            {
                e.Graphics.SmoothingMode = System.Drawing.Drawing2D.SmoothingMode.AntiAlias;
                Rectangle r = new Rectangle(0, 0, card.Width - 1, card.Height - 1);
                using (GraphicsPath gp = Ui.RoundRect(r, Ui.Px(10, s)))
                using (SolidBrush sb = new SolidBrush(Ui.CardBack))
                using (Pen pen = new Pen(Ui.CardBorder))
                {
                    e.Graphics.FillPath(sb, gp);
                    e.Graphics.DrawPath(pen, gp);
                }
            };
            Label cap = Ui.MakeLabel(
                "ПАПКА УСТАНОВКИ",
                new Font("Segoe UI", 7.8f, FontStyle.Bold),
                Ui.Muted,
                new Rectangle(Ui.Px(14, s), Ui.Px(9, s), innerW - Ui.Px(28, s), Ui.Px(15, s)));
            card.Controls.Add(cap);
            _lblPath = Ui.MakeLabel(
                _dir, fBody, Ui.Ink,
                new Rectangle(Ui.Px(14, s), Ui.Px(28, s), innerW - Ui.Px(28, s), Ui.Px(24, s)));
            _lblPath.AutoEllipsis = true;
            card.Controls.Add(_lblPath);
            body.Controls.Add(card);
            y += cardH + Ui.Px(18, s);

            _bar = new SlimProgress();
            _bar.Location = new Point(pad, y);
            _bar.Size = new Size(innerW, Ui.Px(10, s));
            _bar.Value = 0;
            body.Controls.Add(_bar);
            y += Ui.Px(22, s);

            // Reserve two lines for the status text so the layout never jumps.
            int lineH = Ui.TextHeight("Ag", fBody, innerW);
            _lblStatus = Ui.MakeLabel(
                "Нажмите «Установить», чтобы начать.",
                fBody, Ui.Body, new Rectangle(pad, y, innerW, lineH * 2));
            body.Controls.Add(_lblStatus);
            y += lineH * 2 + Ui.Px(8, s);

            _chkLaunch = new CheckBox();
            _chkLaunch.Text = "Запустить " + Core.Product + " после установки";
            _chkLaunch.Font = fBody;
            _chkLaunch.AutoSize = true;
            _chkLaunch.Location = new Point(pad, y);
            _chkLaunch.Visible = false;
            body.Controls.Add(_chkLaunch);
            y += Ui.Px(26, s) + Ui.Px(20, s);

            ClientSize = new Size(W, headerH + footer.Height + y);

            _btnMain.Click += OnMainClick;
            _btnClose.Click += delegate(object sender, EventArgs e) { Close(); };
        }

        private void SetStatus(string text, int percent)
        {
            _lblStatus.Text = text;
            if (percent >= 0)
            {
                _percent = Math.Min(100, Math.Max(0, percent));
                _bar.Value = _percent;
            }
            Refresh();
            Application.DoEvents();
        }

        private void OnMainClick(object sender, EventArgs e)
        {
            if (_state == 0 || _state == 3)
            {
                StartInstall();
            }
            else if (_state == 2)
            {
                bool launch = _chkLaunch.Checked && !_noLaunch;
                Close();
                if (launch)
                {
                    try { Core.StartApp(_dir); }
                    catch (Exception ex) { Core.Log("launch failed: " + ex.Message); }
                }
            }
        }

        private void StartInstall()
        {
            _state = 1;
            _btnMain.Enabled = false;
            _btnClose.Enabled = false;
            _chkLaunch.Visible = false;
            string temp = null;
            try
            {
                Core.Log("install start: dir=" + _dir + " version=" + Core.Version);
                SetStatus("Подготовка…", 3);
                if (Core.IsRunningFrom(_dir))
                {
                    DialogResult r = MessageBox.Show(
                        this,
                        Core.Product + " сейчас запущен.\r\nЗакрыть его и продолжить установку?",
                        Core.Product,
                        MessageBoxButtons.YesNo,
                        MessageBoxIcon.Question);
                    if (r != DialogResult.Yes)
                    {
                        Core.Log("install cancelled by user (app running)");
                        _state = 0;
                        _btnMain.Enabled = true;
                        _btnClose.Enabled = true;
                        SetStatus("Установка отменена.", 0);
                        return;
                    }
                    SetStatus("Закрываю запущенный " + Core.Product + "…", 6);
                    Core.CloseRunning(_dir, true, delegate(string msg) { SetStatus(msg, -1); });
                }

                SetStatus("Распаковка файлов…", 10);
                temp = Core.ExtractPayload();

                SetStatus("Проверка целостности…", 14);
                Core.VerifyManifest(temp);

                long totalBytes = 0;
                SetStatus("Копирование файлов…", 18);
                totalBytes = Core.CopyPayload(temp, _dir, delegate(int done, int total, string name)
                {
                    int pct = 18 + (int)(60.0 * done / Math.Max(1, total));
                    SetStatus("Копирование: " + name, pct);
                });

                bool rustOk = false;
                if (_skipRust)
                {
                    Core.Log("rust: skipped by --skip-rust");
                }
                else
                {
                    SetStatus("Проверка Rust…", 82);
                    rustOk = Core.EnsureRust(delegate(string msg) { SetStatus(msg, -1); });
                }

                SetStatus("Создание ярлыков…", 93);
                Core.CreateShortcuts(_dir);

                SetStatus("Регистрация в Windows…", 97);
                Core.RegisterInstall(_dir, totalBytes);

                try { Directory.Delete(temp, true); }
                catch { }
                temp = null;

                Core.Log("install ok: " + _dir + " bytes=" + totalBytes + " rust=" + (rustOk ? "ok" : "skipped"));
                if (rustOk)
                    SetStatus("Готово! " + Core.Product + " установлен.", 100);
                else
                    SetStatus("Готово! " + Core.Product + " установлен. Rust не установлен — подробности в журнале установки.", 100);
                _state = 2;
                _lblPath.Text = "Установлен в: " + _dir;
                if (!_noLaunch)
                {
                    _chkLaunch.Visible = true;
                    _chkLaunch.Checked = true;
                }
                _btnMain.Text = "Готово";
                _btnMain.Enabled = true;
                _btnClose.Enabled = true;
                _btnClose.Text = "Закрыть";
            }
            catch (Exception ex)
            {
                Core.Log("install failed: " + ex);
                if (temp != null) { try { Directory.Delete(temp, true); } catch { } }
                _state = 3;
                _btnMain.Enabled = true;
                _btnMain.Text = "Повторить";
                _btnClose.Enabled = true;
                SetStatus("Ошибка: " + ex.Message, -1);
                MessageBox.Show(
                    this,
                    "Не удалось установить " + Core.Product + ":\r\n\r\n" + ex.Message,
                    Core.Product,
                    MessageBoxButtons.OK,
                    MessageBoxIcon.Error);
            }
        }
    }

    // ======================================================================
    //  Uninstaller UI
    // ======================================================================

    internal sealed class UninstallForm : Form
    {
        private readonly string _dir;
        private readonly bool _autoPurge;
        private readonly bool _keepData;
        private Label _lblStatus;
        private SlimProgress _bar;
        private CheckBox _chkData;
        private Button _btnMain;
        private Button _btnClose;
        private bool _done;
        private bool _working;

        public UninstallForm(string dir, bool autoPurge, bool keepData)
        {
            _dir = dir;
            _autoPurge = autoPurge;
            _keepData = keepData;
            float s = Ui.Dpi(this);
            AutoScaleMode = AutoScaleMode.None;
            Text = "Удаление " + Core.Product;
            Font = new Font("Segoe UI", 9.75f);
            FormBorderStyle = FormBorderStyle.FixedSingle;
            MaximizeBox = false;
            MinimizeBox = false;
            StartPosition = FormStartPosition.CenterScreen;
            BackColor = Color.White;
            try { Icon = Ui.LoadAppIcon(); }
            catch { }

            int W = Ui.Px(600, s);
            int pad = Ui.Px(28, s);
            int innerW = W - pad * 2;

            int headerH;
            Panel header = Ui.BuildHeader("Удаление программы  ·  версия " + Core.Version, s, out headerH);
            Controls.Add(header);

            Button pri;
            Button sec;
            Panel footer = Ui.BuildFooter(out pri, out sec, "Удалить", "Отмена", s);
            Controls.Add(footer);
            _btnMain = pri;
            _btnClose = sec;
            AcceptButton = _btnMain;
            CancelButton = _btnClose;

            Panel body = new Panel();
            body.Dock = DockStyle.Fill;
            body.BackColor = Color.White;
            Controls.Add(body);
            body.BringToFront();

            int y = Ui.Px(22, s);
            Font fLead = new Font("Segoe UI", 11.5f, FontStyle.Bold);
            Label lead = Ui.MakeLabel(
                "Удалить " + Core.Product + " с этого компьютера?",
                fLead, Ui.Ink, new Rectangle(pad, y, innerW, Ui.Px(28, s)));
            body.Controls.Add(lead);
            y += Ui.Px(32, s);

            Font fBody = new Font("Segoe UI", 9.75f);
            string noteText = "Будут удалены файлы программы, ярлыки и записи в реестре.\r\nПапка установки: " + _dir;
            int noteH = Ui.TextHeight(noteText, fBody, innerW);
            Label note = Ui.MakeLabel(noteText, fBody, Ui.Body, new Rectangle(pad, y, innerW, noteH));
            body.Controls.Add(note);
            y += noteH + Ui.Px(14, s);

            _chkData = new CheckBox();
            _chkData.Text = "Также удалить настройки и данные (" + Core.Product + " в %APPDATA%)";
            _chkData.Font = fBody;
            _chkData.AutoSize = true;
            _chkData.Checked = autoPurge && !keepData;
            _chkData.Enabled = !keepData;
            _chkData.Location = new Point(pad, y);
            body.Controls.Add(_chkData);
            y += Ui.Px(30, s);

            _bar = new SlimProgress();
            _bar.Location = new Point(pad, y);
            _bar.Size = new Size(innerW, Ui.Px(10, s));
            _bar.Value = 0;
            body.Controls.Add(_bar);
            y += Ui.Px(24, s);

            int lineH = Ui.TextHeight("Ag", fBody, innerW);
            _lblStatus = Ui.MakeLabel(
                "Нажмите «Удалить», чтобы продолжить.",
                fBody, Ui.Body, new Rectangle(pad, y, innerW, lineH * 2));
            body.Controls.Add(_lblStatus);
            y += lineH * 2 + Ui.Px(22, s);

            ClientSize = new Size(W, headerH + footer.Height + y);

            _btnMain.Click += OnMainClick;
            _btnClose.Click += delegate(object sender, EventArgs e) { Close(); };
        }

        private void SetStatus(string text, int percent)
        {
            _lblStatus.Text = text;
            if (percent >= 0) _bar.Value = Math.Min(100, Math.Max(0, percent));
            Refresh();
            Application.DoEvents();
        }

        private void OnMainClick(object sender, EventArgs e)
        {
            if (_done)
            {
                Close();
                return;
            }
            if (_working) return;
            StartUninstall();
        }

        private void StartUninstall()
        {
            _working = true;
            _btnMain.Enabled = false;
            _btnClose.Enabled = false;
            try
            {
                Core.Log("uninstall start: dir=" + _dir + " purge=" + _chkData.Checked);
                if (Core.IsRunningFrom(_dir))
                {
                    DialogResult r = MessageBox.Show(
                        this,
                        Core.Product + " сейчас запущен.\r\nЗакрыть его и продолжить удаление?",
                        Core.Product,
                        MessageBoxButtons.YesNo,
                        MessageBoxIcon.Question);
                    if (r != DialogResult.Yes)
                    {
                        Core.Log("uninstall cancelled by user (app running)");
                        _working = false;
                        _btnMain.Enabled = true;
                        _btnClose.Enabled = true;
                        return;
                    }
                    SetStatus("Закрываю запущенный " + Core.Product + "…", 10);
                    Core.CloseRunning(_dir, true, delegate(string msg) { SetStatus(msg, -1); });
                }

                SetStatus("Удаление ярлыков…", 28);
                Core.DeleteShortcuts();

                SetStatus("Удаление записей в реестре…", 42);
                Core.DeleteRegistry();

                if (_chkData.Checked && !_keepData)
                {
                    SetStatus("Удаление настроек и данных…", 56);
                    string roaming = Path.Combine(
                        Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), Core.Product);
                    string local = Path.Combine(
                        Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), Core.Product);
                    Core.DeleteTree(roaming);
                    Core.DeleteTree(local);
                }

                SetStatus("Удаление файлов программы…", 72);
                string self = Application.ExecutablePath;
                Core.DeleteAppFiles(_dir, self);
                Core.ScheduleSelfDelete(_dir, self);

                _done = true;
                _working = false;
                Core.Log("uninstall ok");
                SetStatus("Готово. " + Core.Product + " удалён.", 100);
                _chkData.Enabled = false;
                _btnMain.Text = "Закрыть";
                _btnMain.Enabled = true;
                _btnClose.Enabled = true;
                _btnClose.Visible = false;
            }
            catch (Exception ex)
            {
                Core.Log("uninstall failed: " + ex);
                _working = false;
                _btnMain.Enabled = true;
                _btnMain.Text = "Повторить";
                _btnClose.Enabled = true;
                SetStatus("Ошибка: " + ex.Message, -1);
                MessageBox.Show(
                    this,
                    "Не удалось полностью удалить " + Core.Product + ":\r\n\r\n" + ex.Message,
                    Core.Product,
                    MessageBoxButtons.OK,
                    MessageBoxIcon.Error);
            }
        }
    }

    // ======================================================================
    //  Entry point
    // ======================================================================

    internal static class Program
    {
        [STAThread]
        private static int Main(string[] args)
        {
            bool silent = false;
            bool noLaunch = false;
            bool keepData = false;
            bool skipRust = false;
            string dirOverride = null;
            for (int i = 0; i < args.Length; i++)
            {
                string a = args[i].ToLowerInvariant();
                if (a == "--silent" || a == "/s" || a == "/silent") silent = true;
                else if (a == "--no-launch") noLaunch = true;
                else if (a == "--keep-data") keepData = true;
                else if (a == "--skip-rust") skipRust = true;
                else if (a == "--dir" && i + 1 < args.Length) dirOverride = args[++i];
                else if (a == "--help" || a == "-h" || a == "/?")
                {
                    MessageBox.Show(
                        Core.Product + " " + Core.Version + "\r\n\r\n" +
                        (IsUninstaller ? "Удаление DR1XXCode.\r\n\r\n" : "Установка DR1XXCode для текущего пользователя.\r\n\r\n") +
                        "Параметры командной строки:\r\n" +
                        "  --silent        без интерфейса (код возврата 0 = успех)\r\n" +
                        (IsUninstaller
                            ? "  --keep-data     сохранить настройки и данные\r\n"
                            : "  --no-launch     не запускать DR1XXCode после установки\r\n" +
                              "  --skip-rust     не устанавливать Rust, даже если его нет\r\n") +
                        "  --dir <папка>   другая папка установки",
                        Core.Product,
                        MessageBoxButtons.OK,
                        MessageBoxIcon.Information);
                    return 0;
                }
            }
            string dir = dirOverride != null ? Core.NormalizeDir(dirOverride) : Core.DefaultInstallDir();
#if UNINSTALLER
            return UninstallerMode.Run(dir, silent, keepData);
#else
            return InstallerMode.Run(dir, silent, noLaunch, skipRust);
#endif
        }

#if UNINSTALLER
        private const bool IsUninstaller = true;
#else
        private const bool IsUninstaller = false;
#endif
    }

#if !UNINSTALLER
    internal static class InstallerMode
    {
        public static int Run(string dir, bool silent, bool noLaunch, bool skipRust)
        {
            if (silent)
            {
                string temp = null;
                try
                {
                    Core.Log("silent install start: " + dir + " skipRust=" + skipRust);
                    Core.CloseRunning(dir, true, null);
                    temp = Core.ExtractPayload();
                    Core.VerifyManifest(temp);
                    long total = Core.CopyPayload(temp, dir, null);
                    bool rustOk;
                    if (skipRust)
                    {
                        Core.Log("rust: skipped by --skip-rust");
                        rustOk = false;
                    }
                    else
                    {
                        rustOk = Core.EnsureRust(null);
                    }
                    Core.CreateShortcuts(dir);
                    Core.RegisterInstall(dir, total);
                    try { Directory.Delete(temp, true); } catch { }
                    Core.Log("silent install ok (rust=" + (rustOk ? "ok" : "skipped") + ")");
                    return 0;
                }
                catch (Exception ex)
                {
                    Core.Log("silent install failed: " + ex);
                    if (temp != null) { try { Directory.Delete(temp, true); } catch { } }
                    return 1;
                }
            }
            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);
            using (SetupForm form = new SetupForm(dir, noLaunch, skipRust))
            {
                Application.Run(form);
            }
            return 0;
        }
    }
#else
    internal static class UninstallerMode
    {
        public static int Run(string dir, bool silent, bool keepData)
        {
            if (silent)
            {
                try
                {
                    Core.Log("silent uninstall start: " + dir + " keepData=" + keepData);
                    Core.CloseRunning(dir, true, null);
                    Core.DeleteShortcuts();
                    Core.DeleteRegistry();
                    if (!keepData)
                    {
                        Core.DeleteTree(Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), Core.Product));
                        Core.DeleteTree(Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), Core.Product));
                    }
                    string self = Application.ExecutablePath;
                    Core.DeleteAppFiles(dir, self);
                    Core.ScheduleSelfDelete(dir, self);
                    Core.Log("silent uninstall ok");
                    return 0;
                }
                catch (Exception ex)
                {
                    Core.Log("silent uninstall failed: " + ex);
                    return 1;
                }
            }
            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);
            using (UninstallForm form = new UninstallForm(dir, false, keepData))
            {
                Application.Run(form);
            }
            return 0;
        }
    }
#endif
}
