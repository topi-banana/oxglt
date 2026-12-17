//! Windowed mouse capture for WSLg.
//!
//! WSLg's Weston/RDP backend has no usable pointer capture: Wayland pointer
//! constraints can hide the pointer but cannot clip the Windows host cursor,
//! and a locked pointer suppresses all (absolute-only) RDP motion events.
//! Instead, ask a tiny Windows helper process to clip the host cursor to the
//! game window's client rectangle and recenter it near the edges so mouse look
//! has effectively unlimited range while the window stays windowed.

use std::{
    env,
    io::{BufRead, BufReader, Write},
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::Duration,
};

pub struct WslCursorClip {
    child: Child,
    stdin: ChildStdin,
    rx: Receiver<String>,
}

impl WslCursorClip {
    /// Spawns the Windows cursor-clipping helper when running under WSL.
    pub fn spawn_if_wsl() -> Option<Self> {
        if !running_under_wsl() {
            return None;
        }
        let mut child = spawn_powershell()?;
        let stdin = child.stdin.take()?;
        let stdout = child.stdout.take()?;
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        Some(Self { child, stdin, rx })
    }

    pub fn request_capture(&mut self) {
        let _ = self.stdin.write_all(b"capture\n");
        let _ = self.stdin.flush();
    }

    pub fn release(&mut self) {
        let _ = self.stdin.write_all(b"release\n");
        let _ = self.stdin.flush();
    }

    pub fn poll_events(&mut self) -> Vec<String> {
        let mut events = Vec::new();
        loop {
            match self.rx.try_recv() {
                Ok(line) => events.push(line),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => break,
            }
        }
        events
    }

    pub fn is_alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }
}

impl Drop for WslCursorClip {
    fn drop(&mut self) {
        let _ = self.stdin.write_all(b"quit\n");
        let _ = self.stdin.flush();
        // Give the helper a moment to release ClipCursor, then make sure the
        // process cannot linger.
        for _ in 0..40 {
            if matches!(self.child.try_wait(), Ok(Some(_))) {
                return;
            }
            thread::sleep(Duration::from_millis(5));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub fn running_under_wsl() -> bool {
    cfg!(target_os = "linux")
        && (env::var_os("WSL_DISTRO_NAME").is_some()
            || env::var_os("WSL2_GUI_APPS_ENABLED").is_some()
            || env::var_os("WSL_INTEROP").is_some())
}

fn spawn_powershell() -> Option<Child> {
    const CANDIDATES: [&str; 3] = [
        "powershell.exe",
        "/mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe",
        "pwsh.exe",
    ];
    for exe in CANDIDATES {
        let Ok(child) = Command::new(exe)
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                HELPER_SCRIPT,
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        else {
            continue;
        };
        return Some(child);
    }
    None
}

const HELPER_SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
Add-Type @"
using System;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;

public static class OxgltWslCursor {
    [StructLayout(LayoutKind.Sequential)]
    private struct RECT { public int Left; public int Top; public int Right; public int Bottom; }
    [StructLayout(LayoutKind.Sequential)]
    private struct POINT { public int X; public int Y; }

    private delegate bool EnumWindowsProc(IntPtr hWnd, IntPtr lParam);

    [DllImport("user32.dll")] private static extern bool EnumWindows(EnumWindowsProc cb, IntPtr lParam);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] private static extern int GetWindowText(IntPtr hWnd, StringBuilder text, int count);
    [DllImport("user32.dll")] private static extern bool IsWindowVisible(IntPtr hWnd);
    [DllImport("user32.dll")] private static extern bool GetClientRect(IntPtr hWnd, out RECT rect);
    [DllImport("user32.dll")] private static extern bool ClientToScreen(IntPtr hWnd, ref POINT pt);
    [DllImport("user32.dll")] private static extern bool ClipCursor(ref RECT rect);
    [DllImport("user32.dll")] private static extern bool ClipCursor(IntPtr rect);
    [DllImport("user32.dll")] private static extern bool GetCursorPos(out POINT pt);
    [DllImport("user32.dll")] private static extern bool SetCursorPos(int x, int y);

    private static volatile bool wantCapture = false;
    private static volatile bool quit = false;
    private static volatile int captureEpoch = 0;

    private static IntPtr FindGameWindow() {
        IntPtr found = IntPtr.Zero;
        EnumWindows((h, l) => {
            if (!IsWindowVisible(h)) return true;
            var sb = new StringBuilder(256);
            GetWindowText(h, sb, 256);
            if (sb.ToString().IndexOf("oxglt cluster client", StringComparison.OrdinalIgnoreCase) >= 0) {
                RECT r;
                if (GetClientRect(h, out r) && (r.Right - r.Left) > 200 && (r.Bottom - r.Top) > 100)
                    found = h;
            }
            return true;
        }, IntPtr.Zero);
        return found;
    }

    private static void ReadInput() {
        string line;
        while ((line = Console.ReadLine()) != null) {
            line = line.Trim();
            if (line == "capture") {
                captureEpoch++;
                wantCapture = true;
            } else if (line == "release") {
                wantCapture = false;
            } else if (line == "quit") {
                wantCapture = false;
                quit = true;
                break;
            }
        }
        wantCapture = false;
        quit = true;
    }

    public static void Run() {
        var input = new Thread(ReadInput);
        input.IsBackground = true;
        input.Start();

        bool clipped = false;
        bool acked = false;
        int handledEpoch = -1;

        while (!quit) {
            if (!wantCapture) {
                if (clipped) {
                    ClipCursor(IntPtr.Zero);
                    clipped = false;
                    Console.WriteLine("released");
                    Console.Out.Flush();
                }
                acked = false;
                handledEpoch = -1;
                Thread.Sleep(15);
                continue;
            }

            int epoch = captureEpoch;
            if (epoch != handledEpoch) {
                handledEpoch = epoch;
                acked = false;
            }

            IntPtr h = FindGameWindow();
            if (h != IntPtr.Zero) {
                RECT rc;
                if (GetClientRect(h, out rc)) {
                    POINT tl = new POINT(); tl.X = 0; tl.Y = 0;
                    POINT br = new POINT(); br.X = rc.Right; br.Y = rc.Bottom;
                    if (ClientToScreen(h, ref tl) && ClientToScreen(h, ref br)) {
                        RECT clip = new RECT();
                        clip.Left = tl.X; clip.Top = tl.Y;
                        clip.Right = br.X; clip.Bottom = br.Y;
                        if (clip.Right - clip.Left > 100 && clip.Bottom - clip.Top > 100 &&
                            ClipCursor(ref clip)) {
                            clipped = true;
                            int cx = (clip.Left + clip.Right) / 2;
                            int cy = (clip.Top + clip.Bottom) / 2;
                            POINT p;
                            if (GetCursorPos(out p)) {
                                bool recenter = !acked;
                                if (!recenter) {
                                    const int margin = 40;
                                    bool nearEdge =
                                        p.X <= clip.Left + margin || p.X >= clip.Right - 1 - margin ||
                                        p.Y <= clip.Top + margin || p.Y >= clip.Bottom - 1 - margin;
                                    recenter = nearEdge &&
                                        (Math.Abs(p.X - cx) > 4 || Math.Abs(p.Y - cy) > 4);
                                }
                                if (recenter) {
                                    SetCursorPos(cx, cy);
                                }
                            }
                            if (!acked) {
                                Console.WriteLine("clipped");
                                Console.Out.Flush();
                                acked = true;
                            }
                        }
                    }
                }
            }
            Thread.Sleep(4);
        }
        ClipCursor(IntPtr.Zero);
    }
}
"@
[OxgltWslCursor]::Run()
"#;
