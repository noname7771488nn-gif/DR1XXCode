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
using System.IO;
using System.IO.Compression;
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
[assembly: AssemblyVersion("1.0.0.0")]
[assembly: AssemblyFileVersion("1.0.0.0")]
[assembly: AssemblyInformationalVersion("1.0.0")]

namespace DR1XXCodeSetup
{
    internal static class Core
    {
        public const string Product = "DR1XXCode";
        public const string Version = "1.0.0";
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

        public static void CreateShortcuts(string dir)
        {
            string target = Path.Combine(dir, MainExe);
            string iconPath = Path.Combine(dir, IconFile);
            string icon = (File.Exists(iconPath) ? iconPath : target) + ",0";
            CreateShortcut(StartMenuShortcut(), target, "", dir, icon, Product);
            CreateShortcut(DesktopShortcut(), target, "", dir, icon, Product);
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
                key.SetValue("DisplayIcon", Path.Combine(dir, MainExe) + ",0");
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

    internal static class Ui
    {
        public static readonly Color HeaderBack = Color.FromArgb(28, 38, 46);
        public static readonly Color HeaderSub = Color.FromArgb(158, 182, 194);
        public static readonly Color Accent = Color.FromArgb(96, 152, 172);
        public static readonly Color Muted = Color.FromArgb(104, 112, 120);
        public static readonly Color FooterBack = Color.FromArgb(244, 246, 248);

        public static Panel BuildHeader(string subtitle, Icon icon)
        {
            Panel header = new Panel();
            header.Dock = DockStyle.Top;
            header.Height = 86;
            header.BackColor = HeaderBack;
            header.Paint += delegate(object sender, PaintEventArgs e)
            {
                using (Pen pen = new Pen(Color.FromArgb(52, 70, 82)))
                {
                    e.Graphics.DrawLine(pen, 0, header.Height - 1, header.Width, header.Height - 1);
                }
                using (SolidBrush accent = new SolidBrush(Color.FromArgb(122, 184, 200)))
                {
                    e.Graphics.FillRectangle(accent, 24, 30, 4, 40);
                }
            };

            Label title = new Label();
            title.Text = Core.Product;
            title.Font = new Font("Segoe UI", 19f, FontStyle.Bold);
            title.ForeColor = Color.FromArgb(240, 244, 246);
            title.BackColor = Color.Transparent;
            title.AutoSize = true;
            title.Location = new Point(40, 20);
            header.Controls.Add(title);

            Label sub = new Label();
            sub.Text = subtitle;
            sub.Font = new Font("Segoe UI", 9.5f, FontStyle.Regular);
            sub.ForeColor = HeaderSub;
            sub.BackColor = Color.Transparent;
            sub.AutoSize = true;
            sub.Location = new Point(43, 56);
            header.Controls.Add(sub);

            if (icon != null)
            {
                PictureBox pic = new PictureBox();
                pic.Image = icon.ToBitmap();
                pic.SizeMode = PictureBoxSizeMode.Zoom;
                pic.Size = new Size(44, 44);
                pic.BackColor = Color.Transparent;
                pic.Anchor = AnchorStyles.Top | AnchorStyles.Right;
                pic.Location = new Point(header.Width - 64, 21);
                header.Controls.Add(pic);
                header.Resize += delegate(object sender, EventArgs e)
                {
                    pic.Left = header.Width - 64;
                };
            }
            return header;
        }

        public static Panel BuildFooter(out Button primary, out Button secondary, string primaryText, string secondaryText)
        {
            Panel footer = new Panel();
            footer.Dock = DockStyle.Bottom;
            footer.Height = 58;
            footer.BackColor = FooterBack;
            footer.Paint += delegate(object sender, PaintEventArgs e)
            {
                using (Pen pen = new Pen(Color.FromArgb(222, 226, 230)))
                {
                    e.Graphics.DrawLine(pen, 0, 0, footer.Width, 0);
                }
            };

            Button sec = new Button();
            sec.Text = secondaryText;
            sec.Width = 104;
            sec.Height = 32;
            sec.FlatStyle = FlatStyle.System;
            sec.Anchor = AnchorStyles.Top | AnchorStyles.Right;
            sec.Location = new Point(footer.Width - 24 - sec.Width, 13);
            footer.Controls.Add(sec);

            Button pri = new Button();
            pri.Text = primaryText;
            pri.Width = 164;
            pri.Height = 32;
            pri.FlatStyle = FlatStyle.System;
            pri.Anchor = AnchorStyles.Top | AnchorStyles.Right;
            pri.Location = new Point(sec.Left - 10 - pri.Width, 13);
            footer.Controls.Add(pri);

            footer.Resize += delegate(object sender, EventArgs e)
            {
                sec.Left = footer.Width - 24 - sec.Width;
                pri.Left = sec.Left - 10 - pri.Width;
            };

            Font bold = new Font(pri.Font, FontStyle.Bold);
            pri.Font = bold;

            primary = pri;
            secondary = sec;
            return footer;
        }

        public static ProgressBar BuildProgress(int x, int y, int w)
        {
            ProgressBar bar = new ProgressBar();
            bar.Location = new Point(x, y);
            bar.Size = new Size(w, 14);
            bar.Minimum = 0;
            bar.Maximum = 100;
            bar.Style = ProgressBarStyle.Continuous;
            return bar;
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
        private Panel _body;
        private Label _lblPath;
        private Label _lblStatus;
        private ProgressBar _bar;
        private CheckBox _chkLaunch;
        private Button _btnMain;
        private Button _btnClose;
        private int _state; // 0 = ready, 1 = working, 2 = done, 3 = failed
        private int _percent;

        public SetupForm(string dir, bool noLaunch)
        {
            _dir = dir;
            _noLaunch = noLaunch;
            Text = "Установка " + Core.Product;
            Font = new Font("Segoe UI", 9.75f);
            FormBorderStyle = FormBorderStyle.FixedSingle;
            MaximizeBox = false;
            MinimizeBox = false;
            StartPosition = FormStartPosition.CenterScreen;
            ClientSize = new Size(560, 348);
            BackColor = Color.White;
            AutoScaleMode = AutoScaleMode.Font;
            try { Icon = Ui.LoadAppIcon(); }
            catch { }

            Panel header = Ui.BuildHeader("Установка для Windows  ·  версия " + Core.Version, Ui.LoadAppIcon());
            Controls.Add(header);

            _body = new Panel();
            _body.Dock = DockStyle.Fill;
            _body.BackColor = Color.White;
            Controls.Add(_body);
            _body.BringToFront();

            Label lead = new Label();
            lead.Text = Core.Product + " — лёгкий нативный клиент для OpenCode.";
            lead.Font = new Font("Segoe UI", 10.5f, FontStyle.Bold);
            lead.ForeColor = Color.FromArgb(32, 40, 46);
            lead.AutoSize = true;
            lead.Location = new Point(26, 18);
            _body.Controls.Add(lead);

            Label note = new Label();
            note.Text = "Установка выполняется для текущего пользователя и не требует прав администратора.\r\nБудут добавлены ярлыки в меню «Пуск» и на рабочем столе.";
            note.ForeColor = Ui.Muted;
            note.AutoSize = false;
            note.Location = new Point(26, 48);
            note.Size = new Size(508, 42);
            _body.Controls.Add(note);

            _lblPath = new Label();
            _lblPath.Text = "Папка установки: " + _dir;
            _lblPath.ForeColor = Color.FromArgb(70, 80, 88);
            _lblPath.AutoSize = false;
            _lblPath.AutoEllipsis = true;
            _lblPath.Location = new Point(26, 98);
            _lblPath.Size = new Size(508, 22);
            _body.Controls.Add(_lblPath);

            _bar = Ui.BuildProgress(26, 132, 508);
            _body.Controls.Add(_bar);

            _lblStatus = new Label();
            _lblStatus.Text = "Нажмите «Установить», чтобы начать.";
            _lblStatus.ForeColor = Color.FromArgb(82, 92, 100);
            _lblStatus.AutoSize = false;
            _lblStatus.Location = new Point(26, 154);
            _lblStatus.Size = new Size(508, 40);
            _body.Controls.Add(_lblStatus);

            _chkLaunch = new CheckBox();
            _chkLaunch.Text = "Запустить " + Core.Product + " после установки";
            _chkLaunch.AutoSize = true;
            _chkLaunch.Location = new Point(26, 198);
            _chkLaunch.Visible = false;
            _body.Controls.Add(_chkLaunch);

            Button pri;
            Button sec;
            Panel footer = Ui.BuildFooter(out pri, out sec, "Установить", "Отмена");
            Controls.Add(footer);
            _btnMain = pri;
            _btnClose = sec;
            AcceptButton = _btnMain;
            CancelButton = _btnClose;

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
                    int pct = 18 + (int)(66.0 * done / Math.Max(1, total));
                    SetStatus("Копирование: " + name, pct);
                });

                SetStatus("Создание ярлыков…", 88);
                Core.CreateShortcuts(_dir);

                SetStatus("Регистрация в Windows…", 94);
                Core.RegisterInstall(_dir, totalBytes);

                try { Directory.Delete(temp, true); }
                catch { }
                temp = null;

                Core.Log("install ok: " + _dir + " bytes=" + totalBytes);
                SetStatus("Готово! " + Core.Product + " установлен.", 100);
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
        private ProgressBar _bar;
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
            Text = "Удаление " + Core.Product;
            Font = new Font("Segoe UI", 9.75f);
            FormBorderStyle = FormBorderStyle.FixedSingle;
            MaximizeBox = false;
            MinimizeBox = false;
            StartPosition = FormStartPosition.CenterScreen;
            ClientSize = new Size(560, 322);
            BackColor = Color.White;
            AutoScaleMode = AutoScaleMode.Font;
            try { Icon = Ui.LoadAppIcon(); }
            catch { }

            Panel header = Ui.BuildHeader("Удаление программы  ·  версия " + Core.Version, Ui.LoadAppIcon());
            Controls.Add(header);

            Panel body = new Panel();
            body.Dock = DockStyle.Fill;
            body.BackColor = Color.White;
            Controls.Add(body);
            body.BringToFront();

            Label lead = new Label();
            lead.Text = "Удалить " + Core.Product + " с этого компьютера?";
            lead.Font = new Font("Segoe UI", 10.5f, FontStyle.Bold);
            lead.ForeColor = Color.FromArgb(32, 40, 46);
            lead.AutoSize = true;
            lead.Location = new Point(26, 18);
            body.Controls.Add(lead);

            Label note = new Label();
            note.Text = "Будут удалены файлы программы, ярлыки и записи в реестре.\r\nПапка установки: " + _dir;
            note.ForeColor = Ui.Muted;
            note.AutoSize = false;
            note.Location = new Point(26, 48);
            note.Size = new Size(508, 42);
            body.Controls.Add(note);

            _chkData = new CheckBox();
            _chkData.Text = "Также удалить настройки и данные (" + Core.Product + " в %APPDATA%)";
            _chkData.AutoSize = true;
            _chkData.Checked = autoPurge && !keepData;
            _chkData.Enabled = !keepData;
            _chkData.Location = new Point(26, 98);
            body.Controls.Add(_chkData);

            _bar = Ui.BuildProgress(26, 138, 508);
            _bar.Value = 0;
            body.Controls.Add(_bar);

            _lblStatus = new Label();
            _lblStatus.Text = "Нажмите «Удалить», чтобы продолжить.";
            _lblStatus.ForeColor = Color.FromArgb(82, 92, 100);
            _lblStatus.AutoSize = false;
            _lblStatus.Location = new Point(26, 162);
            _lblStatus.Size = new Size(508, 40);
            body.Controls.Add(_lblStatus);

            Button pri;
            Button sec;
            Panel footer = Ui.BuildFooter(out pri, out sec, "Удалить", "Отмена");
            Controls.Add(footer);
            _btnMain = pri;
            _btnClose = sec;
            AcceptButton = _btnMain;
            CancelButton = _btnClose;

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
            string dirOverride = null;
            for (int i = 0; i < args.Length; i++)
            {
                string a = args[i].ToLowerInvariant();
                if (a == "--silent" || a == "/s" || a == "/silent") silent = true;
                else if (a == "--no-launch") noLaunch = true;
                else if (a == "--keep-data") keepData = true;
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
                            : "  --no-launch     не запускать DR1XXCode после установки\r\n") +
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
            return InstallerMode.Run(dir, silent, noLaunch);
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
        public static int Run(string dir, bool silent, bool noLaunch)
        {
            if (silent)
            {
                string temp = null;
                try
                {
                    Core.Log("silent install start: " + dir);
                    Core.CloseRunning(dir, true, null);
                    temp = Core.ExtractPayload();
                    Core.VerifyManifest(temp);
                    long total = Core.CopyPayload(temp, dir, null);
                    Core.CreateShortcuts(dir);
                    Core.RegisterInstall(dir, total);
                    try { Directory.Delete(temp, true); } catch { }
                    Core.Log("silent install ok");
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
            using (SetupForm form = new SetupForm(dir, noLaunch))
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
